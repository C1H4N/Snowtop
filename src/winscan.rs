//! Finds the normal windows on screen in z-order (topmost first).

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
    /// an app window that snow settles on; otherwise a menu or popup that only hides
    /// the snow of the windows behind it
    pub surface: bool,
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<HWND>);
    v.push(hwnd);
    BOOL(1)
}

/// Never counted: the desktop, the taskbar, Snowtop itself and the shell's invisible
/// full-screen hosts (Alt+Tab, Task View, the desktop menu host).
const NEVER: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "XamlExplorerHostIslandWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "SnowtopLayer",
    "SnowtopCtl",
];

/// Menus, flyouts and shell panels: never snowed on, but they hide the snow behind them.
/// Most are caught by their window styles too; these are the ones that aren't.
const POPUPS: &[&str] = &[
    "#32768",
    "Xaml_WindowedPopupClass",
    "Microsoft.UI.Content.PopupWindowSiteBridge",
    "tooltips_class32",
    "Windows.UI.Core.CoreWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "NotifyIconOverflowWindow",
    "TaskListThumbnailWnd",
];

#[derive(Debug, PartialEq)]
pub enum Kind {
    /// not counted at all
    Skip,
    /// an app window: snow settles on it
    Surface,
    /// a menu or popup: hides the snow behind it
    Cover,
}

/// What a visible, uncloaked top-level window is to the snow. `w`/`h`: its size, `lw`/`lh`: the
/// display's, `min_w`/`min_h`: the smallest window that gets snow.
#[allow(clippy::too_many_arguments)]
pub fn classify(
    cls: &str,
    ex: u32,
    style: u32,
    owned: bool,
    titled: bool,
    w: f32,
    h: f32,
    min_w: f32,
    min_h: f32,
    lw: f32,
    lh: f32,
) -> Kind {
    if NEVER.contains(&cls) || style & WS_CHILD.0 != 0 || w < 4.0 || h < 4.0 {
        return Kind::Skip;
    }
    // click-through overlays (drag images, shadows, other apps' effects) can't be told apart
    // from empty space
    if ex & WS_EX_TRANSPARENT.0 != 0 {
        return Kind::Skip;
    }
    let popup = POPUPS.contains(&cls)
        || ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0
        // a frameless popup that belongs to another window: a menu, a list, a flyout
        || (style & WS_POPUP.0 != 0 && style & WS_CAPTION.0 != WS_CAPTION.0 && owned);
    if popup {
        // the shell's invisible hosts and backdrops cover (nearly) the whole display
        if w * h >= 0.9 * lw * lh {
            return Kind::Skip;
        }
        return Kind::Cover;
    }
    if !titled || w < min_w || h < min_h {
        return Kind::Skip;
    }
    Kind::Surface
}

/// The stretches of window `i`'s top edge (x relative to the window) that no window above it hides.
/// `band`: how far above the edge the snow reaches; `min`: shorter stretches are dropped.
pub fn visible_top(wins: &[WinRect], i: usize, lw: f32, band: f32, min: f32) -> Vec<(f32, f32)> {
    let w = &wins[i];
    let mut ivs: Vec<(f32, f32)> = vec![(w.l.max(0.0), w.r.min(lw))];
    for o in &wins[..i] {
        if o.t <= w.t + 2.0 && o.b > w.t - band {
            let mut next = Vec::with_capacity(ivs.len() + 1);
            for &(a, b) in &ivs {
                if o.r <= a || o.l >= b {
                    next.push((a, b));
                } else {
                    if o.l > a {
                        next.push((a, o.l));
                    }
                    if o.r < b {
                        next.push((o.r, b));
                    }
                }
            }
            ivs = next;
            if ivs.is_empty() {
                break;
            }
        }
    }
    ivs.into_iter().filter(|(a, b)| b - a > min).map(|(a, b)| (a - w.l, b - w.l)).collect()
}

/// Current position of one window (every frame, for smooth tracking). None if it isn't visible.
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
        Some(((r.left - ox) as f32, (r.top - oy) as f32, (r.right - ox) as f32, (r.bottom - oy) as f32))
    }
}

/// What a window is to the snow, and its frame in screen pixels; None if it isn't on screen.
unsafe fn kind_of(h: HWND, lw: f32, lh: f32, min_w: f32, min_h: f32) -> Option<(Kind, RECT)> {
    if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
        return None;
    }
    let mut cloaked: u32 = 0;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
    if cloaked != 0 {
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
        let _ = GetWindowRect(h, &mut r);
    }
    let mut buf = [0u16; 64];
    let n = GetClassNameW(h, &mut buf);
    let cls = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    let kind = classify(
        &cls,
        GetWindowLongPtrW(h, GWL_EXSTYLE) as u32,
        GetWindowLongPtrW(h, GWL_STYLE) as u32,
        GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()),
        GetWindowTextLengthW(h) > 0,
        (r.right - r.left) as f32,
        (r.bottom - r.top) as f32,
        min_w,
        min_h,
        lw,
        lh,
    );
    Some((kind, r))
}

/// Windows on the display in z-order (topmost first): app windows that get snow, and the menus
/// and popups that hide it. ox/oy: top-left corner of the overlay on screen, lw/lh: its size
/// (physical pixels).
#[allow(clippy::too_many_arguments)]
pub fn scan(own: HWND, ox: i32, oy: i32, lw: f32, lh: f32, min_w: f32, min_h: f32) -> Vec<WinRect> {
    let mut hs: Vec<HWND> = Vec::with_capacity(128);
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut hs as *mut _ as isize));
    }
    let mut out = Vec::with_capacity(32);
    for h in hs {
        if h == own {
            continue;
        }
        let Some((kind, r)) = (unsafe { kind_of(h, lw, lh, min_w, min_h) }) else { continue };
        if kind == Kind::Skip {
            continue;
        }
        out.push(WinRect {
            id: h.0 as isize,
            l: (r.left - ox) as f32,
            t: (r.top - oy) as f32,
            r: (r.right - ox) as f32,
            b: (r.bottom - oy) as f32,
            maximized: unsafe { IsZoomed(h).as_bool() },
            surface: kind == Kind::Surface,
        });
    }
    out
}

/// True while a menu, tooltip or other popup is open above the overlay windows `own`: then the
/// overlay must not be raised over it.
pub fn popup_above(own: &[HWND], lw: f32, lh: f32) -> bool {
    unsafe {
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.is_invalid() {
            if own.contains(&h) {
                return false;
            }
            if matches!(kind_of(h, lw, lh, f32::MAX, f32::MAX), Some((Kind::Cover, _))) {
                return true;
            }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: (f32, f32) = (2560.0, 1528.0);

    fn kind(cls: &str, ex: u32, style: u32, owned: bool, titled: bool, w: f32, h: f32) -> Kind {
        classify(cls, ex, style, owned, titled, w, h, 240.0, 150.0, DISPLAY.0, DISPLAY.1)
    }

    #[test]
    fn app_windows_get_snow_menus_only_hide_it() {
        let caption = WS_CAPTION.0 | WS_THICKFRAME.0;
        let (pop, noact, tool) = (WS_POPUP.0, WS_EX_NOACTIVATE.0, WS_EX_TOOLWINDOW.0);
        // File Explorer, the Run dialog
        assert_eq!(kind("CabinetWClass", 0, caption, false, true, 1620.0, 904.0), Kind::Surface);
        assert_eq!(kind("#32770", WS_EX_APPWINDOW.0, pop | WS_CAPTION.0, true, true, 572.0, 338.0), Kind::Surface);
        // the Windows 11 context menu: its list and its command row
        let menu = "Microsoft.UI.Content.PopupWindowSiteBridge";
        assert_eq!(kind(menu, noact, pop, true, true, 619.0, 645.0), Kind::Cover);
        assert_eq!(kind(menu, noact, pop, true, true, 619.0, 122.0), Kind::Cover);
        // a classic menu, a tooltip, a browser's dropdown
        assert_eq!(kind("#32768", tool, pop, false, false, 437.0, 553.0), Kind::Cover);
        assert_eq!(kind("tooltips_class32", tool, pop, true, false, 226.0, 30.0), Kind::Cover);
        assert_eq!(kind("Chrome_WidgetWin_1", 0, pop, true, false, 600.0, 400.0), Kind::Cover);
        // click-through overlays, the shell's full-screen hosts and backdrops count for nothing
        assert_eq!(kind("Chrome_WidgetWin_1", WS_EX_TRANSPARENT.0 | noact, pop, true, false, 900.0, 200.0), Kind::Skip);
        assert_eq!(kind("XamlExplorerHostIslandWindow", tool, pop, false, true, 2560.0, 1528.0), Kind::Skip);
        assert_eq!(kind("larp-backdrop", tool | noact, pop, false, false, 2560.0, 1600.0), Kind::Skip);
        // a tiny or untitled app window gets no snow
        assert_eq!(kind("Notepad", 0, caption, false, true, 200.0, 120.0), Kind::Skip);
        assert_eq!(kind("SomeApp", 0, caption, false, false, 800.0, 600.0), Kind::Skip);
    }

    fn win(l: f32, t: f32, r: f32, b: f32, surface: bool) -> WinRect {
        WinRect { id: 0, l, t, r, b, maximized: false, surface }
    }

    #[test]
    fn a_menu_over_a_window_edge_hides_that_part_of_its_snow() {
        // a context menu (on top) across the top edge of a window from x 400 to 1000
        let wins = [win(600.0, 250.0, 800.0, 700.0, false), win(400.0, 300.0, 1000.0, 900.0, true)];
        assert_eq!(visible_top(&wins, 1, 2560.0, 20.0, 9.0), vec![(0.0, 200.0), (400.0, 600.0)]);
        // a menu lower down, inside the window, hides nothing of its top edge
        let wins = [win(600.0, 500.0, 800.0, 900.0, false), win(400.0, 300.0, 1000.0, 900.0, true)];
        assert_eq!(visible_top(&wins, 1, 2560.0, 20.0, 9.0), vec![(0.0, 600.0)]);
    }
}
