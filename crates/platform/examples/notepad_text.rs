//! Test helper: writes the text of an open Notepad window to a UTF-8 file.
//! usage: notepad_text.exe <file>
#[cfg(windows)]
fn main() {
    use windows::{core::w, Win32::Foundation::*, Win32::UI::WindowsAndMessaging::*};
    // SAFETY: the buffer outlives the call and its length is passed along.
    unsafe {
        let n = FindWindowW(w!("Notepad"), None).expect("no Notepad window");
        let e = FindWindowExW(Some(n), None, w!("Edit"), None).expect("no text area");
        let mut b = vec![0u16; 65536];
        let l = SendMessageW(e, WM_GETTEXT, Some(WPARAM(b.len())), Some(LPARAM(b.as_mut_ptr() as isize)));
        std::fs::write(std::env::args().nth(1).unwrap(), String::from_utf16_lossy(&b[..l.0 as usize])).unwrap();
    }
}
#[cfg(not(windows))]
fn main() {}
