use super::Result;
use windows::{
    core::{w, PCWSTR},
    Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*},
};

/// A transparent picture that floats above everything. Clicks pass through it
/// and it never takes keyboard focus.
pub struct Overlay {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: (i32, i32),
    shown: bool,
    pos: (i32, i32),
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_CLOSE {
        return LRESULT(0); // only the app itself may close an overlay
    }
    // SAFETY: forwards the untouched arguments that Windows gave us.
    unsafe { DefWindowProcW(h, m, w, l) }
}

impl Overlay {
    pub fn new() -> Result<Self> {
        const CLASS: PCWSTR = w!("AirControlOverlay");
        // SAFETY: standard window creation; the class outlives every window.
        unsafe {
            let inst: HINSTANCE = GetModuleHandleW(None)?.into();
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: CLASS, ..Default::default() };
            RegisterClassW(&wc); // fails harmlessly after the first time
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            let hwnd = CreateWindowExW(ex, CLASS, w!("AirControl"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None)?;
            let dc = CreateCompatibleDC(None);
            Ok(Self {
                hwnd,
                dc,
                bitmap: HBITMAP::default(),
                old: HGDIOBJ::default(),
                bits: std::ptr::null_mut(),
                size: (0, 0),
                shown: false,
                pos: (i32::MIN, 0),
            })
        }
    }

    fn resize(&mut self, w: i32, h: i32) -> Result<()> {
        if self.size == (w, h) {
            return Ok(());
        }
        // SAFETY: the new bitmap is selected before the old one is deleted, and
        // `bits` is only used while `bitmap` is alive.
        unsafe {
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(self.dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let prev = SelectObject(self.dc, bmp.into());
            if self.bitmap.is_invalid() {
                self.old = prev;
            } else {
                let _ = DeleteObject(self.bitmap.into());
            }
            self.bitmap = bmp;
            self.bits = bits.cast();
            self.size = (w, h);
        }
        Ok(())
    }

    /// Show a premultiplied RGBA image with its top-left corner at `x`, `y`.
    pub fn show(&mut self, rgba: &[u8], w: u32, h: u32, x: i32, y: i32) -> Result<()> {
        let (w, h) = (w as i32, h as i32);
        if rgba.len() != (w * h * 4) as usize || w == 0 {
            return Ok(());
        }
        self.resize(w, h)?;
        // SAFETY: the bitmap holds exactly w*h*4 bytes after `resize`.
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, rgba.len()) };
        for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(rgba.as_chunks::<4>().0) {
            d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        // SAFETY: all pointers are to live locals.
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&POINT { x, y }),
                Some(&SIZE { cx: w, cy: h }),
                Some(self.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )?;
            if !self.shown {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.raise();
            }
        }
        self.shown = true;
        self.pos = (x, y);
        Ok(())
    }

    /// Move without redrawing.
    pub fn move_to(&mut self, x: i32, y: i32) {
        if self.shown && self.pos != (x, y) {
            self.pos = (x, y);
            // SAFETY: `hwnd` is ours.
            let _ = unsafe { SetWindowPos(self.hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS) };
        }
    }

    /// Stay above other topmost windows such as menus and the taskbar.
    pub fn raise(&self) {
        // SAFETY: `hwnd` is ours.
        let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE) };
    }

    pub fn hide(&mut self) {
        if self.shown {
            self.shown = false;
            // SAFETY: `hwnd` is ours.
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }
    pub fn is_shown(&self) -> bool {
        self.shown
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: releases what `new` and `resize` created, in reverse order.
        unsafe {
            if !self.bitmap.is_invalid() {
                SelectObject(self.dc, self.old);
                let _ = DeleteObject(self.bitmap.into());
            }
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
