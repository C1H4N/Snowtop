//! Ekrandaki normal pencereleri ust uste dizilis sirasiyla (en ustteki once) bulur.

use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy)]
pub struct WinRect {
    pub id: isize,
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
    pub maximized: bool,
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<HWND>);
    v.push(hwnd);
    BOOL(1)
}

const SKIP: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "NotifyIconOverflowWindow",
    "SnowtopLayer",
    "SnowtopCtl",
    "ForegroundStaging",
    "MultitaskingViewFrame",
    "Xaml_WindowedPopupClass",
    "tooltips_class32",
];

/// Tek bir pencerenin guncel konumu (her karede, akici takip icin). Gorunmuyorsa None.
pub fn rect_of(id: isize, ox: i32, oy: i32) -> Option<(f32, f32, f32, f32)> {
    unsafe {
        let h = HWND(id as *mut _);
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            GetWindowRect(h, &mut r).ok()?;
        }
        Some((
            (r.left - ox) as f32,
            (r.top - oy) as f32,
            (r.right - ox) as f32,
            (r.bottom - oy) as f32,
        ))
    }
}

/// ox/oy: katman penceresinin ekrandaki sol-ust kosesi (fiziksel piksel)
pub fn scan(own: HWND, ox: i32, oy: i32, min_w: f32, min_h: f32) -> Vec<WinRect> {
    let mut hs: Vec<HWND> = Vec::with_capacity(128);
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut hs as *mut _ as isize));
    }
    let mut out = Vec::with_capacity(32);
    for h in hs {
        unsafe {
            if h == own || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                continue;
            }
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            if ex & WS_EX_TOOLWINDOW.0 != 0 {
                continue;
            }
            let st = GetWindowLongPtrW(h, GWL_STYLE) as u32;
            if st & WS_CHILD.0 != 0 {
                continue;
            }
            let mut cloaked: u32 = 0;
            let _ = DwmGetWindowAttribute(
                h,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut _,
                4,
            );
            if cloaked != 0 {
                continue;
            }
            if GetWindowTextLengthW(h) == 0 {
                continue;
            }
            let mut buf = [0u16; 64];
            let n = GetClassNameW(h, &mut buf);
            let cls = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            if SKIP.iter().any(|s| *s == cls) {
                continue;
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(
                h,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut r as *mut RECT as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_err()
            {
                let _ = GetWindowRect(h, &mut r);
            }
            let w = (r.right - r.left) as f32;
            let hh = (r.bottom - r.top) as f32;
            if w < min_w || hh < min_h {
                continue;
            }
            out.push(WinRect {
                id: h.0 as isize,
                l: (r.left - ox) as f32,
                t: (r.top - oy) as f32,
                r: (r.right - ox) as f32,
                b: (r.bottom - oy) as f32,
                maximized: IsZoomed(h).as_bool(),
            });
        }
    }
    out
}
