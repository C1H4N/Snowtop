//! The mouse pointer as the snow sees it: where it is, whether it is showing, the outline of
//! its top edge (so snow can settle on any pointer shape and size) and clicks.

use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The top edge of a pointer image, in pixels relative to its hotspot (the point it clicks with).
pub struct Shape {
    /// x of the first column
    pub x0: f32,
    /// for each column, the y of its topmost visible pixel (`f32::NAN` for an empty column)
    pub top: Vec<f32>,
    /// height of the visible part
    pub h: f32,
}

impl Shape {
    /// The highest point of the pointer: (column, y).
    pub fn peak(&self) -> (usize, f32) {
        self.top.iter().enumerate().filter(|(_, y)| !y.is_nan()).fold(
            (0, f32::MAX),
            |a, (i, &y)| {
                if y < a.1 {
                    (i, y)
                } else {
                    a
                }
            },
        )
    }
}

pub struct Pointer {
    pub x: i32,
    pub y: i32,
    pub shown: bool,
    /// changes when the pointer's image changes (arrow, text beam, hand ...)
    pub id: isize,
    pub shape: Option<Rc<Shape>>,
    /// the main mouse button went down since the last frame
    pub clicked: bool,
}

pub struct Tracker {
    /// pointer images seen recently: (handle, shape, when it was read)
    cache: Vec<(isize, Option<Rc<Shape>>, Instant)>,
    down: bool,
}

impl Tracker {
    pub fn new() -> Self {
        Tracker { cache: Vec::new(), down: true }
    }

    pub fn poll(&mut self) -> Pointer {
        unsafe {
            let mut ci = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
            let ok = GetCursorInfo(&mut ci).is_ok();
            let mut pt = ci.ptScreenPos;
            if !ok {
                let _ = GetCursorPos(&mut pt);
            }
            let shown = ok && ci.flags.0 & CURSOR_SHOWING.0 != 0 && !ci.hCursor.is_invalid();
            let id = ci.hCursor.0 as isize;
            let shape = if shown { self.shape(ci.hCursor) } else { None };

            // the main button is the right one when the buttons are swapped
            let vk = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
            let st = GetAsyncKeyState(vk.0 as i32) as u16;
            let down = st & 0x8000 != 0;
            // the low bit also catches a click shorter than one frame
            let clicked = !self.down && (down || st & 1 != 0);
            self.down = down;

            Pointer { x: pt.x, y: pt.y, shown, id, shape, clicked }
        }
    }

    fn shape(&mut self, h: HCURSOR) -> Option<Rc<Shape>> {
        let id = h.0 as isize;
        let now = Instant::now();
        // read again now and then: the pointer size or scheme may have changed in Settings
        if let Some(e) = self.cache.iter().find(|e| e.0 == id && now - e.2 < Duration::from_secs(10)) {
            return e.1.clone();
        }
        let shape = read_shape(h).map(Rc::new);
        self.cache.retain(|e| e.0 != id);
        if self.cache.len() >= 16 {
            self.cache.remove(0);
        }
        self.cache.push((id, shape.clone(), now));
        shape
    }
}

/// The visible pixels of a pointer image, from its colour bitmap (alpha) or its masks.
fn read_shape(h: HCURSOR) -> Option<Shape> {
    unsafe {
        let mut ii = ICONINFO::default();
        GetIconInfo(HICON(h.0), &mut ii).ok()?;
        let dc = GetDC(None);
        let mask = bits(dc, ii.hbmMask);
        let color = if ii.hbmColor.is_invalid() { None } else { bits(dc, ii.hbmColor) };
        ReleaseDC(None, dc);
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(ii.hbmMask.into());
        }
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(ii.hbmColor.into());
        }
        let hot = (ii.xHotspot as i32, ii.yHotspot as i32);
        let white = |p: u32| p & 0x00FF_FFFF != 0;
        match (color, mask) {
            (Some((w, hh, px)), mask) => {
                if px.iter().any(|p| p >> 24 != 0) {
                    // the pointer's own soft shadow is faint: only solid pixels count
                    profile(w, hh, hot, |x, y| px[(y * w + x) as usize] >> 24 >= 128)
                } else {
                    // no alpha: the mask says where it is solid, the colour where it inverts the
                    // screen (the text beam is drawn that way)
                    let (mw, _, m) = mask?;
                    profile(w, hh, hot, |x, y| !white(m[(y * mw + x) as usize]) || white(px[(y * w + x) as usize]))
                }
            }
            // black and white pointer: the mask holds AND (top half) and XOR (bottom half)
            (None, Some((w, h2, m))) => {
                let hh = h2 / 2;
                profile(w, hh, hot, |x, y| !white(m[(y * w + x) as usize]) || white(m[((y + hh) * w + x) as usize]))
            }
            _ => None,
        }
    }
}

unsafe fn bits(dc: HDC, bm: HBITMAP) -> Option<(i32, i32, Vec<u32>)> {
    let mut b = BITMAP::default();
    if GetObjectW(bm.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut BITMAP as *mut _)) == 0 {
        return None;
    }
    let (w, h) = (b.bmWidth, b.bmHeight);
    if w <= 0 || h <= 0 || w > 1024 || h > 2048 {
        return None;
    }
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut px = vec![0u32; (w * h) as usize];
    let n = GetDIBits(dc, bm, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
    (n == h).then_some((w, h, px))
}

/// The top edge of the visible pixels, relative to the hotspot.
fn profile(w: i32, h: i32, hot: (i32, i32), vis: impl Fn(i32, i32) -> bool) -> Option<Shape> {
    let mut top = vec![f32::NAN; w as usize];
    let (mut miny, mut maxy) = (i32::MAX, i32::MIN);
    for x in 0..w {
        for y in 0..h {
            if vis(x, y) {
                top[x as usize] = (y - hot.1) as f32;
                miny = miny.min(y);
                break;
            }
        }
        for y in (0..h).rev() {
            if vis(x, y) {
                maxy = maxy.max(y);
                break;
            }
        }
    }
    let first = top.iter().position(|y| !y.is_nan())?;
    let last = top.iter().rposition(|y| !y.is_nan())?;
    Some(Shape { x0: (first as i32 - hot.0) as f32, top: top[first..=last].to_vec(), h: (maxy - miny + 1) as f32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_profile() {
        // a 6 px arrow with its tip (the hotspot) at the top left, in a 10x10 image
        let p = profile(10, 10, (2, 1), |x, y| x >= 2 && y >= 1 && x - 2 < y && y <= 6).unwrap();
        assert_eq!(p.x0, 0.0);
        assert_eq!(p.top.len(), 6);
        assert_eq!(p.top[0], 0.0);
        assert_eq!(p.top[5], 5.0);
        assert_eq!(p.h, 6.0);
        assert_eq!(p.peak(), (0, 0.0));
        assert!(profile(4, 4, (0, 0), |_, _| false).is_none());
    }
}
