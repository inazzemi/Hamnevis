//! Dictation into any program: hold the shortcut, speak, let go, and the text is typed where the cursor is. A quick tap
//! instead keeps listening until the next tap. The shortcut is an ordinary Windows hot key, so no other key is ever seen.
use crate::catalog::Lang;
use crate::draw::{self, Fonts, Theme};
use crate::engine::{self, Input};
use crate::lang::{t, tf};
use crate::{mic, store};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

pub const WM_DICTATE: u32 = WM_APP + 2; // lparam: Box<Msg> from the worker thread
pub const WM_TRAY: u32 = WM_APP + 3; // the icon next to the clock
pub const TIMER: usize = 2;
const KEY: i32 = 1; // hot key numbers
const ESC: i32 = 2;
const GUARD: i32 = 16; // and the 15 after it
const TAP: Duration = Duration::from_millis(350); // shorter than this is a tap
const TAIL: Duration = Duration::from_millis(200); // still recorded after letting go, for the last syllable
const LONGEST: Duration = Duration::from_secs(600); // so that a forgotten microphone does not stay open

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[derive(Clone, Copy, PartialEq)]
pub struct Shortcut {
    pub mods: u32,
    pub vk: u32,
}

impl Shortcut {
    /// The key just pressed, with the modifiers held now. None: only a modifier so far.
    pub fn pressed(vk: u16) -> Option<Shortcut> {
        if [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].contains(&vk) {
            return None;
        }
        // SAFETY: no pointers.
        let held = |k: u16| unsafe { GetKeyState(k as i32) } < 0;
        let mut mods = 0;
        for (k, m) in [(VK_CONTROL, MOD_CONTROL), (VK_MENU, MOD_ALT), (VK_SHIFT, MOD_SHIFT), (VK_LWIN, MOD_WIN), (VK_RWIN, MOD_WIN)] {
            mods |= if held(k) { m } else { 0 };
        }
        Some(Shortcut { mods, vk: vk as u32 })
    }

    /// Whether taking this key away from every other program would do no harm.
    pub fn check(self) -> Result<(), &'static str> {
        let vk = self.vk as u16;
        let letter = (b'A' as u16..=b'Z' as u16).contains(&vk) || (b'0' as u16..=b'9' as u16).contains(&vk);
        let plain = self.mods & !MOD_SHIFT == 0;
        if [VK_RETURN, VK_TAB, VK_BACK, VK_DELETE, VK_ESCAPE].contains(&vk) {
            return Err(t("That key is needed for typing. Try another."));
        }
        if letter && self.mods.count_ones() < 2 {
            return Err(t("With a letter, hold two of Ctrl, Alt, Shift, Win."));
        }
        if plain && !(VK_F1..=VK_F24).contains(&vk) && ![VK_PAUSE, VK_SCROLL].contains(&vk) {
            return Err(t("Hold Ctrl, Alt or Win with that key."));
        }
        Ok(())
    }

    pub fn name(self) -> String {
        let mut s = String::new();
        for (m, n) in [(MOD_CONTROL, "Ctrl + "), (MOD_WIN, "Win + "), (MOD_ALT, "Alt + "), (MOD_SHIFT, "Shift + ")] {
            s += if self.mods & m != 0 { n } else { "" };
        }
        s + &match self.vk as u16 {
            VK_SPACE => "Space".into(),
            VK_PAUSE => "Pause".into(),
            k @ VK_F1..=VK_F24 => format!("F{}", k - VK_F1 + 1),
            k @ (0x30..=0x39 | 0x41..=0x5a) => (k as u8 as char).to_string(), // whatever the keyboard language
            k => {
                let mut b = [0u16; 64];
                // SAFETY: length given.
                let n = unsafe { GetKeyNameTextW((MapVirtualKeyW(k as u32, MAPVK_VK_TO_VSC) << 16) as i32, b.as_mut_ptr(), 64) };
                if n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { format!("Key {k}") }
            }
        }
    }
}

pub enum Msg {
    Started,
    Level(f32),
    Done(Result<String, String>),
}

enum State {
    Idle,
    Listening { since: Instant, live: bool, free: bool },
    Writing { target: HWND },
    /// Waits until the shortcut is let go: typing while Ctrl is down would give commands, not text.
    Ready { target: HWND, text: String, since: Instant },
}

pub struct Dictation {
    wnd: Cell<HWND>,
    pill: Cell<HWND>, // the little window that says what is going on
    pub on: Cell<bool>,
    pub key: Cell<Shortcut>,
    pub taken: Cell<bool>, // the shortcut belongs to another program
    told: Cell<bool>,      // that closing the window does not quit
    state: RefCell<State>,
    run: Cell<usize>, // number of the current dictation; older ones are ignored
    stop: RefCell<Arc<AtomicBool>>,
    cancel: RefCell<Arc<AtomicBool>>,
    guard: Cell<bool>,
    level: Cell<(f32, f32)>, // shown, heard
    tick: Cell<f32>,
    notice: RefCell<Option<(Instant, String)>>,
    last: RefCell<String>,
    look: Cell<Option<(u32, Theme, Fonts)>>, // for this DPI
}

impl Dictation {
    pub fn new() -> Dictation {
        Dictation {
            wnd: Cell::new(null_mut()),
            pill: Cell::new(null_mut()),
            on: Cell::new(true),
            key: Cell::new(Shortcut { mods: MOD_CONTROL, vk: VK_SPACE as u32 }),
            taken: Cell::new(false),
            told: Cell::new(false),
            state: RefCell::new(State::Idle),
            run: Cell::new(0),
            stop: RefCell::new(Arc::new(AtomicBool::new(false))),
            cancel: RefCell::new(Arc::new(AtomicBool::new(false))),
            guard: Cell::new(false),
            level: Cell::new((0.0, 0.0)),
            tick: Cell::new(0.0),
            notice: RefCell::new(None),
            last: RefCell::new(String::new()),
            look: Cell::new(None),
        }
    }

    pub fn create(&self, wnd: HWND) {
        self.wnd.set(wnd);
        // SAFETY: standard window creation.
        unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: GetModuleHandleW(null()), lpszClassName: w!("HamnevisPill"), ..std::mem::zeroed() };
            RegisterClassW(&class);
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            self.pill.set(CreateWindowExW(ex, w!("HamnevisPill"), w!("Hamnevis dictation"), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), class.hInstance, null()));
        }
        let s = std::fs::read_to_string(store::home().join("dictation.txt")).unwrap_or_default();
        if let [on, mods, vk, told] = s.split_whitespace().collect::<Vec<_>>()[..]
            && let (Ok(mods), Ok(vk)) = (mods.parse(), vk.parse())
            && (Shortcut { mods, vk }).check().is_ok()
        {
            self.on.set(on == "on");
            self.key.set(Shortcut { mods, vk });
            self.told.set(told == "told");
        }
        self.apply();
        if self.taken.get() {
            self.say(&tf("{} is taken by another program. Choose another in Hamnevis.", &self.key.get().name()));
        }
    }

    fn save(&self) {
        let s = format!("{} {} {} {}", if self.on.get() { "on" } else { "off" }, self.key.get().mods, self.key.get().vk, if self.told.get() { "told" } else { "new" });
        let _ = std::fs::create_dir_all(store::home());
        let _ = std::fs::write(store::home().join("dictation.txt"), s);
    }

    /// Takes or gives back the shortcut and the icon next to the clock.
    pub fn apply(&self) {
        let (h, k) = (self.wnd.get(), self.key.get());
        // SAFETY: our own window.
        unsafe {
            UnregisterHotKey(h, KEY);
            self.taken.set(self.on.get() && RegisterHotKey(h, KEY, k.mods | MOD_NOREPEAT, k.vk) == 0);
        }
        self.tray(if self.on.get() { NIM_ADD } else { NIM_DELETE }, None);
    }

    /// While a new shortcut is being chosen, the old one must not fire.
    pub fn pause(&self) {
        // SAFETY: our own window.
        unsafe { UnregisterHotKey(self.wnd.get(), KEY) };
    }

    pub fn switch(&self, on: bool) {
        if !on {
            self.abort();
        }
        self.on.set(on);
        self.apply();
        self.save();
    }

    /// Changes the shortcut; the old one stays if the new one cannot be had.
    pub fn choose(&self, k: Shortcut) -> Result<(), String> {
        let old = self.key.replace(k);
        let r = k.check().map_err(String::from);
        if r.is_ok() {
            self.apply();
            if !self.taken.get() {
                self.save();
                return Ok(());
            }
        }
        self.key.set(old);
        self.apply();
        r.and(Err(tf("{} is taken by another program.", &k.name())))
    }

    pub fn tray(&self, what: u32, balloon: Option<(&str, &str)>) {
        let put = |to: &mut [u16], s: &str| {
            for (a, b) in to[..].iter_mut().zip(wide(s)) {
                *a = b;
            }
        };
        // SAFETY: the structure is filled in as NIF_* say; the icon is shared.
        unsafe {
            let mut n: NOTIFYICONDATAW = std::mem::zeroed();
            let mark = if crate::lang::fa() { "\u{200f}" } else { "" }; // reads right to left, though it may start with Latin letters
            n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            n.hWnd = self.wnd.get();
            n.uID = 1;
            n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            n.uCallbackMessage = WM_TRAY;
            n.hIcon = LoadIconW(GetModuleHandleW(null()), 1 as *const u16);
            put(&mut n.szTip, &(mark.to_string() + &tf("Hamnevis: hold {} to dictate", &self.key.get().name())));
            if let Some((title, text)) = balloon {
                n.uFlags |= NIF_INFO;
                n.dwInfoFlags = NIIF_NONE;
                put(&mut n.szInfoTitle, &(mark.to_string() + title));
                put(&mut n.szInfo, &(mark.to_string() + text));
            }
            if Shell_NotifyIconW(what, &n) == 0 && what == NIM_ADD {
                Shell_NotifyIconW(NIM_MODIFY, &n); // it was there already: only the tip changes
            }
        }
    }

    /// The window was closed, and the program stays: say so, once.
    pub fn stays(&self) {
        if !self.told.replace(true) {
            self.save();
            let text = tf("Hold {} in any program and speak. To quit, right-click this icon.", &self.key.get().name());
            self.tray(NIM_MODIFY, Some((t("Dictation is still on"), &text)));
        }
    }

    pub fn has_last(&self) -> bool {
        !self.last.borrow().is_empty()
    }
    pub fn copy_last(&self) {
        copy(self.wnd.get(), &self.last.borrow());
    }

    fn idle(&self) {
        *self.state.borrow_mut() = State::Idle;
        // SAFETY: our own window.
        unsafe { UnregisterHotKey(self.wnd.get(), ESC) };
    }

    /// Drops what is being said.
    pub fn abort(&self) {
        self.run.set(self.run.get() + 1);
        self.cancel.borrow().store(true, Relaxed);
        self.idle();
        self.show();
    }

    /// A short message where the pill is.
    fn say(&self, s: &str) {
        *self.notice.borrow_mut() = Some((Instant::now() + Duration::from_millis(3500), s.into()));
        self.wake();
    }

    fn wake(&self) {
        // SAFETY: our own window.
        unsafe { SetTimer(self.wnd.get(), TIMER, 30, None) };
        self.show();
    }

    /// WM_HOTKEY. `lang`: the language, if it is ready for use.
    pub fn hotkey(&self, id: i32, lang: Option<&'static Lang>) {
        if id == ESC {
            return self.abort();
        }
        if id != KEY {
            return; // a guard
        }
        let free = match &*self.state.borrow() {
            State::Idle => None,
            State::Listening { free, .. } => Some(*free),
            _ => return,
        };
        match free {
            Some(true) => return self.finish(),
            Some(false) => return,
            None => {}
        }
        let Some(lang) = lang else {
            return self.say(t("Choose and download a language in Hamnevis first"));
        };
        // SAFETY: our own window; plain key events.
        unsafe {
            // if Ctrl is let go a moment before Space, the repeating Space must not be typed: take it with any modifiers
            for m in 0..16 {
                RegisterHotKey(self.wnd.get(), GUARD + m, m as u32, self.key.get().vk);
            }
            // and letting go of a lone Alt or Win would open a menu: a key that means nothing goes in between
            if self.key.get().mods & (MOD_ALT | MOD_WIN) != 0 {
                send_keys(&[(0xe8, 0, 0), (0xe8, 0, KEYEVENTF_KEYUP)]);
            }
        }
        self.guard.set(true);
        *self.notice.borrow_mut() = None;
        self.level.set((0.0, 0.0));
        *self.state.borrow_mut() = State::Listening { since: Instant::now(), live: false, free: false };
        self.begin(lang);
        self.wake();
    }

    /// Records on one thread and transcribes on another meanwhile, so that little is left to do at the end.
    fn begin(&self, lang: &'static Lang) {
        let run = self.run.get() + 1;
        self.run.set(run);
        let (stop, cancel) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        *self.stop.borrow_mut() = stop.clone();
        *self.cancel.borrow_mut() = cancel.clone();
        let wnd = self.wnd.get() as isize;
        let post = move |m: Msg| {
            let p = Box::into_raw(Box::new(m));
            // SAFETY: the window takes the box; if it is gone, it is taken back here.
            unsafe {
                if PostMessageW(wnd as HWND, WM_DICTATE, run, p as isize) == 0 {
                    drop(Box::from_raw(p));
                }
            }
        };
        std::thread::spawn(move || {
            let (tx, rx) = std::sync::mpsc::channel::<Vec<f32>>();
            let c = cancel.clone();
            let mic = std::thread::spawn(move || {
                let (mut sent, mut end) = (0, None);
                let pcm = mic::record(&mut |pcm| {
                    let new = &pcm[sent..];
                    if !new.is_empty() {
                        if sent == 0 {
                            post(Msg::Started);
                        }
                        post(Msg::Level((new.iter().map(|x| x * x).sum::<f32>() / new.len() as f32).sqrt()));
                        let _ = tx.send(new.to_vec());
                        sent = pcm.len();
                    }
                    if stop.load(Relaxed) && end.is_none() {
                        end = Some(Instant::now() + TAIL);
                    }
                    !c.load(Relaxed) && end.is_none_or(|t| Instant::now() < t)
                })?;
                let _ = tx.send(pcm[sent..].to_vec());
                Ok::<(), String>(())
            });
            let mut text = String::new();
            let heard = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                engine::transcribe(lang, Input::Live(rx), &mut |_, s| {
                    text.push_str(s);
                    !cancel.load(Relaxed)
                })
            }));
            let heard = heard.unwrap_or_else(|_| Err(t("Something went wrong. Please try again.").into()));
            if heard.is_err() {
                cancel.store(true, Relaxed); // nobody listens to the microphone any more
            }
            let mic = mic.join().unwrap_or_else(|_| Err(t("The microphone stopped working.").into()));
            post(Msg::Done(heard.and(mic).map(|_| text)));
        });
    }

    fn finish(&self) {
        self.stop.borrow().store(true, Relaxed);
        self.idle();
        // SAFETY: no arguments.
        *self.state.borrow_mut() = State::Writing { target: unsafe { GetForegroundWindow() } };
        self.show();
    }

    /// WM_DICTATE.
    pub fn message(&self, run: usize, m: Msg) {
        if run != self.run.get() {
            return;
        }
        match m {
            Msg::Started => {
                if let State::Listening { live, .. } = &mut *self.state.borrow_mut() {
                    *live = true;
                }
                self.show();
            }
            Msg::Level(rms) => self.level.set((self.level.get().0, ((20.0 * rms.max(1e-6).log10() + 55.0) / 40.0).clamp(0.0, 1.0))),
            Msg::Done(r) => {
                let target = match &*self.state.borrow() {
                    State::Writing { target } => *target,
                    // SAFETY: no arguments.
                    _ => unsafe { GetForegroundWindow() },
                };
                self.idle();
                match r {
                    // one line: in a chat, a line break would send the message
                    Ok(t) if !t.trim().is_empty() => {
                        let text = t.split_whitespace().collect::<Vec<_>>().join(" ") + " ";
                        *self.last.borrow_mut() = text.trim_end().into();
                        *self.state.borrow_mut() = State::Ready { target, text, since: Instant::now() };
                    }
                    Ok(_) => self.say(t("Nothing was heard")),
                    Err(e) => self.say(e.split(". ").next().unwrap_or(&e)),
                }
                self.show();
            }
        }
    }

    /// WM_TIMER. Some text: it is meant for our own window.
    pub fn timer(&self) -> Option<String> {
        // SAFETY: no pointers.
        let down = |k: u32| unsafe { GetAsyncKeyState(k as i32) } < 0;
        let held = down(self.key.get().vk);
        if self.guard.get() && !held {
            self.guard.set(false);
            for m in 0..16 {
                // SAFETY: our own window.
                unsafe { UnregisterHotKey(self.wnd.get(), GUARD + m) };
            }
        }
        let mut finish = false;
        if let State::Listening { since, free, .. } = &mut *self.state.borrow_mut() {
            if !*free && !held {
                if since.elapsed() < TAP {
                    *free = true;
                    // SAFETY: our own window.
                    unsafe { RegisterHotKey(self.wnd.get(), ESC, MOD_NOREPEAT, VK_ESCAPE as u32) };
                } else {
                    finish = true;
                }
            }
            finish |= since.elapsed() > LONGEST;
        }
        if finish {
            self.finish();
        }
        let modifier = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|&k| down(k as u32));
        let late = matches!(&*self.state.borrow(), State::Ready { since, .. } if since.elapsed() > Duration::from_secs(5));
        let mut ours = None;
        if matches!(&*self.state.borrow(), State::Ready { .. }) && (late || !held && !modifier) {
            let State::Ready { target, text, .. } = self.state.replace(State::Idle) else { unreachable!() };
            if target == self.wnd.get() {
                ours = Some(text);
            } else if late || !type_into(target, &text) {
                copy(self.wnd.get(), text.trim_end());
                self.say(t("Not typed, because the window changed. It is copied: press Ctrl + V."));
            }
        }
        let over = self.notice.borrow().as_ref().is_some_and(|n| n.0 < Instant::now());
        if over {
            *self.notice.borrow_mut() = None;
        }
        self.tick.set(self.tick.get() + 0.6);
        let (shown, heard) = self.level.get();
        self.level.set((shown + (heard - shown) * 0.35, heard));
        self.show();
        if matches!(&*self.state.borrow(), State::Idle) && self.notice.borrow().is_none() && !self.guard.get() {
            // SAFETY: our own window.
            unsafe { KillTimer(self.wnd.get(), TIMER) };
        }
        ours
    }

    /// Draws the pill, or hides it.
    fn show(&self) {
        let (mut words, mut hint, mut bars) = (String::new(), String::new(), None);
        match (&*self.state.borrow(), &*self.notice.borrow()) {
            (State::Listening { live: false, since, .. }, _) if since.elapsed() > Duration::from_millis(250) => {
                (words, bars) = (t("Starting the microphone").into(), Some(false));
            }
            (State::Listening { live: true, free, .. }, _) => {
                (words, bars) = (t("Listening").into(), Some(true));
                if *free {
                    hint = tf("{} to finish, Esc to cancel", &self.key.get().name());
                }
            }
            (State::Writing { .. } | State::Ready { .. }, _) => (words, bars) = (t("Writing").into(), Some(false)),
            (State::Idle, Some((_, s))) => words = s.clone(),
            _ => {}
        }
        let h = self.pill.get();
        // SAFETY: our own window; plain structures out.
        unsafe {
            if words.is_empty() {
                ShowWindow(h, SW_HIDE);
                return;
            }
            let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
            GetMonitorInfoW(mon, &mut mi);
            let (mut dpi, mut same) = (96, 96);
            GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            let (theme, fonts) = match self.look.get() {
                Some((d, t, f)) if d == dpi => (t, f),
                old => {
                    if let Some((_, t, f)) = old {
                        t.free();
                        f.free();
                    }
                    let (t, f) = (Theme::current(), Fonts::new(dpi as i32));
                    self.look.set(Some((dpi, t, f)));
                    (t, f)
                }
            };
            let p = |v: i32| v * dpi as i32 / 96;
            let a = mi.rcWork;
            let (ww, hw) = (draw::text_width(h, fonts.button, &words), draw::text_width(h, fonts.body, &hint));
            let left = if bars.is_some() { p(54) } else { p(20) };
            let w = (left + ww + if hint.is_empty() { 0 } else { p(12) + hw } + p(20)).min(a.right - a.left - p(24));
            let tall = p(44);
            let at = POINT { x: (a.left + a.right - w) / 2, y: a.bottom - tall - p(28) };
            draw::floating(h, at, w, tall, |c, dc| {
                c.round(RECT { left: 0, top: 0, right: w, bottom: tall }, tall / 2, Some(theme.card), Some(theme.dash), false, p(1));
                if let Some(live) = bars {
                    for (i, k) in [0.45, 0.75, 1.0, 0.75, 0.45].into_iter().enumerate() {
                        let wave = (self.tick.get() * 0.5 + i as f32 * 0.9).sin().abs();
                        let k = if live { self.level.get().0 * k * (0.75 + 0.25 * wave) } else { 0.2 + 0.5 * wave };
                        let (bw, bh) = (p(4), p(4) + (p(18) as f32 * k) as i32);
                        let x = p(18) + i as i32 * p(6);
                        c.round(draw::mirror(RECT { left: x, top: (tall - bh) / 2, right: x + bw, bottom: (tall - bh) / 2 + bh }, w), bw / 2, Some(if live { theme.danger } else { theme.accent }), None, false, 0);
                    }
                }
                let r = RECT { left, top: 0, right: w - p(20), bottom: tall };
                draw::text(dc, fonts.button, theme.text, &words, draw::mirror(r, w), DT_LEFT | DT_END_ELLIPSIS);
                draw::text(dc, fonts.body, theme.muted, &hint, draw::mirror(RECT { left: (left + ww + p(12)).min(r.right), ..r }, w), DT_LEFT | DT_END_ELLIPSIS);
            });
            ShowWindow(h, SW_SHOWNOACTIVATE);
        }
    }

    /// The Windows colors changed.
    pub fn restyle(&self) {
        if let Some((_, t, f)) = self.look.take() {
            t.free();
            f.free();
        }
    }
}

/// (key, unicode, flags) for each event.
unsafe fn send_keys(keys: &[(u16, u16, u32)]) {
    let v: Vec<INPUT> = keys
        .iter()
        .map(|&(vk, unit, flags)| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 } } })
        .collect();
    // SAFETY: length and size given.
    unsafe { SendInput(v.len() as u32, v.as_ptr(), size_of::<INPUT>() as i32) };
}

/// Types text as characters, whatever the keyboard language; the clipboard is left alone. False: another window came up.
fn type_into(target: HWND, text: &str) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    for c in units.chunks(100) {
        // SAFETY: no pointers.
        if target.is_null() || unsafe { GetForegroundWindow() } != target {
            return false;
        }
        let keys: Vec<_> = c.iter().flat_map(|&u| [(0, u, KEYEVENTF_UNICODE), (0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]).collect();
        // SAFETY: plain key events.
        unsafe { send_keys(&keys) };
        if units.len() > 100 {
            std::thread::sleep(Duration::from_millis(10)); // slow programs lose keys that come all at once
        }
    }
    true
}

fn copy(wnd: HWND, text: &str) {
    let s = wide(text);
    // SAFETY: the block has room for the text; once set, it belongs to the clipboard.
    unsafe {
        if OpenClipboard(wnd) == 0 {
            return;
        }
        EmptyClipboard();
        let m = GlobalAlloc(GMEM_MOVEABLE, s.len() * 2);
        if !m.is_null() {
            std::ptr::copy_nonoverlapping(s.as_ptr(), GlobalLock(m) as *mut u16, s.len());
            GlobalUnlock(m);
            if SetClipboardData(13 /* CF_UNICODETEXT */, m).is_null() {
                GlobalFree(m);
            }
        }
        CloseClipboard();
    }
}

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

/// Whether Hamnevis starts with Windows (for this user), without its window.
pub fn starts_with_windows() -> bool {
    // SAFETY: only asks whether the value is there.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, w!("Hamnevis"), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}
pub fn start_with_windows(on: bool) {
    // SAFETY: lengths given, in bytes with the final zero.
    unsafe {
        if on {
            let mut b = vec![0u16; 32 * 1024];
            let n = GetModuleFileNameW(null_mut(), b.as_mut_ptr(), b.len() as u32) as usize;
            let s = wide(&format!("\"{}\" --tray", String::from_utf16_lossy(&b[..n])));
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("Hamnevis"), REG_SZ, s.as_ptr() as *const _, s.len() as u32 * 2);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Hamnevis"));
        }
    }
}
