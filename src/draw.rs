//! Colors, fonts and smooth shapes.
use crate::lang;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Graphics::GdiPlus::*;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::Accessibility::HIGHCONTRASTW;
use windows_sys::Win32::UI::Controls::SetWindowTheme;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

/// 0xRRGGBB for GDI.
pub fn cr(c: u32) -> COLORREF {
    (c & 0xff) << 16 | (c & 0xff00) | c >> 16
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: u32,
    pub card: u32,
    pub line: u32,
    pub dash: u32,
    pub hot: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_hot: u32,
    pub on_accent: u32,
    pub danger: u32,
    pub danger_hot: u32,
    pub bg_brush: HBRUSH,
    pub card_brush: HBRUSH,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            dark: false,
            bg: 0xffffff,
            card: 0xf7f8fa,
            line: 0xe3e5ea,
            dash: 0xc3c8d2,
            hot: 0xeceef2,
            text: 0x15171c,
            muted: 0x646b78,
            accent: 0x2563eb,
            accent_hot: 0x1d4fc4,
            on_accent: 0xffffff,
            danger: 0xdc2626,
            danger_hot: 0xb91c1c,
            bg_brush: null_mut(),
            card_brush: null_mut(),
        }
    }
}

impl Theme {
    /// Light or dark as Windows is set; its own colors in a contrast theme.
    pub fn current() -> Theme {
        // SAFETY: sizes match the variables.
        unsafe {
            let (mut light, mut n) = (1u32, 4u32);
            let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
            RegGetValueW(HKEY_CURRENT_USER, key, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, null_mut(), &mut light as *mut u32 as *mut _, &mut n);
            let mut t = Theme::default();
            if light == 0 {
                t = Theme {
                    dark: true,
                    bg: 0x17181b,
                    card: 0x1f2125,
                    line: 0x32353c,
                    dash: 0x4a4f59,
                    hot: 0x2b2e34,
                    text: 0xecedef,
                    muted: 0xa0a6b1,
                    accent: 0x3b74ee,
                    accent_hot: 0x2f63d6,
                    danger: 0xd93636,
                    danger_hot: 0xbd2a2a,
                    ..t
                };
            }
            let mut hc: HIGHCONTRASTW = std::mem::zeroed();
            hc.cbSize = size_of::<HIGHCONTRASTW>() as u32;
            if SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, &mut hc as *mut _ as *mut _, 0) != 0 && hc.dwFlags & 1 != 0 {
                let c = |i| cr(GetSysColor(i)); // the swap is its own inverse
                let (bg, text, hi, on) = (c(COLOR_WINDOW), c(COLOR_WINDOWTEXT), c(COLOR_HIGHLIGHT), c(COLOR_HIGHLIGHTTEXT));
                t = Theme { bg, card: bg, line: text, dash: text, hot: bg, text, muted: text, accent: hi, accent_hot: hi, on_accent: on, danger: hi, danger_hot: hi, ..t };
            }
            t.bg_brush = CreateSolidBrush(cr(t.bg));
            t.card_brush = CreateSolidBrush(cr(t.card));
            t
        }
    }
    pub fn free(self) {
        for b in [self.bg_brush, self.card_brush].into_iter().filter(|b| !b.is_null()) {
            // SAFETY: made in `current`, no longer used.
            unsafe { DeleteObject(b) };
        }
    }
    /// A title bar in the color of the window (Windows 11; elsewhere just light or dark).
    pub fn title_bar(&self, h: HWND) {
        for (what, v) in [(20, self.dark as u32), (35, cr(self.bg)), (36, cr(self.text))] {
            // SAFETY: a 4-byte value; unknown attributes only return an error.
            unsafe { DwmSetWindowAttribute(h, what, &v as *const u32 as *const _, 4) };
        }
    }
}

pub fn theme_scrollbar(h: HWND, dark: bool) {
    // SAFETY: zero-terminated names.
    unsafe { SetWindowTheme(h, if dark { w!("DarkMode_Explorer") } else { w!("Explorer") }, null()) };
}

/// Whether Windows is set to show animations.
pub fn animations() -> bool {
    let mut on = 1i32;
    // SAFETY: a BOOL out.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as *mut _, 0) };
    on != 0
}

#[derive(Clone, Copy)]
pub struct Fonts {
    pub body: HFONT,
    pub button: HFONT,
    pub head: HFONT,
    pub timer: HFONT,
    pub text: HFONT,
}

impl Default for Fonts {
    fn default() -> Self {
        Fonts { body: null_mut(), button: null_mut(), head: null_mut(), timer: null_mut(), text: null_mut() }
    }
}

impl Fonts {
    pub fn new(dpi: i32) -> Fonts {
        // SAFETY: zero-terminated names; the DC is released.
        let font = |px: i32, weight: u32| unsafe {
            let make = |name| CreateFontW(-px * dpi / 96, 0, 0, 0, weight as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, name);
            if lang::fa() {
                return make(if weight < 600 { w!("Vazirmatn") } else { w!("Vazirmatn SemiBold") });
            }
            // the Windows 11 face if it is there, else Segoe UI
            let new = make(if px > 18 { w!("Segoe UI Variable Display") } else { w!("Segoe UI Variable Text") });
            let dc = GetDC(null_mut());
            let old = SelectObject(dc, new);
            let mut b = [0u16; 64];
            GetTextFaceW(dc, 64, b.as_mut_ptr());
            SelectObject(dc, old);
            ReleaseDC(null_mut(), dc);
            if String::from_utf16_lossy(&b).starts_with("Segoe UI Var") {
                return new;
            }
            DeleteObject(new);
            make(w!("Segoe UI"))
        };
        Fonts { body: font(14, 400), button: font(14, 600), head: font(22, 600), timer: font(42, 600), text: font(17, 400) }
    }
    pub fn free(self) {
        for f in [self.body, self.button, self.head, self.timer, self.text].into_iter().filter(|f| !f.is_null()) {
            // SAFETY: made in `new`, no longer used by any control.
            unsafe { DeleteObject(f) };
        }
    }
}

fn measure<R>(h: HWND, f: HFONT, run: impl FnOnce(HDC) -> R) -> R {
    // SAFETY: the DC is put back as it was.
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, f);
        let r = run(dc);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        r
    }
}
pub fn text_width(h: HWND, f: HFONT, s: &str) -> i32 {
    let s: Vec<u16> = s.encode_utf16().collect();
    let mut z = SIZE { cx: 0, cy: 0 };
    // SAFETY: length given.
    measure(h, f, |dc| unsafe { GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut z) });
    z.cx
}
pub fn line_height(h: HWND, f: HFONT) -> i32 {
    // SAFETY: a plain struct out.
    measure(h, f, |dc| unsafe {
        let mut m: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(dc, &mut m);
        m.tmHeight
    })
}

/// `r` as seen in a mirror `w` wide, when the program is in Persian.
pub fn mirror(r: RECT, w: i32) -> RECT {
    if lang::fa() { RECT { left: w - r.right, right: w - r.left, ..r } } else { r }
}

/// One line of text, vertically centered, or with DT_WORDBREAK several from the top. In Persian, DT_LEFT means the side where reading starts: the right.
pub fn text(dc: HDC, f: HFONT, color: u32, s: &str, mut r: RECT, how: u32) {
    let how = if !lang::fa() { how } else { DT_RTLREADING | if how & DT_CENTER == 0 { how ^ DT_RIGHT } else { how } };
    if s.is_empty() {
        return; // an empty string has no valid address to pass
    }
    let s: Vec<u16> = s.encode_utf16().collect();
    // SAFETY: length given; the font is deselected again.
    unsafe {
        let old = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, cr(color));
        let lines = if how & DT_WORDBREAK == 0 { DT_SINGLELINE | DT_VCENTER } else { 0 };
        DrawTextW(dc, s.as_ptr(), s.len() as i32, &mut r, how | lines | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

/// Draws off screen, then shows it at once.
pub fn buffered(dc: HDC, r: RECT, paint: impl FnOnce(HDC, RECT)) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    // SAFETY: everything made here is freed here.
    unsafe {
        let m = CreateCompatibleDC(dc);
        let b = CreateCompatibleBitmap(dc, w.max(1), h.max(1));
        let old = SelectObject(m, b);
        paint(m, RECT { left: 0, top: 0, right: w, bottom: h });
        BitBlt(dc, r.left, r.top, w, h, m, 0, 0, SRCCOPY);
        SelectObject(m, old);
        DeleteObject(b);
        DeleteDC(m);
    }
}

/// Shows a borderless window with see-through surroundings. `paint` must stay inside one round shape that fills the size.
pub fn floating(h: HWND, at: POINT, w: i32, tall: i32, paint: impl Fn(&Canvas, HDC)) {
    // SAFETY: the pixels are used while their bitmap lives; everything made here is freed here.
    unsafe {
        let screen = GetDC(null_mut());
        let mut i: BITMAPINFO = std::mem::zeroed();
        i.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -tall, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        // GDI text has no transparency, so everything is drawn on black and on white: what differs is see-through
        let mut on = [null_mut(), null_mut()].map(|_: *mut u8| {
            let mut px = null_mut();
            let m = CreateCompatibleDC(screen);
            let b = CreateDIBSection(screen, &i, DIB_RGB_COLORS, &mut px, null_mut(), 0);
            (m, b, SelectObject(m, b), px as *mut u8)
        });
        for (k, (m, ..)) in on.iter().enumerate() {
            let c = Canvas::new(*m);
            c.fill(RECT { left: 0, top: 0, right: w, bottom: tall }, if k == 0 { 0 } else { 0xffffff });
            paint(&c, *m);
        }
        GdiFlush();
        let n = (w * tall * 4) as usize;
        let (black, white) = (std::slice::from_raw_parts_mut(on[0].3, n), std::slice::from_raw_parts(on[1].3, n));
        for (b, w) in black.chunks_exact_mut(4).zip(white.chunks_exact(4)) {
            b[3] = 255 - w[1].saturating_sub(b[1]);
            for k in 0..3 {
                b[k] = b[k].min(b[3]);
            }
        }
        #[cfg(feature = "shot")]
        if let Some(p) = std::env::var("HAMNEVIS_SHOT").ok() {
            let _ = std::fs::write(p + &format!("pill-{w}x{tall}.bgra"), &*black);
        }
        let (size, zero) = (SIZE { cx: w, cy: tall }, POINT { x: 0, y: 0 });
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        UpdateLayeredWindow(h, screen, &at, &size, on[0].0, &zero, 0, &blend, ULW_ALPHA);
        for (m, b, old, _) in on.iter_mut() {
            SelectObject(*m, *old);
            DeleteObject(*b);
            DeleteDC(*m);
        }
        ReleaseDC(null_mut(), screen);
    }
}

pub fn init() {
    // SAFETY: once, at the start; kept until the program ends.
    unsafe {
        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, std::mem::zeroed());
        input.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &input, null_mut());
        // for the Persian interface; only this program sees them, nothing is installed
        for f in [&include_bytes!("../res/fonts/Vazirmatn-Regular.ttf")[..], include_bytes!("../res/fonts/Vazirmatn-SemiBold.ttf")] {
            let mut n = 0;
            AddFontMemResourceEx(f.as_ptr() as *const _, f.len() as u32, null(), &mut n);
        }
        // Lets scroll bars and file dialogs follow dark mode. Windows has no documented call for it; this one (uxtheme
        // #135, SetPreferredAppMode) has meant the same since build 18362.
        let (mut b, mut n) = ([0u16; 16], 32u32);
        RegGetValueW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), w!("CurrentBuildNumber"), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut _, &mut n);
        let build: u32 = String::from_utf16_lossy(&b).trim_end_matches('\0').parse().unwrap_or(0);
        if build >= 18362 && let Some(f) = GetProcAddress(LoadLibraryW(w!("uxtheme.dll")), 135 as *const u8) {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            set(1);
        }
    }
}

pub struct Canvas(*mut GpGraphics);

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: made in `new`.
        unsafe { GdipDeleteGraphics(self.0) };
    }
}

impl Canvas {
    pub fn new(dc: HDC) -> Canvas {
        let mut g = null_mut();
        // SAFETY: a valid DC.
        unsafe {
            GdipCreateFromHDC(dc, &mut g);
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        }
        Canvas(g)
    }
    pub fn fill(&self, r: RECT, c: u32) {
        // SAFETY: the brush is freed.
        unsafe {
            let mut b = null_mut();
            GdipCreateSolidFill(0xff000000 | c, &mut b);
            GdipFillRectangleI(self.0, b as *mut _, r.left, r.top, r.right - r.left, r.bottom - r.top);
            GdipDeleteBrush(b as *mut _);
        }
    }
    /// A rounded rectangle; the line lies inside it.
    pub fn round(&self, r: RECT, radius: i32, fill: Option<u32>, line: Option<u32>, dashed: bool, width: i32) {
        let lw = if line.is_some() { width.max(1) as f32 } else { 0.0 };
        let (x, y) = (r.left as f32 + lw / 2.0, r.top as f32 + lw / 2.0);
        let (w, h) = ((r.right - r.left) as f32 - lw, (r.bottom - r.top) as f32 - lw);
        let d = (2.0 * radius as f32 - lw).min(w).min(h).max(0.1);
        // SAFETY: everything made here is freed here.
        unsafe {
            let mut p = null_mut();
            GdipCreatePath(FillModeAlternate, &mut p);
            GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(p);
            if let Some(c) = fill {
                let mut b = null_mut();
                GdipCreateSolidFill(0xff000000 | c, &mut b);
                GdipFillPath(self.0, b as *mut _, p);
                GdipDeleteBrush(b as *mut _);
            }
            if let Some(c) = line {
                let mut pen = null_mut();
                GdipCreatePen1(0xff000000 | c, if dashed { lw * 1.5 } else { lw }, UnitPixel, &mut pen);
                if dashed {
                    let dash = [4.0f32, 4.0];
                    GdipSetPenDashArray(pen, dash.as_ptr(), 2);
                }
                GdipDrawPath(self.0, pen, p);
                GdipDeletePen(pen);
            }
            GdipDeletePath(p);
        }
    }
    /// A small "v" centered on x, y.
    pub fn chevron(&self, x: i32, y: i32, s: i32, c: u32, width: f32) {
        let (x, y, s) = (x as f32, y as f32, s as f32);
        // SAFETY: the pen is freed.
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(0xff000000 | c, width, UnitPixel, &mut pen);
            GdipDrawLine(self.0, pen, x - s, y - s / 2.0, x, y + s / 2.0);
            GdipDrawLine(self.0, pen, x, y + s / 2.0, x + s, y - s / 2.0);
            GdipDeletePen(pen);
        }
    }
}

/// Test builds only: the window as raw pixels, in the file %HAMNEVIS_SHOT%-<width>x<height>.bgra.
#[cfg(feature = "shot")]
pub fn shot(h: HWND) {
    // SAFETY: bitmap and buffer have the size of the window.
    unsafe {
        let mut r = std::mem::zeroed();
        GetClientRect(h, &mut r);
        let (w, hh) = (r.right, r.bottom);
        let d = GetDCEx(h, null_mut(), DCX_CACHE);
        let m = CreateCompatibleDC(d);
        let b = CreateCompatibleBitmap(d, w, hh);
        SelectObject(m, b);
        BitBlt(m, 0, 0, w, hh, d, 0, 0, SRCCOPY);
        let mut i: BITMAPINFO = std::mem::zeroed();
        i.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut px = vec![0u8; (w * hh * 4) as usize];
        GetDIBits(m, b, 0, hh as u32, px.as_mut_ptr() as *mut _, &mut i, DIB_RGB_COLORS);
        std::fs::write(std::env::var("HAMNEVIS_SHOT").unwrap() + &format!("-{w}x{hh}.bgra"), px).unwrap();
    }
}
