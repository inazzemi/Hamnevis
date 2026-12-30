//! The window. One thing at a time: choose a language, download it, give it a recording, read the text.
//! Everything is a real Windows control (keyboard, screen readers and right-to-left text work as usual), drawn our way.
use crate::catalog::{LANGS, Lang, PACKS};
use crate::dictate::{self, Dictation, Shortcut, WM_DICTATE, WM_TRAY};
use crate::draw::{self, Canvas, Fonts, Theme};
use crate::engine::{self, Input, Outcome};
use crate::lang::{self, digits, t, tf};
use crate::{links, mic, store};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

const WM_WORK: u32 = WM_APP + 1; // lparam: Box<Msg> from the worker thread
const WM_LANG: u32 = WM_APP + 5; // the program changes its own language
const WM_FRONT: u32 = WM_APP + 4; // Hamnevis was started again: show this window

const MAKER: usize = 100;
const PILL: usize = 101; // the language, top left
const CHOOSE: usize = 102;
const GET: usize = 103;
const OPEN: usize = 104;
const REC: usize = 105;
const STOP: usize = 106;
const CANCEL: usize = 107;
const NEW: usize = 108;
const COPY: usize = 109;
const SAVE: usize = 110;
const BACK: usize = 111;
const DICT: usize = 112; // to the settings
const SWITCH: usize = 113;
const KEYS: usize = 114;
const BOOT: usize = 115;
const DONE: usize = 116;
const UILANG: usize = 117;
const LINKEDIN: usize = 118;
const TWITTER: usize = 119;
const SEARCH: usize = 120;
const LIST: usize = 121;
const TEXT: usize = 122;
const HEAD: usize = 123;
const SUB: usize = 124;
const NOTE: usize = 125;

const BUTTONS: [(usize, &str); 20] = [
    (PILL, "Language"),
    (CHOOSE, "Choose language"),
    (GET, "Download"),
    (OPEN, "Open file"),
    (REC, "Record"),
    (STOP, "Stop"),
    (CANCEL, "Cancel"),
    (NEW, "New"),
    (SAVE, "Save"),
    (COPY, "Copy"),
    (BACK, "Cancel"),
    (DICT, "Settings"),
    (SWITCH, ""),
    (KEYS, ""),
    (BOOT, ""),
    (UILANG, ""),
    (DONE, "Done"),
    (MAKER, "Tabaghe AI"),
    (LINKEDIN, "LinkedIn"),
    (TWITTER, "X (Twitter)"),
];
const ROWS: [usize; 4] = [SWITCH, KEYS, BOOT, UILANG]; // the dictation settings: "name: value", drawn as a line of the card
const LINKS: [(usize, &str); 3] = [(MAKER, links::HOME), (LINKEDIN, links::LINKEDIN), (TWITTER, links::TWITTER)];

enum Msg {
    Recorded,
    Seconds(u32),
    Progress(f32),
    Text(String),
    Done(Result<End, String>),
}

enum End {
    Downloaded,
    Cancelled,
    NoSpeech,
    Finished { damaged: bool },
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Home,
    Work,
    Recording,
    Text,
    Pick,
    Dictate,
}

struct App {
    wnd: Cell<HWND>,
    text: Cell<HWND>,
    view: Cell<View>,
    running: Cell<bool>,
    progress: Cell<f32>,
    hover: Cell<HWND>,
    keys: Cell<bool>, // the keyboard is in use: show which button has the focus
    tick: Cell<f32>, // of the moving bars
    lang: Cell<Option<&'static Lang>>,
    problem: RefCell<Option<(&'static str, String)>>, // shown instead of the usual invitation
    theme: Cell<Theme>,
    fonts: Cell<Fonts>,
    stop: RefCell<Arc<AtomicBool>>,     // cancel
    stop_rec: RefCell<Arc<AtomicBool>>, // end the recording and go on
    dict: Dictation,
    choosing: Cell<bool>, // the next key pressed becomes the shortcut
}

thread_local!(static APP: &'static App = Box::leak(Box::new(App {
    wnd: Cell::new(null_mut()), text: Cell::new(null_mut()), view: Cell::new(View::Home), running: Cell::new(false),
    progress: Cell::new(0.0), hover: Cell::new(null_mut()), keys: Cell::new(false), tick: Cell::new(0.0), lang: Cell::new(None),
    problem: RefCell::new(None), theme: Cell::new(Theme::default()), fonts: Cell::new(Fonts::default()),
    stop: Default::default(), stop_rec: Default::default(), dict: Dictation::new(), choosing: Cell::new(false),
})));

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn send(h: HWND, m: u32, w: usize, l: isize) -> isize {
    // SAFETY: callers pass pointers that outlive the call.
    unsafe { SendMessageW(h, m, w, l) }
}
fn set_text(h: HWND, s: &str) {
    if get_text(h) != s {
        // SAFETY: zero-terminated.
        unsafe { SetWindowTextW(h, wide(s).as_ptr()) };
    }
}
fn get_text(h: HWND) -> String {
    // SAFETY: the buffer has the length given.
    unsafe {
        let mut b = vec![0u16; GetWindowTextLengthW(h) as usize + 1];
        let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
        String::from_utf16_lossy(&b[..n as usize])
    }
}
fn mb(bytes: u64) -> u64 {
    bytes.div_ceil(1_000_000)
}
fn from_wide(b: &[u16]) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    std::ffi::OsString::from_wide(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).into()
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

/// Where things are, in pixels.
struct Places {
    card: RECT,
    icon: RECT,
    bar: RECT,
    field: RECT, // around the search box
}

impl App {
    fn item(&self, id: usize) -> HWND {
        // SAFETY: our own window.
        unsafe { GetDlgItem(self.wnd.get(), id as i32) }
    }
    fn px(&self, v: i32) -> i32 {
        // SAFETY: our own window.
        v * unsafe { GetDpiForWindow(self.wnd.get()) }.max(96) as i32 / 96
    }
    fn ready(&self) -> bool {
        self.lang.get().is_some_and(|l| store::needed(l) == 0)
    }

    fn control(&self, class: *const u16, text: &str, style: u32, ex: u32, id: usize) -> HWND {
        // SAFETY: strings are zero-terminated; the parent is our window; the subclass lives as long as the program.
        unsafe {
            let h = CreateWindowExW(ex, class, wide(text).as_ptr(), WS_CHILD | style, 0, 0, 10, 10, self.wnd.get(), id as HMENU, GetModuleHandleW(null()), null());
            SetWindowSubclass(h, Some(child), 1, id);
            h
        }
    }

    /// Every control but the text box, in the program's language; made anew when that changes.
    fn make_controls(&self) {
        let fa = lang::fa();
        let (reading, side) = if fa { (WS_EX_RTLREADING, WS_EX_RTLREADING | WS_EX_RIGHT | WS_EX_LEFTSCROLLBAR) } else { (0, 0) };
        for id in BUTTONS.iter().map(|b| b.0).chain([HEAD, SUB, NOTE, SEARCH, LIST]) {
            if !self.item(id).is_null() {
                // SAFETY: our own control.
                unsafe { DestroyWindow(self.item(id)) };
            }
        }
        self.hover.set(null_mut());
        set_text(self.wnd.get(), t("Hamnevis"));
        for (id, label) in BUTTONS {
            self.control(w!("BUTTON"), if label.is_empty() { "" } else { lang::t(label) }, WS_TABSTOP | BS_OWNERDRAW as u32, reading, id);
        }
        for id in [HEAD, SUB, NOTE] {
            self.control(w!("STATIC"), "", SS_OWNERDRAW, reading, id);
        }
        let search = self.control(w!("EDIT"), "", WS_TABSTOP | ES_AUTOHSCROLL as u32, side, SEARCH);
        send(search, EM_SETCUEBANNER, 1, wide(t("Search languages")).as_ptr() as isize);
        let list = WS_TABSTOP | WS_VSCROLL | (LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32;
        self.control(w!("LISTBOX"), "", list, side, LIST);
    }

    fn create(&self) {
        self.make_controls();
        let last = std::fs::read_to_string(store::home().join("language.txt")).unwrap_or_default();
        // Persian is what is offered first
        let last = if last.is_empty() { "fa" } else { &last };
        self.lang.set(LANGS.iter().find(|l| l.code == last));
        self.make_text(false);
        self.restyle();
        self.dict.create(self.wnd.get());
        self.go(View::Home);
    }

    /// The text box; made anew when the reading direction changes.
    fn make_text(&self, rtl: bool) {
        let ex = if rtl { WS_EX_RIGHT | WS_EX_RTLREADING | WS_EX_LEFTSCROLLBAR } else { 0 };
        let h = self.control(w!("EDIT"), "", WS_TABSTOP | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32, ex, TEXT);
        send(h, EM_SETLIMITTEXT, 0x7ffffffe, 0);
        send(h, WM_SETFONT, self.fonts.get().text as usize, 0);
        draw::theme_scrollbar(h, self.theme.get().dark);
        let old = self.text.replace(h);
        if !old.is_null() {
            // SAFETY: our own control.
            unsafe { DestroyWindow(old) };
        }
    }

    /// Colors and fonts for the current Windows settings.
    fn restyle(&self) {
        let (theme, old) = (Theme::current(), self.theme.get());
        self.theme.set(theme);
        old.free();
        // SAFETY: our own window.
        let fonts = Fonts::new(unsafe { GetDpiForWindow(self.wnd.get()) }.max(96) as i32);
        let old = self.fonts.replace(fonts);
        theme.title_bar(self.wnd.get());
        self.dict.restyle();
        for (id, _) in BUTTONS {
            send(self.item(id), WM_SETFONT, fonts.button as usize, 0);
        }
        for (id, f) in [(SEARCH, fonts.body), (LIST, fonts.body), (TEXT, fonts.text)] {
            send(self.item(id), WM_SETFONT, f as usize, 0);
        }
        send(self.item(LIST), LB_SETITEMHEIGHT, 0, self.px(40) as isize);
        for id in [LIST, TEXT] {
            draw::theme_scrollbar(self.item(id), theme.dark);
        }
        self.go(self.view.get());
        old.free();
    }

    /// Shows a view: its words, its controls, their places.
    fn go(&self, view: View) {
        self.view.set(view);
        let (lang, ready, running) = (self.lang.get(), self.ready(), self.running.get());
        let name = lang.map_or("", lang::name);
        let (mut head, mut sub) = (String::new(), String::new());
        let mut show: Vec<usize> = Vec::new();
        match view {
            View::Home => {
                match (lang, ready) {
                    (None, _) => {
                        head = t("What language is spoken?").into();
                        sub = t("Choose it once. You can change it any time.").into();
                        show.push(CHOOSE);
                    }
                    (Some(l), false) => {
                        let need = store::needed(l);
                        head = tf("Get {}", name);
                        sub = t("One download, then it works without internet.").into();
                        set_text(self.item(GET), &tf("Download  {} MB", &digits(&mb(need).to_string())));
                        show.extend([PILL, GET]);
                    }
                    (Some(_), true) => {
                        head = t("Drop a recording here").into();
                        sub = t("Audio or video. Nothing leaves this computer.").into();
                        show.extend([PILL, OPEN, REC, NOTE]);
                        let key = self.dict.key.get().name();
                        set_text(
                            self.item(NOTE),
                            &match (self.dict.on.get(), self.dict.taken.get()) {
                                (false, _) => String::new(),
                                (_, false) => tf("Dictate anywhere: hold {}", &key),
                                (_, true) => tf("{} is taken by another program", &key),
                            },
                        );
                    }
                }
                if let Some((h, s)) = &*self.problem.borrow() {
                    (head, sub) = (h.to_string(), s.clone());
                }
                show.extend([HEAD, SUB, DICT]);
            }
            View::Work | View::Recording => {
                show.extend([HEAD, SUB, CANCEL]);
                if view == View::Recording {
                    show.push(STOP);
                }
                (head, sub) = (get_text(self.item(HEAD)), get_text(self.item(SUB)));
            }
            View::Text => show.extend(if running { vec![TEXT, NOTE, CANCEL] } else { vec![PILL, TEXT, NOTE, NEW, SAVE, COPY] }),
            View::Pick => show.extend([SEARCH, LIST, BACK]),
            View::Dictate => {
                let d = &self.dict;
                head = t("Dictate in any program").into();
                sub = t("Hold the shortcut, speak, let go. Or tap to start and tap to finish.").into();
                let yes = |b| if b { t("On") } else { t("Off") };
                set_text(self.item(SWITCH), &format!("{}: {}", t("Dictation"), yes(d.on.get())));
                set_text(self.item(KEYS), &format!("{}: {}", t("Shortcut"), if self.choosing.get() { t("Press the new keys").into() } else { d.key.get().name() }));
                set_text(self.item(BOOT), &format!("{}: {}", t("Start with Windows"), yes(dictate::starts_with_windows())));
                set_text(self.item(UILANG), &format!("{}: {}", t("Language (زبان)"), t("English")));
                show.extend([HEAD, SUB, SWITCH, KEYS, BOOT, UILANG, NOTE, DONE]);
                show.extend(LINKS.iter().filter(|l| !l.1.is_empty()).map(|l| l.0));
            }
        }
        set_text(self.item(HEAD), &head);
        set_text(self.item(SUB), &sub);
        set_text(self.item(PILL), name);
        // SAFETY: our own window and controls.
        unsafe {
            // no flicker; but only if visible, for WM_SETREDRAW would bring a hidden window back
            let seen = IsWindowVisible(self.wnd.get()) != 0;
            if seen {
                SendMessageW(self.wnd.get(), WM_SETREDRAW, 0, 0);
            }
            for id in BUTTONS.iter().map(|b| b.0).chain([HEAD, SUB, NOTE, SEARCH, LIST, TEXT]) {
                ShowWindow(self.item(id), if show.contains(&id) { SW_SHOWNA } else { SW_HIDE });
            }
            self.layout();
            if seen {
                SendMessageW(self.wnd.get(), WM_SETREDRAW, 1, 0);
                RedrawWindow(self.wnd.get(), null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_ERASE);
            }
            let moving = matches!(view, View::Work | View::Recording) && draw::animations();
            if moving {
                SetTimer(self.wnd.get(), 1, 50, None);
            } else {
                KillTimer(self.wnd.get(), 1);
            }
            // keyboard focus goes to the next likely step, unless another program is in use
            let first = match view {
                View::Pick => Some(SEARCH),
                View::Recording => Some(STOP),
                View::Text if !running => Some(COPY),
                View::Dictate => None, // stays on the line just used
                _ => show.iter().copied().find(|id| [CHOOSE, GET, OPEN, CANCEL].contains(id)),
            };
            if let Some(id) = first
                && GetForegroundWindow() == self.wnd.get()
            {
                SetFocus(self.item(id));
            }
        }
    }

    fn places(&self) -> Places {
        let mut r = rect(0, 0, 0, 0);
        // SAFETY: our own window.
        unsafe { GetClientRect(self.wnd.get(), &mut r) };
        let (p, w, h) = (|v| self.px(v), r.right, r.bottom);
        let text = self.view.get() == View::Text;
        let foot = text || matches!(self.view.get(), View::Dictate | View::Home);
        // the language button is hidden while something runs, but keeps its place so that nothing jumps
        let top = if self.view.get() == View::Dictate { p(20) } else { p(68) };
        let card = RECT { left: p(20), top, right: w - p(20), bottom: h - if foot { p(72) } else { p(20) } };
        let mid = (card.top + card.bottom) / 2;
        let bar = if text { rect(card.left + p(20), card.top + p(10), card.right - card.left - p(40), p(3)) } else { rect(w / 2 - p(110), mid + p(46), p(220), p(4)) };
        Places { card, icon: rect(w / 2 - p(32), mid - p(118), p(64), p(56)), bar, field: rect(p(20), p(16), w - p(40 + 92), p(38)) }
    }

    fn layout(&self) {
        let (p, a, view) = (|v| self.px(v), self.places(), self.view.get());
        let whole = a.card.right + p(20);
        let put = |id: usize, x: i32, y: i32, w: i32, h: i32| {
            let x = draw::mirror(rect(x, y, w.max(0), h), whole).left;
            // SAFETY: our own control.
            unsafe { SetWindowPos(self.item(id), null_mut(), x, y, w.max(0), h.max(0), SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS) };
        };
        let width = |id: usize| draw::text_width(self.item(id), self.fonts.get().button, &get_text(self.item(id))) + p(if id == PILL { 46 } else { 40 });
        let (card, mid) = (a.card, (a.card.top + a.card.bottom) / 2);
        let (w, cw) = (card.right + p(20), card.right - card.left);
        put(PILL, p(20), p(18), width(PILL).min(w - p(40)), p(36));
        // Vazirmatn has taller lines
        let head = match (view == View::Recording, lang::fa()) {
            (true, false) => (p(56), p(56)),
            (true, true) => (p(70), p(72)),
            (_, false) => (p(46), p(34)),
            _ => (p(52), p(40)),
        };
        let two_lines = if lang::fa() { p(52) } else { p(44) };
        put(HEAD, card.left + p(16), mid - head.0, cw - p(32), head.1);
        let sub = if view == View::Recording { p(4) } else { p(-8) };
        put(SUB, card.left + p(28), mid + sub, cw - p(56), if view == View::Recording { p(40) } else { two_lines });
        // the buttons in the middle of the card, side by side
        let row: &[usize] = match view {
            View::Home if self.lang.get().is_none() => &[CHOOSE],
            View::Home if !self.ready() => &[GET],
            View::Home => &[OPEN, REC],
            View::Recording => &[STOP, CANCEL],
            View::Work => &[CANCEL],
            _ => &[],
        };
        let total: i32 = row.iter().map(|&b| width(b)).sum::<i32>() + p(10) * (row.len() as i32 - 1).max(0);
        let mut x = w / 2 - total / 2;
        let y = mid + if view == View::Work { p(70) } else { p(50) };
        for &b in row {
            put(b, x, y, width(b), p(38));
            x += width(b) + p(10);
        }
        if view == View::Dictate {
            put(HEAD, card.left + p(16), card.top + p(18), cw - p(32), p(40));
            put(SUB, card.left + p(28), card.top + p(57), cw - p(56), two_lines);
            for (i, id) in ROWS.into_iter().enumerate() {
                put(id, card.left + p(8), card.top + p(110 + 48 * i as i32), cw - p(16), p(44));
            }
            let all: Vec<usize> = LINKS.iter().filter(|l| !l.1.is_empty()).map(|l| l.0).collect();
            let mut x = w / 2 - all.iter().map(|&b| width(b)).sum::<i32>() / 2;
            for b in all {
                put(b, x, card.bottom - p(46), width(b), p(34));
                x += width(b);
            }
        }
        if view == View::Dictate || view == View::Home {
            let id = if view == View::Home { DICT } else { DONE };
            put(id, card.right - width(id), card.bottom + p(17), width(id), p(38));
            put(NOTE, card.left + p(4), card.bottom + p(17), cw - width(id) - p(14), p(38));
        }
        if view == View::Text {
            put(TEXT, card.left + p(20), card.top + p(20), cw - p(32), card.bottom - card.top - p(36));
            let y = card.bottom + p(17);
            let mut x = card.right;
            for &b in if self.running.get() { &[CANCEL][..] } else { &[COPY, SAVE, NEW] } {
                x -= width(b);
                put(b, x, y, width(b), p(38));
                x -= p(10);
            }
            put(NOTE, card.left + p(4), y, x - card.left - p(4), p(38));
            self.fit_scrollbar();
        }
        if view == View::Pick {
            let f = a.field;
            put(SEARCH, f.left + p(14), f.top + if lang::fa() { p(7) } else { p(9) }, f.right - f.left - p(28), if lang::fa() { p(24) } else { p(21) });
            put(BACK, w - p(20) - p(82), f.top, p(82), p(38));
            put(LIST, p(12), p(68), w - p(24), a.card.bottom + p(20) - p(68) - p(8));
        }
    }

    /// The scroll bar only shows when there is something to scroll.
    fn fit_scrollbar(&self) {
        let h = self.text.get();
        let mut r = rect(0, 0, 0, 0);
        // SAFETY: our own control.
        unsafe {
            GetClientRect(h, &mut r);
            let long = send(h, EM_GETLINECOUNT, 0, 0) as i32 * draw::line_height(h, self.fonts.get().text) > r.bottom;
            let has = GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_VSCROLL != 0;
            if long != has {
                ShowScrollBar(h, SB_VERT, long as i32);
            }
        }
    }

    fn paint(&self, dc: HDC, all: RECT) {
        let (t, a, view, p) = (self.theme.get(), self.places(), self.view.get(), |v| self.px(v));
        let c = Canvas::new(dc);
        c.fill(all, t.bg);
        if view == View::Pick {
            c.round(draw::mirror(a.field, all.right), p(10), Some(t.card), Some(t.line), false, p(1));
            return;
        }
        let invite = view == View::Home && self.ready();
        c.round(a.card, p(16), Some(t.card), Some(if invite { t.dash } else { t.line }), invite, p(1));
        if !matches!(view, View::Text | View::Dictate) {
            let rec = view == View::Recording;
            if !rec {
                let color = if self.problem.borrow().is_some() && view == View::Home { t.muted } else { t.accent };
                let still = [0.34, 0.66, 1.0, 0.66, 0.34];
                let (w, gap, tall) = (p(7), p(6), a.icon.bottom - a.icon.top);
                for (i, s) in still.into_iter().enumerate() {
                    let k = if view == View::Work { 0.3 + 0.7 * (self.tick.get() * 0.3 + i as f32 * 0.9).sin().abs() } else { s };
                    let (h, x) = ((tall as f32 * 0.8 * k) as i32, (a.icon.left + a.icon.right) / 2 - (5 * w + 4 * gap) / 2 + i as i32 * (w + gap));
                    let y = (a.icon.top + a.icon.bottom) / 2;
                    c.round(rect(x, y - h / 2, w, h.max(w)), w / 2, Some(color), None, false, 0);
                }
            } else {
                let r = p(9) + (p(3) as f32 * (self.tick.get() * 0.2).sin()) as i32;
                let (x, y) = ((a.icon.left + a.icon.right) / 2, a.icon.top + p(30));
                c.round(rect(x - r, y - r, 2 * r, 2 * r), r, Some(t.danger), None, false, 0);
            }
        }
        if self.running.get() && view != View::Recording {
            c.round(a.bar, (a.bar.bottom - a.bar.top) / 2, Some(t.line), None, false, 0);
            let w = ((a.bar.right - a.bar.left) as f32 * self.progress.get()) as i32;
            if w > 0 {
                c.round(draw::mirror(RECT { right: a.bar.left + w.max(a.bar.bottom - a.bar.top), ..a.bar }, all.right), (a.bar.bottom - a.bar.top) / 2, Some(t.accent), None, false, 0);
            }
        }
    }

    fn draw_button(&self, d: &DRAWITEMSTRUCT) {
        let (t, id, p) = (self.theme.get(), d.CtlID as usize, |v| self.px(v));
        let (hot, down) = (self.hover.get() == d.hwndItem, d.itemState & ODS_SELECTED != 0);
        let in_card = self.view.get() != View::Text && ![PILL, BACK, DICT, DONE].contains(&id);
        if ROWS.contains(&id) {
            return self.draw_row(d, hot || down);
        }
        let (mut fill, mut line, mut ink) = (if in_card { t.card } else { t.bg }, Some(t.line), t.text);
        if [CHOOSE, GET, OPEN, COPY, DONE].contains(&id) {
            (fill, line, ink) = (if hot || down { t.accent_hot } else { t.accent }, None, t.on_accent);
        } else if id == STOP {
            (fill, line, ink) = (if hot || down { t.danger_hot } else { t.danger }, None, t.on_accent);
        } else if hot || down {
            fill = t.hot;
        }
        if [LINKEDIN, TWITTER].contains(&id) {
            (line, ink) = (None, t.accent);
        } else if id == MAKER {
            (fill, line, ink) = (if hot || down { 0xffdf70 } else { 0xffd23f }, None, 0x111833); // the colors of tabagheai.ir
        }
        draw::buffered(d.hDC, d.rcItem, |dc, r| {
            let c = Canvas::new(dc);
            c.fill(r, if in_card { t.card } else { t.bg });
            c.round(r, p(if [PILL, MAKER].contains(&id) { 18 } else { 10 }), Some(fill), line, false, p(1));
            if d.itemState & ODS_FOCUS != 0 && self.keys.get() {
                let i = p(3);
                c.round(RECT { left: r.left + i, top: r.top + i, right: r.right - i, bottom: r.bottom - i }, p(if id == PILL { 15 } else { 7 }), None, Some(ink), false, p(1));
            }
            let mut tr = r;
            if id == PILL {
                tr.left += p(16);
                tr.right -= p(30);
                c.chevron(if lang::fa() { p(20) } else { r.right - p(20) }, (r.top + r.bottom) / 2 + p(1), p(4), t.muted, p(3) as f32 / 2.0);
            }
            let how = if id == PILL { DT_LEFT | DT_END_ELLIPSIS } else { DT_CENTER };
            draw::text(dc, self.fonts.get().button, ink, &get_text(d.hwndItem), draw::mirror(tr, r.right), how);
        });
    }

    fn draw_label(&self, d: &DRAWITEMSTRUCT) {
        let (t, f, id) = (self.theme.get(), self.fonts.get(), d.CtlID as usize);
        draw::buffered(d.hDC, d.rcItem, |dc, r| {
            Canvas::new(dc).fill(r, if id == NOTE { t.bg } else { t.card });
            let (font, ink, how) = match id {
                HEAD => (if self.view.get() == View::Recording { f.timer } else { f.head }, t.text, DT_CENTER | DT_WORDBREAK),
                SUB => (f.body, t.muted, DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS),
                _ => (f.body, t.muted, DT_LEFT | DT_END_ELLIPSIS),
            };
            draw::text(dc, font, ink, &get_text(d.hwndItem), r, how);
        });
    }

    fn draw_row(&self, d: &DRAWITEMSTRUCT, hot: bool) {
        let (t, p, id, f) = (self.theme.get(), |v| self.px(v), d.CtlID as usize, self.fonts.get());
        let label = get_text(d.hwndItem);
        let (name, value) = label.split_once(": ").unwrap_or((&label, ""));
        draw::buffered(d.hDC, d.rcItem, |dc, r| {
            let c = Canvas::new(dc);
            c.fill(r, t.card);
            let focus = d.itemState & ODS_FOCUS != 0 && self.keys.get();
            if hot || focus {
                c.round(r, p(10), Some(if hot { t.hot } else { t.card }), focus.then_some(t.text), false, p(1));
            }
            let tr = RECT { left: r.left + p(16), right: r.right - p(16), ..r };
            draw::text(dc, f.body, t.text, name, draw::mirror(tr, r.right), DT_LEFT);
            let mid = (r.top + r.bottom) / 2;
            if [KEYS, UILANG].contains(&id) {
                let w = draw::text_width(d.hwndItem, f.button, value) + p(24);
                let k = draw::mirror(rect(tr.right - w, mid - p(15), w, p(30)), r.right);
                let on = id == KEYS && self.choosing.get();
                c.round(k, p(8), Some(t.bg), Some(if on { t.accent } else { t.line }), false, p(1));
                draw::text(dc, f.button, if on { t.accent } else { t.text }, value, k, DT_CENTER);
            } else {
                let on = value == lang::t("On");
                let s = draw::mirror(rect(tr.right - p(40), mid - p(11), p(40), p(22)), r.right);
                c.round(s, p(11), Some(if on { t.accent } else { t.card }), Some(if on { t.accent } else { t.muted }), false, p(1));
                let (n, x) = (p(if on { 14 } else { 12 }), if on { p(22) } else { p(5) });
                let knob = draw::mirror(rect(x, 0, n, n), p(40)); // on: at the end of the line
                c.round(rect(s.left + knob.left, mid - n / 2, n, n), n / 2, Some(if on { t.on_accent } else { t.muted }), None, false, 0);
            }
        });
    }

    fn draw_language(&self, d: &DRAWITEMSTRUCT) {
        if d.itemID == u32::MAX {
            return;
        }
        let (t, p, l) = (self.theme.get(), |v| self.px(v), &LANGS[d.itemData]);
        let on = d.itemState & ODS_SELECTED != 0;
        draw::buffered(d.hDC, d.rcItem, |dc, r| {
            let c = Canvas::new(dc);
            c.fill(r, t.bg);
            let inner = RECT { left: r.left + p(8), right: r.right - p(8), ..r };
            if on {
                c.round(inner, p(8), Some(t.hot), None, false, 0);
            }
            let tr = RECT { left: inner.left + p(14), right: inner.right - p(14), ..r };
            let have = store::path(&PACKS[l.pack]).is_file();
            let side = if have { lang::t("On this computer").into() } else { tf("{} MB", &digits(&mb(PACKS[l.pack].size).to_string())) };
            draw::text(dc, self.fonts.get().body, if have { t.accent } else { t.muted }, &side, draw::mirror(tr, r.right), DT_RIGHT);
            draw::text(dc, self.fonts.get().body, t.text, lang::name(l), draw::mirror(RECT { right: tr.right - p(130), ..tr }, r.right), DT_LEFT | DT_END_ELLIPSIS);
        });
    }

    fn pick(&self) {
        set_text(self.item(SEARCH), "");
        self.filter();
        self.go(View::Pick);
    }

    /// The languages that match the search box; Persian first, then the ones on this computer.
    fn filter(&self) {
        let (q, list) = (get_text(self.item(SEARCH)).trim().to_lowercase(), self.item(LIST));
        let typed = q.replace('ي', "ی").replace('ك', "ک").replace('\u{200c}', ""); // however the keyboard writes them
        let known_as = |l: &Lang| match l.code {
            "fa" => "farsi",
            "my" => "myanmar",
            "he" => "ivrit",
            _ if l.code.starts_with("zh") => "mandarin",
            _ => "",
        };
        let mut hits: Vec<usize> = (0..LANGS.len())
            .filter(|&i| LANGS[i].name.to_lowercase().contains(&q) || lang::persian_name(&LANGS[i]).replace('\u{200c}', "").contains(&typed) || known_as(&LANGS[i]).contains(&q) && !q.is_empty() || LANGS[i].code.to_lowercase() == q)
            .collect();
        if lang::fa() {
            hits.sort_by_key(|&i| lang::order(lang::name(&LANGS[i])));
        }
        hits.sort_by_key(|&i| (LANGS[i].code != "fa", !store::path(&PACKS[LANGS[i].pack]).is_file()));
        send(list, WM_SETREDRAW, 0, 0);
        send(list, LB_RESETCONTENT, 0, 0);
        for i in hits {
            let n = send(list, LB_ADDSTRING, 0, wide(lang::name(&LANGS[i])).as_ptr() as isize);
            send(list, LB_SETITEMDATA, n as usize, i as isize);
        }
        send(list, LB_SETCURSEL, 0, 0);
        send(list, WM_SETREDRAW, 1, 0);
        // SAFETY: our own control.
        unsafe { InvalidateRect(list, null(), 1) };
    }

    fn picked(&self) {
        let (list, n) = (self.item(LIST), send(self.item(LIST), LB_GETCURSEL, 0, 0));
        if n < 0 {
            return;
        }
        let lang = &LANGS[send(list, LB_GETITEMDATA, n as usize, 0) as usize];
        self.lang.set(Some(lang));
        *self.problem.borrow_mut() = None;
        let _ = std::fs::create_dir_all(store::home());
        let _ = std::fs::write(store::home().join("language.txt"), lang.code);
        self.go(View::Home);
    }

    /// Leaves the language list without choosing: back to the text if there is one.
    fn back(&self) {
        // SAFETY: our own control.
        let text = unsafe { GetWindowTextLengthW(self.text.get()) } > 0;
        self.go(if text { View::Text } else { View::Home });
    }

    /// Shows the window, wherever it was.
    fn front(&self) {
        // SAFETY: our own window.
        unsafe {
            ShowWindow(self.wnd.get(), if IsIconic(self.wnd.get()) != 0 { SW_RESTORE } else { SW_SHOW });
            SetForegroundWindow(self.wnd.get());
        }
    }

    /// English <-> Persian, all of it at once.
    fn change_language(&self) {
        lang::choose(!lang::fa());
        self.make_controls();
        *self.problem.borrow_mut() = None;
        self.dict.apply();
        self.restyle();
        // SAFETY: our own controls; the text box stays last in the order of the Tab key.
        unsafe {
            SetWindowPos(self.text.get(), HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            SetFocus(self.item(UILANG));
        }
    }

    fn settings(&self) {
        set_text(self.item(NOTE), if self.dict.taken.get() { t("Another program has this shortcut. Choose another.") } else { "" });
        self.go(View::Dictate);
    }

    /// Waits for a new shortcut, or stops waiting.
    fn choose(&self, on: bool) {
        if self.choosing.replace(on) != on {
            if on { self.dict.pause() } else { self.dict.apply() }
            self.go(self.view.get());
        }
    }

    /// A key while a new shortcut is awaited.
    fn chosen(&self, vk: u16) {
        if vk == VK_ESCAPE {
            return self.choose(false);
        }
        let Some(k) = Shortcut::pressed(vk) else { return };
        let r = self.dict.choose(k);
        set_text(self.item(NOTE), &r.err().unwrap_or_default());
        self.choosing.set(false);
        self.go(View::Dictate);
    }

    /// Dictated while this very window was in front: it goes into the text box.
    fn dictated(&self, s: &str) {
        if self.running.get() || matches!(self.view.get(), View::Pick | View::Dictate) {
            return;
        }
        if self.view.get() == View::Home {
            self.make_text(self.lang.get().is_some_and(|l| l.rtl));
            set_text(self.item(NOTE), "");
            *self.problem.borrow_mut() = None;
            self.go(View::Text);
        }
        send(self.text.get(), EM_REPLACESEL, 1, wide(s).as_ptr() as isize);
        self.fit_scrollbar();
    }

    /// The menu of the icon next to the clock.
    fn tray_menu(&self) {
        let last = if self.dict.has_last() { 0 } else { MF_GRAYED };
        // SAFETY: the menu is freed; the window must be in front for the menu to close when something else is clicked.
        let id = unsafe {
            let m = CreatePopupMenu();
            AppendMenuW(m, MF_STRING, 1, wide(t("Open Hamnevis")).as_ptr());
            AppendMenuW(m, MF_STRING, 2, wide(t("Settings")).as_ptr());
            AppendMenuW(m, MF_STRING | last, 3, wide(t("Copy last dictation")).as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            AppendMenuW(m, MF_STRING, 4, wide(t("Quit")).as_ptr());
            SetMenuDefaultItem(m, 1, 0);
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            SetForegroundWindow(self.wnd.get());
            let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | if lang::fa() { TPM_LAYOUTRTL } else { 0 }, p.x, p.y, 0, self.wnd.get(), null());
            DestroyMenu(m);
            id
        };
        match id {
            1 => self.front(),
            2 => {
                self.front();
                if !self.running.get() {
                    self.settings();
                }
            }
            3 => self.dict.copy_last(),
            // SAFETY: our own window; 1: really quit.
            4 => unsafe {
                PostMessageW(self.wnd.get(), WM_CLOSE, 1, 0);
            },
            _ => {}
        }
    }

    /// Runs `work` on another thread; it reports through `post` and sees `stop`.
    fn start(&self, view: View, head: &str, sub: &str, work: impl FnOnce(&dyn Fn(Msg), &AtomicBool) -> Result<End, String> + Send + 'static) {
        let stop = Arc::new(AtomicBool::new(false));
        *self.stop.borrow_mut() = stop.clone();
        *self.problem.borrow_mut() = None;
        self.running.set(true);
        self.progress.set(0.0);
        set_text(self.item(HEAD), head);
        set_text(self.item(SUB), sub);
        self.go(view);
        let wnd = self.wnd.get() as isize;
        std::thread::spawn(move || {
            let post = |m: Msg| {
                let p = Box::into_raw(Box::new(m));
                // SAFETY: the window takes the box; if it is gone, it is taken back here.
                unsafe {
                    if PostMessageW(wnd as HWND, WM_WORK, 0, p as isize) == 0 {
                        drop(Box::from_raw(p));
                    }
                }
            };
            // a bug on some odd file should give a message, not close the program
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&post, &stop)));
            post(Msg::Done(r.unwrap_or_else(|_| Err(t("Something went wrong with this one. Please try another recording.").into()))));
        });
    }

    fn download(&self) {
        let Some(lang) = self.lang.get() else { return };
        self.start(View::Work, &tf("Getting {}", lang::name(lang)), &tf("{} MB", &digits(&mb(store::needed(lang)).to_string())), move |post, stop| {
            let mut shown = -1;
            let whole = store::download(lang, &mut |p| {
                let now = (p * 200.0) as i32;
                if now != shown {
                    shown = now;
                    post(Msg::Progress(p));
                }
                !stop.load(Relaxed)
            })?;
            Ok(if whole { End::Downloaded } else { End::Cancelled })
        });
    }

    fn transcribe(&self, file: Option<PathBuf>) {
        if self.running.get() {
            return;
        }
        let Some(lang) = self.lang.get().filter(|_| self.ready()) else {
            return self.go(View::Home);
        };
        self.make_text(lang.rtl);
        let stop_rec = Arc::new(AtomicBool::new(false));
        *self.stop_rec.borrow_mut() = stop_rec.clone();
        let name = file.as_ref().and_then(|f| f.file_name()).unwrap_or_default().to_string_lossy().into_owned();
        let (view, head, sub) = if file.is_some() { (View::Work, t("Transcribing"), name.as_str()) } else { (View::Recording, "", t("Recording")) };
        let zero = digits("0:00");
        let head = if head.is_empty() { &zero } else { head };
        self.start(view, head, sub, move |post, stop| {
            let input = match file {
                Some(f) => Input::File(f),
                None => {
                    let mut shown = 0;
                    let pcm = mic::record(&mut |pcm| {
                        let s = pcm.len() as u32 / crate::audio::RATE;
                        if s != shown {
                            shown = s;
                            post(Msg::Seconds(shown));
                        }
                        !stop.load(Relaxed) && !stop_rec.load(Relaxed)
                    });
                    if stop.load(Relaxed) {
                        return Ok(End::Cancelled);
                    }
                    post(Msg::Recorded);
                    Input::Pcm(pcm?)
                }
            };
            let mut any = false;
            let r = engine::transcribe(lang, input, &mut |p, s| {
                post(Msg::Progress(p));
                if !s.is_empty() {
                    any = true;
                    post(Msg::Text(s.replace('\n', "\r\n")));
                }
                !stop.load(Relaxed)
            })?;
            Ok(match r {
                Outcome::Cancelled => End::Cancelled,
                Outcome::Done { .. } if !any => End::NoSpeech,
                Outcome::Done { damaged } => End::Finished { damaged },
            })
        });
    }

    fn work(&self, m: Msg) {
        match m {
            Msg::Seconds(s) => set_text(self.item(HEAD), &digits(&format!("{}:{:02}", s / 60, s % 60))),
            Msg::Recorded => {
                set_text(self.item(HEAD), t("Transcribing"));
                set_text(self.item(SUB), t("Your recording"));
                self.go(View::Work);
            }
            Msg::Progress(p) => {
                self.progress.set(p);
                let percent = digits(&((p * 100.0) as u32).to_string());
                if self.view.get() == View::Text {
                    set_text(self.item(NOTE), &tf("Transcribing  {}%", &percent));
                }
                // SAFETY: our own window.
                unsafe { InvalidateRect(self.wnd.get(), &self.places().bar, 0) };
            }
            Msg::Text(s) => {
                let h = self.text.get();
                send(h, EM_SETSEL, 0x7ffffffe, 0x7ffffffe);
                send(h, EM_REPLACESEL, 0, wide(&s).as_ptr() as isize);
                if self.view.get() == View::Work {
                    set_text(self.item(NOTE), t("Transcribing"));
                    self.go(View::Text);
                }
                self.fit_scrollbar();
            }
            Msg::Done(r) => {
                self.running.set(false);
                let text = self.view.get() == View::Text;
                let (problem, note) = match r {
                    Ok(End::Finished { damaged: false }) => (None, ""),
                    Ok(End::Finished { damaged: true }) => (None, t("Part of the file is damaged; the end may be missing")),
                    Ok(End::Cancelled) => (None, t("Stopped early")),
                    Ok(End::Downloaded) => (None, ""),
                    Ok(End::NoSpeech) => {
                        let name = self.lang.get().map_or("", lang::name);
                        (Some((t("No speech was found"), tf("Check that {} is what's spoken, then try again.", name))), "")
                    }
                    Err(e) if text => (None, &*tf("Stopped: {}", &e).leak()),
                    Err(e) => (Some((t("That didn't work"), e)), ""),
                };
                *self.problem.borrow_mut() = problem;
                set_text(self.item(NOTE), note);
                if text {
                    send(self.text.get(), EM_SETSEL, 0, 0); // back to the beginning, ready to read
                    send(self.text.get(), EM_SCROLLCARET, 0, 0);
                }
                self.go(if text { View::Text } else { View::Home });
            }
        }
    }

    fn file_dialog(&self, save: bool) -> Option<PathBuf> {
        let mut name = vec![0u16; 32 * 1024];
        if save {
            let n = wide(t("transcript.txt"));
            name[..n.len()].copy_from_slice(&n);
        }
        let media = "{A}\0*.mp3;*.m4a;*.aac;*.wav;*.ogg;*.oga;*.opus;*.flac;*.mp4;*.m4v;*.mov;*.mkv;*.webm;*.aiff;*.aif;*.caf\0{B}\0*.*\0";
        let media = media.replace("{A}", t("Audio and video")).replace("{B}", t("All files"));
        let filter = wide(&if save { t("Text file").to_string() + "\0*.txt\0" } else { media });
        // SAFETY: every buffer outlives the call; the filter ends with two zeros.
        unsafe {
            let mut o: OPENFILENAMEW = std::mem::zeroed();
            o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
            o.hwndOwner = self.wnd.get();
            o.lpstrFilter = filter.as_ptr();
            o.lpstrFile = name.as_mut_ptr();
            o.nMaxFile = name.len() as u32;
            o.lpstrDefExt = if save { w!("txt") } else { null() };
            o.Flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST };
            let ok = if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) };
            (ok != 0).then(|| from_wide(&name))
        }
    }

    fn command(&self, id: usize, code: u32) {
        let picking = self.view.get() == View::Pick;
        if code == BN_CLICKED && id != KEYS {
            self.choose(false);
        }
        match id {
            // Enter and Escape, from IsDialogMessage
            1 if picking => self.picked(),
            1 => {
                // SAFETY: no arguments; a click for the button that has the focus.
                let h = unsafe { GetFocus() };
                if BUTTONS.iter().any(|b| self.item(b.0) == h) {
                    send(h, BM_CLICK, 0, 0);
                }
            }
            2 if picking || self.view.get() == View::Dictate => self.back(),
            SEARCH if code == EN_CHANGE => self.filter(),
            TEXT if code == EN_CHANGE && self.view.get() == View::Text => self.fit_scrollbar(),
            _ if code != BN_CLICKED => {}
            PILL | CHOOSE => self.pick(),
            BACK | DONE => self.back(),
            DICT => self.settings(),
            SWITCH => {
                self.dict.switch(!self.dict.on.get());
                self.settings();
            }
            KEYS => {
                set_text(self.item(NOTE), "");
                self.choose(!self.choosing.get());
            }
            // not here: this very button is replaced
            // SAFETY: our own window.
            UILANG => unsafe {
                PostMessageW(self.wnd.get(), WM_LANG, 0, 0);
            },
            MAKER | LINKEDIN | TWITTER => {
                let to = wide(LINKS.iter().find(|l| l.0 == id).unwrap().1);
                // SAFETY: a fixed https address, zero-terminated; opens in the browser.
                unsafe { ShellExecuteW(self.wnd.get(), w!("open"), to.as_ptr(), null(), null(), SW_SHOWNORMAL) };
            }
            BOOT => {
                dictate::start_with_windows(!dictate::starts_with_windows());
                self.go(View::Dictate);
            }
            GET => self.download(),
            OPEN => {
                if let Some(f) = self.file_dialog(false) {
                    self.transcribe(Some(f));
                }
            }
            REC => self.transcribe(None),
            STOP => self.stop_rec.borrow().store(true, Relaxed),
            CANCEL => self.stop.borrow().store(true, Relaxed),
            NEW => {
                set_text(self.text.get(), "");
                *self.problem.borrow_mut() = None;
                self.go(View::Home);
            }
            COPY => {
                let h = self.text.get();
                let (mut a, mut b) = (0u32, 0u32);
                send(h, EM_GETSEL, &mut a as *mut _ as usize, &mut b as *mut _ as isize);
                send(h, WM_SETREDRAW, 0, 0);
                send(h, EM_SETSEL, 0, -1);
                send(h, WM_COPY, 0, 0);
                send(h, EM_SETSEL, a as usize, b as isize);
                send(h, WM_SETREDRAW, 1, 0);
                set_text(self.item(NOTE), t("Copied"));
            }
            SAVE => {
                if let Some(f) = self.file_dialog(true) {
                    let s = match std::fs::write(&f, get_text(self.text.get())) {
                        Ok(()) => tf("Saved as {}", &f.file_name().unwrap_or_default().to_string_lossy()),
                        Err(e) => tf("Could not save: {}", &e.to_string()),
                    };
                    set_text(self.item(NOTE), &s);
                }
            }
            _ => {}
        }
    }
}

/// What our controls do beyond the usual: light up under the mouse, and let the search box steer the list.
unsafe extern "system" fn child(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, id: usize) -> LRESULT {
    let app = APP.with(|a| *a);
    // SAFETY: arguments are used as each message defines them.
    unsafe {
        match msg {
            WM_MOUSEMOVE if id == LIST => {
                let hit = SendMessageW(h, LB_ITEMFROMPOINT, 0, lp);
                if hit >> 16 == 0 && hit != SendMessageW(h, LB_GETCURSEL, 0, 0) {
                    SendMessageW(h, LB_SETCURSEL, hit as usize, 0);
                }
            }
            WM_LBUTTONUP if id == LIST => {
                let r = DefSubclassProc(h, msg, wp, lp);
                if SendMessageW(h, LB_ITEMFROMPOINT, 0, lp) >> 16 == 0 {
                    app.picked();
                }
                return r;
            }
            WM_KEYDOWN if id == SEARCH && [VK_DOWN, VK_UP, VK_NEXT, VK_PRIOR].contains(&(wp as u16)) => {
                return SendMessageW(app.item(LIST), msg, wp, lp);
            }
            WM_MOUSEMOVE if id < SEARCH && app.hover.get() != h => {
                app.hover.set(h);
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                InvalidateRect(h, null(), 0);
            }
            WM_MOUSELEAVE if id < SEARCH => {
                app.hover.set(null_mut());
                InvalidateRect(h, null(), 0);
            }
            WM_ERASEBKGND if id < SEARCH => return 1,
            _ => {}
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

/// Explorer sends this when it has started again, without our icon.
fn taskbar_created() -> u32 {
    thread_local!(static ID: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    ID.with(|i| *i)
}

unsafe extern "system" fn proc(wnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let app = APP.with(|a| *a);
    // SAFETY: arguments are used as each message defines them.
    unsafe {
        match msg {
            WM_CREATE => {
                app.wnd.set(wnd);
                app.create();
                DragAcceptFiles(wnd, 1);
            }
            WM_SIZE if wp != SIZE_MINIMIZED as usize => {
                app.layout();
                InvalidateRect(wnd, null(), 0);
            }
            WM_GETMINMAXINFO => {
                let k = GetDpiForWindow(wnd).max(96) as i32;
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 440 * k / 96, y: 500 * k / 96 };
            }
            WM_DPICHANGED => {
                let r = &*(lp as *const RECT);
                SetWindowPos(wnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                app.restyle();
            }
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE if !app.text.get().is_null() => app.restyle(),
            WM_ERASEBKGND => return 1,
            WM_PAINT | WM_PRINTCLIENT => {
                let mut ps = std::mem::zeroed();
                let dc = if msg == WM_PAINT { BeginPaint(wnd, &mut ps) } else { wp as HDC };
                let mut r = rect(0, 0, 0, 0);
                GetClientRect(wnd, &mut r);
                draw::buffered(dc, r, |dc, r| app.paint(dc, r));
                if msg == WM_PAINT {
                    EndPaint(wnd, &ps);
                }
            }
            WM_TIMER if wp == dictate::TIMER => {
                if let Some(s) = app.dict.timer() {
                    app.dictated(&s);
                }
            }
            WM_HOTKEY => app.dict.hotkey(wp as i32, app.lang.get().filter(|_| app.ready())),
            WM_DICTATE => app.dict.message(wp, *Box::from_raw(lp as *mut dictate::Msg)),
            WM_TRAY if lp as u32 == WM_LBUTTONUP => app.front(),
            WM_TRAY if lp as u32 == WM_RBUTTONUP => app.tray_menu(),
            WM_FRONT => app.front(),
            WM_LANG => app.change_language(),
            WM_ACTIVATE if wp & 0xffff == WA_INACTIVE as usize => app.choose(false),
            // closing the window leaves the shortcut working; 1: the menu or the installer means it
            WM_CLOSE if wp != 1 && app.dict.on.get() => {
                ShowWindow(wnd, SW_HIDE);
                app.dict.stays();
            }
            m if m == taskbar_created() && app.dict.on.get() => app.dict.apply(),
            WM_TIMER => {
                app.tick.set(app.tick.get() + 1.0);
                InvalidateRect(wnd, &app.places().icon, 0);
            }
            WM_DRAWITEM => {
                let d = &*(lp as *const DRAWITEMSTRUCT);
                match d.CtlType {
                    ODT_LISTBOX => app.draw_language(d),
                    ODT_STATIC => app.draw_label(d),
                    _ => app.draw_button(d),
                }
                return 1;
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let (t, dc) = (app.theme.get(), wp as HDC);
                let card = GetDlgCtrlID(lp as HWND) as usize != LIST;
                SetTextColor(dc, draw::cr(t.text));
                SetBkColor(dc, draw::cr(if card { t.card } else { t.bg }));
                return if card { t.card_brush } else { t.bg_brush } as LRESULT;
            }
            WM_COMMAND => app.command(wp & 0xffff, (wp >> 16) as u32 & 0xffff),
            WM_DROPFILES => {
                let mut b = vec![0u16; DragQueryFileW(wp as HDROP, 0, null_mut(), 0) as usize + 1];
                DragQueryFileW(wp as HDROP, 0, b.as_mut_ptr(), b.len() as u32);
                DragFinish(wp as HDROP);
                app.transcribe(Some(from_wide(&b)));
            }
            WM_WORK => app.work(*Box::from_raw(lp as *mut Msg)),
            #[cfg(feature = "shot")]
            0x8010 => draw::shot(wnd),
            WM_DESTROY => {
                app.dict.abort();
                app.dict.tray(windows_sys::Win32::UI::Shell::NIM_DELETE, None);
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(wnd, msg, wp, lp),
        }
    }
    0
}

pub fn run(hidden: bool) {
    // SAFETY: standard start-up and message loop.
    unsafe {
        let other = FindWindowW(w!("HamnevisWindow"), null());
        if !other.is_null() {
            // one is enough: two would fight over the shortcut
            let mut pid = 0;
            GetWindowThreadProcessId(other, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(other, WM_FRONT, 0, 0);
            return;
        }
        draw::init();
        let inst = GetModuleHandleW(null());
        let icc = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES };
        InitCommonControlsEx(&icc);
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hIcon: LoadIconW(inst, 1 as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: w!("HamnevisWindow"),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&class);
        let k = GetDpiForSystem() as i32;
        let wnd = CreateWindowExW(WS_EX_CONTROLPARENT, w!("HamnevisWindow"), w!("Hamnevis"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 560 * k / 96, 580 * k / 96, null_mut(), null_mut(), inst, null());
        if !hidden {
            ShowWindow(wnd, SW_SHOWDEFAULT);
        }
        let app = APP.with(|a| *a);
        app.go(View::Home);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if app.choosing.get() && [WM_KEYDOWN, WM_SYSKEYDOWN].contains(&m.message) {
                app.chosen(m.wParam as u16);
                continue;
            }
            let keys = &app.keys;
            if m.message == WM_KEYDOWN && m.wParam as u16 == VK_TAB || m.message == WM_LBUTTONDOWN {
                keys.set(m.message == WM_KEYDOWN);
                InvalidateRect(GetFocus(), null(), 0);
            }
            if IsDialogMessageW(wnd, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}
