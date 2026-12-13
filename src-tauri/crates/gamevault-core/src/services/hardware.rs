//! Hardware Center: CPU, GPU, RAM and temperatures.
//!
//! Rules: values that cannot be measured are `None` and shown as "not available" –
//! nothing is estimated. Sources:
//! * CPU / RAM: the operating system (via `sysinfo`).
//! * Temperatures: sensors the OS exposes. Windows has no official CPU temperature
//!   interface without a kernel driver, so it is usually `None` there.
//! * GPU: NVIDIA's NVML library (ships with the driver, loaded at runtime). For other
//!   GPUs name and VRAM come from the Windows display driver registry.

use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::params;
use serde::Serialize;

use crate::db::Database;
use crate::error::CoreResult;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CpuInfo {
    pub brand: String,
    pub vendor: String,
    pub physical_cores: Option<usize>,
    pub threads: usize,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub vendor: String,
    pub vram_total: Option<u64>,
    /// "nvml" = live values available, "driver" = only name/VRAM known.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub host_name: Option<String>,
    pub os: Option<String>,
    pub uptime_secs: Option<u64>,
    pub cpu: CpuInfo,
    pub gpus: Vec<GpuInfo>,
    pub ram_total: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GpuLive {
    pub name: String,
    pub usage_pct: Option<f32>,
    pub vram_used: Option<u64>,
    pub vram_total: Option<u64>,
    pub temp_c: Option<f32>,
    pub clock_mhz: Option<u32>,
    pub fan_pct: Option<u32>,
    pub power_w: Option<f32>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct HwSnapshot {
    /// unix seconds
    pub ts: i64,
    pub cpu_pct: f32,
    pub per_core: Vec<f32>,
    pub cpu_mhz: Option<u64>,
    pub cpu_temp_c: Option<f32>,
    pub ram_total: u64,
    pub ram_used: u64,
    pub ram_available: u64,
    pub gpus: Vec<GpuLive>,
}

impl HwSnapshot {
    pub fn ram_pct(&self) -> f32 {
        if self.ram_total == 0 {
            0.0
        } else {
            self.ram_used as f32 / self.ram_total as f32 * 100.0
        }
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ----- GPU -----------------------------------------------------------------------------

/// NVML is initialised once; `None` when there is no NVIDIA driver.
fn nvml() -> Option<&'static nvml_wrapper::Nvml> {
    static NVML: OnceLock<Option<nvml_wrapper::Nvml>> = OnceLock::new();
    NVML.get_or_init(|| match nvml_wrapper::Nvml::init() {
        Ok(n) => Some(n),
        Err(e) => {
            log::info!("NVML not available: {e}");
            None
        }
    })
    .as_ref()
}

/// Live values of NVIDIA GPUs (empty without the NVIDIA driver).
pub fn nvml_live() -> Vec<GpuLive> {
    use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
    let Some(n) = nvml() else { return Vec::new() };
    let count = n.device_count().unwrap_or(0);
    (0..count)
        .filter_map(|i| n.device_by_index(i).ok())
        .map(|d| {
            let mem = d.memory_info().ok();
            GpuLive {
                name: d.name().unwrap_or_else(|_| "NVIDIA GPU".into()),
                usage_pct: d.utilization_rates().ok().map(|u| u.gpu as f32),
                vram_used: mem.as_ref().map(|m| m.used),
                vram_total: mem.as_ref().map(|m| m.total),
                temp_c: d.temperature(TemperatureSensor::Gpu).ok().map(|t| t as f32),
                clock_mhz: d.clock_info(Clock::Graphics).ok(),
                fan_pct: d.fan_speed(0).ok(),
                power_w: d.power_usage().ok().map(|mw| mw as f32 / 1000.0),
            }
        })
        .collect()
}

/// Display adapters from the Windows driver registry (name, vendor, VRAM).
#[cfg(windows)]
fn driver_gpus() -> Vec<GpuInfo> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;
    const CLASS: &str =
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let Ok(class) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(CLASS) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for name in class.enum_keys().flatten() {
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(k) = class.open_subkey(&name) else {
            continue;
        };
        let Ok(desc) = k.get_value::<String, _>("DriverDesc") else {
            continue;
        };
        let vendor = k.get_value::<String, _>("ProviderName").unwrap_or_default();
        // Software/remote adapters are not GPUs.
        let lower = desc.to_lowercase();
        if lower.contains("basic display") || lower.contains("remote") || lower.contains("virtual")
        {
            continue;
        }
        let vram = k
            .get_value::<u64, _>("HardwareInformation.qwMemorySize")
            .ok()
            .or_else(|| {
                k.get_raw_value("HardwareInformation.MemorySize")
                    .ok()
                    .and_then(|v| {
                        (v.bytes.len() >= 4).then(|| {
                            u32::from_le_bytes([v.bytes[0], v.bytes[1], v.bytes[2], v.bytes[3]])
                                as u64
                        })
                    })
            })
            .filter(|v| *v > 0);
        out.push(GpuInfo {
            name: desc,
            vendor,
            vram_total: vram,
            source: "driver".into(),
        });
    }
    out
}

#[cfg(not(windows))]
fn driver_gpus() -> Vec<GpuInfo> {
    Vec::new()
}

pub fn gpu_info() -> Vec<GpuInfo> {
    let live = nvml_live();
    let mut out: Vec<GpuInfo> = live
        .iter()
        .map(|g| GpuInfo {
            name: g.name.clone(),
            vendor: "NVIDIA".into(),
            vram_total: g.vram_total,
            source: "nvml".into(),
        })
        .collect();
    for d in driver_gpus() {
        let dup = out.iter().any(|o| o.name.eq_ignore_ascii_case(&d.name));
        if !dup {
            out.push(d);
        }
    }
    out
}

// ----- CPU / RAM -----------------------------------------------------------------------

/// Keeps the `sysinfo` state between samples (CPU usage needs two measurements).
pub struct HwMonitor {
    sys: sysinfo::System,
    components: Option<sysinfo::Components>,
    driver_gpus: Vec<GpuInfo>,
}

impl HwMonitor {
    pub fn new() -> Option<Self> {
        let mut sys = sysinfo::System::new().ok()?;
        sys.refresh_cpu_all();
        sys.refresh_memory();
        Some(Self {
            sys,
            components: sysinfo::Components::new_with_refreshed_list().ok(),
            driver_gpus: driver_gpus(),
        })
    }

    pub fn info(&self) -> SystemInfo {
        let cpus = self.sys.cpus();
        let first = cpus.first();
        SystemInfo {
            host_name: sysinfo::System::host_name().ok(),
            os: sysinfo::System::long_os_version().ok(),
            uptime_secs: sysinfo::System::uptime().ok(),
            cpu: CpuInfo {
                brand: first
                    .map(|c| c.brand().trim().to_string())
                    .unwrap_or_default(),
                vendor: first.map(|c| c.vendor_id().to_string()).unwrap_or_default(),
                physical_cores: sysinfo::System::physical_core_count().ok(),
                threads: cpus.len(),
                arch: sysinfo::System::cpu_arch(),
            },
            gpus: gpu_info(),
            ram_total: self.sys.total_memory(),
        }
    }

    /// One measurement. Call at most every second (CPU usage is the change since the last call).
    pub fn sample(&mut self) -> HwSnapshot {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        let cpus = self.sys.cpus();
        let freq: Vec<u64> = cpus
            .iter()
            .map(|c| c.frequency())
            .filter(|f| *f > 0)
            .collect();
        let cpu_temp = self.components.as_mut().and_then(|c| {
            c.refresh(false);
            cpu_temperature(c.iter().map(|x| (x.label().to_string(), x.temperature())))
        });
        let mut gpus = nvml_live();
        // Other GPUs: name and total VRAM only (no live values without a vendor library).
        for d in &self.driver_gpus {
            if !gpus.iter().any(|g| g.name.eq_ignore_ascii_case(&d.name)) {
                gpus.push(GpuLive {
                    name: d.name.clone(),
                    vram_total: d.vram_total,
                    ..Default::default()
                });
            }
        }
        HwSnapshot {
            ts: now(),
            cpu_pct: self.sys.global_cpu_usage(),
            per_core: cpus.iter().map(|c| c.usage()).collect(),
            cpu_mhz: (!freq.is_empty()).then(|| freq.iter().sum::<u64>() / freq.len() as u64),
            cpu_temp_c: cpu_temp,
            ram_total: self.sys.total_memory(),
            ram_used: self.sys.used_memory(),
            ram_available: self.sys.available_memory(),
            gpus,
        }
    }
}

/// Picks the CPU package temperature from the sensor list (labels differ per system).
pub fn cpu_temperature(sensors: impl Iterator<Item = (String, Option<f32>)>) -> Option<f32> {
    let list: Vec<(String, f32)> = sensors
        .filter_map(|(l, t)| {
            t.filter(|v| v.is_finite() && *v > 0.0 && *v < 130.0)
                .map(|v| (l.to_lowercase(), v))
        })
        .collect();
    for key in ["package", "tctl", "tdie", "cpu"] {
        if let Some((_, v)) = list.iter().find(|(l, _)| l.contains(key)) {
            return Some(*v);
        }
    }
    let cores: Vec<f32> = list
        .iter()
        .filter(|(l, _)| l.starts_with("core"))
        .map(|(_, v)| *v)
        .collect();
    cores.iter().cloned().reduce(f32::max)
}

// ----- History -------------------------------------------------------------------------

pub fn store_sample(db: &Database, s: &HwSnapshot) -> CoreResult<()> {
    let g = s.gpus.first();
    let vram_pct = g.and_then(|g| match (g.vram_used, g.vram_total) {
        (Some(u), Some(t)) if t > 0 => Some(u as f64 / t as f64 * 100.0),
        _ => None,
    });
    db.conn()?.execute(
        "INSERT INTO hw_samples(ts, cpu_pct, ram_pct, gpu_pct, vram_pct, cpu_temp, gpu_temp, gpu_power_w)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            s.ts,
            s.cpu_pct,
            s.ram_pct(),
            g.and_then(|g| g.usage_pct),
            vram_pct,
            s.cpu_temp_c,
            g.and_then(|g| g.temp_c),
            g.and_then(|g| g.power_w)
        ],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPoint {
    pub ts: i64,
    pub cpu_pct: Option<f64>,
    pub ram_pct: Option<f64>,
    pub gpu_pct: Option<f64>,
    pub vram_pct: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub gpu_temp: Option<f64>,
}

/// Stored samples between two times, averaged into at most `max_points` buckets.
pub fn history(
    db: &Database,
    from: i64,
    to: i64,
    max_points: i64,
) -> CoreResult<Vec<HistoryPoint>> {
    let bucket = ((to - from) / max_points.max(1)).max(1);
    let conn = db.conn()?;
    let mut stmt = conn.prepare(
        "SELECT (ts / ?3) * ?3 AS b, AVG(cpu_pct), AVG(ram_pct), AVG(gpu_pct), AVG(vram_pct), AVG(cpu_temp), AVG(gpu_temp)
         FROM hw_samples WHERE ts BETWEEN ?1 AND ?2 GROUP BY b ORDER BY b",
    )?;
    let rows = stmt.query_map(params![from, to, bucket], |r| {
        Ok(HistoryPoint {
            ts: r.get(0)?,
            cpu_pct: r.get(1)?,
            ram_pct: r.get(2)?,
            gpu_pct: r.get(3)?,
            vram_pct: r.get(4)?,
            cpu_temp: r.get(5)?,
            gpu_temp: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Averages and peaks during one play session (from the stored history).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionHardware {
    pub samples: i64,
    pub cpu_avg: Option<f64>,
    pub cpu_max: Option<f64>,
    pub gpu_avg: Option<f64>,
    pub gpu_max: Option<f64>,
    pub ram_avg: Option<f64>,
    pub gpu_temp_max: Option<f64>,
}

pub fn session_hardware(db: &Database, from: i64, to: i64) -> CoreResult<SessionHardware> {
    let conn = db.conn()?;
    Ok(conn.query_row(
        "SELECT COUNT(*), AVG(cpu_pct), MAX(cpu_pct), AVG(gpu_pct), MAX(gpu_pct), AVG(ram_pct), MAX(gpu_temp)
         FROM hw_samples WHERE ts BETWEEN ?1 AND ?2",
        params![from, to],
        |r| {
            Ok(SessionHardware {
                samples: r.get(0)?,
                cpu_avg: r.get(1)?,
                cpu_max: r.get(2)?,
                gpu_avg: r.get(3)?,
                gpu_max: r.get(4)?,
                ram_avg: r.get(5)?,
                gpu_temp_max: r.get(6)?,
            })
        },
    )?)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionWithHardware {
    pub session_id: i64,
    pub game_id: i64,
    pub title: String,
    pub started_at: String,
    pub duration_secs: Option<i64>,
    pub hardware: SessionHardware,
}

/// The last finished play sessions that have stored hardware samples.
pub fn recent_sessions(db: &Database, limit: i64) -> CoreResult<Vec<SessionWithHardware>> {
    type Row = (i64, i64, String, String, Option<i64>, i64, i64);
    let list: Vec<Row> = {
        let conn = db.conn()?;
        let mut stmt = conn.prepare(
            "SELECT s.id, s.game_id, g.title, s.started_at, s.duration_seconds,
                    CAST(strftime('%s', s.started_at) AS INTEGER),
                    CAST(strftime('%s', COALESCE(s.ended_at, s.started_at)) AS INTEGER)
             FROM game_sessions s JOIN games g ON g.id = s.game_id
             WHERE s.ended_at IS NOT NULL
               AND EXISTS (SELECT 1 FROM hw_samples h
                           WHERE h.ts BETWEEN CAST(strftime('%s', s.started_at) AS INTEGER)
                                          AND CAST(strftime('%s', s.ended_at) AS INTEGER))
             ORDER BY s.started_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?;
        rows.collect::<Result<_, _>>()?
    };
    list.into_iter()
        .map(|(id, game_id, title, started_at, duration, from, to)| {
            Ok(SessionWithHardware {
                session_id: id,
                game_id,
                title,
                started_at,
                duration_secs: duration,
                hardware: session_hardware(db, from, to)?,
            })
        })
        .collect()
}

/// Deletes stored samples older than `days`.
pub fn prune_history(db: &Database, days: i64) -> CoreResult<usize> {
    let cutoff = now() - days.max(1) * 86_400;
    Ok(db
        .conn()?
        .execute("DELETE FROM hw_samples WHERE ts < ?1", [cutoff])?)
}

/// Process-wide monitor (one `sysinfo` state for the whole app).
pub fn shared() -> &'static Mutex<Option<HwMonitor>> {
    static M: OnceLock<Mutex<Option<HwMonitor>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HwMonitor::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_real_values_and_never_invents_any() {
        let mut m = HwMonitor::new().expect("process info available");
        let info = m.info();
        assert!(info.cpu.threads > 0);
        assert!(info.ram_total > 0);
        std::thread::sleep(std::time::Duration::from_millis(250));
        let s = m.sample();
        assert!((0.0..=100.0).contains(&s.cpu_pct));
        assert_eq!(s.per_core.len(), info.cpu.threads);
        assert!(s.ram_used <= s.ram_total);
        // In this test machine there is no GPU library: GPU values must be absent, not zero.
        for g in &s.gpus {
            if g.usage_pct.is_none() {
                assert!(g.temp_c.is_none() && g.power_w.is_none());
            }
        }
    }

    #[test]
    fn picks_the_cpu_package_sensor() {
        let s =
            |v: &[(&str, Option<f32>)]| cpu_temperature(v.iter().map(|(l, t)| (l.to_string(), *t)));
        assert_eq!(
            s(&[
                ("acpitz temp1", Some(27.8)),
                ("coretemp Package id 0", Some(51.0)),
                ("Core 0", Some(49.0))
            ]),
            Some(51.0)
        );
        assert_eq!(s(&[("k10temp Tctl", Some(62.5))]), Some(62.5));
        assert_eq!(
            s(&[("Core 0", Some(44.0)), ("Core 1", Some(47.0))]),
            Some(47.0)
        );
        assert_eq!(
            s(&[("nvme Composite", Some(38.0))]),
            None,
            "no CPU sensor → not available"
        );
        assert_eq!(s(&[("cpu", Some(f32::NAN))]), None);
    }

    #[test]
    fn history_buckets_and_session_summary() {
        let db = Database::open_in_memory().unwrap();
        for i in 0..10 {
            let s = HwSnapshot {
                ts: 1_000 + i * 10,
                cpu_pct: 10.0 * i as f32,
                ram_total: 100,
                ram_used: 50,
                gpus: vec![GpuLive {
                    usage_pct: Some(80.0),
                    temp_c: Some(60.0 + i as f32),
                    ..Default::default()
                }],
                ..Default::default()
            };
            store_sample(&db, &s).unwrap();
        }
        let h = history(&db, 1_000, 1_090, 5).unwrap();
        assert!(h.len() <= 6 && !h.is_empty());
        let sess = session_hardware(&db, 1_000, 1_090).unwrap();
        assert_eq!(sess.samples, 10);
        assert_eq!(sess.cpu_max, Some(90.0));
        assert_eq!(sess.gpu_temp_max, Some(69.0));
        db.conn()
            .unwrap()
            .execute_batch(
                "INSERT INTO games(id, title, sort_title, platform_id) VALUES (1, 'Doom', 'doom', 'manual');
                 INSERT INTO game_sessions(game_id, started_at, ended_at, duration_seconds, status)
                 VALUES (1, '1970-01-01T00:16:40Z', '1970-01-01T00:18:10Z', 90, 'completed');",
            )
            .unwrap();
        let rs = recent_sessions(&db, 5).unwrap();
        assert_eq!(rs.len(), 1);
        assert_eq!(rs[0].hardware.samples, 10);
        assert_eq!(prune_history(&db, 1).unwrap(), 10);
    }
}
