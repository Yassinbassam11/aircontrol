use super::Result;
use ac_core::{Rect, P2};
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    System::{Com::*, Variant::VARIANT},
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

/// Clickable controls in the window under the pointer.
#[derive(Clone, Debug, Default)]
pub struct Scan {
    pub rects: Vec<Rect>,
    pub root: isize,
}

/// Reads controls through UI Automation. Slow or hung programs can block these
/// calls, so use this only from its own thread.
pub struct Scanner {
    uia: IUIAutomation,
    cond: IUIAutomationCondition,
    cache: IUIAutomationCacheRequest,
}

impl Scanner {
    pub fn new() -> Result<Self> {
        // SAFETY: COM is initialised for this thread first; every interface is
        // released before the thread ends because `Scanner` never leaves it.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))?;
            if let Ok(u2) = windows::core::Interface::cast::<IUIAutomation2>(&uia) {
                let _ = u2.SetConnectionTimeout(400);
                let _ = u2.SetTransactionTimeout(1500);
            }
            let mut cond: Option<IUIAutomationCondition> = None;
            for id in [
                UIA_ButtonControlTypeId,
                UIA_HyperlinkControlTypeId,
                UIA_CheckBoxControlTypeId,
                UIA_RadioButtonControlTypeId,
                UIA_MenuItemControlTypeId,
                UIA_TabItemControlTypeId,
                UIA_ListItemControlTypeId,
                UIA_TreeItemControlTypeId,
                UIA_ComboBoxControlTypeId,
                UIA_SplitButtonControlTypeId,
                UIA_EditControlTypeId,
            ] {
                let c = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(id.0))?;
                cond = Some(match cond {
                    None => c,
                    Some(a) => uia.CreateOrCondition(&a, &c)?,
                });
            }
            let visible = uia.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?;
            let enabled = uia.CreatePropertyCondition(UIA_IsEnabledPropertyId, &VARIANT::from(true))?;
            let kinds = match cond {
                Some(c) => c,
                None => uia.CreateTrueCondition()?,
            };
            let cond = uia.CreateAndCondition(&uia.CreateAndCondition(&visible, &enabled)?, &kinds)?;
            let cache = uia.CreateCacheRequest()?;
            cache.AddProperty(UIA_BoundingRectanglePropertyId)?;
            // No live link to each element: much faster, and only rectangles are needed.
            cache.SetAutomationElementMode(AutomationElementMode_None)?;
            Ok(Self { uia, cond, cache })
        }
    }

    /// Top-level window under a point. Our own overlays are click-through and
    /// therefore skipped by Windows.
    pub fn root_at(p: P2) -> isize {
        // SAFETY: plain queries.
        unsafe { GetAncestor(WindowFromPoint(POINT { x: p.x as i32, y: p.y as i32 }), GA_ROOT).0 as isize }
    }

    pub fn scan(&self, root: isize) -> Result<Scan> {
        let hwnd = HWND(root as *mut _);
        // SAFETY: interfaces are valid; a window that closed meanwhile gives an error.
        unsafe {
            let mut wr = RECT::default();
            GetWindowRect(hwnd, &mut wr)?;
            let win = Rect::new(wr.left as f32, wr.top as f32, (wr.right - wr.left) as f32, (wr.bottom - wr.top) as f32);
            let el = self.uia.ElementFromHandle(hwnd)?;
            let all = el.FindAllBuildCache(TreeScope_Descendants, &self.cond, &self.cache)?;
            let mut rects = Vec::new();
            for i in 0..all.Length()?.min(3000) {
                let Ok(r) = all.GetElement(i).and_then(|e| e.CachedBoundingRectangle()) else { continue };
                let r = Rect::new(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
                if r.w >= 4.0 && r.h >= 4.0 && win.contains(r.center()) {
                    rects.push(r);
                }
            }
            Ok(Scan { rects, root })
        }
    }

    /// Whether the focused field hides its text.
    pub fn password_focused(&self) -> bool {
        // SAFETY: interfaces are valid.
        unsafe { self.uia.GetFocusedElement().and_then(|e| e.CurrentIsPassword()).map(|b| b.as_bool()).unwrap_or(false) }
    }
}
