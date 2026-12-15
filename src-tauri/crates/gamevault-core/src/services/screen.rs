//! PC screen for the phone: capture a monitor, scale it down, skip unchanged pictures
//! and encode JPEG frames.
//!
//! JPEG frames instead of a video codec: very low delay (every picture stands alone,
//! nothing to wait for), no patent/licence questions, and the phone decodes them with
//! the built-in image decoder. The price is a higher data rate, which the sender keeps in
//! check with resolution, quality, frame rate and the phone's acknowledgements.
//!
//! Capturing uses the Windows GDI copy (BitBlt) incl. the mouse pointer; scaling and
//! JPEG use SIMD. On the PC side capturing runs in parallel to scaling and encoding.
//! Games in
//! exclusive full-screen mode or DRM-protected video may show up black.

use serde::Serialize;

/// One captured picture, BGRA, top-down, `width * 4` bytes per row.
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: usize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

pub trait Grabber: Send {
    fn grab(&mut self) -> Result<Frame, String>;
}

/// Kind marker of a screen frame in the binary protocol.
pub const FRAME_SCREEN: u8 = 8;

/// `[8][seq u32 BE][width u16 BE][height u16 BE][jpeg …]`
pub fn frame_packet(seq: u32, width: u16, height: u16, jpeg: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(9 + jpeg.len());
    v.push(FRAME_SCREEN);
    v.extend_from_slice(&seq.to_be_bytes());
    v.extend_from_slice(&width.to_be_bytes());
    v.extend_from_slice(&height.to_be_bytes());
    v.extend_from_slice(jpeg);
    v
}

/// Output size for a picture of `w × h` that should be at most `max_h` high (even numbers).
pub fn target_size(w: u32, h: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (0, 0);
    }
    let max_h = max_h.clamp(144, 2160);
    if h <= max_h {
        return (w & !1, h & !1);
    }
    let nw = ((w as u64 * max_h as u64) / h as u64) as u32;
    (nw.max(2) & !1, max_h & !1)
}

/// Scales BGRA pictures (reusable – keeps its buffers between pictures). Uses a real
/// filter over all source pixels (SIMD), so text stays readable and nothing flickers when
/// a big monitor is shrunk a lot.
pub struct Scaler {
    resizer: fast_image_resize::Resizer,
}

impl Default for Scaler {
    fn default() -> Self {
        Self::new()
    }
}

impl Scaler {
    pub fn new() -> Self {
        Scaler {
            resizer: fast_image_resize::Resizer::new(),
        }
    }

    /// Scales to at most `max_h` × `percent` % high; returns `(width, height, bgra)`.
    pub fn scale(&mut self, f: &Frame, max_h: u32, percent: u8) -> (u32, u32, Vec<u8>) {
        use fast_image_resize as fr;
        let limit = (max_h as u64 * percent.clamp(25, 100) as u64 / 100) as u32;
        let (ow, oh) = target_size(f.width, f.height, limit);
        if ow == 0 || oh == 0 || f.bgra.len() < (f.width * f.height * 4) as usize {
            return (0, 0, Vec::new());
        }
        if (ow, oh) == (f.width, f.height) {
            return (ow, oh, f.bgra[..(ow * oh * 4) as usize].to_vec());
        }
        let Ok(src) = fr::images::ImageRef::new(f.width, f.height, &f.bgra, fr::PixelType::U8x4)
        else {
            return (0, 0, Vec::new());
        };
        let mut dst = fr::images::Image::new(ow, oh, fr::PixelType::U8x4);
        let opt = fr::ResizeOptions::new()
            .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Bilinear));
        if self.resizer.resize(&src, &mut dst, &opt).is_err() {
            return (0, 0, Vec::new());
        }
        (ow, oh, dst.into_vec())
    }
}

/// One-off scaling (tests, single pictures).
pub fn scale_bgra(f: &Frame, max_h: u32) -> (u32, u32, Vec<u8>) {
    Scaler::new().scale(f, max_h, 100)
}

/// Cheap fingerprint of a picture (every 7th byte) – equal fingerprint = nothing changed.
pub fn fingerprint(px: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in px.iter().step_by(7) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^ px.len() as u64
}

/// JPEG straight from BGRA (no colour conversion pass). From quality 85 on the colours
/// keep full resolution (4:4:4) – sharper coloured text; below that 4:2:0 (half the data).
pub fn encode_jpeg(w: u32, h: u32, bgra: &[u8], quality: u8) -> Result<Vec<u8>, String> {
    if w == 0 || h == 0 || w > u16::MAX as u32 || h > u16::MAX as u32 {
        return Err("size".into());
    }
    let q = quality.clamp(20, 95);
    let mut out = Vec::with_capacity(bgra.len() / 12);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, q);
    enc.set_sampling_factor(if q >= 85 {
        jpeg_encoder::SamplingFactor::F_1_1
    } else {
        jpeg_encoder::SamplingFactor::F_2_2
    });
    enc.encode(bgra, w as u16, h as u16, jpeg_encoder::ColorType::Bgra)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Keeps the data rate in check while the phone (or the network) falls behind: first a
/// little less JPEG quality, then a smaller picture – instead of a mushy picture. When the
/// phone keeps pace again, size comes back first, then quality.
#[derive(Debug, Clone)]
pub struct Pace {
    pub target_quality: u8,
    pub quality: u8,
    /// Picture height in percent of the chosen maximum.
    pub scale: u8,
    blocked: u32,
    sent: u32,
}

impl Pace {
    pub fn new(quality: u8) -> Self {
        let q = quality.clamp(30, 92);
        Pace {
            target_quality: q,
            quality: q,
            scale: 100,
            blocked: 0,
            sent: 0,
        }
    }

    fn floor(&self) -> u8 {
        self.target_quality.saturating_sub(15).max(40)
    }

    /// One tick: `waiting` = the phone has not acknowledged enough pictures yet.
    pub fn tick(&mut self, waiting: bool) {
        if waiting {
            self.blocked += 1;
        } else {
            self.sent += 1;
        }
        let n = self.blocked + self.sent;
        if n >= 30 {
            if self.blocked * 2 > n {
                if self.quality > self.floor() {
                    self.quality = self.quality.saturating_sub(5).max(self.floor());
                } else {
                    self.scale = self.scale.saturating_sub(15).max(55);
                }
            } else if self.blocked == 0 {
                if self.scale < 100 {
                    self.scale = (self.scale + 15).min(100);
                } else if self.quality < self.target_quality {
                    self.quality = (self.quality + 5).min(self.target_quality);
                }
            }
            self.blocked = 0;
            self.sent = 0;
        }
    }
}

// ----- Windows capture --------------------------------------------------------------------

#[cfg(windows)]
mod gdi {
    use super::{Frame, Grabber, MonitorInfo};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors,
        GdiFlush, GetDC, GetMonitorInfoW, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
        BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO, MONITORINFOEXW,
        SRCCOPY,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DrawIconEx, GetCursorInfo, GetIconInfo, CURSORINFO, CURSOR_SHOWING, DI_NORMAL, ICONINFO,
    };

    const MONITORINFOF_PRIMARY: u32 = 1;

    unsafe extern "system" fn collect(
        m: HMONITOR,
        _dc: HDC,
        _r: *mut RECT,
        data: LPARAM,
    ) -> windows_sys::core::BOOL {
        let list = &mut *(data as *mut Vec<MonitorInfo>);
        let mut mi: MONITORINFOEXW = std::mem::zeroed();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO) != 0 {
            let r = mi.monitorInfo.rcMonitor;
            let len = mi
                .szDevice
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(mi.szDevice.len());
            let device = String::from_utf16_lossy(&mi.szDevice[..len]);
            list.push(MonitorInfo {
                id: list.len(),
                name: device.trim_start_matches(r"\\.\").to_string(),
                x: r.left,
                y: r.top,
                width: (r.right - r.left).max(0) as u32,
                height: (r.bottom - r.top).max(0) as u32,
                primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        1
    }

    pub fn monitors() -> Vec<MonitorInfo> {
        let mut v: Vec<MonitorInfo> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                null(),
                Some(collect),
                &mut v as *mut Vec<MonitorInfo> as LPARAM,
            );
        }
        v
    }

    pub struct Gdi {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        screen: HDC,
        mem: HDC,
        bmp: HBITMAP,
        old: HGDIOBJ,
        bits: *mut u8,
    }

    // The handles are only used from the one capture thread that owns the grabber.
    unsafe impl Send for Gdi {}

    impl Gdi {
        pub fn new(m: &MonitorInfo) -> Result<Self, String> {
            let (w, h) = (m.width as i32, m.height as i32);
            if w <= 0 || h <= 0 {
                return Err("monitor_size".into());
            }
            unsafe {
                let screen = GetDC(null_mut());
                if screen.is_null() {
                    return Err("no_screen_dc".into());
                }
                let mem = CreateCompatibleDC(screen);
                let mut bi: BITMAPINFO = std::mem::zeroed();
                bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bi.bmiHeader.biWidth = w;
                bi.bmiHeader.biHeight = -h; // top-down rows
                bi.bmiHeader.biPlanes = 1;
                bi.bmiHeader.biBitCount = 32;
                bi.bmiHeader.biCompression = BI_RGB;
                let mut bits: *mut core::ffi::c_void = null_mut();
                let bmp = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                if mem.is_null() || bmp.is_null() || bits.is_null() {
                    if !bmp.is_null() {
                        DeleteObject(bmp as HGDIOBJ);
                    }
                    if !mem.is_null() {
                        DeleteDC(mem);
                    }
                    ReleaseDC(null_mut(), screen);
                    return Err("capture_setup".into());
                }
                let old = SelectObject(mem, bmp as HGDIOBJ);
                Ok(Gdi {
                    x: m.x,
                    y: m.y,
                    w,
                    h,
                    screen,
                    mem,
                    bmp,
                    old,
                    bits: bits as *mut u8,
                })
            }
        }

        unsafe fn draw_cursor(&self) {
            let mut ci: CURSORINFO = std::mem::zeroed();
            ci.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
            if GetCursorInfo(&mut ci) == 0 || ci.flags & CURSOR_SHOWING == 0 || ci.hCursor.is_null()
            {
                return;
            }
            let mut ii: ICONINFO = std::mem::zeroed();
            if GetIconInfo(ci.hCursor, &mut ii) == 0 {
                return;
            }
            DrawIconEx(
                self.mem,
                ci.ptScreenPos.x - self.x - ii.xHotspot as i32,
                ci.ptScreenPos.y - self.y - ii.yHotspot as i32,
                ci.hCursor,
                0,
                0,
                0,
                null_mut(),
                DI_NORMAL,
            );
            if !ii.hbmMask.is_null() {
                DeleteObject(ii.hbmMask as HGDIOBJ);
            }
            if !ii.hbmColor.is_null() {
                DeleteObject(ii.hbmColor as HGDIOBJ);
            }
        }
    }

    impl Grabber for Gdi {
        fn grab(&mut self) -> Result<Frame, String> {
            unsafe {
                if BitBlt(
                    self.mem,
                    0,
                    0,
                    self.w,
                    self.h,
                    self.screen,
                    self.x,
                    self.y,
                    // No CAPTUREBLT: with the desktop compositor it is not needed, and it
                    // made every copy several times slower and the mouse pointer flicker.
                    SRCCOPY,
                ) == 0
                {
                    return Err("capture_failed".into());
                }
                self.draw_cursor();
                GdiFlush();
                let len = (self.w * self.h * 4) as usize;
                let bgra = std::slice::from_raw_parts(self.bits, len).to_vec();
                Ok(Frame {
                    width: self.w as u32,
                    height: self.h as u32,
                    bgra,
                })
            }
        }
    }

    impl Drop for Gdi {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.mem, self.old);
                DeleteObject(self.bmp as HGDIOBJ);
                DeleteDC(self.mem);
                ReleaseDC(null_mut(), self.screen);
            }
        }
    }
}

/// Monitors of this PC (empty on other systems).
pub fn monitors() -> Vec<MonitorInfo> {
    #[cfg(windows)]
    {
        gdi::monitors()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// A grabber for monitor `id` (or the primary one).
pub fn grabber(id: Option<usize>) -> Result<Box<dyn Grabber>, String> {
    let list = monitors();
    let m = id
        .and_then(|i| list.iter().find(|m| m.id == i))
        .or_else(|| list.iter().find(|m| m.primary))
        .or_else(|| list.first())
        .cloned()
        .ok_or_else(|| "windows_only".to_string())?;
    #[cfg(windows)]
    {
        Ok(Box::new(gdi::Gdi::new(&m)?))
    }
    #[cfg(not(windows))]
    {
        let _ = m;
        Err("windows_only".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Frame {
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let [r, g, b] = f(x, y);
                bgra.extend_from_slice(&[b, g, r, 255]);
            }
        }
        Frame {
            width: w,
            height: h,
            bgra,
        }
    }

    #[test]
    fn sizes() {
        assert_eq!(target_size(1920, 1080, 720), (1280, 720));
        assert_eq!(target_size(2560, 1440, 720), (1280, 720));
        assert_eq!(target_size(1280, 720, 1080), (1280, 720), "never scaled up");
        assert_eq!(target_size(1366, 768, 480), (852, 480));
        assert_eq!(target_size(0, 0, 720), (0, 0));
    }

    #[test]
    fn scaling_keeps_colours_and_detail() {
        // Left half red, right half blue.
        let f = frame(
            400,
            200,
            |x, _| if x < 200 { [255, 0, 0] } else { [0, 0, 255] },
        );
        let (w, h, px) = scale_bgra(&f, 144);
        assert_eq!((w, h), (288, 144));
        assert_eq!(&px[0..3], &[0, 0, 255], "left is red (BGRA order)");
        let last = px.len() - 4;
        assert_eq!(&px[last..last + 3], &[255, 0, 0], "right is blue");
        // Smaller step of the pace (85 %).
        let (w, h, _) = Scaler::new().scale(&f, 200, 85);
        assert_eq!((w, h), (340, 170));
        // Same size: copied as it is.
        let (w, h, px) = Scaler::new().scale(&f, 1080, 100);
        assert_eq!((w, h, px.len()), (400, 200, 400 * 200 * 4));
    }

    #[test]
    fn fine_text_survives_strong_shrinking() {
        // 1-pixel black/white stripes, shrunk to a third: must become even grey,
        // not random stripes (which would flicker and look mushy on the phone).
        let f = frame(
            1200,
            600,
            |x, _| if x % 2 == 0 { [0, 0, 0] } else { [255; 3] },
        );
        let (_, _, px) = scale_bgra(&f, 200);
        let greys: Vec<u8> = px.chunks(4).take(300).map(|p| p[1]).collect();
        assert!(
            greys.iter().all(|g| (100..=155).contains(g)),
            "{:?}",
            &greys[..10]
        );
    }

    #[test]
    fn unchanged_pictures_have_the_same_fingerprint() {
        let a = frame(320, 180, |x, y| [(x % 256) as u8, (y % 256) as u8, 7]);
        let b = frame(320, 180, |x, y| [(x % 256) as u8, (y % 256) as u8, 7]);
        let mut c = b.clone();
        for i in (0..c.bgra.len()).step_by(4).take(2000) {
            c.bgra[i] = 200;
        }
        let fa = fingerprint(&scale_bgra(&a, 180).2);
        assert_eq!(fa, fingerprint(&scale_bgra(&b, 180).2));
        assert_ne!(fa, fingerprint(&scale_bgra(&c, 180).2));
    }

    #[test]
    fn jpeg_and_packet() {
        let f = frame(640, 360, |x, y| [(x / 3) as u8, (y / 2) as u8, 128]);
        let (w, h, px) = scale_bgra(&f, 360);
        for q in [60, 90] {
            let jpg = encode_jpeg(w, h, &px, q).unwrap();
            assert_eq!(&jpg[..2], &[0xFF, 0xD8], "JPEG start marker");
            let decoded = image::load_from_memory(&jpg).unwrap().to_rgb8();
            assert_eq!((decoded.width(), decoded.height()), (640, 360));
            // Colours survive (BGRA read correctly): pixel (300, 100) = (100, 50, 128).
            let p = decoded.get_pixel(300, 100).0;
            assert!(
                p[0].abs_diff(100) < 12 && p[1].abs_diff(50) < 12 && p[2].abs_diff(128) < 12,
                "{p:?}"
            );
        }
        let jpg = encode_jpeg(w, h, &px, 70).unwrap();
        let p = frame_packet(258, 640, 360, &jpg);
        assert_eq!(p[0], FRAME_SCREEN);
        assert_eq!(u32::from_be_bytes([p[1], p[2], p[3], p[4]]), 258);
        assert_eq!(u16::from_be_bytes([p[5], p[6]]), 640);
        assert_eq!(&p[9..11], &[0xFF, 0xD8]);
    }

    #[test]
    fn pace_follows_the_phone() {
        let mut p = Pace::new(75);
        let behind = |p: &mut Pace| (0..30).for_each(|_| p.tick(true));
        let fine = |p: &mut Pace| (0..30).for_each(|_| p.tick(false));
        behind(&mut p);
        assert_eq!(
            (p.quality, p.scale),
            (70, 100),
            "falling behind → a bit less quality first"
        );
        for _ in 0..3 {
            behind(&mut p);
        }
        assert_eq!(
            (p.quality, p.scale),
            (60, 85),
            "quality floor reached → smaller picture"
        );
        for _ in 0..10 {
            behind(&mut p);
        }
        assert_eq!((p.quality, p.scale), (60, 55), "never below 55 %");
        fine(&mut p);
        assert_eq!(
            (p.quality, p.scale),
            (60, 70),
            "keeping pace → size comes back first"
        );
        for _ in 0..10 {
            fine(&mut p);
        }
        assert_eq!((p.quality, p.scale), (75, 100), "then the chosen quality");
    }
}
