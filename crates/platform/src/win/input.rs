use crate::Key;
use ac_core::P2;
use windows::Win32::{Foundation::POINT, UI::Input::KeyboardAndMouse::*, UI::WindowsAndMessaging::*};

/// Sends mouse and keyboard input. Remembers a held button and releases it when
/// dropped, so a crash or exit can never leave the mouse stuck down.
#[derive(Default)]
pub struct Input {
    held: bool,
}

pub fn cursor() -> Option<P2> {
    let mut p = POINT::default();
    // SAFETY: `p` is valid for writes.
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some(P2::new(p.x as f32, p.y as f32))
}

fn send(list: &[INPUT]) -> bool {
    // SAFETY: the slice is valid and the size argument matches its element type.
    unsafe { SendInput(list, std::mem::size_of::<INPUT>() as i32) as usize == list.len() }
}

fn mouse(p: Option<P2>, flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    let (mut dx, mut dy, mut f) = (0, 0, flags);
    if let Some(p) = p {
        // SAFETY: plain queries without pointers.
        let (x, y, w, h) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        // Aim at the middle of the pixel, otherwise rounding can land one off.
        dx = (((p.x - x as f32) as f64 + 0.5) * 65536.0 / w.max(1) as f64) as i32;
        dy = (((p.y - y as f32) as f64 + 0.5) * 65536.0 / h.max(1) as f64) as i32;
        f |= MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    }
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: f, time: 0, dwExtraInfo: 0 } },
    }
}

fn key(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

impl Input {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn move_to(&mut self, p: P2) {
        send(&[mouse(Some(p), MOUSE_EVENT_FLAGS(0), 0)]);
    }
    /// Windows accepts mouse buttons in swapped order for left-handed settings.
    fn buttons() -> [MOUSE_EVENT_FLAGS; 4] {
        // SAFETY: plain query.
        if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 {
            [MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP]
        } else {
            [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP]
        }
    }
    pub fn left_down(&mut self, p: P2) {
        self.held = true;
        send(&[mouse(Some(p), MOUSE_EVENT_FLAGS(0), 0), mouse(None, Self::buttons()[0], 0)]);
    }
    pub fn left_up(&mut self, p: Option<P2>) {
        self.held = false;
        send(&[mouse(p, MOUSE_EVENT_FLAGS(0), 0), mouse(None, Self::buttons()[1], 0)]);
    }
    pub fn right_click(&mut self, p: P2) {
        let b = Self::buttons();
        send(&[mouse(Some(p), MOUSE_EVENT_FLAGS(0), 0), mouse(None, b[2], 0), mouse(None, b[3], 0)]);
    }
    pub fn wheel(&mut self, n: i32) {
        send(&[mouse(None, MOUSEEVENTF_WHEEL, n)]);
    }
    /// Types text as Unicode, so it does not depend on the active keyboard layout.
    pub fn text(&mut self, s: &str) {
        let mut v = Vec::with_capacity(s.len() * 2);
        for u in s.encode_utf16() {
            v.push(key(0, u, KEYEVENTF_UNICODE));
            v.push(key(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
        send(&v);
    }
    pub fn press(&mut self, k: Key, times: usize) {
        let (vk, ext) = match k {
            Key::Backspace => (VK_BACK, false),
            Key::Enter => (VK_RETURN, false),
            Key::Tab => (VK_TAB, false),
            Key::Escape => (VK_ESCAPE, false),
            Key::Left => (VK_LEFT, true),
            Key::Right => (VK_RIGHT, true),
        };
        let f = if ext { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
        let mut v = Vec::with_capacity(times * 2);
        for _ in 0..times.min(200) {
            v.push(key(vk.0, 0, f));
            v.push(key(vk.0, 0, f | KEYEVENTF_KEYUP));
        }
        send(&v);
    }
    /// Safe to call at any time, also from a panic hook.
    pub fn release_all() {
        send(&[mouse(None, Self::buttons()[1], 0)]);
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        if self.held {
            Self::release_all();
        }
    }
}
