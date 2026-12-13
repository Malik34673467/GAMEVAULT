//! PC screen for the phone: capture a monitor, scale it down, skip unchanged pictures
//! and encode JPEG frames.
//!
//! JPEG frames instead of a video codec: very low delay (every picture stands alone,
//! nothing to wait for), no patent/licence questions, and the phone decodes them with
//! the built-in image decoder. The price is a higher data rate, which the sender keeps in
//! check with resolution, quality, frame rate and the phone's acknowledgements.
//!
//! Capturing uses the classic Windows GDI copy (BitBlt) incl. the mouse pointer. Games in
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

/// Scales BGRA down to RGB. Each output pixel averages a 2×2 block around its source
/// position – sharp enough for text, fast enough for 30 pictures per second.
pub fn scale_to_rgb(f: &Frame, max_h: u32) -> (u32, u32, Vec<u8>) {
    let (ow, oh) = target_size(f.width, f.height, max_h);
    let mut out = vec![0u8; (ow * oh * 3) as usize];
    if ow == 0 || oh == 0 || f.bgra.len() < (f.width * f.height * 4) as usize {
        return (0, 0, Vec::new());
    }
    let sw = f.width as usize;
    let sx = f.width as f32 / ow as f32;
    let sy = f.height as f32 / oh as f32;
    let maxx = f.width as usize - 1;
    let maxy = f.height as usize - 1;
    for y in 0..oh as usize {
        let y0 = ((y as f32 + 0.25) * sy) as usize;
        let y1 = (((y as f32 + 0.75) * sy) as usize).min(maxy);
        let y0 = y0.min(maxy);
        let row = y * ow as usize * 3;
        for x in 0..ow as usize {
            let x0 = (((x as f32 + 0.25) * sx) as usize).min(maxx);
            let x1 = (((x as f32 + 0.75) * sx) as usize).min(maxx);
            let p = |xx: usize, yy: usize| (yy * sw + xx) * 4;
            let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
            let px = &f.bgra;
            let o = row + x * 3;
            for (ch, src) in [(0usize, 2usize), (1, 1), (2, 0)] {
                let sum = px[a + src] as u32
                    + px[b + src] as u32
                    + px[c + src] as u32
                    + px[d + src] as u32;
                out[o + ch] = ((sum + 2) / 4) as u8;
            }
        }
    }
    (ow, oh, out)
}

/// Cheap fingerprint of a picture (every 7th byte) – equal fingerprint = nothing changed.
pub fn fingerprint(rgb: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in rgb.iter().step_by(7) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^ rgb.len() as u64
}

pub fn encode_jpeg(w: u32, h: u32, rgb: &[u8], quality: u8) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(rgb.len() / 8);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(20, 95))
        .encode(rgb, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Keeps the data rate in check: quality goes down while the phone falls behind and
/// slowly back up when it keeps pace.
#[derive(Debug, Clone)]
pub struct Pace {
    pub target_quality: u8,
    pub quality: u8,
    blocked: u32,
    sent: u32,
}

impl Pace {
    pub fn new(quality: u8) -> Self {
        let q = quality.clamp(30, 90);
        Pace {
            target_quality: q,
            quality: q,
            blocked: 0,
            sent: 0,
        }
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
                self.quality = self.quality.saturating_sub(10).max(30);
            } else if self.blocked == 0 && self.quality < self.target_quality {
                self.quality = (self.quality + 5).min(self.target_quality);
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
        BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO,
        MONITORINFOEXW, SRCCOPY,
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
                    SRCCOPY | CAPTUREBLT,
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
        let (w, h, rgb) = scale_to_rgb(&f, 144);
        assert_eq!((w, h), (288, 144));
        assert_eq!(&rgb[0..3], &[255, 0, 0], "left is red (BGRA → RGB)");
        let last = rgb.len() - 3;
        assert_eq!(&rgb[last..], &[0, 0, 255], "right is blue");
    }

    #[test]
    fn unchanged_pictures_have_the_same_fingerprint() {
        let a = frame(320, 180, |x, y| [(x % 256) as u8, (y % 256) as u8, 7]);
        let b = frame(320, 180, |x, y| [(x % 256) as u8, (y % 256) as u8, 7]);
        let mut c = b.clone();
        for i in (0..c.bgra.len()).step_by(4).take(2000) {
            c.bgra[i] = 200;
        }
        let fa = fingerprint(&scale_to_rgb(&a, 180).2);
        assert_eq!(fa, fingerprint(&scale_to_rgb(&b, 180).2));
        assert_ne!(fa, fingerprint(&scale_to_rgb(&c, 180).2));
    }

    #[test]
    fn jpeg_and_packet() {
        let f = frame(640, 360, |x, y| [(x / 3) as u8, (y / 2) as u8, 128]);
        let (w, h, rgb) = scale_to_rgb(&f, 360);
        let jpg = encode_jpeg(w, h, &rgb, 70).unwrap();
        assert_eq!(&jpg[..2], &[0xFF, 0xD8], "JPEG start marker");
        let decoded = image::load_from_memory(&jpg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (640, 360));
        let p = frame_packet(258, 640, 360, &jpg);
        assert_eq!(p[0], FRAME_SCREEN);
        assert_eq!(u32::from_be_bytes([p[1], p[2], p[3], p[4]]), 258);
        assert_eq!(u16::from_be_bytes([p[5], p[6]]), 640);
        assert_eq!(&p[9..11], &[0xFF, 0xD8]);
    }

    #[test]
    fn pace_follows_the_phone() {
        let mut p = Pace::new(75);
        for _ in 0..30 {
            p.tick(true);
        }
        assert_eq!(p.quality, 65, "falling behind → lower quality");
        for _ in 0..90 {
            p.tick(false);
        }
        assert_eq!(p.quality, 75, "keeping pace → back to the chosen quality");
    }
}
