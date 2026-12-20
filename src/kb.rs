//! Keyboard and RGB lighting through Windows Dynamic Lighting (HID LampArray, usage page 0x59).
//!
//! Any device that exposes a HID LampArray collection can be driven. Report IDs and field
//! positions are read from the device's own HID descriptor, so devices that do not copy
//! Microsoft's sample descriptor still work.
//!
//! Tested on: ASUS ROG Strix G16 (G615JMR), 4 keyboard zones + 12 light-bar lamps.
//!
//! All device I/O runs on a worker thread, so a slow device never stalls the scene.
//! Handles are opened only while lighting is switched on; when it is released (quit, game,
//! lock screen, idle) the device goes back to its own effect.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Registry::*;

// HID LampArray usages (HID Usage Tables, page 0x59)
const PAGE: u16 = 0x59;
const U_LAMP_ARRAY: u16 = 0x01;
const C_ATTR: u16 = 0x02; // LampArrayAttributesReport
const U_LAMP_COUNT: u16 = 0x03;
const C_REQ: u16 = 0x20; // LampAttributesRequestReport
const U_LAMP_ID: u16 = 0x21;
const C_RESP: u16 = 0x22; // LampAttributesResponseReport
const U_POS_X: u16 = 0x23;
const U_PURPOSES: u16 = 0x26;
const C_MULTI: u16 = 0x50; // LampMultiUpdateReport
const U_RED: u16 = 0x51;
const U_GREEN: u16 = 0x52;
const U_BLUE: u16 = 0x53;
const U_INTENSITY: u16 = 0x54;
const U_FLAGS: u16 = 0x55;
const C_CONTROL: u16 = 0x70; // LampArrayControlReport
const U_AUTONOMOUS: u16 = 0x71;
const PURPOSE_CONTROL: u32 = 0x01; // a key

#[derive(Clone, Copy)]
pub struct Lamp {
    /// true: a key (or keyboard zone), false: light bar / accent / other lamp
    pub key: bool,
    /// left to right, 0..1
    pub t: f32,
}

/// One device's lamp layout.
pub type Layout = Vec<Lamp>;

// HidP_SetData writes into the report, but windows-rs declares the buffer as `&[u8]`.
// Declare it ourselves with a mutable pointer.
mod ffi {
    use windows::Win32::Devices::HumanInterfaceDevice::{HIDP_DATA, HIDP_REPORT_TYPE, PHIDP_PREPARSED_DATA};
    use windows::Win32::Foundation::NTSTATUS;
    #[link(name = "hid.dll", kind = "raw-dylib", modifiers = "+verbatim")]
    extern "system" {
        pub fn HidP_SetData(
            reporttype: HIDP_REPORT_TYPE,
            datalist: *mut HIDP_DATA,
            datalength: *mut u32,
            preparseddata: PHIDP_PREPARSED_DATA,
            report: *mut u8,
            reportlength: u32,
        ) -> NTSTATUS;
    }
}

// ---------- Enumeration ----------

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
        let mut raw = vec![0u64; (need as usize).div_ceil(8)];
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

/// Vendor and product id from a device path such as `\\?\hid#vid_0b05&pid_19b6&...`.
fn vid_pid(path: &str) -> (u16, u16) {
    let num = |key: &str| {
        path.find(key)
            .and_then(|i| path.get(i + key.len()..i + key.len() + 4))
            .and_then(|h| u16::from_str_radix(h, 16).ok())
            .unwrap_or(0)
    };
    (num("vid_"), num("pid_"))
}

/// `rw = false` opens the device for queries only: enough to read its descriptor, and it
/// works for devices the system keeps for itself (keyboards, mice).
unsafe fn open(path: &[u16], rw: bool) -> Option<HANDLE> {
    let access = if rw { (GENERIC_READ | GENERIC_WRITE).0 } else { 0 };
    CreateFileW(
        PCWSTR(path.as_ptr()),
        access,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        None,
        OPEN_EXISTING,
        FILE_FLAGS_AND_ATTRIBUTES(0),
        None,
    )
    .ok()
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct Pre(PHIDP_PREPARSED_DATA);
impl Drop for Pre {
    fn drop(&mut self) {
        unsafe {
            let _ = HidD_FreePreparsedData(self.0);
        }
    }
}

unsafe fn preparsed(h: HANDLE) -> Option<(Pre, HIDP_CAPS)> {
    let mut pp = PHIDP_PREPARSED_DATA::default();
    if !HidD_GetPreparsedData(h, &mut pp) {
        return None;
    }
    let pre = Pre(pp);
    let mut caps = HIDP_CAPS::default();
    if HidP_GetCaps(pre.0, &mut caps).is_err() {
        return None;
    }
    Some((pre, caps))
}

unsafe fn feature_value_caps(pre: &Pre, caps: &HIDP_CAPS) -> Vec<HIDP_VALUE_CAPS> {
    let mut n = caps.NumberFeatureValueCaps;
    if n == 0 {
        return Vec::new();
    }
    let mut v = vec![HIDP_VALUE_CAPS::default(); n as usize];
    if HidP_GetValueCaps(HidP_Feature, v.as_mut_ptr(), &mut n, pre.0).is_err() {
        return Vec::new();
    }
    v.truncate(n as usize);
    v
}

fn is_lamp_array(caps: &HIDP_CAPS) -> bool {
    caps.UsagePage == PAGE && caps.Usage == U_LAMP_ARRAY
}

/// Is this HID collection a LampArray? Query-only: nothing is opened for writing.
unsafe fn lamp_array_at(path: &[u16]) -> bool {
    open(path, false).map(Handle).and_then(|h| preparsed(h.0)).is_some_and(|(_, caps)| is_lamp_array(&caps))
}

/// Device paths of the LampArray collections on this PC, sorted. Query-only.
pub fn probe() -> Vec<String> {
    unsafe {
        let mut v: Vec<String> = hid_paths()
            .iter()
            .filter(|p| lamp_array_at(p))
            .map(|p| String::from_utf16_lossy(&p[..p.len().saturating_sub(1)]).to_lowercase())
            .collect();
        v.sort();
        v
    }
}

// ---------- Report layout from the HID descriptor ----------

#[derive(Clone, Copy, Debug)]
struct Field {
    usage: u16,
    link_usage: u16,
    link: u16,
    id: u8,
    index: u16,
    count: u16,
    bits: u16,
}

fn fields(vcaps: &[HIDP_VALUE_CAPS]) -> Vec<Field> {
    let mut out = Vec::new();
    for c in vcaps.iter().filter(|c| c.UsagePage == PAGE) {
        let base = Field {
            usage: 0,
            link_usage: c.LinkUsage,
            link: c.LinkCollection,
            id: c.ReportID,
            index: 0,
            count: c.ReportCount.max(1),
            bits: c.BitSize,
        };
        unsafe {
            if c.IsRange {
                let r = c.Anonymous.Range;
                for (k, u) in (r.UsageMin..=r.UsageMax).enumerate() {
                    out.push(Field { usage: u, index: r.DataIndexMin + k as u16, count: 1, ..base });
                }
            } else {
                let n = c.Anonymous.NotRange;
                out.push(Field { usage: n.Usage, index: n.DataIndex, ..base });
            }
        }
    }
    out
}

fn find(fs: &[Field], coll: u16, usage: u16) -> Vec<Field> {
    let mut v: Vec<Field> = fs.iter().copied().filter(|f| f.link_usage == coll && f.usage == usage).collect();
    v.sort_by_key(|f| f.index);
    v
}

/// Where the per-lamp values of a multi-update report go.
#[derive(Clone, Debug)]
enum Slots {
    /// One field per lamp slot (Microsoft's sample descriptor): their data indices.
    Each(Vec<u16>),
    /// One usage with a report count > 1 (a value array).
    Array { link: u16, usage: u16, bits: u16, count: usize },
}

#[derive(Clone, Debug)]
struct Reports {
    attr: (u8, u16),
    req: (u8, u16),
    resp: (u8, u16),
    multi: (u8, u16),
    slots: usize,
    ids: Slots,
    rgbi: [Slots; 4],
    control: Option<(u8, u16)>,
}

fn slots_of(fs: &[Field], usage: u16) -> Option<(Slots, usize)> {
    let v = find(fs, C_MULTI, usage);
    match v.as_slice() {
        [] => None,
        [f] if f.count > 1 => {
            Some((Slots::Array { link: f.link, usage, bits: f.bits, count: f.count as usize }, f.count as usize))
        }
        _ => Some((Slots::Each(v.iter().map(|f| f.index).collect()), v.len())),
    }
}

fn reports(fs: &[Field]) -> Option<Reports> {
    let one = |coll: u16, usage: u16| find(fs, coll, usage).first().map(|f| (f.id, f.link));
    let (ids, n0) = slots_of(fs, U_LAMP_ID)?;
    let (r, n1) = slots_of(fs, U_RED)?;
    let (g, n2) = slots_of(fs, U_GREEN)?;
    let (b, n3) = slots_of(fs, U_BLUE)?;
    let (i, n4) = slots_of(fs, U_INTENSITY)?;
    let slots = n0.min(n1).min(n2).min(n3).min(n4);
    if slots == 0 {
        return None;
    }
    Some(Reports {
        attr: one(C_ATTR, U_LAMP_COUNT)?,
        req: one(C_REQ, U_LAMP_ID)?,
        resp: one(C_RESP, U_POS_X)?,
        multi: one(C_MULTI, U_LAMP_COUNT)?,
        slots,
        ids,
        rgbi: [r, g, b, i],
        control: one(C_CONTROL, U_AUTONOMOUS),
    })
}

// ---------- One device ----------

struct Dev {
    h: Handle,
    pre: Pre,
    rep: Reports,
    buf: Vec<u8>,
    lamps: Layout,
    controlled: bool,
    /// colours last sent; empty means "send every lamp next time"
    last: Vec<[u8; 3]>,
    /// consecutive failed updates; after a few the device is left alone
    fails: u32,
}

const MAX_FAILS: u32 = 3;

impl Dev {
    unsafe fn open(path: &[u16]) -> Option<Dev> {
        let h = Handle(open(path, true)?);
        let (pre, caps) = preparsed(h.0)?;
        if !is_lamp_array(&caps) {
            return None;
        }
        let rep = reports(&fields(&feature_value_caps(&pre, &caps)))?;
        let mut d = Dev {
            h,
            pre,
            rep,
            buf: vec![0u8; caps.FeatureReportByteLength as usize],
            lamps: Vec::new(),
            controlled: false,
            last: Vec::new(),
            fails: 0,
        };
        if d.buf.len() < 2 {
            return None;
        }
        d.order_slots();
        if !d.read_lamps() {
            return None;
        }
        // a device whose update report can't be built is never driven
        if !d.build_multi(&[0], &[[0, 0, 0]], true) {
            return None;
        }
        Some(d)
    }

    /// Bit position of one field in its report: set it alone and see which bit changes.
    unsafe fn field_pos(&mut self, id: u8, index: u16) -> usize {
        if !self.init(id) {
            return usize::MAX;
        }
        let base = self.buf.clone();
        let mut d = [HIDP_DATA { DataIndex: index, Reserved: 0, Anonymous: HIDP_DATA_0 { RawValue: 1 } }];
        let mut n = 1u32;
        if ffi::HidP_SetData(
            HidP_Feature,
            d.as_mut_ptr(),
            &mut n,
            self.pre.0,
            self.buf.as_mut_ptr(),
            self.buf.len() as u32,
        )
        .is_err()
        {
            return usize::MAX;
        }
        self.buf
            .iter()
            .zip(base.iter())
            .enumerate()
            .find(|(_, (a, b))| a != b)
            .map(|(i, (a, b))| i * 8 + (a ^ b).trailing_zeros() as usize)
            .unwrap_or(usize::MAX)
    }

    /// The HID parser does not list repeated fields in report order (on the G16 the colour
    /// fields come out reversed), so put the slots in the order they sit in the report.
    unsafe fn order_slots(&mut self) {
        let id = self.rep.multi.0;
        for k in 0..5 {
            let sl = if k == 0 { &self.rep.ids } else { &self.rep.rgbi[k - 1] };
            let Slots::Each(idx) = sl.clone() else { continue };
            let mut keyed: Vec<(usize, u16)> = idx.iter().map(|&i| (self.field_pos(id, i), i)).collect();
            keyed.sort();
            let sorted = Slots::Each(keyed.into_iter().map(|(_, i)| i).collect());
            if k == 0 {
                self.rep.ids = sorted;
            } else {
                self.rep.rgbi[k - 1] = sorted;
            }
        }
    }

    /// Byte offsets of the multi-update slots, for the diagnostics report.
    unsafe fn slot_bytes(&mut self) -> String {
        let id = self.rep.multi.0;
        let mut o = String::new();
        for (k, name) in ["lamp id", "red", "green", "blue", "intensity"].iter().enumerate() {
            let sl = if k == 0 { self.rep.ids.clone() } else { self.rep.rgbi[k - 1].clone() };
            let txt = match sl {
                Slots::Each(idx) => {
                    idx.iter().map(|&i| (self.field_pos(id, i) / 8).to_string()).collect::<Vec<_>>().join(",")
                }
                Slots::Array { count, bits, .. } => format!("array of {count} x {bits} bits"),
            };
            o.push_str(&format!("    {name}: {txt}\r\n"));
        }
        o
    }

    unsafe fn init(&mut self, id: u8) -> bool {
        self.buf.fill(0);
        HidP_InitializeReportForID(HidP_Feature, id, self.pre.0, &mut self.buf).is_ok()
    }

    unsafe fn set_value(&mut self, link: u16, usage: u16, v: u32) -> bool {
        HidP_SetUsageValue(HidP_Feature, PAGE, Some(link), usage, v, self.pre.0, &mut self.buf).is_ok()
    }

    unsafe fn value(&self, link: u16, usage: u16) -> Option<u32> {
        let mut v = 0u32;
        HidP_GetUsageValue(HidP_Feature, PAGE, Some(link), usage, &mut v, self.pre.0, &self.buf).is_ok().then_some(v)
    }

    unsafe fn put(&mut self) -> bool {
        HidD_SetFeature(self.h.0, self.buf.as_ptr() as *const _, self.buf.len() as u32)
    }

    unsafe fn fetch(&mut self, id: u8) -> bool {
        self.buf.fill(0);
        self.buf[0] = id;
        HidD_GetFeature(self.h.0, self.buf.as_mut_ptr() as *mut _, self.buf.len() as u32)
    }

    /// Writes one value per slot (`vals.len()` <= slot count; the rest stay zero).
    unsafe fn put_slots(&mut self, which: usize, vals: &[u32]) -> bool {
        let sl = if which == 0 { self.rep.ids.clone() } else { self.rep.rgbi[which - 1].clone() };
        match sl {
            Slots::Each(idx) => {
                let mut data: Vec<HIDP_DATA> = vals
                    .iter()
                    .zip(idx.iter())
                    .map(|(&v, &i)| HIDP_DATA { DataIndex: i, Reserved: 0, Anonymous: HIDP_DATA_0 { RawValue: v } })
                    .collect();
                let mut n = data.len() as u32;
                ffi::HidP_SetData(
                    HidP_Feature,
                    data.as_mut_ptr(),
                    &mut n,
                    self.pre.0,
                    self.buf.as_mut_ptr(),
                    self.buf.len() as u32,
                )
                .is_ok()
            }
            Slots::Array { link, usage, bits, count } => {
                let bits = bits as usize;
                let mut packed = vec![0u8; (count * bits).div_ceil(8)];
                for (k, &v) in vals.iter().take(count).enumerate() {
                    for b in 0..bits.min(32) {
                        if v >> b & 1 != 0 {
                            let pos = k * bits + b;
                            packed[pos / 8] |= 1 << (pos % 8);
                        }
                    }
                }
                HidP_SetUsageValueArray(HidP_Feature, PAGE, Some(link), usage, &packed, self.pre.0, &mut self.buf)
                    .is_ok()
            }
        }
    }

    unsafe fn read_lamps(&mut self) -> bool {
        let (aid, alink) = self.rep.attr;
        if !self.fetch(aid) {
            return false;
        }
        let count = self.value(alink, U_LAMP_COUNT).unwrap_or(0) as usize;
        if count == 0 || count > 1024 {
            return false;
        }
        let mut xs = vec![0i32; count];
        let mut key = vec![false; count];
        let (qid, qlink) = self.rep.req;
        let (rid, rlink) = self.rep.resp;
        for i in 0..count {
            if !(self.init(qid) && self.set_value(qlink, U_LAMP_ID, i as u32) && self.put()) {
                continue;
            }
            if !self.fetch(rid) {
                continue;
            }
            xs[i] = self.value(rlink, U_POS_X).unwrap_or(0) as i32;
            key[i] = self.value(rlink, U_PURPOSES).unwrap_or(0) & PURPOSE_CONTROL != 0;
        }
        // positions are normalised separately for keys and for the other lamps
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

    unsafe fn autonomous(&mut self, on: bool) {
        if let Some((id, link)) = self.rep.control {
            if self.init(id) && self.set_value(link, U_AUTONOMOUS, on as u32) {
                self.put();
            }
        }
    }

    /// Take control: the device's own effect stops.
    fn take_control(&mut self) {
        unsafe {
            self.autonomous(true);
            self.autonomous(false);
        }
        self.controlled = true;
        self.last.clear();
    }

    /// Ask again now and then, in case another app (vendor tool, G-Helper, Windows) took
    /// control back. Every lamp is sent again, since the other app may have changed them.
    fn reassert(&mut self) {
        if self.controlled {
            unsafe {
                self.autonomous(false);
            }
            self.last.clear();
        }
    }

    /// Let go: the device returns to its own effect.
    fn release(&mut self) {
        if self.controlled {
            unsafe {
                self.autonomous(true);
            }
            self.controlled = false;
        }
    }

    /// Fills the buffer with a multi-update report for `lamps` (at most one report's worth).
    /// `last` sets LampUpdateComplete, which tells the device to show the new colours.
    unsafe fn build_multi(&mut self, lamps: &[usize], colors: &[[u8; 3]], last: bool) -> bool {
        let (id, link) = self.rep.multi;
        let ids: Vec<u32> = lamps.iter().map(|&i| i as u32).collect();
        let ch = |k: usize| lamps.iter().map(|&i| colors[i][k] as u32).collect::<Vec<u32>>();
        if !(self.init(id) && self.set_value(link, U_LAMP_COUNT, lamps.len() as u32)) {
            return false;
        }
        let _ = self.set_value(link, U_FLAGS, last as u32);
        self.put_slots(0, &ids)
            && self.put_slots(1, &ch(0))
            && self.put_slots(2, &ch(1))
            && self.put_slots(3, &ch(2))
            && self.put_slots(4, &vec![255; lamps.len()])
    }

    /// Sends only the lamps whose colour changed.
    fn send(&mut self, colors: &[[u8; 3]]) {
        if self.fails >= MAX_FAILS {
            return; // not answering: leave it alone until it is plugged in again
        }
        if !self.controlled {
            self.take_control();
        }
        let n = colors.len().min(self.lamps.len());
        // right after taking control every lamp is sent
        let full = self.last.len() != n;
        if full {
            self.last = vec![[0, 0, 0]; n];
        }
        let differs = |a: [u8; 3], b: [u8; 3]| (0..3).any(|k| a[k].abs_diff(b[k]) > 1);
        let changed: Vec<usize> = (0..n).filter(|&i| full || differs(colors[i], self.last[i])).collect();
        if changed.is_empty() {
            return;
        }
        let slots = self.rep.slots;
        let chunks = changed.len().div_ceil(slots);
        for (ci, chunk) in changed.chunks(slots).enumerate() {
            let ok = unsafe { self.build_multi(chunk, colors, ci + 1 == chunks) && self.put() };
            if !ok {
                // send everything again next time; `controlled` stays set so that
                // release() still hands the device back
                self.fails += 1;
                self.last.clear();
                if self.fails >= MAX_FAILS {
                    self.release();
                }
                return;
            }
        }
        self.fails = 0;
        for &i in &changed {
            self.last[i] = colors[i];
        }
    }
}

impl Drop for Dev {
    fn drop(&mut self) {
        self.release();
    }
}

/// Opens every LampArray device (other HID devices are only looked at, never opened for writing).
unsafe fn open_all() -> Vec<Dev> {
    hid_paths().iter().filter(|p| lamp_array_at(p)).filter_map(|p| Dev::open(p)).collect()
}

// ---------- Worker thread ----------

enum Msg {
    Frame(Vec<Vec<[u8; 3]>>),
    Release,
    Reassert,
    Quit,
}

type Shared = Arc<Mutex<Option<Arc<Vec<Layout>>>>>;

pub struct Kb {
    tx: Sender<Msg>,
    shared: Shared,
    layout: Option<Arc<Vec<Layout>>>,
    th: Option<JoinHandle<()>>,
    /// signalled when the worker has let go of the devices
    done: Receiver<()>,
    active: bool,
}

impl Kb {
    /// Starts the worker; it opens the devices and reads their lamp layout in the background.
    pub fn start() -> Kb {
        let (tx, rx) = channel();
        let (done_tx, done) = channel();
        let shared: Shared = Arc::new(Mutex::new(None));
        let sh = shared.clone();
        let th = std::thread::Builder::new()
            .name("lighting".into())
            .spawn(move || {
                worker(rx, sh);
                let _ = done_tx.send(());
            })
            .ok();
        Kb { tx, shared, layout: None, th, done, active: false }
    }

    /// Lamp layout of each device, once the worker has opened them (it changes when the worker
    /// opens them again after a failure).
    pub fn layout(&mut self) -> Option<Arc<Vec<Layout>>> {
        if let Ok(g) = self.shared.try_lock() {
            if g.is_some() {
                self.layout = g.clone();
            }
        }
        self.layout.clone()
    }

    /// One colour per lamp, per device (same order as `layout`).
    pub fn frame(&mut self, colors: Vec<Vec<[u8; 3]>>) {
        self.active = true;
        let _ = self.tx.send(Msg::Frame(colors));
    }

    pub fn reassert(&self) {
        if self.active {
            let _ = self.tx.send(Msg::Reassert);
        }
    }

    /// Snowtop is driving the device right now (not handed back to its own effect).
    pub fn active(&self) -> bool {
        self.active
    }

    pub fn release(&mut self) {
        if self.active {
            self.active = false;
            let _ = self.tx.send(Msg::Release);
        }
    }
}

impl Drop for Kb {
    /// Gives the worker a moment to hand the devices back, but never hangs the app on a
    /// device that stopped answering.
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Quit);
        if let Some(t) = self.th.take() {
            if self.done.recv_timeout(std::time::Duration::from_secs(2)).is_ok() {
                let _ = t.join();
            }
        }
    }
}

fn worker(rx: Receiver<Msg>, shared: Shared) {
    let publish = |devs: &[Dev]| {
        if let Ok(mut g) = shared.lock() {
            *g = Some(Arc::new(devs.iter().map(|d| d.lamps.clone()).collect()));
        }
    };
    let mut devs = unsafe { open_all() };
    publish(&devs);
    let mut retry_at = std::time::Instant::now();
    let mut pending: Option<Msg> = None;
    loop {
        // a device that couldn't be opened (busy at sign-in) or stopped answering (it came
        // back after sleep with the same name) is opened again now and then
        if (devs.is_empty() || devs.iter().any(|d| d.fails >= MAX_FAILS)) && std::time::Instant::now() >= retry_at {
            retry_at = std::time::Instant::now() + std::time::Duration::from_secs(10);
            let fresh = unsafe { open_all() };
            if !fresh.is_empty() {
                devs = fresh; // the old ones are released as they are dropped
                publish(&devs);
            }
        }
        let m = match pending.take() {
            Some(m) => m,
            None => match rx.recv_timeout(std::time::Duration::from_secs(5)) {
                Ok(m) => m,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            },
        };
        match m {
            Msg::Frame(mut f) => {
                // only the newest frame matters
                while let Ok(n) = rx.try_recv() {
                    match n {
                        Msg::Frame(g) => f = g,
                        other => {
                            pending = Some(other);
                            break;
                        }
                    }
                }
                for (d, c) in devs.iter_mut().zip(f.iter()) {
                    d.send(c);
                }
            }
            Msg::Release => devs.iter_mut().for_each(|d| d.release()),
            Msg::Reassert => devs.iter_mut().for_each(|d| d.reassert()),
            Msg::Quit => break,
        }
    }
    // dropping the devices releases them and closes the handles
}

// ---------- Diagnostics (`Snowtop.exe --lamp-info`) ----------

/// A plain-text report of every LampArray device and how Snowtop reads it. Nothing is changed
/// on the device: only its descriptor and lamp attributes are read.
pub fn diag() -> String {
    use std::fmt::Write;
    let mut o = String::new();
    let _ = writeln!(o, "Snowtop {} lighting report", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(o, "Windows Dynamic Lighting (HID LampArray, usage page 0x59) devices:\r");
    let mut found = 0;
    unsafe {
        let paths = hid_paths();
        for p in &paths {
            let Some(h) = open(p, false).map(Handle) else { continue };
            let Some((pre, caps)) = preparsed(h.0) else { continue };
            if !is_lamp_array(&caps) {
                continue;
            }
            found += 1;
            let s = String::from_utf16_lossy(p).to_lowercase();
            let (vid, pid) = vid_pid(&s);
            let _ = writeln!(
                o,
                "\r\nDevice {found}: VID {vid:04X} PID {pid:04X}, feature report {} bytes\r",
                caps.FeatureReportByteLength
            );
            let fs = fields(&feature_value_caps(&pre, &caps));
            let _ = writeln!(o, "  Fields (report id, collection usage, usage, data index, count x bits):\r");
            for f in &fs {
                let _ = writeln!(
                    o,
                    "    id {:3}  coll 0x{:02X}  usage 0x{:02X}  index {:3}  {} x {}\r",
                    f.id, f.link_usage, f.usage, f.index, f.count, f.bits
                );
            }
            match reports(&fs) {
                Some(r) => {
                    let _ = writeln!(
                        o,
                        "  Reports: attributes {}, request {}, response {}, multi-update {} ({} lamps per report), control {}\r",
                        r.attr.0,
                        r.req.0,
                        r.resp.0,
                        r.multi.0,
                        r.slots,
                        r.control.map(|c| c.0.to_string()).unwrap_or_else(|| "none".into())
                    );
                }
                None => {
                    let _ = writeln!(o, "  Not usable: required LampArray reports are missing.\r");
                }
            }
            drop(h);
            match Dev::open(p) {
                Some(mut d) => {
                    let _ = write!(o, "  Multi-update byte offsets, in slot order:\r\n{}", d.slot_bytes());
                    if d.lamps.len() >= 2 && d.build_multi(&[0, 1], &[[0x11, 0x22, 0x33], [0x44, 0x55, 0x66]], true) {
                        let hex: Vec<String> = d.buf.iter().map(|b| format!("{b:02X}")).collect();
                        let _ = writeln!(
                            o,
                            "  Sample update (lamp 0 = 112233, lamp 1 = 445566; not sent):\r\n    {}\r",
                            hex.join(" ")
                        );
                    }
                    let keys = d.lamps.iter().filter(|l| l.key).count();
                    let _ = writeln!(o, "  Lamps: {} ({} keys, {} other)\r", d.lamps.len(), keys, d.lamps.len() - keys);
                    let _ = writeln!(o, "  All HID collections of this device:\r");
                    {
                        for q in &paths {
                            if vid_pid(&String::from_utf16_lossy(q).to_lowercase()) != (vid, pid) {
                                continue;
                            }
                            let Some(h) = open(q, false).map(Handle) else { continue };
                            let Some((pre, c)) = preparsed(h.0) else { continue };
                            let mut ids: Vec<u8> = feature_value_caps(&pre, &c).iter().map(|v| v.ReportID).collect();
                            ids.dedup();
                            let rw = open(q, true).map(Handle).is_some();
                            let _ = writeln!(
                                o,
                                "    collection page 0x{:04X} usage 0x{:02X}: feature {} bytes, feature report ids {:?}, writable {}\r",
                                c.UsagePage, c.Usage, c.FeatureReportByteLength, ids, rw
                            );
                        }
                    }
                }
                None => {
                    let _ = writeln!(o, "  Could not open the device for writing, or it did not report its lamps.\r");
                }
            }
        }
    }
    if found == 0 {
        let _ = writeln!(o, "\r\nNone found.\r");
    }
    other_lighting(&mut o, found);
    o
}

/// For laptops whose keyboard light isn't a Dynamic Lighting device: what the PC is and which
/// maker-specific lighting interfaces it has, so support for it can be asked for and built.
fn other_lighting(o: &mut String, found: usize) {
    use std::fmt::Write;
    let _ = writeln!(o, "\r\nThis PC:\r");
    for (name, label) in [
        ("SystemManufacturer", "maker"),
        ("SystemProductName", "model"),
        ("BaseBoardManufacturer", "board maker"),
        ("BaseBoardProduct", "board"),
    ] {
        if let Some(v) = hklm_sz("HARDWARE\\DESCRIPTION\\System\\BIOS", name) {
            let _ = writeln!(o, "  {label}: {v}\r");
        }
    }
    let _ = writeln!(o, "\r\nOther lighting interfaces (Snowtop can't drive these):\r");
    let mut n = 0;
    if hklm_has("SYSTEM\\CurrentControlSet\\Services\\CCDCHUService") {
        n += 1;
        let _ = writeln!(o, "  Clevo / Insyde Control Center driver (CCDCHUService), used by Clevo-based laptops\r");
    }
    // maker-defined HID collections (usage pages 0xFF00 and up): lighting controllers are among them
    let mut seen = std::collections::BTreeSet::new();
    unsafe {
        for p in hid_paths() {
            let (vid, pid) = vid_pid(&String::from_utf16_lossy(&p).to_lowercase());
            let Some(h) = open(&p, false).map(Handle) else { continue };
            if let Some((_, c)) = preparsed(h.0) {
                if c.UsagePage >= 0xFF00 {
                    seen.insert((vid, pid, c.UsagePage, c.Usage));
                }
            }
        }
    }
    for (vid, pid, page, usage) in seen {
        n += 1;
        let note = if vid == 0x048D { " (ITE: often a laptop keyboard light controller)" } else { "" };
        let _ = writeln!(o, "  HID VID {vid:04X} PID {pid:04X}, maker page 0x{page:04X} usage 0x{usage:02X}{note}\r");
    }
    if n == 0 {
        let _ = writeln!(o, "  none found\r");
    }
    if found == 0 {
        let _ = writeln!(
            o,
            "\r\nSnowtop drives Windows Dynamic Lighting devices. This PC has none: its keyboard light is set by\r\n\
             the maker's own app, and Settings > Personalization > Dynamic Lighting won't list it either.\r\n\
             To ask for support, open an issue at https://github.com/C1H4N/Snowtop/issues with this report.\r"
        );
    }
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn hklm_sz(key: &str, name: &str) -> Option<String> {
    let (k, n) = (wide_z(key), wide_z(name));
    let mut buf = [0u16; 256];
    let mut sz = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(k.as_ptr()),
            PCWSTR(n.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut sz),
        )
    };
    if r != ERROR_SUCCESS {
        return None;
    }
    let len = (sz as usize / 2).saturating_sub(1).min(buf.len());
    let v = String::from_utf16_lossy(&buf[..len]).trim().to_string();
    (!v.is_empty()).then_some(v)
}

fn hklm_has(key: &str) -> bool {
    let k = wide_z(key);
    let mut hk = HKEY::default();
    unsafe {
        let ok = RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(k.as_ptr()), None, KEY_READ, &mut hk) == ERROR_SUCCESS;
        if ok {
            let _ = RegCloseKey(hk);
        }
        ok
    }
}
