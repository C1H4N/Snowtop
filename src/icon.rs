//! Tepsi simgesi: kodla cizilen kucuk bir kar tanesi.

use std::f32::consts::PI;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (cx, cy) = (ax + dx * t, ay + dy * t);
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

pub unsafe fn make_icon() -> HICON {
    const N: usize = 32;
    let mut px = vec![0u32; N * N];
    for y in 0..N {
        for x in 0..N {
            let fx = x as f32 + 0.5 - 16.0;
            let fy = y as f32 + 0.5 - 16.0;
            let mut d = 99f32;
            for k in 0..6 {
                let a = k as f32 * PI / 3.0 - PI / 2.0;
                let (dx, dy) = (a.cos(), a.sin());
                d = d.min(seg_dist(fx, fy, 0.0, 0.0, dx * 13.0, dy * 13.0));
                let (bx, by) = (dx * 8.0, dy * 8.0);
                for s in [-1.0f32, 1.0] {
                    let b = a + s * PI / 4.0;
                    d = d.min(seg_dist(fx, fy, bx, by, bx + b.cos() * 4.5, by + b.sin() * 4.5));
                }
            }
            let (core, edge) = (1.3f32, 2.7f32);
            let (r, g, b, a): (u32, u32, u32, u32) = if d < core {
                (236, 245, 255, 255)
            } else if d < edge {
                (60, 100, 150, (((edge - d) / (edge - core)) * 255.0) as u32)
            } else {
                (0, 0, 0, 0)
            };
            px[y * N + x] = (a << 24) | (r << 16) | (g << 8) | b;
        }
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: N as i32,
            biHeight: -(N as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let hdc = GetDC(None);
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let hbm = match CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        Ok(h) => h,
        Err(_) => {
            ReleaseDC(None, hdc);
            return LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        }
    };
    std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, N * N);
    ReleaseDC(None, hdc);
    let mask_bits = vec![0u8; N * N / 8];
    let mask = CreateBitmap(N as i32, N as i32, 1, 1, Some(mask_bits.as_ptr() as *const _));
    let ii = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: hbm,
    };
    CreateIconIndirect(&ii).unwrap_or_else(|_| LoadIconW(None, IDI_APPLICATION).unwrap_or_default())
}
