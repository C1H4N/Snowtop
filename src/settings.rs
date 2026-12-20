//! Settings in HKCU\Software\Snowtop, the optional autostart (Run) entry and the Start menu
//! shortcut.
//! Settings from the earlier private build (HKCU\Software\NoelKar) are copied over once.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

pub const APP: &str = "Snowtop";

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    /// 0 off, 1 light, 2 normal, 3 heavy, 4 blizzard
    pub density: u32,
    /// 0 small, 1 normal, 2 large
    pub flake_size: u32,
    /// 0 calm, 1 breeze, 2 windy
    pub wind: u32,
    /// snow piles up above the taskbar
    pub ground: bool,
    /// snow piles up on top of windows
    pub caps: bool,
    /// 0 low, 1 medium, 2 high, 3 very high
    pub pile_max: u32,
    pub save_snow: bool,
    pub melt: bool,
    pub fireplace: bool,
    pub tree: bool,
    pub snowman: bool,
    /// 0 fireplace on the left, 1 on the right
    pub side: u32,
    /// 0 small, 1 normal, 2 large
    pub deco_size: u32,
    pub hover_fade: bool,
    /// 0 twinkle, 1 chase, 2 alternate, 3 steady
    pub lights: u32,
    pub glow: bool,
    /// 0 off, 1 rarely, 2 sometimes, 3 often
    pub santa: u32,
    /// keyboard / RGB lighting: 0 off, 1 match the scene, 2 fireplace, 3 Christmas lights, 4 snow
    pub kb: u32,
    /// 0 low, 1 medium, 2 high
    pub kb_bright: u32,
    /// 0 = 20, 1 = 30, 2 = 60 FPS
    pub fps: u32,
    /// on battery: 0 normal, 1 power saving, 2 pause
    pub battery: u32,
    pub paused: bool,
    pub all_displays: bool,
    /// how fast snow piles up: 0 slow, 1 normal, 2 fast, 3 very fast
    pub pile_speed: u32,
    /// keep the overlay out of screenshots, recordings and screen sharing
    pub hide_capture: bool,
    /// only show the snow from December 1 to January 6
    pub season_only: bool,
    /// quick sideways mouse swipes push the snow off
    pub sweep: bool,
    /// 0 white, 1 icy blue, 2 warm white (these tint all the snow), 3 pastel (falling flakes only)
    pub snow_color: u32,
    /// snow transparency: 0 none, 1 20 %, 2 40 %, 3 60 %
    pub snow_opacity: u32,
    /// 0 round, 1 crystal, 2 mixed
    pub flake_shape: u32,
    /// frost in the top corners of the screen
    pub frost: bool,
    /// snow settles on the mouse pointer while it rests
    pub pointer_snow: bool,
    /// fast pointer moves leave a little snow dust behind
    pub pointer_trail: bool,
    /// a click throws up a puff of snow
    pub click_snow: bool,
    /// the keyboard lighting keeps going while a full-screen game or video hides the snow
    pub kb_fullscreen: bool,
}

pub const DEFAULT: Settings = Settings {
    density: 2,
    flake_size: 1,
    wind: 1,
    ground: true,
    caps: true,
    pile_max: 1,
    save_snow: true,
    melt: false,
    fireplace: true,
    tree: true,
    snowman: true,
    side: 0,
    deco_size: 1,
    hover_fade: true,
    lights: 0,
    glow: true,
    santa: 2,
    kb: 0,
    kb_bright: 2,
    fps: 1,
    battery: 1,
    paused: false,
    all_displays: true,
    pile_speed: 1,
    hide_capture: false,
    season_only: false,
    sweep: true,
    snow_color: 0,
    snow_opacity: 0,
    flake_shape: 0,
    frost: false,
    pointer_snow: true,
    pointer_trail: true,
    click_snow: true,
    kb_fullscreen: true,
};

const N: usize = 35;
const NAMES: [&str; N] = [
    "Density",
    "FlakeSize",
    "Wind",
    "PileOnTaskbar",
    "PileOnWindows",
    "PileMax",
    "KeepSnow",
    "Melt",
    "Fireplace",
    "Tree",
    "Snowman",
    "Side",
    "DecoSize",
    "HoverFade",
    "Lights",
    "Glow",
    "Santa",
    "Lighting",
    "LightingBrightness",
    "Fps",
    "Battery",
    "Paused",
    "AllDisplays",
    "PileSpeed",
    "HideFromCapture",
    "SeasonOnly",
    "Sweep",
    "SnowColor",
    "SnowTransparency",
    "FlakeShape",
    "Frost",
    "PointerSnow",
    "PointerTrail",
    "ClickSnow",
    "LightingInFullScreen",
];
/// Value names of the earlier private build, same order (the settings after these are new).
const OLD_NAMES: [&str; 22] = [
    "Yogunluk",
    "Boyut",
    "Ruzgar",
    "Yer",
    "Pencere",
    "KarYuk",
    "Kaydet",
    "Erime",
    "Somine",
    "Agac",
    "KardanAdam",
    "Taraf",
    "DekorBoyut",
    "Saydam",
    "Isik",
    "Parlama",
    "NoelBaba",
    "Klavye",
    "KlavyeParlak",
    "FPS",
    "Pil",
    "Duraklat",
];
const VERSION_VALUE: &str = "Version";
const SETTINGS_VERSION: u32 = 1;

impl Settings {
    fn to_arr(self) -> [u32; N] {
        let b = |x: bool| x as u32;
        [
            self.density,
            self.flake_size,
            self.wind,
            b(self.ground),
            b(self.caps),
            self.pile_max,
            b(self.save_snow),
            b(self.melt),
            b(self.fireplace),
            b(self.tree),
            b(self.snowman),
            self.side,
            self.deco_size,
            b(self.hover_fade),
            self.lights,
            b(self.glow),
            self.santa,
            self.kb,
            self.kb_bright,
            self.fps,
            self.battery,
            b(self.paused),
            b(self.all_displays),
            self.pile_speed,
            b(self.hide_capture),
            b(self.season_only),
            b(self.sweep),
            self.snow_color,
            self.snow_opacity,
            self.flake_shape,
            b(self.frost),
            b(self.pointer_snow),
            b(self.pointer_trail),
            b(self.click_snow),
            b(self.kb_fullscreen),
        ]
    }
    fn from_arr(a: [u32; N]) -> Self {
        Settings {
            density: a[0].min(4),
            flake_size: a[1].min(2),
            wind: a[2].min(2),
            ground: a[3] != 0,
            caps: a[4] != 0,
            pile_max: a[5].min(3),
            save_snow: a[6] != 0,
            melt: a[7] != 0,
            fireplace: a[8] != 0,
            tree: a[9] != 0,
            snowman: a[10] != 0,
            side: a[11].min(1),
            deco_size: a[12].min(2),
            hover_fade: a[13] != 0,
            lights: a[14].min(3),
            glow: a[15] != 0,
            santa: a[16].min(3),
            kb: a[17].min(4),
            kb_bright: a[18].min(2),
            fps: a[19].min(2),
            battery: a[20].min(2),
            paused: a[21] != 0,
            all_displays: a[22] != 0,
            pile_speed: a[23].min(3),
            hide_capture: a[24] != 0,
            season_only: a[25] != 0,
            sweep: a[26] != 0,
            snow_color: a[27].min(3),
            snow_opacity: a[28].min(3),
            flake_shape: a[29].min(2),
            frost: a[30] != 0,
            pointer_snow: a[31] != 0,
            pointer_trail: a[32] != 0,
            click_snow: a[33] != 0,
            kb_fullscreen: a[34] != 0,
        }
    }
}

thread_local! {
    static S: Cell<Settings> = const { Cell::new(DEFAULT) };
    /// apps (exe names, lower case) that hide the snow while they are in front
    static HIDDEN_APPS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

const HIDDEN_APPS_VALUE: PCWSTR = w!("HiddenApps");

const KEY: PCWSTR = w!("Software\\Snowtop");
const OLD_KEY: PCWSTR = w!("Software\\NoelKar");
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Snowtop");
const OLD_RUN_VALUE: PCWSTR = w!("NoelKar");

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_dword(key: PCWSTR, name: &str) -> Option<u32> {
    let n = wide(name);
    unsafe {
        let mut v: u32 = 0;
        let mut sz = 4u32;
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            PCWSTR(n.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut sz),
        );
        (r == ERROR_SUCCESS).then_some(v)
    }
}

fn key_exists(key: PCWSTR) -> bool {
    unsafe {
        let mut hk = HKEY::default();
        let ok = RegOpenKeyExW(HKEY_CURRENT_USER, key, None, KEY_READ, &mut hk) == ERROR_SUCCESS;
        if ok {
            let _ = RegCloseKey(hk);
        }
        ok
    }
}

fn write_all(vals: &[(&str, u32)]) {
    unsafe {
        let mut hk = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            KEY,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hk,
            None,
        ) == ERROR_SUCCESS
        {
            for (name, v) in vals {
                let n = wide(name);
                let _ = RegSetValueExW(hk, PCWSTR(n.as_ptr()), None, REG_DWORD, Some(&v.to_le_bytes()));
            }
            let _ = RegCloseKey(hk);
        }
    }
}

/// The "waiting for December" notice is shown at most once a year. Returns true (and
/// remembers it) the first time it is asked for in `year`.
pub fn season_notice_due(year: u32) -> bool {
    const NAME: &str = "SeasonNoticeYear";
    if read_dword(KEY, NAME) == Some(year) {
        return false;
    }
    write_all(&[(NAME, year)]);
    true
}

pub fn hidden_apps() -> Vec<String> {
    HIDDEN_APPS.with(|c| c.borrow().clone())
}

/// Saved as one string, "app1.exe|app2.exe".
pub fn set_hidden_apps(apps: Vec<String>) {
    let joined = apps.join("|");
    HIDDEN_APPS.with(|c| *c.borrow_mut() = apps);
    unsafe {
        let mut hk = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            KEY,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hk,
            None,
        ) == ERROR_SUCCESS
        {
            let wv = wide(&joined);
            let bytes = std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
            let _ = RegSetValueExW(hk, HIDDEN_APPS_VALUE, None, REG_SZ, Some(bytes));
            let _ = RegCloseKey(hk);
        }
    }
}

/// Reads the settings. Returns true on the very first run (nothing saved yet, nothing to
/// migrate); the defaults are then saved so the next start is not a first run.
pub fn load() -> bool {
    let apps = read_sz(KEY, HIDDEN_APPS_VALUE).unwrap_or_default();
    HIDDEN_APPS.with(|c| {
        *c.borrow_mut() = apps.split('|').map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()).collect()
    });
    let mut a = DEFAULT.to_arr();
    let saved = read_dword(KEY, VERSION_VALUE).is_some();
    let mut first_run = false;
    if saved {
        for (i, name) in NAMES.iter().enumerate() {
            if let Some(v) = read_dword(KEY, name) {
                a[i] = v;
            }
        }
    } else if key_exists(OLD_KEY) {
        migrate(&mut a);
    } else {
        first_run = true;
    }
    let s = Settings::from_arr(a);
    if saved {
        S.with(|c| c.set(s));
    } else {
        set(s);
    }
    first_run
}

/// Copies the settings and the saved snow of the earlier private build ("NoelKar").
fn migrate(a: &mut [u32; N]) {
    for (i, name) in OLD_NAMES.iter().enumerate() {
        if let Some(v) = read_dword(OLD_KEY, name) {
            a[i] = v;
        }
    }
    // its first version had three density steps (light/normal/heavy)
    if read_dword(OLD_KEY, "Surum").unwrap_or(1) < 2 {
        if let Some(d) = read_dword(OLD_KEY, "Yogunluk") {
            a[0] = (d + 1).min(3);
        }
    }
    let old = local_dir("NoelKar").join("kar.dat");
    let new = snow_file();
    if old.exists() && !new.exists() {
        let _ = std::fs::create_dir_all(data_dir());
        let _ = std::fs::copy(old, new);
    }
    // its autostart entry becomes Snowtop's, so the two never start side by side
    if run_value_of(OLD_RUN_VALUE).is_some() {
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, OLD_RUN_VALUE);
        }
        set_autostart(true);
    }
}

pub fn get() -> Settings {
    S.with(|c| c.get())
}

pub fn set(s: Settings) {
    S.with(|c| c.set(s));
    let a = s.to_arr();
    let mut vals: Vec<(&str, u32)> = NAMES.iter().copied().zip(a.iter().copied()).collect();
    vals.push((VERSION_VALUE, SETTINGS_VERSION));
    write_all(&vals);
}

fn run_value() -> Option<String> {
    run_value_of(RUN_VALUE)
}

fn run_value_of(name: PCWSTR) -> Option<String> {
    read_sz(RUN, name)
}

fn read_sz(key: PCWSTR, name: PCWSTR) -> Option<String> {
    unsafe {
        let mut buf = [0u16; 4096];
        let mut sz = (buf.len() * 2) as u32;
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut sz),
        );
        if r != ERROR_SUCCESS {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..n]))
    }
}

pub fn autostart() -> bool {
    run_value().is_some()
}

pub fn set_autostart(on: bool) {
    unsafe {
        if on {
            let exe = std::env::current_exe().unwrap_or_default();
            let val = format!("\"{}\"", exe.display());
            let wv = wide(&val);
            let bytes = std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
            let mut hk = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, RUN, None, KEY_SET_VALUE, &mut hk) == ERROR_SUCCESS {
                let _ = RegSetValueExW(hk, RUN_VALUE, None, REG_SZ, Some(bytes));
                let _ = RegCloseKey(hk);
            }
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, RUN_VALUE);
        }
    }
}

/// If autostart is on but points to an exe that no longer exists (the user moved it),
/// point it at this exe.
const SHORTCUT_VALUE: &str = "StartMenuShortcut";

/// %APPDATA%\Microsoft\Windows\Start Menu\Programs\Snowtop.lnk
fn start_menu_link() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None).ok()?;
        let dir = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        Some(PathBuf::from(dir?).join(format!("{APP}.lnk")))
    }
}

/// Runs `f` with COM ready on this thread.
fn with_com<T>(f: impl FnOnce() -> windows::core::Result<T>) -> Option<T> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = f();
        if init.is_ok() {
            CoUninitialize();
        }
        r.ok()
    }
}

fn link_target(link: &std::path::Path) -> Option<PathBuf> {
    with_com(|| unsafe {
        let sl: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        sl.cast::<IPersistFile>()?.Load(&HSTRING::from(link.as_os_str()), STGM_READ)?;
        let mut buf = [0u16; 1024];
        sl.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Ok(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
    })
}

fn write_link(link: &std::path::Path, exe: &std::path::Path) -> bool {
    with_com(|| unsafe {
        let sl: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let exe_w = HSTRING::from(exe.as_os_str());
        sl.SetPath(&exe_w)?;
        if let Some(dir) = exe.parent() {
            sl.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        sl.SetIconLocation(&exe_w, 0)?;
        sl.cast::<IPersistFile>()?.Save(&HSTRING::from(link.as_os_str()), true)
    })
    .is_some()
}

/// A Start menu shortcut, so that the Start menu and Windows search find Snowtop (they don't
/// look inside AppData). It is made once: if the user deletes it, it stays deleted. If the exe
/// was moved, the shortcut follows it.
pub fn ensure_start_menu() {
    let (Some(link), Ok(exe)) = (start_menu_link(), std::env::current_exe()) else { return };
    let made_before = read_dword(KEY, SHORTCUT_VALUE).is_some();
    if ensure_link(&link, &exe, made_before) && !made_before {
        write_all(&[(SHORTCUT_VALUE, 1)]);
    }
}

/// Makes `link` point at `exe` unless it already points at a file that exists, or unless it was
/// made before and has since been deleted. True if the link is there afterwards.
fn ensure_link(link: &std::path::Path, exe: &std::path::Path, made_before: bool) -> bool {
    if link.exists() {
        match link_target(link) {
            Some(t) if t.exists() => true,
            _ => write_link(link, exe),
        }
    } else {
        !made_before && write_link(link, exe)
    }
}

/// For `--uninstall`: the shortcut goes, and a later start may make it again.
pub fn remove_start_menu() {
    if let Some(link) = start_menu_link() {
        let _ = std::fs::remove_file(link);
    }
    let n = wide(SHORTCUT_VALUE);
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, PCWSTR(n.as_ptr()));
    }
}

pub fn repair_autostart() {
    if let Some(v) = run_value() {
        let path = v.trim().trim_matches('"');
        if !std::path::Path::new(path).exists() {
            set_autostart(true);
        }
    }
}

fn local_dir(name: &str) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join(name)
}

/// %LOCALAPPDATA%\Snowtop: saved snow and the status file.
pub fn data_dir() -> PathBuf {
    local_dir(APP)
}

pub fn snow_file() -> PathBuf {
    data_dir().join("snow.dat")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_menu_shortcut_is_made_once_and_follows_a_moved_exe() {
        let dir = std::env::temp_dir().join(format!("snowtop-link-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let link = dir.join("Snowtop.lnk");
        let exe = std::env::current_exe().unwrap();
        let gone = dir.join("moved-away").join("Snowtop.exe");

        // first start: made, pointing at this exe
        assert!(ensure_link(&link, &exe, false));
        assert_eq!(link_target(&link).as_deref(), Some(exe.as_path()));
        // it points at the old place of a moved exe: it follows
        assert!(write_link(&link, &gone));
        assert!(ensure_link(&link, &exe, true));
        assert_eq!(link_target(&link).as_deref(), Some(exe.as_path()));
        // the user deleted it: it stays deleted
        std::fs::remove_file(&link).unwrap();
        assert!(!ensure_link(&link, &exe, true));
        assert!(!link.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
