use super::Result;
use ac_core::{Rect, P2};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Media::timeBeginPeriod,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Toggle,
    Keyboard,
    Preview,
    Calibrate,
    Settings,
    Quit,
}
const COMMANDS: [(Command, &str, u16); 6] = [
    (Command::Toggle, "Start or pause\tCtrl+Alt+Space", VK_SPACE.0),
    (Command::Keyboard, "Keyboard\tCtrl+Alt+K", b'K' as u16),
    (Command::Preview, "Camera view\tCtrl+Alt+V", b'V' as u16),
    (Command::Calibrate, "Calibrate pinch\tCtrl+Alt+C", b'C' as u16),
    (Command::Settings, "Open settings file", 0),
    (Command::Quit, "Quit\tCtrl+Alt+Q", b'Q' as u16),
];

/// Call first, before any window exists: real pixels on every monitor.
pub fn init_process() {
    // SAFETY: plain calls; failure only means coarser timing or scaling.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        timeBeginPeriod(1);
    }
}

/// `false` if another copy is already running.
pub fn single_instance() -> bool {
    // SAFETY: the handle is deliberately kept until the process ends.
    unsafe { CreateMutexW(None, true, w!("Local\\AirControlSingleInstance")).is_ok() && GetLastError() != ERROR_ALREADY_EXISTS }
}

pub fn raise_thread_priority() {
    // SAFETY: affects only the current thread.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
}

pub fn message_box(text: &str, error: bool) {
    let icon = if error { MB_ICONERROR } else { MB_ICONINFORMATION };
    // SAFETY: the string outlives the call.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("AirControl"), MB_OK | icon) };
}

pub fn open_file(path: &std::path::Path) {
    // SAFETY: the string outlives the call.
    unsafe { ShellExecuteW(None, w!("open"), w!("notepad.exe"), &HSTRING::from(format!("\"{}\"", path.display())), None, SW_SHOWNORMAL) };
}

/// All monitors together, the main monitor, and its area without the taskbar.
pub fn screens() -> (Rect, Rect, Rect) {
    // SAFETY: plain queries; `r` is valid for writes.
    unsafe {
        let m = |i| GetSystemMetrics(i) as f32;
        let all = Rect::new(m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN));
        let main = Rect::new(0.0, 0.0, m(SM_CXSCREEN), m(SM_CYSCREEN));
        let mut r = RECT::default();
        let ok =
            SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&mut r as *mut RECT).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok();
        let work = Rect::new(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
        (all, main, if ok && work.w > 0.0 { work } else { main })
    }
}

pub fn window_at(p: P2) -> isize {
    super::Scanner::root_at(p)
}

const WM_TRAY: u32 = WM_APP + 1;

/// Tray icon, global shortcuts and the message loop. Lives on the main thread.
pub struct Shell {
    hwnd: HWND,
    pub missing_hotkeys: Vec<&'static str>,
}

thread_local! {
    static PENDING: std::cell::RefCell<Vec<Command>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn push(c: Command) {
    PENDING.with(|p| p.borrow_mut().push(c));
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_HOTKEY => {
            if let Some(c) = COMMANDS.get(wp.0) {
                push(c.0);
            }
            LRESULT(0)
        }
        WM_TRAY => {
            match lp.0 as u32 & 0xffff {
                WM_LBUTTONUP => push(Command::Toggle),
                // SAFETY: called on the thread that owns `h`.
                WM_RBUTTONUP => unsafe { menu(h) },
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE | WM_ENDSESSION => {
            push(Command::Quit);
            LRESULT(0)
        }
        // SAFETY: forwards the untouched arguments.
        _ => unsafe { DefWindowProcW(h, m, wp, lp) },
    }
}

unsafe fn menu(h: HWND) {
    // SAFETY: the menu is created, used and destroyed here, on the owner thread.
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        for (i, c) in COMMANDS.iter().enumerate() {
            let _ = AppendMenuW(m, MF_STRING, i + 1, &HSTRING::from(c.1));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(h);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, None, h, None);
        if let Some(c) = COMMANDS.get((id.0 as usize).wrapping_sub(1)) {
            push(c.0);
        }
        let _ = DestroyMenu(m);
    }
}

impl Shell {
    pub fn new() -> Result<Self> {
        const CLASS: PCWSTR = w!("AirControlShell");
        // SAFETY: standard window, tray icon and hotkey registration.
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: CLASS, ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("AirControl"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
            let mut s = Self { hwnd, missing_hotkeys: vec![] };
            for (i, (_, label, vk)) in COMMANDS.iter().enumerate() {
                if *vk != 0 && RegisterHotKey(Some(hwnd), i as i32, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, *vk as u32).is_err() {
                    s.missing_hotkeys.push(label);
                }
            }
            let mut n = s.icon();
            n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            n.uCallbackMessage = WM_TRAY;
            n.hIcon = LoadIconW(None, IDI_APPLICATION)?;
            for (d, c) in n.szTip.iter_mut().zip("AirControl - click to start or pause".encode_utf16()) {
                *d = c;
            }
            let _ = Shell_NotifyIconW(NIM_ADD, &n);
            Ok(s)
        }
    }
    fn icon(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hwnd, uID: 1, ..Default::default() }
    }

    /// Handle waiting messages, sleeping up to `ms` if there are none.
    pub fn pump(&self, ms: u32) -> Vec<Command> {
        // SAFETY: standard message loop on the owner thread.
        unsafe {
            MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        // SAFETY: undoes `new`.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.icon());
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
