//! Protects the REMOTE server against guessing and flooding.
//!
//! * Only addresses of the own networks may connect (home network, cable, Tailscale) –
//!   never an address from the open internet, even if somebody opens the router port.
//! * Too many wrong logins or pairing codes from one address lock it out for a while.
//! * The number of open connections is limited, in total and per address.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Open connections in total. A phone needs one or two, a few more while it tries
/// several addresses at once.
pub const MAX_OPEN: usize = 48;
/// Open connections per address.
pub const MAX_OPEN_PER_IP: usize = 12;
/// Wrong logins/codes from one address within [`WINDOW`] until it is locked out.
pub const MAX_FAILS: u32 = 8;
pub const WINDOW: Duration = Duration::from_secs(5 * 60);
/// First lock-out; doubles with every further one, up to [`MAX_LOCK`].
pub const LOCK: Duration = Duration::from_secs(5 * 60);
pub const MAX_LOCK: Duration = Duration::from_secs(60 * 60);
/// Remembered addresses (older ones are forgotten first).
const MAX_ENTRIES: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Address from the internet.
    NotLocal,
    /// Too many wrong logins.
    Locked,
    /// Too many open connections.
    Busy,
}

#[derive(Debug)]
struct Entry {
    open: usize,
    fails: u32,
    since: Instant,
    locked_until: Option<Instant>,
    locks: u32,
}

impl Entry {
    fn forgive(&mut self) {
        self.fails = 0;
        self.locks = 0;
        self.locked_until = None;
    }
}

#[derive(Default)]
struct State {
    open: usize,
    ips: HashMap<IpAddr, Entry>,
}

#[derive(Default)]
pub struct Guard {
    state: Mutex<State>,
}

/// Home network, loopback (USB cable), link-local and Tailscale (100.64.0.0/10).
pub fn is_own_network(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || (o[0] == 100 && (64..128).contains(&o[1]))
        }
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_own_network(IpAddr::V4(v4)),
            None => {
                let s = v6.segments();
                v6.is_loopback() || (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80
            }
        },
    }
}

/// One open connection; counts itself out when dropped.
pub struct Permit {
    guard: Arc<Guard>,
    ip: IpAddr,
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut s = self.guard.lock();
        s.open = s.open.saturating_sub(1);
        if let Some(e) = s.ips.get_mut(&self.ip) {
            e.open = e.open.saturating_sub(1);
        }
    }
}

impl Guard {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A new connection wants in.
    pub fn enter(self: &Arc<Self>, ip: IpAddr) -> Result<Permit, Refusal> {
        self.enter_at(ip, Instant::now())
    }

    fn enter_at(self: &Arc<Self>, ip: IpAddr, now: Instant) -> Result<Permit, Refusal> {
        if !is_own_network(ip) {
            return Err(Refusal::NotLocal);
        }
        let mut s = self.lock();
        if s.ips.len() >= MAX_ENTRIES {
            s.ips.retain(|_, e| {
                e.open > 0
                    || e.locked_until.map(|t| t > now).unwrap_or(false)
                    || now.duration_since(e.since) < WINDOW
            });
        }
        if s.open >= MAX_OPEN {
            return Err(Refusal::Busy);
        }
        let e = s.ips.entry(ip).or_insert(Entry {
            open: 0,
            fails: 0,
            since: now,
            locked_until: None,
            locks: 0,
        });
        if e.locked_until.map(|t| t > now).unwrap_or(false) {
            return Err(Refusal::Locked);
        }
        if e.open >= MAX_OPEN_PER_IP {
            return Err(Refusal::Busy);
        }
        e.open += 1;
        s.open += 1;
        Ok(Permit {
            guard: self.clone(),
            ip,
        })
    }

    /// A wrong login or pairing code. Returns `true` if this locks the address out.
    pub fn failed(&self, ip: IpAddr) -> bool {
        self.failed_at(ip, Instant::now())
    }

    fn failed_at(&self, ip: IpAddr, now: Instant) -> bool {
        let mut s = self.lock();
        let Some(e) = s.ips.get_mut(&ip) else {
            return false;
        };
        if now.duration_since(e.since) > WINDOW {
            e.fails = 0;
            e.since = now;
        }
        e.fails += 1;
        if e.fails < MAX_FAILS {
            return false;
        }
        let time = LOCK
            .checked_mul(1 << e.locks.min(6))
            .unwrap_or(MAX_LOCK)
            .min(MAX_LOCK);
        e.locks += 1;
        e.fails = 0;
        e.since = now;
        e.locked_until = Some(now + time);
        true
    }

    /// A correct login: earlier mistakes are forgotten.
    pub fn succeeded(&self, ip: IpAddr) {
        if let Some(e) = self.lock().ips.get_mut(&ip) {
            e.forgive();
        }
    }

    /// The user wants to connect a phone right now (he opened the pairing window at the PC):
    /// a phone that was locked out gets a new chance instead of an unexplained silence.
    /// Guessing gains nothing – the code is new every time and he still has to agree.
    pub fn forgive_all(&self) {
        self.lock().ips.values_mut().for_each(Entry::forgive);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn only_own_networks() {
        for ok in [
            "192.168.178.58",
            "10.0.0.4",
            "172.16.3.1",
            "127.0.0.1",
            "169.254.1.1",
            "100.101.102.103",
            "::1",
            "fd7a:115c:a1e0::1",
            "::ffff:192.168.1.2",
        ] {
            assert!(is_own_network(ip(ok)), "{ok}");
        }
        for bad in [
            "8.8.8.8",
            "172.32.0.1",
            "100.128.0.1",
            "100.63.0.1",
            "93.184.216.34",
            "2001:4860:4860::8888",
            "::ffff:8.8.8.8",
        ] {
            assert!(!is_own_network(ip(bad)), "{bad}");
        }
        assert_eq!(
            Guard::new().enter(ip("8.8.8.8")).err(),
            Some(Refusal::NotLocal)
        );
    }

    #[test]
    fn wrong_logins_lock_one_address_only() {
        let g = Guard::new();
        let (bad, good) = (ip("192.168.1.66"), ip("192.168.1.7"));
        let t = Instant::now();
        let _a = g.enter_at(bad, t).unwrap();
        let _b = g.enter_at(good, t).unwrap();
        for i in 1..MAX_FAILS {
            assert!(!g.failed_at(bad, t), "{i}");
        }
        assert!(g.failed_at(bad, t), "locked now");
        assert_eq!(g.enter_at(bad, t).err(), Some(Refusal::Locked));
        assert!(g.enter_at(good, t).is_ok(), "others are not affected");
        // The lock ends …
        let later = t + LOCK + Duration::from_secs(1);
        assert!(g.enter_at(bad, later).is_ok());
        // … and the next one is longer.
        for _ in 0..MAX_FAILS {
            g.failed_at(bad, later);
        }
        let again = later + LOCK + Duration::from_secs(1);
        assert_eq!(g.enter_at(bad, again).err(), Some(Refusal::Locked));
        assert!(g
            .enter_at(bad, later + LOCK * 2 + Duration::from_secs(1))
            .is_ok());
    }

    #[test]
    fn old_mistakes_and_a_correct_login_are_forgotten() {
        let g = Guard::new();
        let a = ip("192.168.1.8");
        let t = Instant::now();
        let _p = g.enter_at(a, t).unwrap();
        for _ in 1..MAX_FAILS {
            g.failed_at(a, t);
        }
        let later = t + WINDOW + Duration::from_secs(1);
        assert!(!g.failed_at(a, later), "the old ones do not count any more");
        for _ in 0..(MAX_FAILS - 2) {
            assert!(!g.failed_at(a, later));
        }
        g.succeeded(a);
        assert!(!g.failed_at(a, later));
    }

    #[test]
    fn pairing_at_the_pc_gives_a_new_chance() {
        let g = Guard::new();
        let a = ip("192.168.1.20");
        let t = Instant::now();
        let _p = g.enter_at(a, t).unwrap();
        for _ in 0..MAX_FAILS {
            g.failed_at(a, t);
        }
        assert_eq!(g.enter_at(a, t).err(), Some(Refusal::Locked));
        g.forgive_all();
        assert!(g.enter_at(a, t).is_ok());
    }

    #[test]
    fn open_connections_are_limited_and_given_back() {
        let g = Guard::new();
        let a = ip("192.168.1.9");
        let mut open: Vec<Permit> = (0..MAX_OPEN_PER_IP).map(|_| g.enter(a).unwrap()).collect();
        assert_eq!(g.enter(a).err(), Some(Refusal::Busy));
        open.pop();
        assert!(g.enter(a).is_ok());
        drop(open);
        let mut all = Vec::new();
        for i in 0..MAX_OPEN {
            all.push(
                g.enter(ip(&format!("10.0.{}.{}", i / 200, i % 200 + 1)))
                    .unwrap(),
            );
        }
        assert_eq!(g.enter(a).err(), Some(Refusal::Busy), "limit in total");
        drop(all);
        assert!(g.enter(a).is_ok());
    }

    #[test]
    fn the_memory_stays_small() {
        let g = Guard::new();
        let t = Instant::now();
        for i in 0..3000u32 {
            let a = IpAddr::V4(Ipv4Addr::from(0x0a00_0001 + i));
            // Each address much later than the one before.
            drop(g.enter_at(a, t + WINDOW * 2 * i));
        }
        assert!(g.lock().ips.len() <= MAX_ENTRIES);
    }
}
