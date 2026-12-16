//! DirectComposition: sahne tek bir tam ekran yuzey yerine kucuk parcalardan olusur.
//! Kar taneleri bir kez cizilen kucuk resimlerdir; her karede sadece konumlari degisir.
//! Bu, pencere takibini akici yapar ve bellek/ekran karti kullanimini dusurur.
//! Guc tasarrufu icin dusuk guclu GPU (Intel) secilir; NVIDIA uyandirilmaz.

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::{Matrix3x2, Vector2};

pub struct Comp {
    pub dev: IDCompositionDesktopDevice,
    _target: IDCompositionTarget,
    pub root: IDCompositionVisual2,
    pub rctx: ID2D1DeviceContext,
    pub factory: ID2D1Factory1,
    pub brush: ID2D1SolidColorBrush,
    pub glows: Vec<(u32, ID2D1RadialGradientBrush)>,
    _d2dev: ID2D1Device,
    _d3d: ID3D11Device,
}

/// Parlama renkleri (sicak kartpostal paleti)
pub const GLOW_COLORS: [u32; 7] = [0xFF9A3C, 0xFF4A3A, 0x6BE07A, 0xFFD36B, 0x7EC8FF, 0xFFF4DC, 0xFF6A1A];

impl Comp {
    pub fn new(hwnd: HWND) -> Result<Self> {
        unsafe {
            let dxgi_factory: IDXGIFactory6 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED;
            let mut dev: Option<ID3D11Device> = None;
            let adapter: Option<IDXGIAdapter1> = dxgi_factory
                .EnumAdapterByGpuPreference(0, DXGI_GPU_PREFERENCE_MINIMUM_POWER)
                .ok();
            let made = match &adapter {
                Some(a) => D3D11CreateDevice(
                    a,
                    D3D_DRIVER_TYPE_UNKNOWN,
                    HMODULE::default(),
                    flags,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut dev),
                    None,
                    None,
                ),
                None => Err(Error::from(E_FAIL)),
            };
            if made.is_err() || dev.is_none() {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    HMODULE::default(),
                    flags,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut dev),
                    None,
                    None,
                )?;
            }
            let d3d = dev.ok_or_else(|| Error::from(E_FAIL))?;
            let dxgi_dev: IDXGIDevice = d3d.cast()?;

            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2dev = factory.CreateDevice(&dxgi_dev)?;
            let rctx = d2dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;

            let dcomp: IDCompositionDesktopDevice = DCompositionCreateDevice2(&d2dev)?;
            let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
            let root = dcomp.CreateVisual()?;
            target.SetRoot(&root)?;

            let brush = rctx.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;

            let rt: &ID2D1RenderTarget = &rctx;
            let mut glows = Vec::new();
            for c in GLOW_COLORS {
                let col = |a: f32| D2D1_COLOR_F {
                    r: ((c >> 16) & 255) as f32 / 255.0,
                    g: ((c >> 8) & 255) as f32 / 255.0,
                    b: (c & 255) as f32 / 255.0,
                    a,
                };
                let stops = [
                    D2D1_GRADIENT_STOP { position: 0.0, color: col(0.95) },
                    D2D1_GRADIENT_STOP { position: 0.22, color: col(0.55) },
                    D2D1_GRADIENT_STOP { position: 0.55, color: col(0.16) },
                    D2D1_GRADIENT_STOP { position: 1.0, color: col(0.0) },
                ];
                let coll = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: Vector2 { X: 0.0, Y: 0.0 },
                    gradientOriginOffset: Vector2 { X: 0.0, Y: 0.0 },
                    radiusX: 1.0,
                    radiusY: 1.0,
                };
                let b = rt.CreateRadialGradientBrush(&props, None, &coll)?;
                glows.push((c, b));
            }

            dcomp.Commit()?;
            Ok(Comp {
                dev: dcomp,
                _target: target,
                root,
                rctx,
                factory,
                brush,
                glows,
                _d2dev: d2dev,
                _d3d: d3d,
            })
        }
    }

    /// Same devices and brushes, drawing into another window (one window per display).
    /// One `commit()` on any of them commits all.
    pub fn sibling(&self, hwnd: HWND) -> Result<Self> {
        unsafe {
            let target = self.dev.CreateTargetForHwnd(hwnd, true)?;
            let root = self.dev.CreateVisual()?;
            target.SetRoot(&root)?;
            Ok(Comp {
                dev: self.dev.clone(),
                _target: target,
                root,
                rctx: self.rctx.clone(),
                factory: self.factory.clone(),
                brush: self.brush.clone(),
                glows: self.glows.clone(),
                _d2dev: self._d2dev.clone(),
                _d3d: self._d3d.clone(),
            })
        }
    }

    pub fn visual(&self) -> Result<IDCompositionVisual2> {
        unsafe {
            let v = self.dev.CreateVisual()?;
            v.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            v.SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT)?;
            Ok(v)
        }
    }

    pub fn visual3(&self) -> Result<IDCompositionVisual3> {
        self.visual()?.cast()
    }

    pub fn surface(&self, w: u32, h: u32) -> Result<IDCompositionSurface> {
        unsafe {
            self.dev
                .CreateSurface(w.max(1), h.max(1), DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)
        }
    }

    pub fn commit(&self) -> Result<()> {
        unsafe { self.dev.Commit() }
    }

    /// Yuzeye ciz: cizim fonksiyonu Painter alir (koordinatlar yuzeyin sol ustunden).
    pub fn draw(&self, surf: &IDCompositionSurface, f: impl FnOnce(&crate::scene::Painter)) -> Result<()> {
        unsafe {
            let mut off = POINT::default();
            let ctx: ID2D1DeviceContext = surf.BeginDraw(None, &mut off)?;
            ctx.SetDpi(96.0, 96.0);
            let ox = off.x as f32;
            let oy = off.y as f32;
            ctx.SetTransform(&Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: ox, M32: oy });
            ctx.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            {
                let p = crate::scene::Painter::new(&ctx, &self.brush, &self.factory, &self.glows, ox, oy);
                f(&p);
            }
            surf.EndDraw()
        }
    }
}
