#![windows_subsystem = "windows"]
//! NoelKar: gorev cubugunun ustunde biriken kar, somine, Noel Baba ve kardan adam.
//! Tiklamalari engellemeyen, ekran kartiyla cizen, oyunda kendini durduran hafif katman.
//! Klavye ve isik cubugu sahneyle uyumlu efektler alir (Windows Dinamik Aydinlatma / LampArray).

mod comp;
mod icon;
mod kb;
mod rng;
mod scene;
mod settings;
mod winscan;

use std::cell::{Cell, RefCell};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const WM_WTSSESSION_CHANGE_C: u32 = 0x02B1;
const WTS_LOCK: usize = 7;
const WTS_UNLOCK: usize = 8;
const PBT_POWERSETTINGCHANGE_C: usize = 0x8013;
const GUID_DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);

#[derive(Default, Clone, Copy)]
struct Flags {
    locked: bool,
    display_off: bool,
    quit: bool,
    summon: bool,
    geo_changed: bool,
    clear_snow: bool,
}

thread_local! {
    static FLAGS: RefCell<Flags> = RefCell::new(Flags::default());
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static HICON_TRAY: Cell<isize> = const { Cell::new(0) };
    static KB_OK: Cell<bool> = const { Cell::new(false) };
}

fn flags() -> Flags {
    FLAGS.with(|f| *f.borrow())
}
fn set_flags(f: impl FnOnce(&mut Flags)) {
    FLAGS.with(|x| f(&mut x.borrow_mut()));
}

struct Geo {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: f32,
    mon: RECT,
}

unsafe fn geometry() -> Geo {
    let hm = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(hm, &mut mi);
    let (mut dx, mut dy) = (96u32, 96u32);
    let _ = GetDpiForMonitor(hm, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let m = mi.rcMonitor;
    let wa = mi.rcWork;
    // Katman gorev cubugunun tam ustunde biter: kar gorev cubugunun ust cizgisine birikir.
    let mut h = wa.bottom - m.top;
    if wa.bottom >= m.bottom {
        h -= 1; // tam ekran sayilmamak icin
    }
    Geo { x: m.left, y: m.top, w: m.right - m.left, h, s: dx as f32 / 96.0, mon: m }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn tray_add(hwnd: HWND) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: HICON(HICON_TRAY.with(|c| c.get()) as *mut _),
        ..Default::default()
    };
    let tip = wide("NoelKar - ayarlar için tıkla");
    for (i, c) in tip.iter().take(nid.szTip.len() - 1).enumerate() {
        nid.szTip[i] = *c;
    }
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn tray_remove(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

// ---------- Ayar menusu ----------
unsafe fn item(m: HMENU, id: u32, text: &str, checked: bool) {
    let t = wide(text);
    let f = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
    let _ = AppendMenuW(m, f, id as usize, PCWSTR(t.as_ptr()));
}
unsafe fn item_off(m: HMENU, text: &str) {
    let t = wide(text);
    let _ = AppendMenuW(m, MF_STRING | MF_GRAYED, 0, PCWSTR(t.as_ptr()));
}
unsafe fn sep(m: HMENU) {
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
}
unsafe fn sub(m: HMENU, text: &str, child: HMENU) {
    let t = wide(text);
    let _ = AppendMenuW(m, MF_POPUP, child.0 as usize, PCWSTR(t.as_ptr()));
}
unsafe fn radio(m: HMENU, base: u32, cur: u32, names: &[&str]) {
    for (i, n) in names.iter().enumerate() {
        item(m, base + i as u32, n, cur == i as u32);
    }
}

unsafe fn show_menu(hwnd: HWND) {
    let s = settings::get();
    let Ok(m) = CreatePopupMenu() else { return };

    let snow = CreatePopupMenu().unwrap_or_default();
    radio(snow, 100, s.density, &["Kapalı", "Az", "Normal", "Yoğun", "Tipi"]);
    sep(snow);
    radio(snow, 110, s.flake_size, &["Küçük taneler", "Normal taneler", "Büyük taneler"]);
    sep(snow);
    radio(snow, 120, s.wind, &["Sakin hava", "Hafif rüzgâr", "Rüzgârlı"]);
    sub(m, "Kar yağışı", snow);

    let pile = CreatePopupMenu().unwrap_or_default();
    item(pile, 200, "Görev çubuğunun üstünde", s.ground);
    item(pile, 201, "Pencerelerin üstünde", s.caps);
    sep(pile);
    radio(pile, 210, s.pile_max, &["En yüksek: Alçak", "En yüksek: Orta", "En yüksek: Yüksek", "En yüksek: Çok yüksek"]);
    sep(pile);
    item(pile, 220, "Kapatınca biriken karı sakla", s.save_snow);
    item(pile, 221, "Yavaşça erisin", s.melt);
    sep(pile);
    item(pile, 230, "Biriken karı temizle", false);
    sub(m, "Kar birikintisi", pile);

    let deco = CreatePopupMenu().unwrap_or_default();
    item(deco, 300, "Şömine", s.fireplace);
    item(deco, 301, "Yılbaşı ağacı", s.tree);
    item(deco, 302, "Kardan adam", s.snowman);
    sep(deco);
    radio(deco, 310, s.side, &["Şömine solda", "Şömine sağda"]);
    sep(deco);
    radio(deco, 320, s.deco_size, &["Küçük", "Normal", "Büyük"]);
    sep(deco);
    item(deco, 330, "Fare yaklaşınca saydamlaş", s.hover_fade);
    sub(m, "Süsler", deco);

    let lights = CreatePopupMenu().unwrap_or_default();
    radio(lights, 400, s.lights, &["Parıltı", "Sırayla akan", "Dönüşümlü", "Sabit"]);
    sep(lights);
    item(lights, 410, "Parlama efekti", s.glow);
    sub(m, "Işıklar", lights);

    let santa = CreatePopupMenu().unwrap_or_default();
    radio(santa, 500, s.santa, &["Kapalı", "Seyrek (8-12 dk)", "Normal (4-7 dk)", "Sık (1,5-3 dk)"]);
    sep(santa);
    item(santa, 510, "Şimdi çağır", false);
    sub(m, "Noel Baba", santa);

    let kbm = CreatePopupMenu().unwrap_or_default();
    if KB_OK.with(|c| c.get()) {
        radio(
            kbm,
            600,
            s.kb,
            &["Kapalı (G-Helper yönetsin)", "Sahneyle uyumlu", "Şömine ateşi", "Noel ışıkları", "Kar"],
        );
        sep(kbm);
        radio(kbm, 610, s.kb_bright, &["Parlaklık: Düşük", "Parlaklık: Orta", "Parlaklık: Yüksek"]);
    } else {
        item_off(kbm, "Uyumlu klavye bulunamadı");
    }
    sub(m, "Klavye ve ışık çubuğu", kbm);

    let perf = CreatePopupMenu().unwrap_or_default();
    radio(perf, 700, s.fps, &["20 kare/sn (en hafif)", "30 kare/sn", "60 kare/sn (en akıcı)"]);
    sep(perf);
    radio(perf, 710, s.battery, &["Pilde: normal", "Pilde: tasarruf", "Pilde: durdur"]);
    sub(m, "Performans", perf);

    sep(m);
    item(m, 800, "Duraklat", s.paused);
    item(m, 801, "Windows açılışında başlat", settings::autostart());
    sep(m);
    item(m, 900, "Kapat", false);
    item(m, 901, "Başlangıçtan kaldır ve kapat", false);

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN, pt.x, pt.y, None, hwnd, None);
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(m); // alt menuler de silinir
    on_cmd(cmd.0 as u32);
}

fn on_cmd(id: u32) {
    let mut s = settings::get();
    match id {
        100..=104 => s.density = id - 100,
        110..=112 => s.flake_size = id - 110,
        120..=122 => s.wind = id - 120,
        200 => s.ground = !s.ground,
        201 => s.caps = !s.caps,
        210..=213 => s.pile_max = id - 210,
        220 => s.save_snow = !s.save_snow,
        221 => s.melt = !s.melt,
        230 => set_flags(|f| f.clear_snow = true),
        300 => s.fireplace = !s.fireplace,
        301 => s.tree = !s.tree,
        302 => s.snowman = !s.snowman,
        310..=311 => s.side = id - 310,
        320..=322 => s.deco_size = id - 320,
        330 => s.hover_fade = !s.hover_fade,
        400..=403 => s.lights = id - 400,
        410 => s.glow = !s.glow,
        500..=503 => s.santa = id - 500,
        510 => set_flags(|f| f.summon = true),
        600..=604 => s.kb = id - 600,
        610..=612 => s.kb_bright = id - 610,
        700..=702 => s.fps = id - 700,
        710..=712 => s.battery = id - 710,
        800 => s.paused = !s.paused,
        801 => settings::set_autostart(!settings::autostart()),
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
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => {
                if msg != 0 && msg == TASKBAR_CREATED.with(|c| c.get()) {
                    tray_add(hwnd);
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
    }
}

unsafe fn fullscreen_active(own: HWND, mon: RECT) -> bool {
    if let Ok(st) = SHQueryUserNotificationState() {
        if st == QUNS_RUNNING_D3D_FULL_SCREEN || st == QUNS_PRESENTATION_MODE || st == QUNS_BUSY {
            return true;
        }
    }
    let fg = GetForegroundWindow();
    if fg.0.is_null() || fg == own {
        return false;
    }
    let mut buf = [0u16; 64];
    let n = GetClassNameW(fg, &mut buf);
    let cls = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if cls == "Progman" || cls == "WorkerW" || cls == "Shell_TrayWnd" {
        return false;
    }
    let mut r = RECT::default();
    if GetWindowRect(fg, &mut r).is_err() {
        return false;
    }
    r.left <= mon.left && r.top <= mon.top && r.right >= mon.right && r.bottom >= mon.bottom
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

// ---------- Biriken karin kaydi ----------
fn snow_file() -> std::path::PathBuf {
    settings::data_dir().join("kar.dat")
}

fn save_snow(sc: &scene::Scene) {
    let (w, cw, dep) = sc.snow_data();
    let mut b = Vec::with_capacity(24 + dep.len() * 4);
    b.extend_from_slice(b"NKR2");
    b.extend_from_slice(&w.to_le_bytes());
    b.extend_from_slice(&cw.to_le_bytes());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    b.extend_from_slice(&now.to_le_bytes());
    b.extend_from_slice(&(dep.len() as u32).to_le_bytes());
    for d in dep {
        b.extend_from_slice(&d.to_le_bytes());
    }
    let _ = std::fs::create_dir_all(settings::data_dir());
    let _ = std::fs::write(snow_file(), b);
}

fn load_snow(sc: &mut scene::Scene, melt: bool, s: f32) {
    let Ok(b) = std::fs::read(snow_file()) else { return };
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
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(ts);
    let hours = now.saturating_sub(ts) as f32 / 3600.0;
    let melt_px = if melt { hours * 9.0 * s } else { 0.0 };
    sc.load_snow(w, cw, &dep, melt_px);
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let args: Vec<String> = std::env::args().collect();
        if args.iter().any(|a| a == "--kaldir") {
            settings::set_autostart(false);
            return;
        }

        let _mutex = CreateMutexW(None, true, w!("Local\\NoelKar_Tekil"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        settings::load();
        if args.iter().any(|a| a == "--kur") {
            settings::set_autostart(true);
        }

        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("NoelKarPencere");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            lpszClassName: cls,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        TASKBAR_CREATED.with(|c| c.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
        HICON_TRAY.with(|c| c.set(icon::make_icon().0 as isize));

        let mut geo = geometry();
        let ex = WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_TRANSPARENT
            | WS_EX_LAYERED
            | WS_EX_NOACTIVATE;
        let Ok(hwnd) = CreateWindowExW(ex, cls, w!("NoelKar"), WS_POPUP, geo.x, geo.y, geo.w, geo.h, None, None, Some(hinst), None)
        else {
            return;
        };
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(12345);
        let mut applied = settings::get();
        let build = |geo: &Geo, st: settings::Settings| -> Option<(comp::Comp, scene::Scene)> {
            let c = comp::Comp::new(hwnd).ok()?;
            let sc = scene::Scene::new(&c, geo.w as f32, geo.h as f32, geo.s, geo.x, geo.y, st, seed).ok()?;
            Some((c, sc))
        };
        let Some((mut comp, mut scene)) = build(&geo, applied) else { return };
        if applied.save_snow {
            load_snow(&mut scene, applied.melt, geo.s);
        }

        let mut kb = kb::Kb::open();
        KB_OK.with(|c| c.set(kb.is_some()));
        let kb_line = {
            match &kb {
                Some(k) => {
                    let keys = k.lamps.iter().filter(|l| l.key).count();
                    format!(
                        "Klavye bulundu: {} isik ({} klavye bolgesi, {} isik cubugu)\r\n",
                        k.lamps.len(),
                        keys,
                        k.lamps.len() - keys
                    )
                }
                None => "Uyumlu klavye bulunamadi\r\n".to_string(),
            }
        };
        let write_status = |sc: &scene::Scene| {
            let (fl, caps, segs, mx) = sc.stats();
            let txt = format!(
                "{kb_line}Kar tanesi: {fl}\r\nKarli pencere: {caps} ({segs} gorunen parca), en yuksek pencere kari: {mx:.1} px\r\n"
            );
            let _ = std::fs::create_dir_all(settings::data_dir());
            let _ = std::fs::write(settings::data_dir().join("durum.txt"), txt);
        };
        write_status(&scene);
        let mut t_status = 10.0f32;
        let mut kb_buf: Vec<[u8; 3]> = Vec::new();

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        tray_add(hwnd);
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        let _ = RegisterPowerSettingNotification(HANDLE(hwnd.0), &GUID_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);

        let timer = CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).ok();

        let mut last = Instant::now();
        let mut t_state = 0.0f32;
        let mut t_top = 0.0f32;
        let mut t_kb = 0.0f32;
        let mut t_kb_ctrl = 4.0f32;
        let mut t_save = 60.0f32;
        let mut t_trim = 8.0f32;
        let mut t_rebuild = 0.0f32;
        let mut visible = true;
        let mut hidden = false;
        let mut on_ac = true;
        let mut idle = 0.0f32;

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
                let g2 = geometry();
                if g2.w != geo.w || g2.h != geo.h || g2.x != geo.x || g2.y != geo.y || g2.s != geo.s {
                    geo = g2;
                    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), geo.x, geo.y, geo.w, geo.h, SWP_NOACTIVATE);
                    scene.resize(&comp, geo.w as f32, geo.h as f32, geo.s, geo.x, geo.y);
                }
            }
            let cur = settings::get();
            if cur != applied {
                scene.apply(&comp, cur);
                if cur.kb == 0 {
                    if let Some(k) = kb.as_mut() {
                        k.release();
                    }
                }
                if cur.save_snow && !applied.save_snow {
                    save_snow(&scene);
                }
                applied = cur;
            }
            if fl.clear_snow {
                set_flags(|f| f.clear_snow = false);
                scene.clear_snow();
            }
            if fl.summon {
                set_flags(|f| f.summon = false);
                scene.summon_santa(&comp);
            }

            let frame_start = Instant::now();
            let dt = (frame_start - last).as_secs_f32().min(0.1);
            last = frame_start;

            t_state -= dt;
            if t_state <= 0.0 {
                t_state = 0.5;
                on_ac = on_ac_power();
                idle = idle_secs();
                hidden = applied.paused
                    || fl.locked
                    || fl.display_off
                    || (applied.battery == 2 && !on_ac)
                    || fullscreen_active(hwnd, geo.mon);
            }
            if hidden {
                if visible {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    visible = false;
                    if let Some(k) = kb.as_mut() {
                        k.release(); // oyunda/kilitte klavye G-Helper efektine doner
                    }
                    if applied.save_snow {
                        save_snow(&scene);
                    }
                }
                let _ = MsgWaitForMultipleObjects(None, false, 500, QS_ALLINPUT);
                t_state = 0.0;
                last = Instant::now();
                continue;
            } else if !visible {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                visible = true;
            }

            t_top -= dt;
            if t_top <= 0.0 {
                t_top = 2.0;
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }

            let mut cp = POINT::default();
            let _ = GetCursorPos(&mut cp);
            scene.update(&comp, hwnd, dt, (cp.x - geo.x) as f32, (cp.y - geo.y) as f32);
            scene.render(&comp, dt);
            if comp.commit().is_err() {
                // ekran karti surucusu yenilendi vb.: yeniden kur
                t_rebuild -= dt;
                if t_rebuild <= 0.0 {
                    t_rebuild = 5.0;
                    drop(scene);
                    drop(comp);
                    match build(&geo, applied) {
                        Some((c, s)) => {
                            comp = c;
                            scene = s;
                        }
                        None => {
                            drop(kb);
                            tray_remove(hwnd);
                            return;
                        }
                    }
                }
            }

            // klavye ve isik cubugu
            let saver = applied.battery == 1 && !on_ac;
            if let Some(k) = kb.as_mut() {
                if applied.kb > 0 {
                    if idle > 300.0 {
                        k.release(); // kullanilmiyorken klavye kendi zaman asimina birakilir
                    } else {
                        t_kb -= dt;
                        if t_kb <= 0.0 {
                            t_kb = if saver { 1.0 / 8.0 } else { 1.0 / 15.0 };
                            scene.kb_colors(&k.lamps, &mut kb_buf);
                            k.send(&kb_buf);
                        }
                        t_kb_ctrl -= dt;
                        if t_kb_ctrl <= 0.0 {
                            t_kb_ctrl = 4.0;
                            k.reassert();
                        }
                    }
                }
            }

            t_save -= dt;
            if t_save <= 0.0 {
                t_save = 60.0;
                if applied.save_snow && scene.take_changed() {
                    save_snow(&scene);
                }
            }
            t_status -= dt;
            if t_status <= 0.0 {
                t_status = 30.0;
                write_status(&scene);
            }
            t_trim -= dt;
            if t_trim <= 0.0 {
                t_trim = 90.0;
                let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }

            // kare hizi: ayara gore; pencere surukleniyorsa kisa sure 60
            let mut fps = [20.0, 30.0, 60.0][applied.fps as usize];
            if saver {
                fps = f32::min(fps, 20.0);
            }
            if scene.is_moving() && !saver {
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
                    None => std::thread::sleep(std::time::Duration::from_secs_f32(remain)),
                }
            }
        }

        if applied.save_snow {
            save_snow(&scene);
        }
        drop(kb);
        tray_remove(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}
