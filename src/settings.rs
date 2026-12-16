//! Ayarlar: HKCU\Software\NoelKar ve baslangic (Run) kaydi.

use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;

#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    /// 0 kapali, 1 az, 2 normal, 3 yogun, 4 tipi
    pub density: u32,
    /// 0 kucuk, 1 normal, 2 buyuk
    pub flake_size: u32,
    /// 0 sakin, 1 hafif, 2 ruzgarli
    pub wind: u32,
    pub ground: bool,
    pub caps: bool,
    /// 0 alcak, 1 orta, 2 yuksek, 3 cok yuksek
    pub pile_max: u32,
    pub save_snow: bool,
    pub melt: bool,
    pub fireplace: bool,
    pub tree: bool,
    pub snowman: bool,
    /// 0 somine solda, 1 somine sagda
    pub side: u32,
    /// 0 kucuk, 1 normal, 2 buyuk
    pub deco_size: u32,
    pub hover_fade: bool,
    /// 0 parilti, 1 sirayla, 2 donusumlu, 3 sabit
    pub lights: u32,
    pub glow: bool,
    /// 0 kapali, 1 seyrek, 2 normal, 3 sik
    pub santa: u32,
    /// 0 kapali (G-Helper), 1 sahneyle uyumlu, 2 somine, 3 noel isiklari, 4 kar
    pub kb: u32,
    /// 0 dusuk, 1 orta, 2 yuksek
    pub kb_bright: u32,
    /// 0 = 20, 1 = 30, 2 = 60 FPS
    pub fps: u32,
    /// 0 normal, 1 tasarruf, 2 durdur
    pub battery: u32,
    pub paused: bool,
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
    kb: 1,
    kb_bright: 2,
    fps: 1,
    battery: 1,
    paused: false,
};

const N: usize = 22;
const NAMES: [&str; N] = [
    "Yogunluk", "Boyut", "Ruzgar", "Yer", "Pencere", "KarYuk", "Kaydet", "Erime", "Somine", "Agac",
    "KardanAdam", "Taraf", "DekorBoyut", "Saydam", "Isik", "Parlama", "NoelBaba", "Klavye",
    "KlavyeParlak", "FPS", "Pil", "Duraklat",
];

impl Settings {
    fn to_arr(self) -> [u32; N] {
        let b = |x: bool| x as u32;
        [
            self.density, self.flake_size, self.wind, b(self.ground), b(self.caps), self.pile_max,
            b(self.save_snow), b(self.melt), b(self.fireplace), b(self.tree), b(self.snowman),
            self.side, self.deco_size, b(self.hover_fade), self.lights, b(self.glow), self.santa,
            self.kb, self.kb_bright, self.fps, self.battery, b(self.paused),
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
        }
    }
}

thread_local! {
    static S: Cell<Settings> = const { Cell::new(DEFAULT) };
}

const KEY: PCWSTR = w!("Software\\NoelKar");
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_dword(name: &str) -> Option<u32> {
    let n = wide(name);
    unsafe {
        let mut v: u32 = 0;
        let mut sz = 4u32;
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            PCWSTR(n.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut sz),
        );
        if r == ERROR_SUCCESS {
            Some(v)
        } else {
            None
        }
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

pub fn load() {
    let mut a = DEFAULT.to_arr();
    let v2 = read_dword("Surum").unwrap_or(1) >= 2;
    for (i, name) in NAMES.iter().enumerate() {
        if let Some(v) = read_dword(name) {
            a[i] = v;
        }
    }
    // Surum 1'de yogunluk 0..2 idi (az/normal/yogun)
    if !v2 {
        if let Some(d) = read_dword("Yogunluk") {
            a[0] = (d + 1).min(3);
        }
    }
    S.with(|c| c.set(Settings::from_arr(a)));
}

pub fn get() -> Settings {
    S.with(|c| c.get())
}

pub fn set(s: Settings) {
    S.with(|c| c.set(s));
    let a = s.to_arr();
    let mut vals: Vec<(&str, u32)> = NAMES.iter().copied().zip(a.iter().copied()).collect();
    vals.push(("Surum", 2));
    write_all(&vals);
}

pub fn autostart() -> bool {
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN, w!("NoelKar"), RRF_RT_REG_SZ, None, None, None)
            == ERROR_SUCCESS
    }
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
                let _ = RegSetValueExW(hk, w!("NoelKar"), None, REG_SZ, Some(bytes));
                let _ = RegCloseKey(hk);
            }
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("NoelKar"));
        }
    }
}

/// Kaydedilen kar birikintisi dosyasi
pub fn data_dir() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("NoelKar")
}
