#![windows_subsystem = "windows"]
//! Snowtop: a cozy Christmas overlay for the Windows desktop.
//!
//! Snow falls and piles up above the taskbar and on top of windows; a fireplace, a lit tree,
//! a snowman and Santa's sleigh sit on the desktop. The overlay never takes clicks, draws on
//! the low-power GPU and hides itself in games and full-screen apps. Optionally, keyboard and
//! RGB lighting follows the scene (Windows Dynamic Lighting / HID LampArray).

mod comp;
mod icon;
mod kb;
mod lang;
mod pointer;
mod rng;
mod scene;
mod settings;
mod winscan;

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, RegisterHotKey, LASTINPUTINFO, MOD_ALT, MOD_NOREPEAT, MOD_WIN,
};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
/// Sent by a second Snowtop.exe: the running one opens its menu.
const WM_OPEN_MENU: u32 = WM_APP + 2;
const OPEN_MENU_TIMER: usize = 1;
/// Sent by `Snowtop.exe --santa`: Santa flies by now.
const WM_SUMMON_SANTA: u32 = WM_APP + 3;
/// Win+Alt+S pauses and resumes the snow.
const HOTKEY_PAUSE: i32 = 1;
const HOTKEY_TEXT: &str = "Win+Alt+S";
const WM_WTSSESSION_CHANGE_C: u32 = 0x02B1;
const WTS_LOCK: usize = 7;
const WTS_UNLOCK: usize = 8;
const PBT_POWERSETTINGCHANGE_C: usize = 0x8013;
const DBT_DEVNODES_CHANGED: usize = 0x0007;
const GUID_DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);

const CTL_CLASS: PCWSTR = w!("SnowtopCtl");
const LAYER_CLASS: PCWSTR = w!("SnowtopLayer");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = env!("CARGO_PKG_REPOSITORY");

#[derive(Default, Clone, Copy)]
struct Flags {
    locked: bool,
    display_off: bool,
    quit: bool,
    summon: bool,
    geo_changed: bool,
    clear_snow: bool,
    dev_changed: bool,
}

thread_local! {
    static FLAGS: RefCell<Flags> = RefCell::new(Flags::default());
    /// the saved-snow file as it would be written now, refreshed every few seconds, so that it
    /// can be written when Windows shuts down or signs out
    static SNOW_LATEST: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static HICON_TRAY: Cell<isize> = const { Cell::new(0) };
    static KB_FOUND: Cell<bool> = const { Cell::new(false) };
    static DISPLAYS: Cell<usize> = const { Cell::new(1) };
    static CTL: Cell<isize> = const { Cell::new(0) };
    static HOTKEY_OK: Cell<bool> = const { Cell::new(false) };
    /// the last app that was in front (exe name), offered in the menu
    static LAST_APP: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn flags() -> Flags {
    FLAGS.with(|f| *f.borrow())
}
fn set_flags(f: impl FnOnce(&mut Flags)) {
    FLAGS.with(|x| f(&mut x.borrow_mut()));
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill(dst: &mut [u16], s: &str) {
    for (i, c) in s.encode_utf16().take(dst.len() - 1).enumerate() {
        dst[i] = c;
    }
}

// ---------- Displays ----------

/// Where the overlay sits on one display (physical pixels).
#[derive(Clone, Copy, PartialEq)]
struct Geo {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: f32,
    primary: bool,
    /// the whole display, for the full-screen check
    mon: RECT,
}

/// The overlay covers the display's work area, so snow piles up against the taskbar
/// wherever it is (bottom, top or side) and never covers it.
unsafe fn geo_of(hm: HMONITOR) -> Option<Geo> {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(hm, &mut mi).as_bool() {
        return None;
    }
    let (mut dx, mut dy) = (96u32, 96u32);
    let _ = GetDpiForMonitor(hm, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let (m, wa) = (mi.rcMonitor, mi.rcWork);
    let w = wa.right - wa.left;
    let mut h = wa.bottom - wa.top;
    if w <= 0 || h <= 0 {
        return None;
    }
    if wa == m {
        // no taskbar here (or it auto-hides): a topmost window covering a whole display
        // counts as full screen, so stay one pixel short
        h -= 1;
    }
    Some(Geo {
        x: wa.left,
        y: wa.top,
        w,
        h,
        s: dx as f32 / 96.0,
        primary: mi.dwFlags & MONITORINFOF_PRIMARY != 0,
        mon: m,
    })
}

unsafe extern "system" fn monitor_cb(hm: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<HMONITOR>);
    v.push(hm);
    BOOL(1)
}

/// The displays to cover, main display first.
unsafe fn displays(all: bool) -> Vec<Geo> {
    let mut hms: Vec<HMONITOR> = Vec::new();
    let _ = EnumDisplayMonitors(None, None, Some(monitor_cb), LPARAM(&mut hms as *mut _ as isize));
    let mut v: Vec<Geo> = hms.into_iter().filter_map(|h| geo_of(h)).collect();
    if v.is_empty() {
        v.extend(geo_of(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)));
    }
    DISPLAYS.with(|c| c.set(v.len()));
    v.sort_by_key(|g| !g.primary);
    for (i, g) in v.iter_mut().enumerate() {
        g.primary = i == 0;
    }
    if !all {
        v.truncate(1);
    }
    v
}

// ---------- Overlay windows ----------

struct Win(HWND);
impl Drop for Win {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

/// One click-through overlay window per display. Fields drop in order: scene, then the
/// composition target, then the window.
struct Layer {
    scene: scene::Scene,
    comp: comp::Comp,
    win: Win,
    geo: Geo,
    shown: bool,
}

unsafe fn layer_window(hinst: HINSTANCE, g: &Geo) -> Option<HWND> {
    let ex = WS_EX_NOREDIRECTIONBITMAP
        | WS_EX_TOPMOST
        | WS_EX_TOOLWINDOW
        | WS_EX_TRANSPARENT
        | WS_EX_LAYERED
        | WS_EX_NOACTIVATE;
    let hwnd =
        CreateWindowExW(ex, LAYER_CLASS, w!("Snowtop"), WS_POPUP, g.x, g.y, g.w, g.h, None, None, Some(hinst), None)
            .ok()?;
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
    Some(hwnd)
}

unsafe fn build_layers(hinst: HINSTANCE, geos: &[Geo], st: settings::Settings, seed: u64) -> Vec<Layer> {
    let mut out: Vec<Layer> = Vec::new();
    for (i, g) in geos.iter().enumerate() {
        let Some(hwnd) = layer_window(hinst, g) else { continue };
        let win = Win(hwnd);
        // all displays share one GPU device
        let comp = match out.first() {
            Some(l) => l.comp.sibling(hwnd),
            None => comp::Comp::new(hwnd),
        };
        let Ok(comp) = comp else { continue };
        let seed = seed.wrapping_add(i as u64 * 0x9E37_79B9);
        let Ok(scene) = scene::Scene::new(&comp, g.w as f32, g.h as f32, g.s, g.x, g.y, st, seed, g.primary) else {
            continue;
        };
        set_capture(hwnd, st.hide_capture);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        out.push(Layer { scene, comp, win, geo: *g, shown: true });
    }
    out
}

/// Keeps the overlay out of screenshots, recordings and screen sharing (Windows 10 2004+).
unsafe fn set_capture(hwnd: HWND, hide: bool) {
    let _ = SetWindowDisplayAffinity(hwnd, if hide { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
}

/// Displays were added or removed, or "all displays" changed: start over, keeping the snow.
unsafe fn rebuild(hinst: HINSTANCE, layers: &mut Vec<Layer>, st: settings::Settings, seed: u64) {
    if st.save_snow {
        if let Some(l) = layers.first() {
            save_snow(&l.scene);
        }
    }
    layers.clear();
    *layers = build_layers(hinst, &displays(st.all_displays), st, seed);
    if st.save_snow {
        if let Some(l) = layers.first_mut() {
            load_snow(&mut l.scene, st.melt, l.geo.s);
        }
    }
}

// ---------- Tray icon ----------

unsafe fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() }
}

unsafe fn tray_add(hwnd: HWND) {
    let mut nid = tray_data(hwnd);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = HICON(HICON_TRAY.with(|c| c.get()) as *mut _);
    fill(&mut nid.szTip, lang::get().tip);
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn tray_balloon(hwnd: HWND, title: &str, text: &str) {
    let mut nid = tray_data(hwnd);
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
    nid.hBalloonIcon = HICON(HICON_TRAY.with(|c| c.get()) as *mut _);
    fill(&mut nid.szInfoTitle, title);
    fill(&mut nid.szInfo, text);
    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn tray_remove(hwnd: HWND) {
    let _ = Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
}

// ---------- Settings menu ----------

/// Menu text: Windows reads "&" as the shortcut-letter marker, so a literal one is doubled.
fn menu_text(text: &str) -> Vec<u16> {
    wide(&text.replace('&', "&&"))
}

unsafe fn item(m: HMENU, id: u32, text: &str, checked: bool) {
    let t = menu_text(text);
    let f = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
    let _ = AppendMenuW(m, f, id as usize, PCWSTR(t.as_ptr()));
}
unsafe fn item_off(m: HMENU, text: &str) {
    let t = menu_text(text);
    let _ = AppendMenuW(m, MF_STRING | MF_GRAYED, 0, PCWSTR(t.as_ptr()));
}
unsafe fn sep(m: HMENU) {
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
}
unsafe fn sub(m: HMENU, text: &str, child: HMENU) {
    let t = menu_text(text);
    let _ = AppendMenuW(m, MF_POPUP, child.0 as usize, PCWSTR(t.as_ptr()));
}
unsafe fn radio(m: HMENU, base: u32, cur: u32, names: &[&str]) {
    for (i, n) in names.iter().enumerate() {
        item(m, base + i as u32, n, cur == i as u32);
    }
}

unsafe fn show_menu(hwnd: HWND) {
    let s = settings::get();
    let t = lang::get();
    let Ok(m) = CreatePopupMenu() else { return };

    let snow = CreatePopupMenu().unwrap_or_default();
    radio(snow, 100, s.density, &t.density);
    sep(snow);
    radio(snow, 110, s.flake_size, &t.flakes);
    sep(snow);
    radio(snow, 120, s.wind, &t.wind);
    sub(m, t.snowfall, snow);

    let look = CreatePopupMenu().unwrap_or_default();
    radio(look, 130, s.flake_shape, &t.flake_shape);
    sep(look);
    radio(look, 140, s.snow_color, &t.snow_color);
    sep(look);
    radio(look, 150, s.snow_opacity, &t.snow_opacity);
    sub(m, t.snow_look, look);

    let pile = CreatePopupMenu().unwrap_or_default();
    item(pile, 200, t.pile_taskbar, s.ground);
    item(pile, 201, t.pile_windows, s.caps);
    sep(pile);
    radio(pile, 210, s.pile_max, &t.pile_max);
    sep(pile);
    radio(pile, 240, s.pile_speed, &t.pile_speed);
    sep(pile);
    item(pile, 225, t.sweep, s.sweep);
    item(pile, 220, t.keep_snow, s.save_snow);
    item(pile, 221, t.melt, s.melt);
    sep(pile);
    item(pile, 230, t.clear_snow, false);
    sub(m, t.pile, pile);

    let ptr = CreatePopupMenu().unwrap_or_default();
    item(ptr, 250, t.pointer_snow, s.pointer_snow);
    item(ptr, 251, t.pointer_trail, s.pointer_trail);
    item(ptr, 252, t.click_snow, s.click_snow);
    sub(m, t.pointer, ptr);

    let deco = CreatePopupMenu().unwrap_or_default();
    item(deco, 300, t.fireplace, s.fireplace);
    item(deco, 301, t.tree, s.tree);
    item(deco, 302, t.snowman, s.snowman);
    sep(deco);
    radio(deco, 310, s.side, &t.side);
    sep(deco);
    radio(deco, 320, s.deco_size, &t.deco_size);
    sep(deco);
    item(deco, 335, t.frost, s.frost);
    sep(deco);
    item(deco, 330, t.hover_fade, s.hover_fade);
    sub(m, t.decorations, deco);

    let lights = CreatePopupMenu().unwrap_or_default();
    radio(lights, 400, s.lights, &t.light_modes);
    sep(lights);
    item(lights, 410, t.glow, s.glow);
    sub(m, t.lights, lights);

    let santa = CreatePopupMenu().unwrap_or_default();
    radio(santa, 500, s.santa, &t.santa_freq);
    sep(santa);
    item(santa, 510, t.santa_now, false);
    sub(m, t.santa, santa);

    if KB_FOUND.with(|c| c.get()) {
        let kbm = CreatePopupMenu().unwrap_or_default();
        radio(kbm, 600, s.kb, &t.lighting_modes);
        sep(kbm);
        radio(kbm, 610, s.kb_bright, &t.lighting_bright);
        sep(kbm);
        item(kbm, 620, t.lighting_fullscreen, s.kb_fullscreen);
        sub(m, t.lighting, kbm);
    } else {
        item_off(m, t.lighting_none);
    }

    let perf = CreatePopupMenu().unwrap_or_default();
    radio(perf, 700, s.fps, &t.fps);
    sep(perf);
    radio(perf, 710, s.battery, &t.battery);
    sub(m, t.performance, perf);

    let vis = CreatePopupMenu().unwrap_or_default();
    item(vis, 750, t.hide_capture, s.hide_capture);
    item(vis, 751, t.season_only, s.season_only);
    let (last, others) = menu_apps();
    if last.is_some() || !others.is_empty() {
        sep(vis);
    }
    if let Some(app) = &last {
        item(vis, 760, &t.hide_app.replace("{}", app), settings::hidden_apps().contains(app));
    }
    for (i, app) in others.iter().enumerate() {
        item(vis, 761 + i as u32, &t.hide_app.replace("{}", app), true);
    }
    sub(m, t.visibility, vis);

    sep(m);
    if DISPLAYS.with(|c| c.get()) > 1 {
        item(m, 802, t.all_displays, s.all_displays);
    }
    let pause = if HOTKEY_OK.with(|c| c.get()) { format!("{}\t{HOTKEY_TEXT}", t.pause) } else { t.pause.to_string() };
    item(m, 800, &pause, s.paused);
    item(m, 801, t.autostart, settings::autostart());
    item(m, 803, &format!("{} {VERSION}", t.about), false);
    sep(m);
    item(m, 900, t.quit, false);
    item(m, 901, t.quit_remove, false);

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN,
        pt.x,
        pt.y,
        None,
        hwnd,
        None,
    );
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(m); // destroys the submenus too
    on_cmd(cmd.0 as u32);
}

fn on_cmd(id: u32) {
    let mut s = settings::get();
    match id {
        100..=104 => s.density = id - 100,
        110..=112 => s.flake_size = id - 110,
        120..=122 => s.wind = id - 120,
        130..=132 => s.flake_shape = id - 130,
        140..=143 => s.snow_color = id - 140,
        150..=153 => s.snow_opacity = id - 150,
        200 => s.ground = !s.ground,
        201 => s.caps = !s.caps,
        210..=213 => s.pile_max = id - 210,
        240..=243 => s.pile_speed = id - 240,
        220 => s.save_snow = !s.save_snow,
        221 => s.melt = !s.melt,
        225 => s.sweep = !s.sweep,
        230 => set_flags(|f| f.clear_snow = true),
        250 => s.pointer_snow = !s.pointer_snow,
        251 => s.pointer_trail = !s.pointer_trail,
        252 => s.click_snow = !s.click_snow,
        300 => s.fireplace = !s.fireplace,
        301 => s.tree = !s.tree,
        302 => s.snowman = !s.snowman,
        310..=311 => s.side = id - 310,
        320..=322 => s.deco_size = id - 320,
        330 => s.hover_fade = !s.hover_fade,
        335 => s.frost = !s.frost,
        400..=403 => s.lights = id - 400,
        410 => s.glow = !s.glow,
        500..=503 => s.santa = id - 500,
        510 => set_flags(|f| f.summon = true),
        600..=604 => s.kb = id - 600,
        610..=612 => s.kb_bright = id - 610,
        620 => s.kb_fullscreen = !s.kb_fullscreen,
        700..=702 => s.fps = id - 700,
        710..=712 => s.battery = id - 710,
        750 => s.hide_capture = !s.hide_capture,
        760..=780 => {
            let (last, others) = menu_apps();
            let mut apps = settings::hidden_apps();
            let app = if id == 760 { last } else { others.get((id - 761) as usize).cloned() };
            if let Some(app) = app {
                if let Some(k) = apps.iter().position(|a| *a == app) {
                    apps.remove(k);
                } else {
                    apps.push(app);
                }
                settings::set_hidden_apps(apps);
            }
            return;
        }
        751 => s.season_only = !s.season_only,
        800 => s.paused = !s.paused,
        801 => settings::set_autostart(!settings::autostart()),
        802 => s.all_displays = !s.all_displays,
        803 => open_url(REPO),
        900 => set_flags(|f| f.quit = true),
        901 => {
            settings::set_autostart(false);
            set_flags(|f| f.quit = true);
        }
        _ => return,
    }
    if s != settings::get() {
        settings::set(s);
    }
}

/// For the menu: the last app that was in front, and the other apps that hide the snow.
fn menu_apps() -> (Option<String>, Vec<String>) {
    let last = LAST_APP.with(|c| c.borrow().clone());
    let others = settings::hidden_apps().into_iter().filter(|a| Some(a) != last.as_ref()).take(20).collect();
    (last, others)
}

fn open_url(target: &str) {
    let t = wide(target);
    unsafe {
        let _ = ShellExecuteW(None, w!("open"), PCWSTR(t.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

fn is_ctl(hwnd: HWND) -> bool {
    hwnd.0 as isize == CTL.with(|c| c.get())
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TRAY => {
                let ev = (lp.0 & 0xffff) as u32;
                if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP || ev == WM_CONTEXTMENU {
                    show_menu(hwnd);
                }
                LRESULT(0)
            }
            WM_OPEN_MENU => {
                // wait until the second Snowtop.exe has exited, or the menu closes at once
                let _ = SetTimer(Some(hwnd), OPEN_MENU_TIMER, 300, None);
                LRESULT(0)
            }
            WM_TIMER if wp.0 == OPEN_MENU_TIMER => {
                let _ = KillTimer(Some(hwnd), OPEN_MENU_TIMER);
                show_menu(hwnd);
                LRESULT(0)
            }
            WM_HOTKEY if wp.0 == HOTKEY_PAUSE as usize => {
                let mut s = settings::get();
                s.paused = !s.paused;
                settings::set(s);
                LRESULT(0)
            }
            WM_SUMMON_SANTA => {
                set_flags(|f| f.summon = true);
                LRESULT(0)
            }
            WM_WTSSESSION_CHANGE_C => {
                match wp.0 {
                    WTS_LOCK => set_flags(|f| f.locked = true),
                    WTS_UNLOCK => set_flags(|f| f.locked = false),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_POWERBROADCAST => {
                if wp.0 == PBT_POWERSETTINGCHANGE_C && lp.0 != 0 {
                    let p = lp.0 as *const u8;
                    let guid = std::ptr::read_unaligned(p as *const GUID);
                    if guid == GUID_DISPLAY_STATE {
                        let state = std::ptr::read_unaligned(p.add(20) as *const u32);
                        set_flags(|f| f.display_off = state == 0);
                    }
                }
                LRESULT(1)
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                set_flags(|f| f.geo_changed = true);
                LRESULT(0)
            }
            WM_SETTINGCHANGE => {
                set_flags(|f| f.geo_changed = true);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_DEVICECHANGE => {
                if wp.0 == DBT_DEVNODES_CHANGED {
                    set_flags(|f| f.dev_changed = true);
                }
                LRESULT(1)
            }
            WM_QUERYENDSESSION => LRESULT(1),
            WM_ENDSESSION => {
                // Windows is shutting down or signing out: the app may be ended without another
                // frame, so the snow is written from the latest copy
                if wp.0 != 0 && is_ctl(hwnd) {
                    if let Some(b) = SNOW_LATEST.with(|c| c.borrow_mut().take()) {
                        let _ = std::fs::create_dir_all(settings::data_dir());
                        let _ = std::fs::write(settings::snow_file(), b);
                    }
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                // e.g. `taskkill /im Snowtop.exe`: quit cleanly (save the snow, release the keyboard)
                set_flags(|f| f.quit = true);
                LRESULT(0)
            }
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_DESTROY => {
                if is_ctl(hwnd) {
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
            _ => {
                if msg != 0 && msg == TASKBAR_CREATED.with(|c| c.get()) && is_ctl(hwnd) {
                    tray_add(hwnd);
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
    }
}

// ---------- State ----------

fn ignored_class(cls: &str) -> bool {
    // the last three are the shell's full-screen hosts (Alt+Tab, Task View, desktop menus), not apps
    matches!(
        cls,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "SnowtopCtl"
            | "SnowtopLayer"
            | "XamlExplorerHostIslandWindow"
            | "MultitaskingViewFrame"
            | "ForegroundStaging"
    )
}

unsafe fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = GetClassNameW(h, &mut buf);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The rectangle of the display this window covers completely, unless it is a maximized
/// window (with an auto-hide taskbar those cover the whole display too).
unsafe fn covered_display(h: HWND) -> Option<RECT> {
    if IsZoomed(h).as_bool() {
        return None;
    }
    let mut r = RECT::default();
    GetWindowRect(h, &mut r).ok()?;
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
        return None;
    }
    let m = mi.rcMonitor;
    (r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom).then_some(m)
}

/// The app in front is full screen (a game, a video, a presentation): everything pauses.
unsafe fn fullscreen_foreground() -> bool {
    if let Ok(st) = SHQueryUserNotificationState() {
        if st == QUNS_RUNNING_D3D_FULL_SCREEN || st == QUNS_PRESENTATION_MODE || st == QUNS_BUSY {
            return true;
        }
    }
    let fg = GetForegroundWindow();
    !fg.0.is_null() && !ignored_class(&class_of(fg)) && covered_display(fg).is_some()
}

unsafe extern "system" fn window_cb(h: HWND, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<HWND>);
    v.push(h);
    BOOL(1)
}

/// Displays that show a full-screen window which is not in front, such as a video on the
/// second display while you work on the first. Snow stays off those displays.
unsafe fn covered_displays() -> Vec<RECT> {
    let mut hs: Vec<HWND> = Vec::with_capacity(128);
    let _ = EnumWindows(Some(window_cb), LPARAM(&mut hs as *mut _ as isize));
    let mut out = Vec::new();
    for h in hs {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowTextLengthW(h) == 0 {
            continue;
        }
        // tool windows and click-through overlays (Snowtop itself, game overlays) don't count
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0) != 0 {
            continue;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        if cloaked != 0 || ignored_class(&class_of(h)) {
            continue;
        }
        if let Some(m) = covered_display(h) {
            if !out.contains(&m) {
                out.push(m);
            }
        }
    }
    out
}

/// The holidays: December 1 to January 6.
fn in_holidays(month: u16, day: u16) -> bool {
    month == 12 || (month == 1 && day <= 6)
}

unsafe fn holidays_now() -> bool {
    let t = GetLocalTime();
    in_holidays(t.wMonth, t.wDay)
}

/// Lower-case exe file name of a process.
unsafe fn exe_of(pid: u32) -> Option<String> {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
    let _ = CloseHandle(h);
    if !ok {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    path.rsplit('\\').next().map(|n| n.to_lowercase())
}

/// The app in front, as a lower-case exe name. `None` while Snowtop's own menu is in front
/// (keep the last answer); `Some(None)` for the desktop, the taskbar or an unknown window.
unsafe fn foreground_app() -> Option<Option<String>> {
    let fg = GetForegroundWindow();
    if fg.0.is_null() || ignored_class(&class_of(fg)) {
        return Some(None);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(fg, Some(&mut pid));
    if pid == GetCurrentProcessId() {
        return None;
    }
    let name = exe_of(pid);
    if name.as_deref() == Some("applicationframehost.exe") {
        // a Store app: its frame belongs to a shared host, the app itself owns a child window
        let mut kids: Vec<HWND> = Vec::new();
        let _ = EnumChildWindows(Some(fg), Some(window_cb), LPARAM(&mut kids as *mut _ as isize));
        for k in kids {
            let mut kpid = 0u32;
            GetWindowThreadProcessId(k, Some(&mut kpid));
            if kpid != 0 && kpid != pid {
                if let Some(app) = exe_of(kpid) {
                    return Some(Some(app));
                }
            }
        }
    }
    Some(name)
}

unsafe fn on_ac_power() -> bool {
    let mut st = SYSTEM_POWER_STATUS::default();
    if GetSystemPowerStatus(&mut st).is_ok() {
        st.ACLineStatus != 0
    } else {
        true
    }
}

unsafe fn idle_secs() -> f32 {
    let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if GetLastInputInfo(&mut li).as_bool() {
        GetTickCount().wrapping_sub(li.dwTime) as f32 / 1000.0
    } else {
        0.0
    }
}

// ---------- Saved snow (main display only) ----------

/// One step of the keyboard effect: a frame every 1/15 s (1/8 s when saving power), and the
/// device's control asserted again every few seconds.
fn kb_step(
    k: &mut kb::Kb,
    sc: &scene::Scene,
    buf: &mut Vec<[u8; 3]>,
    t_kb: &mut f32,
    t_ctrl: &mut f32,
    dt: f32,
    saver: bool,
) {
    let Some(lay) = k.layout() else { return };
    *t_kb -= dt;
    if *t_kb <= 0.0 {
        *t_kb = if saver { 1.0 / 8.0 } else { 1.0 / 15.0 };
        let frame = lay
            .iter()
            .map(|lamps| {
                sc.kb_colors(lamps, buf);
                buf.clone()
            })
            .collect();
        k.frame(frame);
    }
    *t_ctrl -= dt;
    if *t_ctrl <= 0.0 {
        *t_ctrl = 4.0;
        k.reassert();
    }
}

fn save_snow(sc: &scene::Scene) {
    let _ = std::fs::create_dir_all(settings::data_dir());
    let _ = std::fs::write(settings::snow_file(), snow_bytes(sc));
}

fn snow_bytes(sc: &scene::Scene) -> Vec<u8> {
    let (w, cw, dep) = sc.snow_data();
    let mut b = Vec::with_capacity(24 + dep.len() * 4);
    b.extend_from_slice(b"NKR2"); // format id, kept from the earlier build
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&cw.to_le_bytes());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    b.extend_from_slice(&now.to_le_bytes());
    b.extend_from_slice(&(dep.len() as u32).to_le_bytes());
    for d in dep {
        b.extend_from_slice(&d.to_le_bytes());
    }
    b
}

fn load_snow(sc: &mut scene::Scene, melt: bool, s: f32) {
    let Ok(b) = std::fs::read(settings::snow_file()) else { return };
    if b.len() < 24 || &b[0..4] != b"NKR2" {
        return;
    }
    let f = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let w = f(4);
    let cw = f(8);
    let ts = u64::from_le_bytes(b[12..20].try_into().unwrap_or([0; 8]));
    let n = u32::from_le_bytes(b[20..24].try_into().unwrap_or([0; 4])) as usize;
    if b.len() < 24 + n * 4 {
        return;
    }
    let dep: Vec<f32> = (0..n).map(|i| f(24 + i * 4)).collect();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(ts);
    let hours = now.saturating_sub(ts) as f32 / 3600.0;
    let melt_px = if melt { hours * 9.0 * s } else { 0.0 };
    sc.load_snow(w, cw, &dep, melt_px);
}

/// %LOCALAPPDATA%\Snowtop\status.txt: what Snowtop sees, for bug reports.
/// `hidden`: why the snow is hidden right now, if it is.
fn write_status(
    layers: &[Layer],
    kb: &mut Option<kb::Kb>,
    kb_found: bool,
    kb_on: bool,
    season_only: bool,
    hidden: Option<&str>,
) {
    use std::fmt::Write;
    let mut o = String::new();
    let _ = writeln!(o, "Snowtop {VERSION}\r");
    let _ = writeln!(o, "Displays: {} (snow on {})\r", DISPLAYS.with(|c| c.get()), layers.len());
    let light = match (kb_found, kb_on, kb.as_mut().and_then(|k| k.layout())) {
        (false, _, _) => "no Dynamic Lighting device".to_string(),
        (true, false, _) => "off".to_string(),
        (true, true, None) => "starting".to_string(),
        (true, true, Some(l)) => {
            let lamps: usize = l.iter().map(|d| d.len()).sum();
            let keys: usize = l.iter().map(|d| d.iter().filter(|x| x.key).count()).sum();
            let now = if kb.as_ref().is_some_and(|k| k.active()) { "Snowtop" } else { "the device's own effect" };
            format!("{} device(s), {lamps} lamps ({keys} keys, {} other); showing now: {now}", l.len(), lamps - keys)
        }
    };
    let _ = writeln!(o, "Keyboard & RGB lighting: {light}\r");
    let _ = writeln!(o, "Snow: {}\r", hidden.map(|h| format!("hidden ({h})")).unwrap_or_else(|| "shown".into()));
    let hotkey = if HOTKEY_OK.with(|c| c.get()) { HOTKEY_TEXT } else { "unavailable (used by another app)" };
    let _ = writeln!(o, "Pause shortcut: {hotkey}\r");
    let season = match (season_only, unsafe { holidays_now() }) {
        (false, _) => "always",
        (true, true) => "December 1 to January 6 (showing now)",
        (true, false) => "December 1 to January 6 (waiting)",
    };
    let _ = writeln!(o, "Season: {season}\r");
    let apps = settings::hidden_apps();
    let apps = if apps.is_empty() { "none".to_string() } else { apps.join(", ") };
    let _ = writeln!(o, "Hidden while in front: {apps}\r");
    if let Some(l) = layers.iter().find(|l| l.scene.pointer_stats().0.is_some()) {
        let (shape, amt, landed) = l.scene.pointer_stats();
        let (w, h) = shape.unwrap_or_default();
        let _ = writeln!(
            o,
            "Mouse pointer: top edge {w} px wide, {h:.0} px tall; snow on it {:.0} %, {landed} flakes landed\r",
            amt * 100.0
        );
    } else {
        let _ = writeln!(o, "Mouse pointer: shape not read yet (or hidden)\r");
    }
    for (i, l) in layers.iter().enumerate() {
        let (fl, caps, segs, mx, fresh, pile) = l.scene.stats();
        let _ = writeln!(
            o,
            "Display {}: {}x{} at {},{} scale {:.2}; {fl} flakes, taskbar pile {pile:.1} px (fresh {fresh:.1} px), {caps} windows with snow ({segs} visible parts), tallest {mx:.1} px\r",
            i + 1,
            l.geo.w,
            l.geo.h,
            l.geo.x,
            l.geo.y,
            l.geo.s
        );
    }
    let _ = std::fs::create_dir_all(settings::data_dir());
    let _ = std::fs::write(settings::data_dir().join("status.txt"), o);
}

/// `Snowtop.exe --lamp-info`: writes a lighting report and opens it in the text editor
/// (or prints it, when the output is redirected).
fn lamp_info() {
    use std::io::Write;
    let report = kb::diag();
    let dir = settings::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("lighting.txt");
    let saved = std::fs::write(&p, &report).is_ok();
    let piped = unsafe {
        use windows::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE};
        GetStdHandle(STD_OUTPUT_HANDLE).is_ok_and(|h| !h.is_invalid() && !h.0.is_null())
    };
    if piped {
        let _ = std::io::stdout().write_all(report.as_bytes());
    } else if saved {
        open_url(&p.to_string_lossy());
    }
}

/// Snowtop is already running: hand it the request (open the menu, or call Santa)
/// instead of starting a second copy.
unsafe fn tell_running(msg: u32) {
    if let Ok(h) = FindWindowW(CTL_CLASS, PCWSTR::null()) {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        let _ = PostMessageW(Some(h), msg, WPARAM(0), LPARAM(0));
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let args: Vec<String> = std::env::args().skip(1).map(|a| a.to_lowercase()).collect();
        let has = |names: &[&str]| args.iter().any(|a| names.contains(&a.as_str()));
        if has(&["--uninstall", "--kaldir"]) {
            settings::set_autostart(false);
            settings::remove_start_menu();
            return;
        }
        if has(&["--lamp-info"]) {
            lamp_info();
            return;
        }

        let _mutex = CreateMutexW(None, true, w!("Local\\Snowtop.SingleInstance"));
        let santa = has(&["--santa"]);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if has(&["--autostart", "--kur"]) {
                // already running: turn on Start with Windows all the same
                settings::set_autostart(true);
            }
            tell_running(if santa { WM_SUMMON_SANTA } else { WM_OPEN_MENU });
            return;
        }
        if santa {
            set_flags(|f| f.summon = true);
        }
        let first_run = settings::load();
        if first_run {
            // a fresh install starts with Windows from now on; the welcome notice says so and
            // the menu turns it off
            settings::set_autostart(true);
        }
        if has(&["--autostart", "--kur"]) {
            settings::set_autostart(true);
        }
        settings::repair_autostart();
        settings::ensure_start_menu();

        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        for cls in [CTL_CLASS, LAYER_CLASS] {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: hinst,
                lpszClassName: cls,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        }
        TASKBAR_CREATED.with(|c| c.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
        HICON_TRAY.with(|c| c.set(icon::make_icon().0 as isize));

        // hidden window: tray icon, session / power / display / device notifications
        let Ok(ctl) = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CTL_CLASS,
            w!("Snowtop"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst),
            None,
        ) else {
            return;
        };
        CTL.with(|c| c.set(ctl.0 as isize));
        // the shortcut is skipped quietly if another app already uses it
        let hotkey = RegisterHotKey(Some(ctl), HOTKEY_PAUSE, MOD_WIN | MOD_ALT | MOD_NOREPEAT, u32::from(b'S')).is_ok();
        HOTKEY_OK.with(|c| c.set(hotkey));

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(12345);
        let mut applied = settings::get();
        // if no overlay can be created yet (graphics driver busy), the loop keeps trying
        let mut layers = build_layers(hinst, &displays(applied.all_displays), applied, seed);
        if applied.save_snow {
            if let Some(l) = layers.first_mut() {
                let s = l.geo.s;
                load_snow(&mut l.scene, applied.melt, s);
            }
        }

        let mut lamp_arrays = kb::probe();
        KB_FOUND.with(|c| c.set(!lamp_arrays.is_empty()));
        let mut kb: Option<kb::Kb> = (applied.kb > 0 && !lamp_arrays.is_empty()).then(kb::Kb::start);

        tray_add(ctl);
        if first_run {
            let t = lang::get();
            tray_balloon(ctl, t.welcome_title, t.welcome);
        }
        let _ = WTSRegisterSessionNotification(ctl, NOTIFY_FOR_THIS_SESSION);
        let _ = RegisterPowerSettingNotification(HANDLE(ctl.0), &GUID_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);

        let timer =
            CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)
                .ok();

        let mut last = Instant::now();
        let mut pointer = pointer::Tracker::new();
        let mut t_state = 0.0f32;
        let mut t_top = 0.0f32;
        let mut t_kb = 0.0f32;
        let mut t_kb_ctrl = 4.0f32;
        let mut t_save = 60.0f32;
        let mut t_snap = 5.0f32;
        let mut t_status = 3.0f32;
        let mut t_trim = 8.0f32;
        let mut retry_at = Instant::now() + Duration::from_secs(5);
        let mut dev_due: Option<Instant> = None;
        // everything paused (game, lock screen, ...) and the windows already hidden
        let mut stop_all = false;
        // "only during the holidays" is on and it is not the holidays: tell the user once
        let mut season_told = false;
        // the app in front is one the user chose to hide the snow for
        let mut app_hidden = false;
        // the snow is hidden for a game, a video or a chosen app, and the keyboard keeps going
        let mut keep_kb = false;
        // the snow is hidden for a game, a video or a chosen app (not paused or away)
        let mut content_hidden = false;
        let mut all_hidden = false;
        let mut covered: Vec<RECT> = Vec::new();
        let mut on_ac = true;
        let mut idle = 0.0f32;
        let mut kb_buf: Vec<[u8; 3]> = Vec::new();

        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    set_flags(|f| f.quit = true);
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let fl = flags();
            if fl.quit {
                break;
            }
            if fl.geo_changed {
                set_flags(|f| f.geo_changed = false);
                let g2 = displays(applied.all_displays);
                if g2.len() == layers.len() {
                    for (g, l) in g2.iter().zip(layers.iter_mut()) {
                        if *g != l.geo {
                            let _ = SetWindowPos(l.win.0, Some(HWND_TOPMOST), g.x, g.y, g.w, g.h, SWP_NOACTIVATE);
                            l.scene.resize(&l.comp, g.w as f32, g.h as f32, g.s, g.x, g.y);
                            l.geo = *g;
                        }
                    }
                } else {
                    rebuild(hinst, &mut layers, applied, seed);
                    all_hidden = false;
                }
            }
            let cur = settings::get();
            if cur != applied {
                if cur.all_displays != applied.all_displays {
                    rebuild(hinst, &mut layers, cur, seed);
                    all_hidden = false;
                } else {
                    for l in layers.iter_mut() {
                        l.scene.apply(&l.comp, cur);
                    }
                }
                if cur.hide_capture != applied.hide_capture {
                    for l in &layers {
                        set_capture(l.win.0, cur.hide_capture);
                    }
                }
                if cur.kb == 0 {
                    kb = None; // releases the device and closes it
                } else if kb.is_none() && !lamp_arrays.is_empty() {
                    kb = Some(kb::Kb::start());
                }
                if cur.save_snow && !applied.save_snow {
                    if let Some(l) = layers.first() {
                        save_snow(&l.scene);
                    }
                }
                applied = cur;
            }
            if fl.clear_snow {
                set_flags(|f| f.clear_snow = false);
                for l in layers.iter_mut() {
                    l.scene.clear_snow();
                }
            }
            if fl.summon {
                set_flags(|f| f.summon = false);
                if let Some(l) = layers.first_mut() {
                    l.scene.summon_santa(&l.comp);
                }
            }
            if fl.dev_changed {
                set_flags(|f| f.dev_changed = false);
                dev_due = Some(Instant::now() + Duration::from_secs(2)); // let the device settle
            }
            if dev_due.is_some_and(|t| Instant::now() >= t) {
                dev_due = None;
                let now = kb::probe();
                if now != lamp_arrays {
                    // a lighting device was plugged in or removed
                    lamp_arrays = now;
                    KB_FOUND.with(|c| c.set(!lamp_arrays.is_empty()));
                    if applied.kb > 0 {
                        kb = None;
                        if !lamp_arrays.is_empty() {
                            kb = Some(kb::Kb::start());
                        }
                    }
                }
            }

            let frame_start = Instant::now();
            let raw_dt = (frame_start - last).as_secs_f32();
            let dt = raw_dt.min(0.1);
            last = frame_start;

            if layers.is_empty() {
                // no overlay yet (graphics driver reset, displays switching): try again
                if Instant::now() >= retry_at {
                    retry_at = Instant::now() + Duration::from_secs(5);
                    rebuild(hinst, &mut layers, applied, seed);
                    all_hidden = false;
                }
                if layers.is_empty() {
                    let _ = MsgWaitForMultipleObjects(None, false, 500, QS_ALLINPUT);
                    last = Instant::now();
                    continue;
                }
            }

            t_state -= dt;
            if t_state <= 0.0 {
                t_state = 0.5;
                on_ac = on_ac_power();
                idle = idle_secs();
                let off_season = applied.season_only && !holidays_now();
                if off_season && !season_told && settings::season_notice_due(u32::from(GetLocalTime().wYear)) {
                    let t = lang::get();
                    tray_balloon(ctl, t.season_title, t.season_text);
                }
                season_told = off_season;
                if let Some(app) = foreground_app() {
                    app_hidden = app.as_ref().is_some_and(|a| settings::hidden_apps().contains(a));
                    if app.is_some() {
                        LAST_APP.with(|c| *c.borrow_mut() = app);
                    }
                }
                let away =
                    applied.paused || off_season || fl.locked || fl.display_off || (applied.battery == 2 && !on_ac);
                let content = app_hidden || fullscreen_foreground();
                stop_all = away || content;
                content_hidden = content && !away;
                keep_kb = content && !away && applied.kb > 0 && applied.kb_fullscreen;
                // with more than one display a full-screen app can fill one while another has focus
                covered = if DISPLAYS.with(|c| c.get()) > 1 && !stop_all { covered_displays() } else { Vec::new() };
            }
            if stop_all {
                if !all_hidden {
                    for l in layers.iter_mut() {
                        let _ = ShowWindow(l.win.0, SW_HIDE);
                        l.shown = false;
                        l.scene.forget_cursor();
                    }
                    all_hidden = true;
                    t_status = 0.0; // say why right away
                    if applied.save_snow {
                        save_snow(&layers[0].scene);
                    }
                }
                let saver = applied.battery == 1 && !on_ac;
                match kb.as_mut() {
                    // a game or a video in front: the snow is hidden, the keyboard effect goes on
                    // (no idle check: nobody touches the keyboard during a film)
                    Some(k) if keep_kb => {
                        layers[0].scene.tick(dt);
                        kb_step(k, &layers[0].scene, &mut kb_buf, &mut t_kb, &mut t_kb_ctrl, dt, saver);
                    }
                    Some(k) => k.release(), // the keyboard goes back to its own effect
                    None => {}
                }
                t_status -= raw_dt;
                if t_status <= 0.0 {
                    t_status = 30.0;
                    let why = match (content_hidden, keep_kb) {
                        (true, true) => "a full-screen app or a chosen app is in front; keyboard lighting goes on",
                        (true, false) => "a full-screen app or a chosen app is in front",
                        _ => "paused, locked, display off, on battery or out of season",
                    };
                    write_status(
                        &layers,
                        &mut kb,
                        !lamp_arrays.is_empty(),
                        applied.kb > 0,
                        applied.season_only,
                        Some(why),
                    );
                }
                if keep_kb && kb.is_some() {
                    let _ = MsgWaitForMultipleObjects(None, false, 66, QS_ALLINPUT);
                } else {
                    let _ = MsgWaitForMultipleObjects(None, false, 500, QS_ALLINPUT);
                    t_state = 0.0;
                }
                // `last` stays at this frame's start, so the next dt includes the wait (it is
                // capped at 0.1 s, so coming back after a long pause doesn't jump)
                continue;
            }
            all_hidden = false;
            for l in layers.iter_mut() {
                let show = !covered.contains(&l.geo.mon);
                if show != l.shown {
                    let _ = ShowWindow(l.win.0, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
                    l.shown = show;
                    l.scene.forget_cursor();
                }
            }

            t_top -= dt;
            if t_top <= 0.0 {
                t_top = 2.0;
                // stay below an open menu, tooltip or popup (they are always-on-top windows too)
                let own: Vec<HWND> = layers.iter().map(|l| l.win.0).collect();
                let (lw, lh) = (layers[0].geo.w as f32, layers[0].geo.h as f32);
                let popup = winscan::popup_above(&own, lw, lh);
                for l in layers.iter().filter(|l| l.shown && !popup) {
                    let _ =
                        SetWindowPos(l.win.0, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }

            let p = pointer.poll();
            if p.clicked {
                // a click may have raised an always-on-top window (the taskbar, say) above the snow:
                // come back on top right away instead of at the next regular check
                t_top = t_top.min(0.1);
            }
            for l in layers.iter_mut().filter(|l| l.shown) {
                l.scene.update(&l.comp, l.win.0, dt, (p.x - l.geo.x) as f32, (p.y - l.geo.y) as f32, &p);
                l.scene.render(&l.comp, dt);
            }
            // all layers share one device: one commit covers them all
            if layers[0].comp.commit().is_err() {
                // the graphics driver was updated or reset: start over, keeping the snow
                if Instant::now() >= retry_at {
                    retry_at = Instant::now() + Duration::from_secs(5);
                    rebuild(hinst, &mut layers, applied, seed);
                    all_hidden = false;
                    continue;
                }
            }

            // keyboard and RGB lighting, timed with the main display's scene
            let saver = applied.battery == 1 && !on_ac;
            if let Some(k) = kb.as_mut() {
                // the main display may show something full screen while another display has focus
                let full = !layers[0].shown;
                if (full && !applied.kb_fullscreen) || (idle > 300.0 && !full) {
                    // not in use, or full screen without the keyboard: it goes back to its own effect
                    k.release();
                } else {
                    if full {
                        layers[0].scene.tick(dt);
                    }
                    kb_step(k, &layers[0].scene, &mut kb_buf, &mut t_kb, &mut t_kb_ctrl, dt, saver);
                }
            }

            t_snap -= dt;
            if t_snap <= 0.0 {
                t_snap = 5.0;
                let latest = applied.save_snow.then(|| snow_bytes(&layers[0].scene));
                SNOW_LATEST.with(|c| *c.borrow_mut() = latest);
            }
            t_save -= dt;
            if t_save <= 0.0 {
                t_save = 60.0;
                if applied.save_snow && layers[0].scene.take_changed() {
                    save_snow(&layers[0].scene);
                }
            }
            t_status -= dt;
            if t_status <= 0.0 {
                t_status = 30.0;
                write_status(&layers, &mut kb, !lamp_arrays.is_empty(), applied.kb > 0, applied.season_only, None);
            }
            t_trim -= dt;
            if t_trim <= 0.0 {
                t_trim = 90.0;
                let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }

            // frame rate: from the settings; briefly 60 while a window is dragged
            let mut fps = [20.0, 30.0, 60.0][applied.fps as usize];
            if saver {
                fps = f32::min(fps, 20.0);
            }
            if layers.iter().any(|l| l.scene.is_moving()) && !saver {
                fps = 60.0;
            }
            let target = 1.0 / fps;
            let remain = (target - frame_start.elapsed().as_secs_f32()).max(0.0);
            if remain > 0.0005 {
                match timer {
                    Some(t) => {
                        let due: i64 = -((remain * 10_000_000.0) as i64);
                        if SetWaitableTimer(t, &due, 0, None, None, false).is_ok() {
                            let _ = MsgWaitForMultipleObjects(Some(&[t]), false, 100, QS_ALLINPUT);
                        }
                    }
                    None => std::thread::sleep(Duration::from_secs_f32(remain)),
                }
            }
        }

        if applied.save_snow {
            if let Some(l) = layers.first() {
                save_snow(&l.scene);
            }
        }
        drop(kb);
        tray_remove(ctl);
        layers.clear();
        let _ = DestroyWindow(ctl);
    }
}

#[cfg(test)]
mod tests {
    use super::in_holidays;

    #[test]
    fn holidays_run_from_december_1_to_january_6() {
        assert!(in_holidays(12, 1));
        assert!(in_holidays(12, 31));
        assert!(in_holidays(1, 1));
        assert!(in_holidays(1, 6));
        assert!(!in_holidays(1, 7));
        assert!(!in_holidays(11, 30));
        assert!(!in_holidays(7, 15));
    }
}
