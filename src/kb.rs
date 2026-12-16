//! Klavye ve Aura isik cubugu: Windows Dinamik Aydinlatma standardi (HID LampArray).
//! G-Helper'in da bu laptopta kullandigi yol. Kontrol birakilinca (cikis, oyun, kilit)
//! klavye G-Helper'da secili efekte (ornegin Breathe) geri doner.

use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;

const ASUS_PATH: &str = "vid_0b05&pid_19b6";
const AURA_ID: u8 = 0x5D;
const RID_ATTR: u8 = 0x01;
const RID_REQ: u8 = 0x02;
const RID_RESP: u8 = 0x03;
const RID_MULTI: u8 = 0x04;
const RID_CONTROL: u8 = 0x06;
const MULTI_MAX: usize = 8;

#[derive(Clone, Copy)]
pub struct Lamp {
    /// true: klavye, false: isik cubugu
    pub key: bool,
    /// soldan saga 0..1
    pub t: f32,
}

pub struct Kb {
    lamp: HANDLE,
    aura: Option<HANDLE>,
    aura_len: usize,
    feat: usize,
    pub lamps: Vec<Lamp>,
    controlled: bool,
    buf: Vec<u8>,
}

unsafe fn caps_of(h: HANDLE) -> Option<(HIDP_CAPS, bool)> {
    let mut pp = PHIDP_PREPARSED_DATA::default();
    if !HidD_GetPreparsedData(h, &mut pp) {
        return None;
    }
    let mut caps = HIDP_CAPS::default();
    let ok = HidP_GetCaps(pp, &mut caps).is_ok();
    // Aura rapor kimligi (0x5D) bu koleksiyonda var mi?
    let mut has_aura = false;
    if ok && caps.NumberFeatureValueCaps > 0 {
        let mut n = caps.NumberFeatureValueCaps;
        let mut v = vec![HIDP_VALUE_CAPS::default(); n as usize];
        if HidP_GetValueCaps(HidP_Feature, v.as_mut_ptr(), &mut n, pp).is_ok() {
            has_aura = v[..n as usize].iter().any(|c| c.ReportID == AURA_ID);
        }
    }
    let _ = HidD_FreePreparsedData(pp);
    if ok {
        Some((caps, has_aura))
    } else {
        None
    }
}

unsafe fn hid_paths() -> Vec<Vec<u16>> {
    let mut out = Vec::new();
    let guid = HidD_GetHidGuid();
    let Ok(set) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else {
        return out;
    };
    let mut i = 0u32;
    loop {
        let mut data = SP_DEVICE_INTERFACE_DATA {
            cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };
        if SetupDiEnumDeviceInterfaces(set, None, &guid, i, &mut data).is_err() {
            break;
        }
        i += 1;
        let mut need = 0u32;
        let _ = SetupDiGetDeviceInterfaceDetailW(set, &data, None, 0, Some(&mut need), None);
        if need < 8 {
            continue;
        }
        let mut raw = vec![0u64; (need as usize + 7) / 8];
        let detail = raw.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        if SetupDiGetDeviceInterfaceDetailW(set, &data, Some(detail), need, None, None).is_ok() {
            let p = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let mut len = 0usize;
            while *p.add(len) != 0 {
                len += 1;
            }
            let mut v: Vec<u16> = std::slice::from_raw_parts(p, len).to_vec();
            v.push(0);
            out.push(v);
        }
    }
    let _ = SetupDiDestroyDeviceInfoList(set);
    out
}

impl Kb {
    pub fn open() -> Option<Kb> {
        unsafe {
            let mut lamp: Option<(HANDLE, usize)> = None;
            let mut aura: Option<(HANDLE, usize)> = None;
            for path in hid_paths() {
                let s = String::from_utf16_lossy(&path).to_lowercase();
                if !s.contains(ASUS_PATH) {
                    continue;
                }
                let Ok(h) = CreateFileW(
                    PCWSTR(path.as_ptr()),
                    (GENERIC_READ | GENERIC_WRITE).0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                ) else {
                    continue;
                };
                let mut keep = false;
                if let Some((caps, has_aura)) = caps_of(h) {
                    if caps.UsagePage == 0x59 && caps.Usage == 0x01 && lamp.is_none() {
                        lamp = Some((h, caps.FeatureReportByteLength as usize));
                        keep = true;
                    } else if has_aura && aura.is_none() && caps.FeatureReportByteLength >= 6 {
                        aura = Some((h, caps.FeatureReportByteLength as usize));
                        keep = true;
                    }
                }
                if !keep {
                    let _ = CloseHandle(h);
                }
            }
            let Some((lh, feat)) = lamp else {
                if let Some((a, _)) = aura {
                    let _ = CloseHandle(a);
                }
                return None;
            };
            let mut kb = Kb {
                lamp: lh,
                aura: aura.map(|a| a.0),
                aura_len: aura.map(|a| a.1).unwrap_or(64),
                feat: feat.max(3 + MULTI_MAX * 6),
                lamps: Vec::new(),
                controlled: false,
                buf: Vec::new(),
            };
            kb.buf = vec![0u8; kb.feat];
            if !kb.read_lamps() {
                return None; // Drop: tutamaclari kapatir
            }
            Some(kb)
        }
    }

    unsafe fn get(&mut self, id: u8) -> bool {
        self.buf.iter_mut().for_each(|b| *b = 0);
        self.buf[0] = id;
        HidD_GetFeature(self.lamp, self.buf.as_mut_ptr() as *mut _, self.feat as u32)
    }

    unsafe fn set(&mut self, data: &[u8]) -> bool {
        self.buf.iter_mut().for_each(|b| *b = 0);
        let n = data.len().min(self.feat);
        self.buf[..n].copy_from_slice(&data[..n]);
        HidD_SetFeature(self.lamp, self.buf.as_ptr() as *const _, self.feat as u32)
    }

    unsafe fn aura_cmd(&self, data: &[u8]) {
        if let Some(h) = self.aura {
            let mut b = vec![0u8; self.aura_len];
            let n = data.len().min(b.len());
            b[..n].copy_from_slice(&data[..n]);
            let _ = HidD_SetFeature(h, b.as_ptr() as *const _, b.len() as u32);
        }
    }

    fn read_lamps(&mut self) -> bool {
        unsafe {
            if !self.get(RID_ATTR) {
                return false;
            }
            let count = (self.buf[1] as usize) | ((self.buf[2] as usize) << 8);
            if count == 0 || count > 512 {
                return false;
            }
            let mut xs = vec![0i32; count];
            let mut key = vec![false; count];
            for i in 0..count {
                if !self.set(&[RID_REQ, (i & 0xFF) as u8, (i >> 8) as u8]) || !self.get(RID_RESP) {
                    continue;
                }
                let rd = |o: usize, b: &[u8]| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
                xs[i] = rd(3, &self.buf);
                let purpose = rd(19, &self.buf) as u32;
                key[i] = purpose & 0x01 != 0;
            }
            let range = |want: bool| {
                let it = xs.iter().zip(key.iter()).filter(|(_, k)| **k == want).map(|(x, _)| *x);
                let mn = it.clone().min().unwrap_or(0);
                let mx = it.max().unwrap_or(1);
                (mn, (mx - mn).max(1))
            };
            let (kmin, kspan) = range(true);
            let (bmin, bspan) = range(false);
            self.lamps = (0..count)
                .map(|i| {
                    let (mn, sp) = if key[i] { (kmin, kspan) } else { (bmin, bspan) };
                    Lamp { key: key[i], t: ((xs[i] - mn) as f32 / sp as f32).clamp(0.0, 1.0) }
                })
                .collect();
            true
        }
    }

    /// Kontrolu al (cihazin kendi efekti durur).
    fn control(&mut self) {
        unsafe {
            self.aura_cmd(&[AURA_ID, 0xC0, 0x03, 0x01]);
            self.set(&[RID_CONTROL, 0x01]);
            self.set(&[RID_CONTROL, 0x00]);
        }
        self.controlled = true;
    }

    /// Baska bir uygulama (G-Helper) kontrolu geri aldiysa diye ara sira yeniden iste.
    pub fn reassert(&mut self) {
        if self.controlled {
            unsafe {
                self.aura_cmd(&[AURA_ID, 0xC0, 0x03, 0x01]);
                self.set(&[RID_CONTROL, 0x00]);
            }
        }
    }

    /// Kontrolu birak: klavye G-Helper'daki efekte doner.
    pub fn release(&mut self) {
        if self.controlled {
            unsafe {
                self.set(&[RID_CONTROL, 0x01]);
                self.aura_cmd(&[AURA_ID, 0xC0, 0x04, 0x01, 0x01]);
            }
            self.controlled = false;
        }
    }

    pub fn send(&mut self, colors: &[[u8; 3]]) {
        if !self.controlled {
            self.control();
        }
        let n = colors.len().min(self.lamps.len());
        let mut start = 0;
        while start < n {
            let cnt = (n - start).min(MULTI_MAX);
            let mut r = [0u8; 3 + MULTI_MAX * 2 + MULTI_MAX * 4];
            r[0] = RID_MULTI;
            r[1] = cnt as u8;
            r[2] = if start + cnt >= n { 0x01 } else { 0x00 };
            for i in 0..cnt {
                let lamp = start + i;
                r[3 + i * 2] = (lamp & 0xFF) as u8;
                r[3 + i * 2 + 1] = (lamp >> 8) as u8;
                let c = colors[lamp];
                let o = 3 + MULTI_MAX * 2 + i * 4;
                r[o] = c[0];
                r[o + 1] = c[1];
                r[o + 2] = c[2];
                r[o + 3] = 0xFF;
            }
            unsafe {
                if !self.set(&r) {
                    // cihaz yeniden baglandiysa sonraki denemede tekrar kontrol al
                    self.controlled = false;
                    return;
                }
            }
            start += cnt;
        }
    }
}

impl Drop for Kb {
    fn drop(&mut self) {
        self.release();
        unsafe {
            let _ = CloseHandle(self.lamp);
            if let Some(a) = self.aura {
                let _ = CloseHandle(a);
            }
        }
    }
}
