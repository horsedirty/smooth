//! Whether the window in front is written to in Chinese or in English, and switching between the two.
//!
//! Every thread with a window has a hidden one for its input method, and that answers questions from outside.
//! A window that hangs would let us wait, so all of it happens on a thread of its own.
use crate::Post;
use smooth_core::ime::{chinese, switched, writing, Writing, NATIVE, SYMBOL};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::OnceLock;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::{LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES};
use windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Look,
    /// A key that may have changed it. The input method gets it after us.
    Soon,
    Switch,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `None` where there is no Chinese to switch to.
    Now(Option<Writing>),
    /// The window in front does not let us: it runs as administrator, or hangs.
    Refused,
}

// What the window of an input method can be asked, from `imm.h`.
const GET_MODE: usize = 1;
const SET_MODE: usize = 2;
const GET_OPEN: usize = 5;
const SET_OPEN: usize = 6;
const PATIENCE: u32 = 200;

/// The thread that has the keyboard, and its input method.
struct Front {
    window: HWND,
    ime: HWND,
    layout: HKL,
}
impl Front {
    fn now() -> Option<Front> {
        unsafe {
            let h = GetForegroundWindow();
            if h.is_invalid() {
                return None;
            }
            // Store apps have a frame of another process around them, so ask where the caret really is.
            let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            let inner = GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut i).is_ok() && !i.hwndFocus.is_invalid();
            let window = if inner { i.hwndFocus } else { h };
            Some(Front { window, ime: ImmGetDefaultIMEWnd(window), layout: GetKeyboardLayout(GetWindowThreadProcessId(window, None)) })
        }
    }
    fn ask(&self, what: usize, value: u32) -> Option<u32> {
        let mut out = 0;
        let ok = unsafe { SendMessageTimeoutW(self.ime, WM_IME_CONTROL, WPARAM(what), LPARAM(value as isize), SMTO_ABORTIFHUNG, PATIENCE, Some(&mut out)) };
        (ok.0 != 0).then_some(out as u32)
    }
    fn lang(&self) -> u16 {
        lang(self.layout)
    }
    /// What is written, and the mode in numbers.
    fn read(&self) -> Option<(Writing, u32)> {
        let (open, mode) = if chinese(self.lang()) { (self.ask(GET_OPEN, 0)? != 0, self.ask(GET_MODE, 0)?) } else { (false, 0) };
        Some((writing(self.lang(), &tag(self.lang()), open, mode), mode))
    }
    fn set(&self, on: bool, last: u32) -> Option<()> {
        if on {
            self.ask(SET_OPEN, 1)?;
        }
        self.ask(SET_MODE, switched(self.ask(GET_MODE, 0)?, on, last)).map(drop)
    }
}
fn lang(l: HKL) -> u16 {
    l.0 as usize as u16
}
fn tag(lang: u16) -> String {
    let mut b = [0u16; 85];
    unsafe { LCIDToLocaleName(lang as u32, Some(&mut b), LOCALE_ALLOW_NEUTRAL_NAMES) };
    crate::util::text(&b)
}
/// A keyboard for Chinese, if there is one.
fn ours() -> Option<HKL> {
    let mut v = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut v)) }.clamp(0, 32) as usize;
    v[..n].iter().copied().find(|l| chinese(lang(*l)))
}

static TO: OnceLock<Sender<Cmd>> = OnceLock::new();
/// For the keyboard hook: a key went up that input methods are switched with.
pub fn soon() {
    if let Some(t) = TO.get() {
        let _ = t.send(Cmd::Soon);
    }
}

/// Says what is written now and whenever it has changed, as far as it was asked to look.
pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let _ = TO.set(tx.clone());
    crate::util::thread("ime", move || run(rx, post));
    tx
}
fn run(rx: Receiver<Cmd>, post: Post<Event>) {
    let mut said = None;
    let mut last = NATIVE | SYMBOL;
    let mut say = |now: Option<Writing>| {
        if said.as_ref() != Some(&now) {
            said = Some(now.clone());
            post(Event::Now(now));
        }
    };
    while let Ok(mut c) = rx.recv() {
        if c == Cmd::Soon {
            std::thread::sleep(Duration::from_millis(60));
        }
        // One look answers all who asked in the meantime, but nobody who wants a switch is passed over.
        while c != Cmd::Switch {
            match rx.try_recv() {
                Ok(next) => c = next,
                Err(_) => break,
            }
        }
        let front = Front::now();
        let now = front.as_ref().and_then(Front::read);
        if let Some((Writing::Chinese, mode)) = now {
            last = mode;
        }
        let here = front.as_ref().is_some_and(|f| chinese(f.lang()));
        let other = if here { None } else { ours() };
        if !here && other.is_none() {
            // Nothing to choose between. With no window in front there is nothing to say at all.
            if front.is_some() {
                say(None);
            }
            continue;
        }
        if c != Cmd::Switch {
            if let Some((w, _)) = now {
                say(Some(w));
            }
            continue;
        }
        let done = match (&front, &now, other) {
            (Some(f), Some((w, _)), None) => f.set(*w != Writing::Chinese, last),
            (Some(f), _, Some(l)) => unsafe { PostMessageW(Some(f.window), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(l.0 as isize)) }.ok().and_then(|()| {
                std::thread::sleep(Duration::from_millis(150));
                Front::now()?.set(true, last)
            }),
            _ => None,
        };
        // Whatever came of it, tell what is true now.
        if let Some((w, _)) = Front::now().and_then(|f| f.read()) {
            say(Some(w));
        }
        if done.is_none() {
            post(Event::Refused);
        }
    }
}
