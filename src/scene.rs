//! The scene: snowfall, snow piles, snow and icicles on windows, fireplace, tree,
//! snowman, Santa and the keyboard lighting colours.
//! "Warm postcard" style: soft whites, warm reds and oranges, soft glows on the lights.

use crate::comp::Comp;
use crate::kb::Lamp;
use crate::pointer::{Pointer, Shape};
use crate::rng::Rng;
use crate::settings::Settings;
use crate::winscan::{self, WinRect};
use std::cell::Cell;
use std::f32::consts::PI;
use std::rc::Rc;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows_numerics::{Matrix3x2, Vector2};

// ---------- Colours ----------
const SNOW: u32 = 0xF6F9FD;
const SNOW_MID: u32 = 0xE4ECF5;
const SNOW_SHADE: u32 = 0xD0DCEA;
const SNOW_EDGE: u32 = 0x9FB3CA;
const RED: u32 = 0xC8323A;
const DEEP_RED: u32 = 0xB52B30;
const GOLD: u32 = 0xE1B84C;
const GREEN: u32 = 0x2F6B45;
const GREEN_DARK: u32 = 0x24563A;
const WOOD: u32 = 0x5C3523;
const BRICK: u32 = 0x9A4030;
const MORTAR: u32 = 0x7C3326;
const COAL: u32 = 0x2A2A30;
const ICE: u32 = 0xDCEAF8;

// glow colours (same as comp::GLOW_COLORS)
const G_WARM: u32 = 0xFF9A3C;
const G_RED: u32 = 0xFF4A3A;
const G_GREEN: u32 = 0x6BE07A;
const G_GOLD: u32 = 0xFFD36B;
const G_BLUE: u32 = 0x7EC8FF;
const G_WHITE: u32 = 0xFFF4DC;
const G_FIRE: u32 = 0xFF6A1A;

/// Falling-flake colours for the "Pastel" snow colour, one per depth layer.
const PASTEL: [u32; 5] = [0xFFC8D8, 0xC9F2DC, 0xCFE3FF, 0xFFF0B8, 0xE2D4FF];

/// Multiplies two colours channel by channel (white leaves `c` unchanged).
fn mul_rgb(c: u32, t: u32) -> u32 {
    if t == 0xFFFFFF {
        return c;
    }
    let ch = |sh: u32| (((c >> sh) & 255) * ((t >> sh) & 255) / 255) << sh;
    ch(16) | ch(8) | ch(0)
}

/// Bulb colours: (body, glow)
const BULBS: [(u32, u32); 4] = [(0xE8473B, G_RED), (0xF4C24E, G_GOLD), (0x5DBB67, G_GREEN), (0x6FB4EA, G_BLUE)];

#[inline]
fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

fn hex(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c >> 16) & 255) as f32 / 255.0,
        g: ((c >> 8) & 255) as f32 / 255.0,
        b: (c & 255) as f32 / 255.0,
        a: a.clamp(0.0, 1.0),
    }
}

fn aff(a: f32, b: f32, c: f32, d: f32, tx: f32, ty: f32) -> Matrix3x2 {
    Matrix3x2 { M11: a, M12: b, M21: c, M22: d, M31: tx, M32: ty }
}

fn hash(k: f32) -> f32 {
    ((k * 12.9898).sin() * 43758.547).fract().abs()
}

fn fire_level(t: f32, ph: f32) -> f32 {
    (0.62 + 0.22 * (t * 7.3 + ph).sin() + 0.10 * (t * 13.1 + ph * 2.1).sin() + 0.06 * (t * 2.3 + ph * 0.7).sin())
        .clamp(0.15, 1.0)
}

// ---------- Drawing helper ----------
pub struct Painter<'a> {
    ctx: &'a ID2D1DeviceContext,
    brush: &'a ID2D1SolidColorBrush,
    factory: &'a ID2D1Factory1,
    glows: &'a [(u32, ID2D1RadialGradientBrush)],
    amul: Cell<f32>,
    /// every colour is multiplied by this (the snow colour setting); white leaves it unchanged
    tint: Cell<u32>,
    ox: f32,
    oy: f32,
}

impl<'a> Painter<'a> {
    pub fn new(
        ctx: &'a ID2D1DeviceContext,
        brush: &'a ID2D1SolidColorBrush,
        factory: &'a ID2D1Factory1,
        glows: &'a [(u32, ID2D1RadialGradientBrush)],
        ox: f32,
        oy: f32,
    ) -> Self {
        Painter { ctx, brush, factory, glows, amul: Cell::new(1.0), tint: Cell::new(0xFFFFFF), ox, oy }
    }
    fn set_tint(&self, c: u32) {
        self.tint.set(c);
    }
    fn col(&self, c: u32, a: f32) {
        let col = hex(mul_rgb(c, self.tint.get()), a * self.amul.get());
        unsafe { self.brush.SetColor(&col) }
    }
    fn circle(&self, x: f32, y: f32, r: f32, c: u32, a: f32) {
        self.ellipse(x, y, r, r, c, a)
    }
    fn ellipse(&self, x: f32, y: f32, rx: f32, ry: f32, c: u32, a: f32) {
        self.col(c, a);
        unsafe { self.ctx.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: rx, radiusY: ry }, self.brush) }
    }
    fn rect(&self, l: f32, t: f32, r: f32, b: f32, c: u32, a: f32) {
        self.col(c, a);
        unsafe {
            self.ctx.FillRectangle(
                &D2D_RECT_F { left: l.min(r), top: t.min(b), right: l.max(r), bottom: t.max(b) },
                self.brush,
            )
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn rrect(&self, l: f32, t: f32, r: f32, b: f32, rad: f32, c: u32, a: f32) {
        self.col(c, a);
        unsafe {
            self.ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F { left: l.min(r), top: t.min(b), right: l.max(r), bottom: t.max(b) },
                    radiusX: rad,
                    radiusY: rad,
                },
                self.brush,
            )
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: u32, a: f32) {
        self.col(c, a);
        unsafe { self.ctx.DrawLine(v(x0, y0), v(x1, y1), self.brush, w, None) }
    }
    fn path(&self, c: u32, a: f32, f: impl FnOnce(&Sk)) {
        unsafe {
            let Ok(g) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = g.Open() else { return };
            f(&Sk(&sink));
            if sink.Close().is_ok() {
                self.col(c, a);
                self.ctx.FillGeometry(&g, self.brush, None);
            }
        }
    }
    /// Soft halo of light (radial gradient)
    fn glow(&self, x: f32, y: f32, rx: f32, ry: f32, c: u32, a: f32) {
        let a = a * self.amul.get();
        if a <= 0.01 {
            return;
        }
        let b = self.glows.iter().find(|(k, _)| *k == c).or(self.glows.first());
        if let Some((_, b)) = b {
            unsafe {
                b.SetCenter(v(x, y));
                b.SetRadiusX(rx);
                b.SetRadiusY(ry);
                b.SetOpacity(a.min(1.0));
                self.ctx.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: rx, radiusY: ry }, b);
            }
        }
    }
    fn tf(&self, m: Matrix3x2) {
        let m = Matrix3x2 { M31: m.M31 + self.ox, M32: m.M32 + self.oy, ..m };
        unsafe { self.ctx.SetTransform(&m) }
    }
    /// Local frame with y up: screen = (fx + k*x, fy - k*y)
    fn frame(&self, k: f32, fx: f32, fy: f32) {
        self.tf(aff(k, 0.0, 0.0, -k, fx, fy));
    }
    /// Same frame, rotated around (cx, cy)
    fn frame_rot(&self, k: f32, fx: f32, fy: f32, deg: f32, cx: f32, cy: f32) {
        let a = deg * PI / 180.0;
        let (c, sn) = (a.cos(), a.sin());
        self.tf(aff(k * c, -k * sn, -k * sn, -k * c, fx + k * cx, fy - k * cy));
    }
}

/// Path building shortcuts
struct Sk<'a>(&'a ID2D1GeometrySink);
impl Sk<'_> {
    fn begin(&self, x: f32, y: f32) {
        unsafe { self.0.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED) }
    }
    fn to(&self, x: f32, y: f32) {
        unsafe { self.0.AddLine(v(x, y)) }
    }
    fn bez(&self, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32) {
        unsafe { self.0.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(x2, y2), point3: v(x3, y3) }) }
    }
    fn quad(&self, x1: f32, y1: f32, x2: f32, y2: f32) {
        unsafe { self.0.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(x2, y2) }) }
    }
    fn end(&self) {
        unsafe { self.0.EndFigure(D2D1_FIGURE_END_CLOSED) }
    }
    /// A smooth ridge through `top`, closed back along the `bottom` points (right to left).
    fn smooth_band(&self, top: &[(f32, f32)], bottom: &[(f32, f32)]) {
        if top.len() < 2 {
            return;
        }
        self.begin(top[0].0, top[0].1);
        for i in 0..top.len() - 1 {
            let (x0, y0) = top[i];
            let (x1, y1) = top[i + 1];
            self.quad(x0, y0, (x0 + x1) * 0.5, (y0 + y1) * 0.5);
        }
        let last = top[top.len() - 1];
        self.to(last.0, last.1);
        for &(x, y) in bottom {
            self.to(x, y);
        }
        self.end();
    }
    /// A smooth ridge through the points, closed along the `base` line below.
    fn smooth_fill(&self, pts: &[(f32, f32)], base: f32) {
        if pts.len() < 2 {
            return;
        }
        self.begin(pts[0].0, base);
        self.to(pts[0].0, pts[0].1);
        for i in 0..pts.len() - 1 {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[i + 1];
            self.quad(x0, y0, (x0 + x1) * 0.5, (y0 + y1) * 0.5);
        }
        let last = pts[pts.len() - 1];
        self.to(last.0, last.1);
        self.to(last.0, base);
        self.end();
    }
}

// ---------- Scene data ----------
struct Sprite {
    surf: IDCompositionSurface,
    half: f32,
}

struct Flake {
    x: f32,
    y: f32,
    vy: f32,
    ph: f32,
    sw: f32,
    fr: f32,
    b: usize,
    /// half the size of its sprite (round and crystal sprites differ)
    half: f32,
    vis: IDCompositionVisual2,
}

struct Clump {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    vis: IDCompositionVisual2,
}

struct Dust {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
    vis: IDCompositionVisual3,
}

struct P {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
    r: f32,
    c: u32,
}

/// Snow dust and click puffs around the mouse pointer.
struct Puff {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    g: f32,
    drag: f32,
    life: f32,
    max: f32,
    half: f32,
    vis: IDCompositionVisual3,
}

/// Snow resting on the mouse pointer.
struct PtrCap {
    /// how much snow, 0 to 1
    amt: f32,
    /// the amount the picture was last drawn with
    drawn: f32,
    shape: Option<Rc<Shape>>,
    id: isize,
    /// where the pointer rests, and for how long
    rest: (f32, f32),
    still: f32,
    vis: IDCompositionVisual3,
    surf: Option<IDCompositionSurface>,
    surf_sz: (u32, u32),
    /// top left of the picture, relative to the pointer's hotspot
    org: (f32, f32),
    /// flakes that landed on the pointer since start (for the status file)
    landed: u32,
}

/// What the falling snow needs to know to land on the pointer.
struct Catch {
    sh: Rc<Shape>,
    cx: f32,
    cy: f32,
    /// snow thickness over each column
    th: Vec<f32>,
    /// y of the pointer's highest point
    top_y: f32,
    /// where flakes are steered to, how far around it, and the pointer's left and right ends
    tx: f32,
    spread: f32,
    lo: f32,
    hi: f32,
    full: bool,
}

struct Spark {
    x: f32,
    depth: f32,
    ph: f32,
    fr: f32,
}

struct Cap {
    id: isize,
    l: f32,
    t: f32,
    w: f32,
    h: Vec<f32>,
    /// visible parts (x relative to the window)
    ivs: Vec<(f32, f32)>,
    vis: IDCompositionVisual2,
    surf: Option<IDCompositionSurface>,
    surf_w: u32,
    dirty: bool,
    since: f32,
    seen: bool,
    /// icicles: (x, length, width)
    ice: Vec<(f32, f32, f32)>,
}

struct Santa {
    t: f32,
    dur: f32,
    dir: f32,
    y0: f32,
    ph: f32,
    dust_acc: f32,
}

pub struct Scene {
    /// The main display shows the decorations, Santa and the keyboard effect;
    /// other displays only get snow.
    primary: bool,
    w: f32,
    h: f32,
    s: f32,
    ox: i32,
    oy: i32,
    st: Settings,
    rng: Rng,
    t: f32,

    far: IDCompositionVisual3,
    capsv: IDCompositionVisual3,
    santav: IDCompositionVisual3,
    dustv: IDCompositionVisual2,
    decov: IDCompositionVisual3,
    snowv: IDCompositionVisual3,
    pilev: IDCompositionVisual3,
    near: IDCompositionVisual3,
    /// frost in the top corners: (visual, surface), drawn once
    frost: Vec<(IDCompositionVisual3, IDCompositionSurface)>,
    frost_a: f32,
    frost_a_set: f32,

    sprites: Vec<Sprite>,
    crystals: Vec<Sprite>,
    clump_sp: Option<Sprite>,
    dust_sp: Vec<Sprite>,
    flakes: Vec<Flake>,
    clumps: Vec<Clump>,
    dust: Vec<Dust>,

    cw: f32,
    prof: Vec<f32>,
    dep: Vec<f32>,
    gmax: Vec<f32>,
    pile_surf: Option<IDCompositionSurface>,
    pile_sz: (u32, u32),
    band_h: f32,
    pile_t: f32,
    sparks: Vec<Spark>,

    caps: Vec<Cap>,
    scan_t: f32,

    deco_surf: Option<IDCompositionSurface>,
    deco_sz: (u32, u32),
    deco_pos: (f32, f32),
    fire_x: f32,
    tree_x: f32,
    snow_surf: Option<IDCompositionSurface>,
    snow_sz: (u32, u32),
    snow_pos: (f32, f32),
    snow_t: f32,

    santa: Option<Santa>,
    santa_surf: Option<IDCompositionSurface>,
    santa_sz: (u32, u32),
    santa_wait: f32,

    embers: Vec<P>,
    gust_wait: f32,
    gust_t: f32,
    gust_amp: f32,
    deco_a: f32,
    pile_a: f32,
    deco_a_set: f32,
    pile_a_set: f32,
    blink_wait: f32,
    blink: f32,
    wave_wait: f32,
    wave: f32,
    ember_acc: f32,
    motion: f32,
    snow_changed: bool,
    /// snow swept off the taskbar pile by the mouse; it fills up again over time
    swept: Vec<f32>,
    last_cursor: Option<(f32, f32)>,

    /// on top of everything: snow on the pointer, its dust trail and click puffs
    ptrv: IDCompositionVisual3,
    pcap: PtrCap,
    powder_sp: Vec<Sprite>,
    puffs: Vec<Puff>,
}

const M: f32 = 22.0; // room for glows around the decorations (units)

impl Scene {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        comp: &Comp,
        w: f32,
        h: f32,
        s: f32,
        ox: i32,
        oy: i32,
        st: Settings,
        seed: u64,
        primary: bool,
    ) -> windows::core::Result<Self> {
        let st = mask(st, primary);
        let mk = || comp.visual();
        let mk3 = || comp.visual3();
        let far = mk3()?;
        let capsv = mk3()?;
        let santav = mk3()?;
        let dustv = mk()?;
        let decov = mk3()?;
        let snowv = mk3()?;
        let pilev = mk3()?;
        let near = mk3()?;
        let ptrv = mk3()?;
        let capv = mk3()?;
        unsafe {
            for vis in [&far, &capsv] {
                comp.root.AddVisual(vis, true, None::<&IDCompositionVisual>)?;
            }
            comp.root.AddVisual(&santav, true, None::<&IDCompositionVisual>)?;
            comp.root.AddVisual(&dustv, true, None::<&IDCompositionVisual>)?;
            comp.root.AddVisual(&decov, true, None::<&IDCompositionVisual>)?;
            comp.root.AddVisual(&snowv, true, None::<&IDCompositionVisual>)?;
            comp.root.AddVisual(&pilev, true, None::<&IDCompositionVisual>)?;
            comp.root.AddVisual(&near, true, None::<&IDCompositionVisual>)?;
            comp.root.AddVisual(&ptrv, true, None::<&IDCompositionVisual>)?;
            ptrv.AddVisual(&capv, true, None::<&IDCompositionVisual>)?;
            capv.SetVisible(false)?;
            santav.SetVisible(false)?;
        }
        let mut sc = Scene {
            primary,
            w,
            h,
            s,
            ox,
            oy,
            st,
            rng: Rng::new(seed),
            t: 0.0,
            far,
            capsv,
            santav,
            dustv,
            decov,
            snowv,
            pilev,
            near,
            frost: Vec::new(),
            frost_a: 1.0,
            frost_a_set: -1.0,
            sprites: Vec::new(),
            crystals: Vec::new(),
            clump_sp: None,
            dust_sp: Vec::new(),
            flakes: Vec::new(),
            clumps: Vec::new(),
            dust: Vec::new(),
            cw: (5.0 * s).max(4.0),
            prof: Vec::new(),
            dep: Vec::new(),
            gmax: Vec::new(),
            pile_surf: None,
            pile_sz: (0, 0),
            band_h: 0.0,
            pile_t: 0.0,
            sparks: Vec::new(),
            caps: Vec::new(),
            scan_t: 0.0,
            deco_surf: None,
            deco_sz: (0, 0),
            deco_pos: (0.0, 0.0),
            fire_x: 0.0,
            tree_x: 0.0,
            snow_surf: None,
            snow_sz: (0, 0),
            snow_pos: (0.0, 0.0),
            snow_t: 0.0,
            santa: None,
            santa_surf: None,
            santa_sz: (0, 0),
            santa_wait: 18.0,
            embers: Vec::new(),
            gust_wait: 40.0,
            gust_t: -1.0,
            gust_amp: 0.0,
            deco_a: 1.0,
            pile_a: 1.0,
            deco_a_set: -1.0,
            pile_a_set: -1.0,
            blink_wait: 3.0,
            blink: 0.0,
            wave_wait: 25.0,
            wave: -1.0,
            ember_acc: 0.0,
            motion: 0.0,
            snow_changed: false,
            swept: Vec::new(),
            last_cursor: None,
            ptrv,
            pcap: PtrCap {
                amt: 0.0,
                drawn: 0.0,
                shape: None,
                id: 0,
                rest: (-1e6, -1e6),
                still: 0.0,
                vis: capv,
                surf: None,
                surf_sz: (0, 0),
                org: (0.0, 0.0),
                landed: 0,
            },
            powder_sp: Vec::new(),
            puffs: Vec::new(),
        };
        sc.rebuild_all(comp);
        sc.apply_opacity();
        Ok(sc)
    }

    // ---------- Measures ----------
    fn ds(&self) -> f32 {
        self.s * [0.8, 1.0, 1.25][self.st.deco_size as usize]
    }
    fn pmax(&self) -> f32 {
        [9.0, 15.0, 22.0, 30.0][self.st.pile_max as usize] * self.s
    }
    /// How much snow one landing flake adds (the "piles up" setting).
    fn pile_rate(&self) -> f32 {
        [0.4, 1.0, 2.5, 6.0][self.st.pile_speed as usize]
    }
    fn cmax(&self) -> f32 {
        [5.0, 8.0, 12.0, 16.0][self.st.pile_max as usize] * self.s
    }
    fn wind_mul(&self) -> f32 {
        [0.35, 1.0, 2.0][self.st.wind as usize]
    }
    fn fire_origin(&self) -> f32 {
        self.deco_pos.0 + self.fire_x * self.ds()
    }
    fn tree_origin(&self) -> f32 {
        self.deco_pos.0 + self.tree_x * self.ds()
    }
    fn snowman_cx(&self) -> f32 {
        let ds = self.ds();
        if self.st.side == 0 {
            self.w - 78.0 * ds
        } else {
            78.0 * ds
        }
    }

    /// For the status file: the pointer's image size (None if it couldn't be read), the snow on it
    /// (0 to 1) and how many flakes have landed on it.
    pub fn pointer_stats(&self) -> (Option<(usize, f32)>, f32, u32) {
        let shape = self.pcap.shape.as_ref().map(|sh| (sh.top.len(), sh.h));
        (shape, self.pcap.amt, self.pcap.landed)
    }

    pub fn is_moving(&self) -> bool {
        self.motion > 0.0
    }

    /// For the status file: (flakes, windows with snow, visible snow parts, tallest window snow in px,
    /// average fresh snow and average height of the taskbar pile in px)
    pub fn stats(&self) -> (usize, usize, usize, f32, f32, f32) {
        let segs: usize = self.caps.iter().map(|c| c.ivs.len()).sum();
        let mx = self.caps.iter().flat_map(|c| c.h.iter()).fold(0.0f32, |a, &b| a.max(b));
        let n = self.dep.len().max(1) as f32;
        let fresh = self.dep.iter().sum::<f32>() / n;
        let pile = (0..self.prof.len()).map(|i| self.ground_h(i)).sum::<f32>() / n;
        (self.flakes.len(), self.caps.len(), segs, mx, fresh, pile)
    }

    // ---------- Setup ----------
    fn rebuild_all(&mut self, comp: &Comp) {
        self.build_sprites(comp);
        self.build_flakes(comp);
        self.layout_deco(comp);
        self.init_ground(comp);
        self.clear_caps();
        self.layout_frost(comp);
    }

    /// How see-through the snow is (the "transparency" setting).
    fn snow_alpha(&self) -> f32 {
        [1.0, 0.8, 0.6, 0.4][self.st.snow_opacity as usize]
    }

    /// Colour multiplier for the snow on the ground and on windows.
    fn snow_tint(&self) -> u32 {
        [0xFFFFFF, 0xD3E6FF, 0xFFEFD6, 0xFFFFFF][self.st.snow_color as usize]
    }

    fn apply_opacity(&mut self) {
        let a = self.snow_alpha();
        unsafe {
            let _ = self.far.SetOpacity2(a);
            let _ = self.near.SetOpacity2(a);
            let _ = self.capsv.SetOpacity2(a);
            let _ = self.ptrv.SetOpacity2(a);
        }
        self.pile_a_set = -1.0; // the pile combines it with the hover fade
    }

    /// Frost on the glass in the two top corners. Drawn once; costs nothing per frame.
    fn layout_frost(&mut self, comp: &Comp) {
        unsafe {
            for (v, _) in self.frost.drain(..) {
                let _ = comp.root.RemoveVisual(&v);
            }
        }
        if !self.st.frost {
            return;
        }
        let s = self.s;
        let glow = self.st.glow;
        let size = (300.0 * s).min(self.w / 2.0).min(self.h / 2.0).round().max(1.0);
        for (right, seed) in [(false, 0x0F20_57A1u64), (true, 0x0F20_57B2u64)] {
            let (Ok(v), Ok(sf)) = (comp.visual3(), comp.surface(size as u32, size as u32)) else { continue };
            let _ = comp.draw(&sf, |p| {
                if right {
                    p.tf(aff(-1.0, 0.0, 0.0, 1.0, size, 0.0)); // mirrored for the right corner
                }
                draw_frost(p, size, s, seed, glow);
            });
            unsafe {
                let _ = v.SetContent(&sf);
                let _ = v.SetOffsetX2(if right { self.w - size } else { 0.0 });
                let _ = v.SetOffsetY2(0.0);
                let _ = comp.root.AddVisual(&v, true, None::<&IDCompositionVisual>);
                // on top
            }
            self.frost.push((v, sf));
        }
        self.frost_a_set = -1.0;
    }

    pub fn resize(&mut self, comp: &Comp, w: f32, h: f32, s: f32, ox: i32, oy: i32) {
        let saved = if self.st.save_snow { Some(self.dep.clone()) } else { None };
        self.w = w;
        self.h = h;
        self.s = s;
        self.ox = ox;
        self.oy = oy;
        self.cw = (5.0 * s).max(4.0);
        self.forget_cursor();
        self.rebuild_all(comp);
        if let Some(d) = saved {
            if d.len() == self.dep.len() {
                self.dep = d;
                self.clamp_ground();
            }
        }
    }

    /// Settings changed: rebuild only the parts they affect.
    pub fn apply(&mut self, comp: &Comp, n: Settings) {
        let n = mask(n, self.primary);
        let o = self.st;
        self.st = n;
        if o.flake_size != n.flake_size
            || o.glow != n.glow
            || o.snow_color != n.snow_color
            || o.flake_shape != n.flake_shape
        {
            self.build_sprites(comp);
            self.build_flakes(comp);
        } else if o.density != n.density {
            self.build_flakes(comp);
        }
        if o.deco_size != n.deco_size
            || o.side != n.side
            || o.fireplace != n.fireplace
            || o.tree != n.tree
            || o.snowman != n.snowman
        {
            self.layout_deco(comp);
            self.make_gmax();
            self.clamp_ground();
            self.pile_t = 0.0;
        }
        if o.pile_max != n.pile_max {
            let keep = self.dep.clone();
            self.init_ground(comp);
            if keep.len() == self.dep.len() {
                self.dep = keep;
            }
            self.clamp_ground();
            self.clear_caps();
        }
        if o.ground != n.ground {
            unsafe {
                let _ = self.pilev.SetVisible(n.ground);
            }
        }
        if o.caps != n.caps && !n.caps {
            self.clear_caps();
        }
        if o.santa != n.santa {
            self.santa_wait = self.santa_wait.min(self.santa_interval());
        }
        if o.snow_color != n.snow_color {
            // redraw the snow on the ground, on windows and on the pointer in the new colour
            self.pile_t = 0.0;
            self.pcap.drawn = -1.0;
            for c in &mut self.caps {
                c.dirty = true;
            }
        }
        if o.snow_opacity != n.snow_opacity {
            self.apply_opacity();
        }
        if o.frost != n.frost || (n.frost && o.glow != n.glow) {
            self.layout_frost(comp);
        }
    }

    fn build_sprites(&mut self, comp: &Comp) {
        let s = self.s;
        let mul = [0.75, 1.0, 1.35][self.st.flake_size as usize];
        let tint = self.snow_tint();
        let pastel = self.st.snow_color == 3;
        let color = |b: usize| if pastel { PASTEL[b % PASTEL.len()] } else { tint };
        let mut sprites = Vec::new();
        for b in 0..8 {
            let d = (b as f32 + 0.5) / 8.0;
            let r = (0.9 + 2.3 * d) * s * mul;
            let a = 0.45 + 0.5 * d;
            let c = color(b);
            let half = (r * 1.5 + 1.6 * s).ceil();
            let sz = (half * 2.0) as u32;
            if let Ok(surf) = comp.surface(sz, sz) {
                let _ = comp.draw(&surf, |p| {
                    p.circle(half + 0.6 * s, half + 0.8 * s, r, 0x5A6B80, a * 0.16);
                    if r > 2.4 * s {
                        p.circle(half, half, r * 1.45, c, a * 0.2);
                    }
                    p.circle(half, half, r, c, a);
                });
                sprites.push(Sprite { surf, half });
            }
        }
        self.sprites = sprites;
        // six-armed crystals, only built when they are used
        let mut crystals = Vec::new();
        if self.st.flake_shape != 0 {
            for b in 0..8 {
                let d = (b as f32 + 0.5) / 8.0;
                let rc = (0.9 + 2.3 * d) * s * mul * 2.2;
                let a = 0.5 + 0.5 * d;
                let c = color(b);
                let half = (rc + 2.0 * s).ceil();
                let sz = (half * 2.0) as u32;
                let Ok(surf) = comp.surface(sz, sz) else { continue };
                let w = (rc * 0.13).max(0.75 * s);
                let rot = b as f32 * 0.37;
                let _ = comp.draw(&surf, |p| {
                    for (off, col, alpha) in [(0.7 * s, 0x5A6B80, a * 0.14), (0.0, c, a)] {
                        let (cx, cy) = (half + off, half + off);
                        for k in 0..6 {
                            let ang = rot + k as f32 * PI / 3.0;
                            let (dx, dy) = (ang.cos(), ang.sin());
                            p.line(cx, cy, cx + dx * rc, cy + dy * rc, w, col, alpha);
                            if rc > 3.5 * s {
                                let (bx, by) = (cx + dx * rc * 0.55, cy + dy * rc * 0.55);
                                for side in [-1.0f32, 1.0] {
                                    let ba = ang + side * PI / 4.0;
                                    let l = rc * 0.32;
                                    p.line(bx, by, bx + ba.cos() * l, by + ba.sin() * l, w * 0.8, col, alpha);
                                }
                            }
                        }
                    }
                    p.circle(half, half, w * 0.9, c, a);
                });
                crystals.push(Sprite { surf, half });
            }
        }
        self.crystals = crystals;
        let r = 2.2 * s * mul;
        let half = (r * 1.4 + 1.6 * s).ceil();
        self.clump_sp = comp.surface((half * 2.0) as u32, (half * 2.0) as u32).ok().map(|surf| {
            let _ = comp.draw(&surf, |p| {
                p.circle(half + 0.6 * s, half + 0.8 * s, r, 0x5A6B80, 0.18);
                p.circle(half, half, r, tint, 0.97);
            });
            Sprite { surf, half }
        });
        // snow dust around the pointer, three sizes
        self.powder_sp = [0.85f32, 1.2, 1.65]
            .iter()
            .enumerate()
            .filter_map(|(i, &k)| {
                let r = k * s * mul;
                let c = color(i * 2 + 1);
                let half = (r * 2.2 + s).ceil();
                let surf = comp.surface((half * 2.0) as u32, (half * 2.0) as u32).ok()?;
                let _ = comp.draw(&surf, |p| {
                    p.circle(half + 0.4 * s, half + 0.5 * s, r, 0x5A6B80, 0.14);
                    p.circle(half, half, r * 1.9, c, 0.14);
                    p.circle(half, half, r, c, 0.95);
                });
                Some(Sprite { surf, half })
            })
            .collect();
        let glow = self.st.glow;
        self.dust_sp = [(0xFFFFFF, G_WHITE), (0xF2D78A, G_GOLD)]
            .iter()
            .filter_map(|&(c, g)| {
                let r = 1.3 * s;
                let half = (5.0 * s).ceil();
                let surf = comp.surface((half * 2.0) as u32, (half * 2.0) as u32).ok()?;
                let _ = comp.draw(&surf, |p| {
                    if glow {
                        p.glow(half, half, half, half, g, 0.7);
                    }
                    p.circle(half, half, r, c, 1.0);
                });
                Some(Sprite { surf, half })
            })
            .collect();
    }

    fn target_count(&self) -> usize {
        let base = [0.0, 55.0, 115.0, 210.0, 340.0][self.st.density as usize];
        let area = (self.w / self.s) * (self.h / self.s) / (1707.0 * 1019.0);
        (base * area.clamp(0.4, 3.0)) as usize
    }

    fn build_flakes(&mut self, comp: &Comp) {
        unsafe {
            let _ = self.far.RemoveAllVisuals();
            let _ = self.near.RemoveAllVisuals();
        }
        self.flakes.clear();
        self.clumps.clear();
        if self.sprites.len() < 8 {
            return;
        }
        let n = self.target_count();
        for _ in 0..n {
            let d = self.rng.f().powf(0.9);
            let b = ((d * 8.0) as usize).min(7);
            let Ok(vis) = comp.visual() else { continue };
            let crystal = self.crystals.len() == 8
                && match self.st.flake_shape {
                    1 => true,
                    2 => self.rng.f() < 0.4,
                    _ => false,
                };
            let sp = if crystal { &self.crystals[b] } else { &self.sprites[b] };
            let half = sp.half;
            unsafe {
                let _ = vis.SetContent(&sp.surf);
                let parent = if b >= 4 { &self.near } else { &self.far };
                let _ = parent.AddVisual(&vis, true, None::<&IDCompositionVisual>);
            }
            let mut f = Flake { x: 0.0, y: 0.0, vy: 0.0, ph: 0.0, sw: 0.0, fr: 1.0, b, half, vis };
            Self::reset_flake(&mut self.rng, &mut f, self.w, self.h, self.s, self.st.density, true);
            self.flakes.push(f);
        }
    }

    fn reset_flake(rng: &mut Rng, f: &mut Flake, w: f32, h: f32, s: f32, density: u32, init: bool) {
        let d = (f.b as f32 + rng.f()) / 8.0;
        f.x = rng.range(-50.0 * s, w + 50.0 * s);
        f.y = if init { rng.range(-20.0 * s, h) } else { rng.range(-70.0 * s, -8.0 * s) };
        let storm = if density >= 4 { 1.3 } else { 1.0 };
        f.vy = (16.0 + d * 40.0) * s * rng.range(0.85, 1.15) * storm;
        f.ph = rng.range(0.0, 2.0 * PI);
        f.sw = (5.0 + d * 10.0) * s;
        f.fr = rng.range(0.5, 1.6);
    }

    // ---------- Decoration layout ----------
    fn layout_deco(&mut self, comp: &Comp) {
        let ds = self.ds();
        // units: fireplace -6..90, tree 0..44, 12 between them
        let (fire_x, tree_x) = if self.st.side == 0 { (M + 6.0, M + 108.0) } else { (M + 62.0, M) };
        self.fire_x = fire_x;
        self.tree_x = tree_x;
        let wu = M * 2.0 + 152.0;
        let hu = 108.0;
        let sw = (wu * ds).ceil() as u32;
        let sh = (hu * ds).ceil() as u32;
        let x = if self.st.side == 0 { 26.0 * ds - fire_x * ds } else { self.w - 110.0 * ds - fire_x * ds };
        self.deco_pos = (x, self.h - sh as f32);
        if (self.st.fireplace || self.st.tree) && (self.deco_surf.is_none() || self.deco_sz != (sw, sh)) {
            self.deco_surf = comp.surface(sw, sh).ok();
            self.deco_sz = (sw, sh);
            unsafe {
                if let Some(sf) = &self.deco_surf {
                    let _ = self.decov.SetContent(sf);
                }
            }
        }
        unsafe {
            let _ = self.decov.SetVisible(self.st.fireplace || self.st.tree);
            let _ = self.decov.SetOffsetX2(self.deco_pos.0);
            let _ = self.decov.SetOffsetY2(self.deco_pos.1);
        }
        // snowman
        let snw = (70.0 * ds).ceil() as u32;
        let snh = (92.0 * ds).ceil() as u32;
        let cx = self.snowman_cx();
        self.snow_pos = (cx - 35.0 * ds, self.h - snh as f32);
        if self.st.snowman && (self.snow_surf.is_none() || self.snow_sz != (snw, snh)) {
            self.snow_surf = comp.surface(snw, snh).ok();
            self.snow_sz = (snw, snh);
            unsafe {
                if let Some(sf) = &self.snow_surf {
                    let _ = self.snowv.SetContent(sf);
                }
            }
        }
        unsafe {
            let _ = self.snowv.SetVisible(self.st.snowman);
            let _ = self.snowv.SetOffsetX2(self.snow_pos.0);
            let _ = self.snowv.SetOffsetY2(self.snow_pos.1);
        }
    }

    // ---------- Snow pile above the taskbar ----------
    fn init_ground(&mut self, comp: &Comp) {
        let s = self.s;
        let pm = self.pmax();
        let n = (self.w / self.cw) as usize + 2;
        let mut rng = Rng::new(0x5EED_1234 ^ (self.w as u64));
        let (p1, p2, p3, p4) = (rng.range(0.0, 6.0), rng.range(0.0, 6.0), rng.range(0.0, 6.0), rng.range(0.0, 6.0));
        // wind-swept drifts (asymmetric ridges)
        let mut drifts = Vec::new();
        let count = ((self.w / s) / 220.0) as usize + 3;
        for _ in 0..count {
            drifts.push((
                rng.range(0.0, self.w),
                rng.range(30.0, 140.0) * s,
                rng.range(0.18, 0.45) * pm,
                if rng.f() < 0.5 { 1.0 } else { -1.0 },
            ));
        }
        self.prof = (0..n)
            .map(|i| {
                let x = i as f32 * self.cw;
                let xs = x / s;
                let mut g = pm * 0.40
                    + pm * 0.14 * (xs * 0.0042 + p1).sin()
                    + pm * 0.09 * (xs * 0.0123 + p2).sin()
                    + pm * 0.05 * (xs * 0.0310 + p3).sin()
                    + pm * 0.025 * (xs * 0.0870 + p4).sin();
                for &(cx, wd, hd, dir) in &drifts {
                    let d = (x - cx) / wd;
                    // steep on the lee side, gentle on the windward side
                    let k = if d * dir > 0.0 { d * 2.2 } else { d };
                    g += hd * (-k * k).exp();
                }
                g.clamp(pm * 0.2, pm * 0.9)
            })
            .collect();
        self.dep = vec![0.0; n];
        self.swept = vec![0.0; n];
        self.make_gmax();
        // sparkle points
        self.sparks = (0..((self.w / s) / 34.0) as usize)
            .map(|_| Spark {
                x: rng.range(0.0, self.w),
                depth: rng.range(0.15, 0.7),
                ph: rng.range(0.0, 2.0 * PI),
                fr: rng.range(0.25, 0.7),
            })
            .collect();
        // surface
        self.band_h = (pm + 16.0 * s).ceil();
        let sz = (self.w.ceil() as u32, self.band_h as u32);
        if self.pile_surf.is_none() || self.pile_sz != sz {
            self.pile_surf = comp.surface(sz.0, sz.1).ok();
            self.pile_sz = sz;
            unsafe {
                if let Some(sf) = &self.pile_surf {
                    let _ = self.pilev.SetContent(sf);
                }
            }
        }
        unsafe {
            let _ = self.pilev.SetOffsetX2(0.0);
            let _ = self.pilev.SetOffsetY2(self.h - self.band_h);
            let _ = self.pilev.SetVisible(self.st.ground);
        }
        self.pile_t = 0.0;
    }

    fn make_gmax(&mut self) {
        let ds = self.ds();
        let pm = self.pmax();
        let n = self.prof.len();
        let fo = self.fire_origin();
        let to = self.tree_origin();
        let sm = self.snowman_cx();
        self.gmax = (0..n)
            .map(|i| {
                let x = i as f32 * self.cw;
                let mut m = pm;
                if self.st.fireplace && x >= fo - 8.0 * ds && x <= fo + 92.0 * ds {
                    m = m.min(4.5 * ds); // keep the hearth stone visible
                }
                if self.st.tree && x >= to + 13.0 * ds && x <= to + 31.0 * ds {
                    m = m.min(7.0 * ds);
                }
                if self.st.snowman && (x - sm).abs() < 18.0 * ds {
                    m = m.max(13.0 * ds).min(pm.max(13.0 * ds));
                }
                m
            })
            .collect();
    }

    fn clamp_ground(&mut self) {
        for i in 0..self.dep.len().min(self.prof.len()) {
            let room = (self.gmax[i] - self.prof[i].min(self.gmax[i])).max(0.0);
            self.dep[i] = self.dep[i].clamp(0.0, room);
        }
        self.pile_t = 0.0;
    }

    fn ground_h(&self, i: usize) -> f32 {
        let swept = self.swept.get(i).copied().unwrap_or(0.0);
        (self.prof[i] + self.dep[i] - swept).clamp(0.0, self.gmax[i])
    }

    fn ground_at(&self, x: f32) -> f32 {
        if self.prof.is_empty() {
            return 0.0;
        }
        let i = ((x / self.cw).round() as isize).clamp(0, self.prof.len() as isize - 1) as usize;
        self.ground_h(i)
    }

    pub fn clear_snow(&mut self) {
        self.dep.iter_mut().for_each(|d| *d = 0.0);
        self.swept.iter_mut().for_each(|d| *d = 0.0);
        for c in &mut self.caps {
            c.h.iter_mut().for_each(|h| *h = 0.6 * self.s);
            c.dirty = true;
        }
        self.pile_t = 0.0;
        self.snow_changed = true;
    }

    pub fn snow_data(&self) -> (f32, f32, &[f32]) {
        (self.w, self.cw, &self.dep)
    }

    pub fn load_snow(&mut self, w: f32, cw: f32, dep: &[f32], melt_px: f32) {
        if (w - self.w).abs() < 1.0 && (cw - self.cw).abs() < 0.01 && dep.len() == self.dep.len() {
            for (d, &s) in self.dep.iter_mut().zip(dep.iter()) {
                *d = (s - melt_px).max(0.0);
            }
            self.clamp_ground();
        }
    }

    /// Did anything change that should be saved? (clears the flag)
    pub fn take_changed(&mut self) -> bool {
        std::mem::replace(&mut self.snow_changed, false)
    }

    // ---------- Snow on windows ----------
    fn clear_caps(&mut self) {
        unsafe {
            let _ = self.capsv.RemoveAllVisuals();
        }
        self.caps.clear();
    }

    fn rescan(&mut self, comp: &Comp, own: windows::Win32::Foundation::HWND) {
        let s = self.s;
        let wins: Vec<WinRect> = winscan::scan(own, self.ox, self.oy, 160.0 * s, 100.0 * s);
        for c in &mut self.caps {
            c.seen = false;
        }
        let cmax = self.cmax();
        for (i, w) in wins.iter().enumerate() {
            if w.maximized || w.t < 6.0 * s || w.t > self.h - 40.0 * s || w.r < 0.0 || w.l > self.w {
                continue;
            }
            let width = w.r - w.l;
            // remove the parts covered by windows above
            let mut ivs: Vec<(f32, f32)> = vec![(w.l.max(0.0), w.r.min(self.w))];
            for o in &wins[..i] {
                if o.t <= w.t + 2.0 && o.b > w.t - cmax - 3.0 * s {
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
            let ivs: Vec<(f32, f32)> =
                ivs.into_iter().filter(|(a, b)| b - a > 6.0 * s).map(|(a, b)| (a - w.l, b - w.l)).collect();
            let idx = match self.caps.iter().position(|c| c.id == w.id) {
                Some(k) => k,
                None => {
                    let Ok(vis) = comp.visual() else { continue };
                    unsafe {
                        let _ = self.capsv.AddVisual(&vis, true, None::<&IDCompositionVisual>);
                    }
                    let n = (width / self.cw) as usize + 1;
                    let mut h = vec![0.0f32; n];
                    for (j, hv) in h.iter_mut().enumerate() {
                        *hv = 1.2 * s + 0.5 * s * ((j as f32) * 0.7).sin();
                    }
                    taper(&mut h, cmax);
                    let mut r = Rng::new(w.id as u64 ^ 0x9E37_79B9);
                    let mut ice = Vec::new();
                    let mut x = r.range(16.0, 60.0) * s;
                    while x < width - 150.0 * s {
                        ice.push((x, r.range(4.0, 10.0) * s, r.range(1.6, 2.8) * s));
                        x += r.range(40.0, 120.0) * s;
                    }
                    self.caps.push(Cap {
                        id: w.id,
                        l: w.l,
                        t: w.t,
                        w: width,
                        h,
                        ivs: Vec::new(),
                        vis,
                        surf: None,
                        surf_w: 0,
                        dirty: true,
                        since: 1.0,
                        seen: true,
                        ice,
                    });
                    self.caps.len() - 1
                }
            };
            let c = &mut self.caps[idx];
            c.seen = true;
            if c.ivs != ivs {
                c.ivs = ivs;
                c.dirty = true;
            }
        }
        // snow of closed or minimized windows disappears
        let capsv = &self.capsv;
        self.caps.retain(|c| {
            if !c.seen {
                unsafe {
                    let _ = capsv.RemoveVisual(&c.vis);
                }
            }
            c.seen
        });
    }

    /// Read window positions every frame so the snow moves smoothly with its window.
    fn track_caps(&mut self, comp: &Comp, dt: f32) {
        let s = self.s;
        let cmax = self.cmax();
        let above = cmax + 3.0 * s;
        let mut spawn: Vec<(f32, f32, f32, f32)> = Vec::new();
        for c in &mut self.caps {
            if let Some((l, t, r, _)) = winscan::rect_of(c.id, self.ox, self.oy) {
                let (dx, dy) = (l - c.l, t - c.t);
                let moved = (dx * dx + dy * dy).sqrt();
                if moved > 0.4 {
                    self.motion = 0.7;
                    let speed = moved / dt.max(0.001);
                    let thr = 450.0 * s;
                    if speed > thr {
                        // fast drag: the snow shakes off
                        let f = (((speed - thr) / (2600.0 * s)).min(1.0) * (dt * 7.0).min(1.0)).min(0.6);
                        let (vx, vy) = (dx / dt.max(0.001), dy / dt.max(0.001));
                        for (j, hv) in c.h.iter_mut().enumerate() {
                            let lost = *hv * f;
                            if lost > 0.7 * s && j % 3 == 0 && spawn.len() < 14 {
                                spawn.push((l + j as f32 * self.cw, t - *hv * 0.5, vx * 0.25, vy * 0.25));
                            }
                            *hv -= lost;
                        }
                        c.dirty = true;
                    }
                    c.l = l;
                    c.t = t;
                }
                let width = r - l;
                if (c.w - width).abs() > 1.0 {
                    let n = (width / self.cw) as usize + 1;
                    let old = std::mem::take(&mut c.h);
                    c.h = (0..n)
                        .map(|j| {
                            let src = (j as f32 / n.max(1) as f32 * old.len() as f32) as usize;
                            old.get(src).copied().unwrap_or(1.0 * s)
                        })
                        .collect();
                    taper(&mut c.h, cmax);
                    c.w = width;
                    c.dirty = true;
                    self.motion = 0.7;
                }
            }
            unsafe {
                let _ = c.vis.SetOffsetX2(c.l);
                let _ = c.vis.SetOffsetY2(c.t - above);
            }
        }
        for (x, y, vx, vy) in spawn {
            let jx = self.rng.range(-30.0, 30.0) * s;
            let jy = self.rng.range(20.0, 60.0) * s;
            self.spawn_clump(comp, x, y, vx + jx, vy.max(0.0) + jy);
        }
    }

    /// A quick, mostly sideways swipe of the mouse through the snow pushes it off (the "sweep"
    /// setting). Moving down to the taskbar doesn't sweep.
    /// The layer was hidden or paused: the next cursor position starts fresh instead of
    /// counting as a swipe from wherever the cursor was before.
    pub fn forget_cursor(&mut self) {
        self.last_cursor = None;
        self.drop_pointer_snow();
    }

    fn sweep(&mut self, comp: &Comp, dt: f32, cx: f32, cy: f32) {
        let Some((px, py)) = self.last_cursor.replace((cx, cy)) else { return };
        if !self.st.sweep || dt <= 0.0 || dt >= 0.09 {
            return;
        }
        let s = self.s;
        let (dx, dy) = (cx - px, cy - py);
        let vx = dx / dt;
        // a jump this long in one frame is a touch or pen tap, or a programmatic move: not a swipe
        if dx.hypot(dy) > 400.0 * s {
            return;
        }
        if vx.abs() < 600.0 * s || dx.abs() < dy.abs() * 1.5 {
            return;
        }
        let power = ((vx.abs() - 600.0 * s) / (1800.0 * s)).clamp(0.25, 1.0);
        let brush = 12.0 * s;
        let (xa, xb) = (px.min(cx), px.max(cx));
        let y_at = |x: f32| py + (x.clamp(xa, xb) - px) / dx * dy;
        let mut thrown: Vec<(f32, f32)> = Vec::new();

        // taskbar pile
        if self.st.ground && !self.prof.is_empty() && xb + brush >= 0.0 && xa - brush <= self.w {
            let n = self.prof.len();
            let i0 = ((xa - brush) / self.cw).floor().max(0.0) as usize;
            let i1 = (((xb + brush) / self.cw).ceil().max(0.0) as usize).min(n - 1);
            for i in i0..=i1 {
                let x = i as f32 * self.cw;
                let y = y_at(x);
                let g = self.ground_h(i);
                let top = self.h - g;
                let depth = y + brush - top; // how far the brush reaches into the snow
                if depth <= 0.0 || y > self.h + brush {
                    continue;
                }
                let take = depth.min(g) * power;
                if take > 0.05 * s {
                    // snow above the height limit (next to the fireplace and tree) isn't drawn:
                    // skip past it so the sweep shows right away
                    let hidden = (self.prof[i] + self.dep[i] - self.gmax[i]).max(0.0);
                    self.swept[i] = (self.swept[i].max(hidden) + take).min(self.prof[i] + self.dep[i]);
                    if i % 3 == 0 {
                        thrown.push((x, top));
                    }
                }
            }
        }

        // tops of windows
        let cw = self.cw;
        for c in &mut self.caps {
            if xb + brush < c.l || xa - brush > c.l + c.w || c.h.is_empty() {
                continue;
            }
            let j0 = ((xa - brush - c.l) / cw).floor().max(0.0) as usize;
            let j1 = (((xb + brush - c.l) / cw).ceil().max(0.0) as usize).min(c.h.len() - 1);
            for j in j0..=j1 {
                let lx = j as f32 * cw;
                if !c.ivs.iter().any(|&(a, b)| lx >= a && lx <= b) {
                    continue;
                }
                let y = y_at(c.l + lx);
                let top = c.t - c.h[j];
                let depth = y + brush - top;
                if depth <= 0.0 || y > c.t + brush {
                    continue;
                }
                let take = depth.min(c.h[j]) * power;
                if take > 0.05 * s {
                    c.h[j] = (c.h[j] - take).max(0.5 * s);
                    c.dirty = true;
                    if j % 3 == 0 {
                        thrown.push((c.l + lx, top));
                    }
                }
            }
        }

        if thrown.is_empty() {
            return;
        }
        self.motion = self.motion.max(0.5);
        let dir = vx.signum();
        for (x, y) in thrown.into_iter().take(6) {
            if self.clumps.len() > 80 {
                break;
            }
            let fly = self.rng.range(0.25, 0.55) * vx.abs().min(2500.0 * s) * dir;
            let up = -self.rng.range(60.0, 160.0) * s;
            self.spawn_clump(comp, x, y - 2.0 * s, fly, up);
        }
    }

    fn spawn_clump(&mut self, comp: &Comp, x: f32, y: f32, vx: f32, vy: f32) {
        let Some(sp) = &self.clump_sp else { return };
        let Ok(vis) = comp.visual() else { return };
        unsafe {
            let _ = vis.SetContent(&sp.surf);
            let _ = vis.SetOffsetX2(x - sp.half);
            let _ = vis.SetOffsetY2(y - sp.half);
            let _ = self.near.AddVisual(&vis, true, None::<&IDCompositionVisual>);
        }
        self.clumps.push(Clump { x, y, vx, vy, vis });
    }

    fn draw_caps(&mut self, comp: &Comp, dt: f32) {
        let s = self.s;
        let cmax = self.cmax();
        let above = cmax + 3.0 * s;
        let below = 11.0 * s;
        let hh = (above + below).ceil() as u32;
        let cw = self.cw;
        let glow = self.st.glow;
        let t = self.t;
        let tint = self.snow_tint();
        for c in &mut self.caps {
            c.since += dt;
            if !c.dirty || c.since < 0.1 {
                continue;
            }
            let sw = c.w.ceil().max(1.0) as u32;
            if c.surf.is_none() || c.surf_w != sw {
                c.surf = comp.surface(sw, hh).ok();
                c.surf_w = sw;
                unsafe {
                    if let Some(sf) = &c.surf {
                        let _ = c.vis.SetContent(sf);
                    }
                }
            }
            let Some(sf) = &c.surf else { continue };
            let base = above + 1.5 * s; // just below the window's top edge
            let top_line = above;
            let _ = comp.draw(sf, |p| {
                p.set_tint(tint);
                for &(a, b) in &c.ivs {
                    let j0 = ((a / cw).floor().max(0.0)) as usize;
                    let j1 = ((b / cw).ceil() as usize).min(c.h.len().saturating_sub(1));
                    if j1 <= j0 {
                        continue;
                    }
                    let mk = |mul: f32, add: f32| -> Vec<(f32, f32)> {
                        (j0..=j1).map(|j| ((j as f32 * cw).clamp(a, b), top_line - c.h[j] * mul - add)).collect()
                    };
                    p.path(SNOW_EDGE, 0.35, |k| k.smooth_fill(&mk(1.0, 0.8 * s), base));
                    p.path(SNOW, 1.0, |k| k.smooth_fill(&mk(1.0, 0.0), base));
                    p.path(SNOW_SHADE, 0.85, |k| k.smooth_fill(&mk(0.3, -0.6 * s), base));
                    // icicles
                    for &(x, len, wd) in &c.ice {
                        if x < a || x > b {
                            continue;
                        }
                        let j = ((x / cw) as usize).min(c.h.len() - 1);
                        let grow = ((c.h[j] - 2.0 * s) / (3.0 * s)).clamp(0.0, 1.0);
                        if grow <= 0.0 {
                            continue;
                        }
                        let l = len * grow;
                        p.path(ICE, 0.82, |k| {
                            k.begin(x - wd / 2.0, base - 0.5 * s);
                            k.to(x + wd / 2.0, base - 0.5 * s);
                            k.quad(x + wd * 0.2, base + l * 0.6, x + 0.2 * s, base + l);
                            k.quad(x - wd * 0.15, base + l * 0.6, x - wd / 2.0, base - 0.5 * s);
                            k.end();
                        });
                        p.line(x - wd * 0.15, base + 0.5 * s, x - 0.1 * s, base + l * 0.7, 0.6 * s, 0xFFFFFF, 0.6);
                        if glow {
                            let tw = (t * 0.9 + x * 0.05).sin().max(0.0).powi(12);
                            if tw > 0.05 {
                                p.glow(x, base + l * 0.85, 3.5 * s, 3.5 * s, G_BLUE, tw * 0.8);
                            }
                        }
                    }
                }
            });
            c.dirty = false;
            c.since = 0.0;
        }
    }

    // ---------- Mouse pointer ----------
    /// The snow on the pointer goes at once, without lumps (the layer was hidden or rebuilt).
    fn drop_pointer_snow(&mut self) {
        self.pcap.amt = 0.0;
        self.pcap.drawn = 0.0;
        self.pcap.still = 0.0;
        self.pcap.rest = (-1e6, -1e6);
        unsafe {
            let _ = self.pcap.vis.SetVisible(false);
        }
    }

    /// Snow settling on the resting pointer, dust behind fast moves and a puff on clicks.
    /// While the pointer rests, returns what the falling flakes need to land on it.
    fn pointer_fx(
        &mut self,
        comp: &Comp,
        dt: f32,
        prev: Option<(f32, f32)>,
        cx: f32,
        cy: f32,
        p: &Pointer,
    ) -> Option<Catch> {
        let s = self.s;
        let inside = p.shown && cx >= 0.0 && cy >= 0.0 && cx < self.w && cy < self.h;
        // how fast the pointer moved this frame; a long jump is a touch tap or a programmatic move
        let (vx, vy, jump) = match prev {
            Some((px, py)) if dt > 0.0 && dt < 0.09 => {
                let (dx, dy) = (cx - px, cy - py);
                (dx / dt, dy / dt, dx.hypot(dy) > 400.0 * s)
            }
            _ => (0.0, 0.0, true),
        };

        // snow on the pointer: it falls off when the pointer moves or changes shape
        let pc = &self.pcap;
        let moved = (cx - pc.rest.0).hypot(cy - pc.rest.1) > 2.5 * s;
        if moved || p.id != pc.id || !inside || !self.st.pointer_snow {
            if self.pcap.amt > 0.02 {
                let (svx, svy) = if jump { (0.0, 0.0) } else { (vx, vy) };
                self.shake_pointer_snow(comp, svx, svy);
            }
            self.drop_pointer_snow();
            self.pcap.rest = (cx, cy);
            self.pcap.id = p.id;
            self.pcap.shape = if inside { p.shape.clone() } else { None };
        } else {
            self.pcap.still += dt;
        }

        // snow dust behind fast moves, shed from the middle of the pointer
        if self.st.pointer_trail && inside && !jump {
            let v = vx.hypot(vy);
            if let (Some((px, py)), true) = (prev, v > 700.0 * s) {
                let (bx, by) = match &p.shape {
                    Some(sh) => (sh.x0 + sh.top.len() as f32 * 0.4, sh.peak().1 + sh.h * 0.4),
                    None => (0.0, 0.0),
                };
                let k = ((v - 700.0 * s) / (1500.0 * s)).clamp(0.25, 1.0);
                let n = ((cx - px).hypot(cy - py) / (8.0 * s) * k).round().min(10.0) as usize;
                for _ in 0..n {
                    let u = self.rng.f();
                    let x = px + (cx - px) * u + bx + self.rng.range(-2.5, 2.5) * s;
                    let y = py + (cy - py) * u + by + self.rng.range(-2.5, 2.5) * s;
                    let pvx = vx * 0.05 + self.rng.range(-25.0, 25.0) * s;
                    let pvy = vy * 0.05 + self.rng.range(-8.0, 22.0) * s;
                    let life = self.rng.range(0.35, 0.75);
                    let size = (self.rng.f() * 2.0) as usize;
                    self.spawn_puff(comp, x, y, pvx, pvy, 70.0 * s, 2.5, life, size);
                }
            }
        }

        // a click throws up a little snow
        if self.st.click_snow && inside && p.clicked {
            for _ in 0..10 {
                let a = -PI / 2.0 + self.rng.range(-1.15, 1.15);
                let sp = self.rng.range(70.0, 200.0) * s;
                let life = self.rng.range(0.8, 1.3);
                let size = 1 + (self.rng.f() * 1.99) as usize;
                let (x, y) = (cx + self.rng.range(-2.0, 2.0) * s, cy + self.rng.range(-2.0, 2.0) * s);
                self.spawn_puff(comp, x, y, a.cos() * sp, a.sin() * sp, 330.0 * s, 1.6, life, size);
            }
        }

        let pc = &self.pcap;
        if !(self.st.pointer_snow && inside && pc.still >= 0.8 && self.st.density > 0) {
            return None;
        }
        let sh = pc.shape.clone()?;
        let (pi, peak) = sh.peak();
        let width = cap_thickness(&sh, 1.0, s).iter().filter(|&&t| t > 0.3 * s).count() as f32;
        Some(Catch {
            th: cap_thickness(&sh, pc.amt, s),
            top_y: cy + peak,
            tx: cx + sh.x0 + pi as f32 + 0.5,
            spread: (width * 0.35).max(1.5 * s),
            lo: cx + sh.x0 + 0.5,
            hi: cx + sh.x0 + sh.top.len() as f32 - 0.5,
            full: pc.amt >= 1.0,
            cx,
            cy,
            sh,
        })
    }

    /// The snow on the pointer falls off in lumps, thrown the way the pointer moved.
    fn shake_pointer_snow(&mut self, comp: &Comp, vx: f32, vy: f32) {
        let s = self.s;
        let Some(sh) = self.pcap.shape.clone() else { return };
        let th = cap_thickness(&sh, self.pcap.amt, s);
        let cols: Vec<usize> = (0..th.len()).filter(|&i| th[i] > 0.3 * s && !sh.top[i].is_nan()).collect();
        if cols.is_empty() {
            return;
        }
        let n = (self.pcap.amt * cols.len() as f32 / (4.0 * s)).ceil().clamp(1.0, 7.0) as usize;
        let (rx, ry) = self.pcap.rest;
        let lim = 1500.0 * s;
        let (vx, vy) = (vx.clamp(-lim, lim), vy.clamp(-lim, lim));
        for k in 0..n {
            let i = cols[k * cols.len() / n];
            let x = rx + sh.x0 + i as f32 + 0.5;
            let y = ry + sh.top[i] - th[i] * 0.5;
            let fvx = vx * self.rng.range(0.15, 0.35) + self.rng.range(-40.0, 40.0) * s;
            let fvy = vy * self.rng.range(0.1, 0.25) - self.rng.range(20.0, 80.0) * s;
            self.spawn_clump(comp, x, y, fvx, fvy);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_puff(&mut self, comp: &Comp, x: f32, y: f32, vx: f32, vy: f32, g: f32, drag: f32, life: f32, size: usize) {
        if self.puffs.len() >= 240 {
            return;
        }
        let Some(sp) = self.powder_sp.get(size) else { return };
        let Ok(vis) = comp.visual3() else { return };
        let half = sp.half;
        unsafe {
            let _ = vis.SetContent(&sp.surf);
            let _ = vis.SetOffsetX2(x - half);
            let _ = vis.SetOffsetY2(y - half);
            let _ = self.ptrv.AddVisual(&vis, true, None::<&IDCompositionVisual>);
        }
        self.puffs.push(Puff { x, y, vx, vy, g, drag, life, max: life, half, vis });
    }

    fn update_puffs(&mut self, dt: f32) {
        let h = self.h;
        let ptrv = &self.ptrv;
        self.puffs.retain_mut(|q| {
            q.vx *= 1.0 - (q.drag * dt).min(1.0);
            q.vy += q.g * dt;
            q.vy *= 1.0 - (q.drag * 0.4 * dt).min(1.0);
            q.x += q.vx * dt;
            q.y += q.vy * dt;
            q.life -= dt;
            unsafe {
                if q.life <= 0.0 || q.y > h + 10.0 {
                    let _ = ptrv.RemoveVisual(&q.vis);
                    return false;
                }
                let _ = q.vis.SetOffsetX2(q.x - q.half);
                let _ = q.vis.SetOffsetY2(q.y - q.half);
                let _ = q.vis.SetOpacity2((q.life / q.max * 1.8).min(1.0));
            }
            true
        });
    }

    /// Draws the snow on the pointer when it has grown since the last picture.
    fn draw_pointer_cap(&mut self, comp: &Comp) {
        let s = self.s;
        let tint = self.snow_tint();
        let pc = &mut self.pcap;
        if pc.amt <= 0.02 || (pc.amt - pc.drawn).abs() < 0.04 {
            return;
        }
        let Some(sh) = pc.shape.clone() else { return };
        let th = cap_thickness(&sh, pc.amt, s);
        let idx: Vec<usize> = (0..th.len()).filter(|&i| th[i] > 0.25 * s && !sh.top[i].is_nan()).collect();
        if idx.len() < 2 {
            return;
        }
        let (_, peak) = sh.peak();
        let tfull = cap_tmax(&sh, s);
        let pad = 3.0 * s;
        let depth = cap_depth(&sh, s);
        let size = (
            (sh.top.len() as f32 + 2.0 * pad + 1.2 * tfull).ceil() as u32,
            (tfull + depth + 2.0 * pad + 2.0 * s).ceil() as u32,
        );
        if pc.surf.is_none() || pc.surf_sz != size {
            pc.surf = comp.surface(size.0, size.1).ok();
            pc.surf_sz = size;
            unsafe {
                if let Some(sf) = &pc.surf {
                    let _ = pc.vis.SetContent(sf);
                }
            }
        }
        let Some(sf) = &pc.surf else { return };
        pc.org = (sh.x0 - pad - 0.6 * tfull, peak - tfull - pad);
        let (ox, oy) = pc.org;
        let col_x = |i: usize| sh.x0 + i as f32 + 0.5 - ox;
        let (a, b) = (idx[0], idx[idx.len() - 1]);
        // the ridge, rounded off at both ends
        let ridge = |mul: f32, add: f32| -> Vec<(f32, f32)> {
            let mut v = vec![(col_x(a) - th[a] * 0.6, sh.top[a] + 0.3 * s - oy)];
            v.extend(idx.iter().map(|&i| (col_x(i), sh.top[i] - th[i] * mul - add - oy)));
            v.push((col_x(b) + th[b] * 0.6, sh.top[b] + 0.3 * s - oy));
            v
        };
        // along the pointer's edge, a little inside it (the pointer is drawn on top)
        let bottom: Vec<(f32, f32)> = idx.iter().rev().map(|&i| (col_x(i), sh.top[i] + 1.2 * s - oy)).collect();
        let _ = comp.draw(sf, |p| {
            p.set_tint(tint);
            // a darker rim than on windows: the heap is small and must show on light backgrounds too
            p.path(SNOW_EDGE, 0.55, |k| k.smooth_band(&ridge(1.0, 0.8 * s), &bottom));
            p.path(SNOW, 1.0, |k| k.smooth_band(&ridge(1.0, 0.0), &bottom));
            p.path(SNOW_SHADE, 0.8, |k| k.smooth_band(&ridge(0.3, -0.5 * s), &bottom));
        });
        unsafe {
            let _ = pc.vis.SetOffsetX2(pc.rest.0 + ox);
            let _ = pc.vis.SetOffsetY2(pc.rest.1 + oy);
            let _ = pc.vis.SetVisible(true);
        }
        pc.drawn = pc.amt;
    }

    // ---------- Santa ----------
    fn santa_interval(&mut self) -> f32 {
        match self.st.santa {
            0 => f32::MAX,
            1 => self.rng.range(480.0, 720.0),
            2 => self.rng.range(240.0, 420.0),
            _ => self.rng.range(90.0, 180.0),
        }
    }

    pub fn summon_santa(&mut self, comp: &Comp) {
        if self.primary && self.santa.is_none() {
            self.spawn_santa(comp);
        }
    }

    fn spawn_santa(&mut self, comp: &Comp) {
        let dir = if self.rng.f() < 0.5 { -1.0 } else { 1.0 };
        let speed = 150.0 * self.s;
        let k = 1.25 * self.s;
        let sz = ((123.0 * k + 6.0).ceil() as u32, (40.0 * k + 6.0).ceil() as u32);
        if self.santa_surf.is_none() || self.santa_sz != sz {
            self.santa_surf = comp.surface(sz.0, sz.1).ok();
            self.santa_sz = sz;
            unsafe {
                if let Some(sf) = &self.santa_surf {
                    let _ = self.santav.SetContent(sf);
                }
            }
        }
        self.santa = Some(Santa {
            t: 0.0,
            dur: (self.w + 520.0 * self.s) / speed,
            dir,
            y0: self.h * self.rng.range(0.09, 0.2),
            ph: self.rng.range(0.0, 2.0 * PI),
            dust_acc: 0.0,
        });
        unsafe {
            let _ = self.santav.SetVisible(true);
        }
    }

    fn santa_pos(&self, sa: &Santa) -> (f32, f32) {
        let p = sa.t / sa.dur;
        let span = self.w + 520.0 * self.s;
        let x = if sa.dir > 0.0 { -260.0 * self.s + span * p } else { self.w + 260.0 * self.s - span * p };
        let y = sa.y0 - (p * PI).sin() * 34.0 * self.s
            + (p * PI * 3.0 + sa.ph).sin() * 12.0 * self.s
            + (self.t * 6.0).sin() * 1.5 * self.s;
        (x, y)
    }

    /// Santa's horizontal position on screen, 0..1 (for the keyboard effect)
    fn santa_t(&self) -> Option<f32> {
        self.santa.as_ref().map(|sa| (self.santa_pos(sa).0 / self.w).clamp(-0.2, 1.2))
    }

    // ---------- Update ----------
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        comp: &Comp,
        own: windows::Win32::Foundation::HWND,
        dt: f32,
        cx: f32,
        cy: f32,
        ptr: &Pointer,
    ) {
        let s = self.s;
        self.t += dt;
        let t = self.t;
        self.motion = (self.motion - dt).max(0.0);

        // windows: full scan now and then, position tracking every frame
        if self.st.caps {
            self.scan_t -= dt;
            if self.scan_t <= 0.0 {
                self.scan_t = if self.motion > 0.0 { 0.08 } else { 0.25 };
                self.rescan(comp, own);
            }
            self.track_caps(comp, dt);
        }

        // wind: a slowly changing breeze plus an occasional gust
        self.gust_wait -= dt;
        if self.gust_wait <= 0.0 && self.gust_t < 0.0 {
            self.gust_t = 0.0;
            self.gust_amp = self.rng.range(25.0, 45.0) * s * if self.rng.f() < 0.5 { -1.0 } else { 1.0 };
        }
        let mut gust = 0.0;
        if self.gust_t >= 0.0 {
            self.gust_t += dt;
            let p = self.gust_t / 7.0;
            gust = self.gust_amp * (p * PI).sin().max(0.0);
            if p >= 1.0 {
                self.gust_t = -1.0;
                self.gust_wait = self.rng.range(45.0, 95.0);
            }
        }
        let wind = (11.0 * s * (t * 0.05).sin() + 6.0 * s * (t * 0.13 + 1.0).sin() + gust) * self.wind_mul();

        let prev = self.last_cursor;
        self.sweep(comp, dt, cx, cy);
        let catch = self.pointer_fx(comp, dt, prev, cx, cy, ptr);
        let (caught, n) = self.update_flakes(dt, wind, cx, cy, catch.as_ref());
        self.pcap.amt = (self.pcap.amt + caught).min(1.0);
        self.pcap.landed += n;
        self.update_clumps(dt);
        self.update_puffs(dt);

        // pile: only freshly fallen snow slowly smooths out (the shape stays)
        let k = (0.12 * dt).min(0.3);
        let melt = if self.st.melt { 0.0025 * s * dt } else { 0.0 };
        let n = self.dep.len();
        for i in 1..n.saturating_sub(1) {
            let avg = 0.5 * (self.dep[i - 1] + self.dep[i + 1]);
            self.dep[i] += (avg - self.dep[i]) * k;
            self.dep[i] = (self.dep[i] - melt).max(0.0);
        }
        // swept spots soften at the edges and fill up again by themselves (half-life about a minute)
        let heal = (0.012 * dt).min(1.0);
        for i in 0..self.swept.len() {
            if i > 0 && i + 1 < self.swept.len() {
                let avg = 0.5 * (self.swept[i - 1] + self.swept[i + 1]);
                self.swept[i] += (avg - self.swept[i]) * k;
            }
            self.swept[i] *= 1.0 - heal;
        }
        if melt > 0.0 {
            for c in &mut self.caps {
                for hv in &mut c.h {
                    *hv = (*hv - melt).max(0.5 * s);
                }
            }
        }

        // fireplace embers (fireplace units, y up)
        if self.st.fireplace {
            self.ember_acc += dt * 4.0;
            while self.ember_acc >= 1.0 {
                self.ember_acc -= 1.0;
                let max = self.rng.range(0.9, 1.6);
                let e = P {
                    x: 42.0 + self.rng.range(-9.0, 9.0),
                    y: 18.0,
                    vx: self.rng.range(-5.0, 5.0),
                    vy: self.rng.range(14.0, 24.0),
                    life: max,
                    max,
                    r: self.rng.range(0.6, 1.0),
                    c: if self.rng.f() < 0.5 { 0xFFA548 } else { 0xFFD27A },
                };
                self.embers.push(e);
            }
            for e in &mut self.embers {
                e.x += (e.vx + (t * 5.0 + e.max * 10.0).sin() * 3.0) * dt;
                e.y += e.vy * dt;
                e.life -= dt;
            }
            self.embers.retain(|e| e.life > 0.0 && e.y < 45.0);
        }

        // Santa
        if self.santa.is_none() && self.st.santa > 0 {
            self.santa_wait -= dt;
            if self.santa_wait <= 0.0 {
                self.spawn_santa(comp);
            }
        }
        if let Some(mut sa) = self.santa.take() {
            sa.t += dt;
            sa.dust_acc += dt;
            let (x, y) = self.santa_pos(&sa);
            let k = 1.25 * s;
            while sa.dust_acc > 0.035 {
                sa.dust_acc -= 0.035;
                let gold = self.rng.f() >= 0.6;
                let max = self.rng.range(0.9, 1.6);
                let (px, py) = (
                    x - sa.dir * 26.0 * k + self.rng.range(-3.0, 3.0) * s,
                    y + 5.0 * k + self.rng.range(-2.0, 2.0) * s,
                );
                let (vx, vy) = (self.rng.range(-8.0, 8.0) * s, self.rng.range(4.0, 18.0) * s);
                if let (Some(sp), Ok(vis)) = (self.dust_sp.get(gold as usize), comp.visual3()) {
                    unsafe {
                        let _ = vis.SetContent(&sp.surf);
                        let _ = self.dustv.AddVisual(&vis, true, None::<&IDCompositionVisual>);
                    }
                    self.dust.push(Dust { x: px, y: py, vx, vy, life: max, max, vis });
                }
            }
            if sa.t < sa.dur {
                self.santa = Some(sa);
            } else {
                self.santa_wait = self.santa_interval();
                unsafe {
                    let _ = self.santav.SetVisible(false);
                }
            }
        }
        let half = self.dust_sp.first().map(|d| d.half).unwrap_or(0.0);
        let dustv = &self.dustv;
        self.dust.retain_mut(|p| {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
            unsafe {
                if p.life <= 0.0 {
                    let _ = dustv.RemoveVisual(&p.vis);
                    return false;
                }
                let _ = p.vis.SetOffsetX2(p.x - half);
                let _ = p.vis.SetOffsetY2(p.y - half);
                let _ = p.vis.SetOpacity2((p.life / p.max) * 0.95);
            }
            true
        });

        // fade when the mouse is over
        let m = 10.0 * s;
        let inside = |l: f32, tp: f32, r: f32, b: f32| cx >= l - m && cx <= r + m && cy >= tp - m && cy <= b + m;
        let (dx, dy) = self.deco_pos;
        let (sx, sy) = self.snow_pos;
        let over_deco = self.st.hover_fade
            && (((self.st.fireplace || self.st.tree)
                && inside(dx + 10.0 * s, dy + 10.0 * s, dx + self.deco_sz.0 as f32 - 10.0 * s, self.h))
                || (self.st.snowman && inside(sx, sy, sx + self.snow_sz.0 as f32, self.h)));
        // only when the pointer is really over the snow (pile height there plus a small margin)
        let over_pile = self.st.hover_fade
            && self.st.ground
            && cx >= 0.0
            && cx <= self.w
            && cy >= self.h - self.ground_at(cx) - 6.0 * s
            && cy <= self.h + 2.0;
        let k = (dt * 6.0).min(1.0);
        self.deco_a += ((if over_deco { 0.12 } else { 1.0 }) - self.deco_a) * k;
        self.pile_a += ((if over_pile { 0.22 } else { 1.0 }) - self.pile_a) * k;
        let fs = self.frost.first().map(|_| (300.0 * s).min(self.w / 2.0).min(self.h / 2.0)).unwrap_or(0.0);
        let over_frost = self.st.hover_fade
            && fs > 0.0
            && (0.0..=self.w).contains(&cx)
            && (0.0..=fs).contains(&cy)
            && (cx <= fs || cx >= self.w - fs);
        self.frost_a += ((if over_frost { 0.15 } else { 1.0 }) - self.frost_a) * k;

        // snowman blinks and waves
        self.blink_wait -= dt;
        if self.blink_wait <= 0.0 {
            self.blink = 0.14;
            self.blink_wait = self.rng.range(3.5, 7.0);
        }
        self.blink = (self.blink - dt).max(0.0);
        self.wave_wait -= dt;
        if self.wave_wait <= 0.0 && self.wave < 0.0 {
            self.wave = 0.0;
        }
        if self.wave >= 0.0 {
            self.wave += dt;
            if self.wave > 2.2 {
                self.wave = -1.0;
                self.wave_wait = self.rng.range(20.0, 40.0);
            }
        }
    }

    /// Moves the falling snow. Returns how much snow landed on the resting pointer, and how many flakes.
    fn update_flakes(&mut self, dt: f32, wind: f32, cx: f32, cy: f32, catch: Option<&Catch>) -> (f32, u32) {
        let s = self.s;
        let t = self.t;
        let (w, h) = (self.w, self.h);
        let cw = self.cw;
        let cmax = self.cmax();
        let ground_on = self.st.ground;
        let density = self.st.density;
        let rate = self.pile_rate();
        let rad = 70.0 * s;
        let span = w + 120.0 * s;
        let reach = 420.0 * s;
        let mut caught = 0.0;
        let mut n_caught = 0;
        let Scene { flakes, caps, prof, dep, gmax, rng, snow_changed, swept, .. } = self;
        for f in flakes.iter_mut() {
            let d = (f.b as f32 + 0.5) / 8.0;
            let mut drift = (wind * (0.35 + 0.65 * d) + (t * f.fr + f.ph).sin() * f.sw) * dt;
            let mut x = f.x;
            let mut y = f.y;
            // falling towards the resting pointer: it is on the glass, in front of every window,
            // so these flakes don't settle on the windows on their way down
            let mut to_pointer = false;
            match catch {
                // the pointer rests: front flakes above it drift onto it, the others pass behind
                Some(ct) => {
                    let above = ct.top_y - y;
                    let tx = (ct.tx + f.ph.sin() * ct.spread).clamp(ct.lo, ct.hi);
                    // a cone above the pointer: wide high up, narrow close to it
                    to_pointer =
                        f.b >= 4 && !ct.full && above > 0.0 && (x - tx).abs() < 30.0 * s + 0.35 * above.min(reach);
                    if to_pointer && above < reach {
                        let c = (1.0 - above / reach).powi(2);
                        drift *= 1.0 - 0.85 * c; // the last stretch is sheltered from the wind
                        x += (tx - x) * ((0.6 + 7.4 * c) * dt).min(1.0);
                    }
                }
                // a moving pointer parts the snow
                None => {
                    let (dx, dy) = (x - cx, y - cy);
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist < rad && dist > 0.1 {
                        let push = (1.0 - dist / rad) * 140.0 * s * dt;
                        x += dx / dist * push;
                        y += dy / dist * push * 0.4;
                    }
                }
            }
            x += drift;
            let ny = y + f.vy * dt;
            let r = (0.9 + 2.3 * d) * s;
            let mut landed = false;
            if f.b >= 4 {
                // the resting pointer
                if let Some(ct) = catch {
                    let i = (x - (ct.cx + ct.sh.x0)).floor();
                    if i >= 0.0 && (i as usize) < ct.th.len() {
                        let ty = ct.sh.top[i as usize];
                        let top = ct.cy + ty - ct.th[i as usize];
                        if !ty.is_nan() && y < top && ny >= top {
                            if !ct.full {
                                caught += 0.09 * (r / (2.2 * s)) * rate;
                            }
                            n_caught += 1;
                            landed = true;
                        }
                    }
                }
                // tops of windows
                let caps: &mut [Cap] = if landed || to_pointer { &mut [] } else { caps.as_mut_slice() };
                'caps: for c in caps.iter_mut() {
                    let lx = x - c.l;
                    for &(a, b) in &c.ivs {
                        if lx >= a && lx <= b {
                            let j = (lx / cw) as isize;
                            let len = c.h.len() as isize;
                            let hv = if j >= 0 && j < len { c.h[j as usize] } else { 0.0 };
                            let top = c.t - hv;
                            if y < top && ny >= top {
                                let amt = 0.6 * s * (r / (2.0 * s)) * rate;
                                for kk in -2isize..=2 {
                                    let q = j + kk;
                                    if q >= 0 && q < len {
                                        let lim = cmax * edge_factor(q as usize, c.h.len());
                                        let wgt = (-((kk * kk) as f32) / 2.5).exp();
                                        c.h[q as usize] = (c.h[q as usize] + amt * wgt).min(lim);
                                    }
                                }
                                c.dirty = true;
                                landed = true;
                                break 'caps;
                            }
                        }
                    }
                }
                // above the taskbar
                if !landed && ground_on && !prof.is_empty() {
                    let i = ((x / cw).round() as isize).clamp(0, prof.len() as isize - 1) as usize;
                    let g = (prof[i] + dep[i] - swept[i]).clamp(0.0, gmax[i]);
                    if ny >= h - g {
                        let amt = 0.5 * s * (r / (2.0 * s)) * rate;
                        for kk in -3isize..=3 {
                            let q = i as isize + kk;
                            if q < 0 || q >= prof.len() as isize {
                                continue;
                            }
                            let q = q as usize;
                            let wgt = (-((kk * kk) as f32) / 4.5).exp();
                            let room = (gmax[q] - prof[q].min(gmax[q])).max(0.0);
                            let add = amt * wgt;
                            let fill = add.min(swept[q]); // swept spots fill up first
                            swept[q] -= fill;
                            dep[q] = (dep[q] + add - fill).min(room);
                        }
                        *snow_changed = true;
                        landed = true;
                    }
                }
                if !landed && ny >= h {
                    landed = true;
                }
            } else if ny >= h - 2.0 * s * (1.0 - d) {
                landed = true;
            }
            if landed {
                Self::reset_flake(rng, f, w, h, s, density, false);
            } else {
                y = ny;
                if x < -60.0 * s {
                    x += span;
                } else if x > w + 60.0 * s {
                    x -= span;
                }
                f.x = x;
                f.y = y;
            }
            let half = f.half;
            unsafe {
                let _ = f.vis.SetOffsetX2(f.x - half);
                let _ = f.vis.SetOffsetY2(f.y - half);
            }
        }
        (caught, n_caught)
    }

    fn update_clumps(&mut self, dt: f32) {
        let s = self.s;
        let h = self.h;
        let half = self.clump_sp.as_ref().map(|c| c.half).unwrap_or(0.0);
        let mut landed: Vec<(f32, f32)> = Vec::new();
        let near = &self.near;
        let ground_on = self.st.ground;
        let (prof, dep, gmax, swept, cw) = (&self.prof, &self.dep, &self.gmax, &self.swept, self.cw);
        self.clumps.retain_mut(|c| {
            c.vx *= 1.0 - (1.5 * dt).min(1.0);
            c.vy += 260.0 * s * dt;
            c.x += c.vx * dt;
            c.y += c.vy * dt;
            let g = if ground_on && !prof.is_empty() {
                let i = ((c.x / cw).round() as isize).clamp(0, prof.len() as isize - 1) as usize;
                (prof[i] + dep[i] - swept[i]).clamp(0.0, gmax[i])
            } else {
                0.0
            };
            if c.y >= h - g {
                landed.push((c.x, 0.8 * s));
                unsafe {
                    let _ = near.RemoveVisual(&c.vis);
                }
                return false;
            }
            unsafe {
                let _ = c.vis.SetOffsetX2(c.x - half);
                let _ = c.vis.SetOffsetY2(c.y - half);
            }
            true
        });
        if ground_on {
            for (x, amt) in landed {
                let i = ((x / self.cw).round() as isize).clamp(0, self.dep.len() as isize - 1) as usize;
                for kk in -2isize..=2 {
                    let q = i as isize + kk;
                    if q >= 0 && (q as usize) < self.dep.len() {
                        let q = q as usize;
                        let room = (self.gmax[q] - self.prof[q].min(self.gmax[q])).max(0.0);
                        let fill = amt.min(self.swept[q]);
                        self.swept[q] -= fill;
                        self.dep[q] = (self.dep[q] + amt - fill).min(room);
                    }
                }
            }
        }
    }

    // ---------- Drawing (every frame) ----------
    pub fn render(&mut self, comp: &Comp, dt: f32) {
        // opacity
        unsafe {
            if (self.deco_a - self.deco_a_set).abs() > 0.01 {
                let _ = self.decov.SetOpacity2(self.deco_a);
                let _ = self.snowv.SetOpacity2(self.deco_a);
                self.deco_a_set = self.deco_a;
            }
            if (self.pile_a - self.pile_a_set).abs() > 0.01 {
                let _ = self.pilev.SetOpacity2(self.pile_a * self.snow_alpha());
                self.pile_a_set = self.pile_a;
            }
            if (self.frost_a - self.frost_a_set).abs() > 0.01 {
                for (v, _) in &self.frost {
                    let _ = v.SetOpacity2(self.frost_a);
                }
                self.frost_a_set = self.frost_a;
            }
        }
        if self.st.caps {
            self.draw_caps(comp, dt);
        }
        self.draw_pointer_cap(comp);
        // pile: 12 fps is enough (it changes slowly; for the sparkles)
        self.pile_t -= dt;
        if self.st.ground && self.pile_t <= 0.0 {
            self.pile_t = 1.0 / 12.0;
            if let Some(sf) = self.pile_surf.clone() {
                let _ = comp.draw(&sf, |p| self.draw_pile(p));
            }
        }
        // fireplace + tree (every frame, for the flames and lights)
        if self.st.fireplace || self.st.tree {
            if let Some(sf) = self.deco_surf.clone() {
                let _ = comp.draw(&sf, |p| self.draw_deco(p));
            }
        }
        // snowman: 15 fps
        self.snow_t -= dt;
        if self.st.snowman && self.snow_t <= 0.0 {
            self.snow_t = 1.0 / 15.0;
            if let Some(sf) = self.snow_surf.clone() {
                let _ = comp.draw(&sf, |p| {
                    let ds = self.ds();
                    p.frame(ds, 35.0 * ds, self.snow_sz.1 as f32 - 3.0 * ds);
                    self.draw_snowman(p);
                });
            }
        }
        // Santa
        if let (Some(sa), Some(sf)) = (&self.santa, self.santa_surf.clone()) {
            let k = 1.25 * self.s;
            let (x, y) = self.santa_pos(sa);
            let oxs = if sa.dir > 0.0 { 26.0 * k + 3.0 } else { self.santa_sz.0 as f32 - (26.0 * k + 3.0) };
            let oys = 30.0 * k + 3.0;
            let dir = sa.dir;
            let _ = comp.draw(&sf, |p| {
                p.tf(aff(dir * k, 0.0, 0.0, k, oxs, oys));
                self.draw_santa(p);
            });
            unsafe {
                let _ = self.santav.SetOffsetX2(x - oxs);
                let _ = self.santav.SetOffsetY2(y - oys);
            }
        }
    }

    fn draw_pile(&self, p: &Painter) {
        p.set_tint(self.snow_tint());
        let s = self.s;
        let bh = self.band_h;
        let n = self.prof.len();
        let hg: Vec<f32> = (0..n).map(|i| self.ground_h(i)).collect();
        let pts = |mul: f32, add: f32| -> Vec<(f32, f32)> {
            hg.iter().enumerate().map(|(i, g)| (i as f32 * self.cw, bh - g * mul - add)).collect()
        };
        let bottom = bh + 1.0;
        p.path(SNOW_EDGE, 0.35, |k| k.smooth_fill(&pts(1.0, 0.9 * s), bottom));
        p.path(SNOW, 1.0, |k| k.smooth_fill(&pts(1.0, 0.0), bottom));
        p.path(SNOW_MID, 0.75, |k| k.smooth_fill(&pts(0.66, 0.0), bottom));
        p.path(SNOW_SHADE, 0.9, |k| k.smooth_fill(&pts(0.32, 0.0), bottom));
        // thin bright line along the top
        p.path(0xFFFFFF, 0.9, |k| {
            let top = pts(1.0, 0.0);
            let lower = pts(1.0, -1.1 * s);
            if top.len() < 2 {
                return;
            }
            k.begin(top[0].0, top[0].1);
            for q in top.iter().skip(1) {
                k.to(q.0, q.1);
            }
            for q in lower.iter().rev() {
                k.to(q.0, q.1);
            }
            k.end();
        });
        // snow sparkle
        if self.st.glow {
            for sp in &self.sparks {
                let tw = (self.t * sp.fr * 2.0 * PI + sp.ph).sin().max(0.0).powi(16);
                if tw < 0.04 {
                    continue;
                }
                let g = self.ground_at(sp.x);
                let y = bh - g * (1.0 - sp.depth);
                let r = 2.6 * s * tw;
                p.glow(sp.x, y, 5.0 * s, 5.0 * s, G_BLUE, tw * 0.55);
                p.line(sp.x - r, y, sp.x + r, y, 0.7 * s, 0xFFFFFF, tw);
                p.line(sp.x, y - r, sp.x, y + r, 0.7 * s, 0xFFFFFF, tw);
            }
        }
    }

    fn draw_deco(&self, p: &Painter) {
        let ds = self.ds();
        let base = self.deco_sz.1 as f32 - 3.5 * ds;
        if self.st.tree {
            p.frame(ds, self.tree_x * ds, base + 1.0 * ds);
            self.draw_tree(p);
        }
        if self.st.fireplace {
            p.frame(ds, self.fire_x * ds, base);
            self.draw_fireplace(p, ds, self.fire_x * ds, base);
        }
    }

    /// Bulb brightness 0..1 for the selected light pattern. n: number of bulbs in the string.
    fn bulb_level(&self, i: usize, n: usize, seed: f32) -> f32 {
        let t = self.t;
        let n = n.max(1);
        match self.st.lights {
            0 => {
                let rate = 0.8 + 0.9 * hash(i as f32 * 1.618 + seed);
                let a = (t * rate + i as f32 * 2.399 + seed).sin();
                0.22 + 0.78 * (0.5 + 0.5 * a).powf(1.4)
            }
            1 => {
                let p = (t * 3.0) % n as f32;
                let mut d = (i as f32 - p).abs();
                d = d.min(n as f32 - d);
                (1.0 - d / 2.0).max(0.16)
            }
            2 => {
                let c = t * 1.1;
                let on = (i as i64 + c.floor() as i64) % 2 == 0;
                let f = (c.fract() / 0.15).min(1.0);
                if on {
                    0.2 + 0.8 * f
                } else {
                    1.0 - 0.8 * f
                }
            }
            _ => 1.0,
        }
    }

    fn bulb(&self, p: &Painter, x: f32, y: f32, r: f32, idx: usize, level: f32) {
        let (body, glow) = BULBS[idx % BULBS.len()];
        if self.st.glow {
            p.glow(x, y, r * 4.2, r * 4.2, glow, 0.85 * level);
        }
        p.circle(x, y, r, body, 0.35 + 0.65 * level);
        p.circle(x - r * 0.3, y + r * 0.3, r * 0.35, 0xFFFFFF, 0.85 * level);
    }

    // Fireplace: local units, y up, (0,0) bottom left
    fn draw_fireplace(&self, p: &Painter, k: f32, fx: f32, fy: f32) {
        let t = self.t;
        let glow = self.st.glow;
        let fl = fire_level(t, 0.0);
        // hearth stone
        p.rect(-4.0, 0.0, 88.0, 7.0, 0x6F625A, 1.0);
        p.rect(-4.0, 6.0, 88.0, 7.0, 0x8B7D73, 1.0);
        // brick body
        p.rect(0.0, 7.0, 84.0, 62.0, BRICK, 1.0);
        let mut row = 0;
        let mut y = 14.0;
        while y < 62.0 {
            p.line(0.0, y, 84.0, y, 0.9, MORTAR, 1.0);
            let off = if row % 2 == 0 { 0.0 } else { 7.0 };
            let mut x = off;
            while x < 84.0 {
                p.line(x, y, x, (y + 7.0).min(62.0), 0.9, MORTAR, 1.0);
                x += 14.0;
            }
            y += 7.0;
            row += 1;
        }
        // warm firelight on the bricks
        if glow {
            p.glow(42.0, 24.0, 52.0, 40.0, G_WARM, 0.30 + 0.12 * fl);
        }
        // firebox opening (arch)
        p.path(0x3A2018, 1.0, |k| {
            k.begin(14.0, 7.0);
            k.to(14.0, 38.0);
            k.bez(14.0, 52.0, 70.0, 52.0, 70.0, 38.0);
            k.to(70.0, 7.0);
            k.end();
        });
        p.path(0x1C120E, 1.0, |k| {
            k.begin(17.0, 7.0);
            k.to(17.0, 37.0);
            k.bez(17.0, 48.5, 67.0, 48.5, 67.0, 37.0);
            k.to(67.0, 7.0);
            k.end();
        });
        if glow {
            p.glow(42.0, 18.0, 30.0, 24.0, G_FIRE, 0.55 + 0.25 * fl);
        }
        // logs
        p.frame_rot(k, fx, fy, -7.0, 42.0, 11.0);
        p.rrect(-18.0, -3.5, 18.0, 3.5, 3.0, 0x6B4226, 1.0);
        p.circle(17.0, 0.0, 3.2, 0xB07E4C, 1.0);
        p.frame_rot(k, fx, fy, 9.0, 42.0, 12.5);
        p.rrect(-17.0, -3.2, 17.0, 3.2, 3.0, 0x7A4A2A, 1.0);
        p.circle(-16.0, 0.0, 3.0, 0xB98A57, 1.0);
        p.frame(k, fx, fy);

        // flames
        let flames: [(f32, f32, f32, f32); 5] = [
            (-11.0, 12.0, 19.0, 0.0),
            (10.0, 12.0, 21.0, 1.7),
            (0.0, 16.0, 30.0, 3.1),
            (-4.0, 8.0, 16.0, 4.4),
            (6.0, 7.0, 15.0, 5.3),
        ];
        let layers: [(f32, u32); 4] = [(1.0, 0xD23E1E), (0.7, 0xF27A22), (0.45, 0xFFC447), (0.22, 0xFFF1BE)];
        for (li, (scale, col)) in layers.iter().enumerate() {
            for (fi, &(dx, w, h, ph)) in flames.iter().enumerate() {
                if li == 3 && fi != 2 {
                    continue;
                }
                let hh = h * (0.82 + 0.12 * (t * 7.3 + ph).sin() + 0.06 * (t * 13.1 + ph * 2.1).sin()) * scale;
                let ww = w * (0.55 + 0.45 * scale);
                let sway = w * 0.35 * (t * 3.1 + ph).sin() + w * 0.15 * (t * 8.7 + ph).sin();
                flame(p, 42.0 + dx, 13.0, ww, hh, sway * scale.sqrt(), *col);
            }
        }
        for e in &self.embers {
            let a = (e.life / e.max).min(1.0);
            if glow {
                p.glow(e.x, e.y, e.r * 3.5, e.r * 3.5, G_WARM, a * 0.7);
            }
            p.circle(e.x, e.y, e.r, e.c, a);
        }
        // light falling on the hearth stone
        if glow {
            p.glow(42.0, 4.5, 50.0, 8.0, G_WARM, 0.35 + 0.15 * fl);
        }

        // mantel
        p.rect(-6.0, 62.0, 90.0, 70.0, WOOD, 1.0);
        p.rect(-6.0, 69.0, 90.0, 70.0, 0x7A4A32, 1.0);
        // candles
        for (i, mx) in [10.0f32, 74.0].iter().enumerate() {
            p.rect(mx - 1.8, 70.0, mx + 1.8, 79.0, 0xF3E6C8, 1.0);
            let f = 1.0 + 0.15 * (t * 9.0 + i as f32 * 2.0).sin();
            if glow {
                p.glow(*mx, 82.0, 9.0, 9.0, G_WARM, 0.55 * f);
            }
            flame(p, *mx, 79.5, 2.6, 5.5 * f, 0.6 * (t * 4.0 + i as f32).sin(), 0xF59A2C);
            flame(p, *mx, 79.8, 1.4, 3.0 * f, 0.3 * (t * 4.0 + i as f32).sin(), 0xFFE08A);
        }
        // snow on the mantel
        p.path(SNOW, 1.0, |k| {
            k.begin(-7.0, 70.0);
            k.bez(-6.0, 74.0, 4.0, 74.5, 8.0, 72.5);
            k.bez(14.0, 75.0, 24.0, 74.0, 30.0, 72.0);
            k.bez(40.0, 75.5, 52.0, 74.0, 58.0, 72.5);
            k.bez(66.0, 75.0, 82.0, 74.5, 91.0, 70.0);
            k.end();
        });
        // garland and blinking bulbs
        let gp = |x: f32| 65.5 - 2.6 * ((x + 6.0) / 96.0 * PI * 3.0).sin().abs();
        let mut x = -5.0;
        while x < 89.0 {
            let x2 = x + 4.0;
            p.line(x, gp(x), x2, gp(x2), 3.4, GREEN_DARK, 1.0);
            p.line(x, gp(x) + 0.8, x2, gp(x2) + 0.8, 1.2, 0x3D7A4E, 0.9);
            x = x2;
        }
        let nb = 10;
        for i in 0..nb {
            let bx = -2.0 + i as f32 * 9.6;
            let lv = self.bulb_level(i, nb, 0.0);
            p.rect(bx - 0.8, gp(bx) - 0.6, bx + 0.8, gp(bx) - 1.6, 0x3A3A40, 1.0);
            self.bulb(p, bx, gp(bx) - 3.2, 2.2, i, lv);
        }
        // stockings
        for (i, sx) in [3.0f32, 74.0].iter().enumerate() {
            let col = if i == 0 { RED } else { 0x2F7D4A };
            p.rect(*sx, 47.0, sx + 7.0, 61.0, col, 1.0);
            p.ellipse(sx + 5.0, 47.5, 5.5, 3.6, col, 1.0);
            p.rect(sx - 0.6, 56.5, sx + 7.6, 61.5, 0xF5F1EA, 1.0);
        }
    }

    // Tree: local units, y up, (0,0) bottom left
    fn draw_tree(&self, p: &Painter) {
        let t = self.t;
        let glow = self.st.glow;
        p.rect(19.0, 0.0, 25.0, 8.0, 0x6B4226, 1.0);
        let tiers: [(f32, f32, f32); 3] = [(6.0, 44.0, 30.0), (22.0, 34.0, 45.0), (37.0, 24.0, 59.0)];
        for &(by, w, top) in &tiers {
            p.path(GREEN, 1.0, |k| {
                k.begin(22.0 - w / 2.0, by);
                k.quad(22.0, by - 3.0, 22.0 + w / 2.0, by);
                k.to(22.0, top);
                k.end();
            });
            p.path(GREEN_DARK, 1.0, |k| {
                k.begin(22.0, by - 2.2);
                k.quad(22.0 + w / 4.0, by - 2.4, 22.0 + w / 2.0, by);
                k.to(22.0, top);
                k.end();
            });
            p.path(SNOW, 0.95, |k| {
                let l = 22.0 - w / 2.0;
                let r = 22.0 + w / 2.0;
                k.begin(l + 1.0, by + 0.5);
                k.quad(l + w * 0.25, by + 3.6, 22.0, by + 1.6);
                k.quad(r - w * 0.25, by + 3.6, r - 1.0, by + 0.5);
                k.quad(22.0, by - 2.4, l + 1.0, by + 0.5);
                k.end();
            });
        }
        // baubles
        let orn: [(f32, f32, u32); 6] = [
            (11.0, 12.0, 0xC8323A),
            (31.0, 13.0, GOLD),
            (15.0, 28.0, 0x3F7FC0),
            (29.0, 31.0, 0xC8323A),
            (22.0, 40.5, GOLD),
            (18.0, 51.0, 0xC8323A),
        ];
        for &(x, y, c) in &orn {
            p.circle(x, y, 2.3, c, 1.0);
            p.circle(x - 0.7, y + 0.7, 0.7, 0xFFFFFF, 0.8);
        }
        // string of fairy lights
        let lights: [(f32, f32); 17] = [
            (6.0, 10.0),
            (12.0, 9.0),
            (18.0, 10.0),
            (26.0, 9.5),
            (33.0, 10.0),
            (39.0, 9.0),
            (15.0, 19.0),
            (22.0, 18.0),
            (29.0, 19.0),
            (11.0, 26.0),
            (17.0, 25.0),
            (25.0, 26.0),
            (32.0, 25.0),
            (19.0, 34.0),
            (25.0, 33.5),
            (17.0, 43.0),
            (27.0, 44.0),
        ];
        let n = lights.len();
        for (i, &(x, y)) in lights.iter().enumerate() {
            let lv = self.bulb_level(i, n, 3.7);
            let idx = [1usize, 0, 2, 3][i % 4];
            self.bulb(p, x, y, 1.35, idx, lv);
        }
        // star: glow + slowly turning rays
        let (cx, cy) = (22.0, 62.5);
        let tw = 0.75 + 0.25 * (t * 2.2).sin();
        if glow {
            p.glow(cx, cy, 16.0 * tw, 16.0 * tw, G_GOLD, 0.85);
            let a0 = t * 0.6;
            for i in 0..4 {
                let a = a0 + i as f32 * PI / 2.0;
                let len = 9.0 + 3.0 * (t * 3.0 + i as f32).sin();
                p.line(cx, cy, cx + a.cos() * len, cy + a.sin() * len, 0.6, 0xFFF3C4, 0.55 * tw);
            }
        }
        p.path(GOLD, 1.0, |k| {
            let (ro, ri) = (5.4, 2.3);
            for i in 0..10 {
                let a = PI / 2.0 + i as f32 * PI / 5.0;
                let r = if i % 2 == 0 { ro } else { ri };
                let (x, y) = (cx + a.cos() * r, cy + a.sin() * r);
                if i == 0 {
                    k.begin(x, y);
                } else {
                    k.to(x, y);
                }
            }
            k.end();
        });
        p.circle(cx, cy, 1.4, 0xFFF6D8, 0.9 * tw);
    }

    // Snowman: local units, y up, x=0 centre
    fn draw_snowman(&self, p: &Painter) {
        let t = self.t;
        let wave = if self.wave >= 0.0 { (self.wave * 9.0).sin() * 14.0 * (self.wave * PI / 2.2).sin() } else { 0.0 };
        p.line(-9.0, 38.0, -22.0, 46.0, 1.7, 0x6B4A2E, 1.0);
        p.line(-18.0, 43.5, -21.0, 49.0, 1.3, 0x6B4A2E, 1.0);
        let a = (24.0 + wave) * PI / 180.0;
        let (ex, ey) = (9.0 + a.cos() * 15.0, 38.0 + a.sin() * 15.0);
        p.line(9.0, 38.0, ex, ey, 1.7, 0x6B4A2E, 1.0);
        p.line(
            ex - a.cos() * 4.0,
            ey - a.sin() * 4.0,
            ex - a.cos() * 4.0 + 2.5,
            ey - a.sin() * 4.0 + 4.5,
            1.3,
            0x6B4A2E,
            1.0,
        );
        for &(y, r) in &[(14.0f32, 15.0f32), (37.0, 11.0), (54.0, 8.2)] {
            p.circle(1.2, y - 1.2, r, 0xD5E0EE, 1.0);
            p.circle(-0.4, y + 0.4, r - 0.6, 0xF8FBFF, 1.0);
        }
        for y in [33.0f32, 38.0, 43.0] {
            p.circle(0.0, y, 1.2, COAL, 1.0);
        }
        let sw = (t * 1.8).sin() * 2.0;
        p.rrect(-9.0, 45.0, 9.0, 49.5, 2.0, RED, 1.0);
        p.path(RED, 1.0, |k| {
            k.begin(4.0, 47.0);
            k.to(8.0, 47.5);
            k.to(9.5 + sw, 36.5);
            k.to(5.5 + sw, 36.0);
            k.end();
        });
        p.line(-8.0, 46.3, 8.0, 46.3, 0.7, 0xF5F1EA, 0.9);
        p.line(-8.0, 48.2, 8.0, 48.2, 0.7, 0xF5F1EA, 0.9);
        let eye_ry = if self.blink > 0.0 { 0.25 } else { 1.25 };
        p.ellipse(-2.8, 56.5, 1.15, eye_ry, COAL, 1.0);
        p.ellipse(2.8, 56.5, 1.15, eye_ry, COAL, 1.0);
        p.path(0xEE8A2A, 1.0, |k| {
            k.begin(0.0, 54.6);
            k.to(9.0, 53.4);
            k.to(0.0, 52.2);
            k.end();
        });
        for i in 0..5 {
            let a = PI * (1.15 + i as f32 * 0.175);
            p.circle(a.cos() * 4.0, 52.5 + a.sin() * 3.0, 0.55, COAL, 1.0);
        }
        p.rect(-9.5, 60.5, 9.5, 62.6, 0x2B2B33, 1.0);
        p.rect(-6.0, 62.5, 6.0, 73.0, 0x2B2B33, 1.0);
        p.rect(-6.0, 63.0, 6.0, 65.6, RED, 1.0);
        p.path(SNOW, 0.95, |k| {
            k.begin(-6.3, 73.0);
            k.quad(0.0, 75.5, 6.3, 73.0);
            k.end();
        });
    }

    // Santa: local units, y down, facing right
    fn draw_santa(&self, p: &Painter) {
        let t = self.t;
        let deer = [34.0f32, 56.0, 78.0];
        p.line(8.0, -11.0, 34.0, -6.0, 0.8, 0xC9A44C, 1.0);
        p.line(34.0, -6.0, 78.0, -6.0, 0.8, 0xC9A44C, 1.0);
        for (i, &dx) in deer.iter().enumerate() {
            let lg = (t * 9.0 + i as f32 * 0.9).sin() * 4.0;
            let col = 0x8B5A3C;
            p.line(dx + 5.0, -3.0, dx + 5.0 + lg, 5.0, 1.4, 0x6E4630, 1.0);
            p.line(dx + 3.0, -3.0, dx + 3.0 - lg, 5.0, 1.4, 0x6E4630, 1.0);
            p.line(dx - 5.0, -3.0, dx - 5.0 - lg, 5.0, 1.4, 0x6E4630, 1.0);
            p.line(dx - 3.0, -3.0, dx - 3.0 + lg, 5.0, 1.4, 0x6E4630, 1.0);
            p.ellipse(dx, -6.0, 9.0, 4.5, col, 1.0);
            p.ellipse(dx - 9.0, -7.5, 1.8, 1.4, 0xF2EEE6, 1.0);
            p.line(dx + 6.0, -8.0, dx + 10.0, -13.5, 3.0, col, 1.0);
            p.ellipse(dx + 12.0, -15.0, 4.0, 2.6, col, 1.0);
            p.line(dx + 11.0, -17.0, dx + 9.0, -23.0, 0.9, 0x6B4A2E, 1.0);
            p.line(dx + 10.0, -20.0, dx + 7.0, -21.0, 0.9, 0x6B4A2E, 1.0);
            p.line(dx + 12.5, -17.0, dx + 14.0, -23.0, 0.9, 0x6B4A2E, 1.0);
            p.line(dx + 13.4, -20.5, dx + 16.0, -21.5, 0.9, 0x6B4A2E, 1.0);
            p.circle(dx + 13.0, -15.8, 0.6, COAL, 1.0);
            if i == 2 {
                if self.st.glow {
                    p.glow(dx + 16.2, -15.0, 5.0, 5.0, G_RED, 0.6 + 0.3 * (t * 5.0).sin());
                }
                p.circle(dx + 16.2, -15.0, 1.5, 0xE23B2E, 1.0);
            }
        }
        p.ellipse(-14.0, -9.0, 8.0, 9.0, 0x8B5E34, 1.0);
        p.line(-14.0, -17.0, -12.0, -19.0, 1.2, 0x6B4A2E, 1.0);
        p.ellipse(-4.0, -9.0, 7.0, 8.0, RED, 1.0);
        p.line(-1.0, -10.0, 8.0, -11.0, 2.6, RED, 1.0);
        p.circle(8.2, -11.0, 1.4, 0xF2EEE6, 1.0);
        p.circle(-1.0, -17.5, 4.2, 0xF2C9A8, 1.0);
        p.ellipse(0.2, -14.6, 4.4, 3.8, 0xF7F4EF, 1.0);
        p.path(RED, 1.0, |k| {
            k.begin(-5.2, -19.6);
            k.to(3.0, -20.5);
            k.quad(-3.0, -27.0, -9.5, -26.0);
            k.end();
        });
        p.rect(-5.6, -21.2, 3.6, -19.0, 0xF7F4EF, 1.0);
        p.circle(-9.8, -26.2, 1.8, 0xF7F4EF, 1.0);
        p.path(DEEP_RED, 1.0, |k| {
            k.begin(-22.0, -8.0);
            k.to(10.0, -8.0);
            k.bez(18.0, -8.0, 20.0, -2.0, 14.0, 2.0);
            k.to(-18.0, 2.0);
            k.bez(-22.0, 2.0, -24.0, -4.0, -22.0, -8.0);
            k.end();
        });
        p.line(-22.0, -7.6, 10.0, -7.6, 1.4, GOLD, 1.0);
        p.line(-12.0, 2.0, -12.0, 6.0, 1.2, 0x6B4A2E, 1.0);
        p.line(6.0, 2.0, 6.0, 6.0, 1.2, 0x6B4A2E, 1.0);
        p.line(-21.0, 6.0, 15.0, 6.0, 1.4, 0x6B4A2E, 1.0);
        p.line(15.0, 6.0, 20.0, 4.5, 1.4, 0x6B4A2E, 1.0);
        p.line(20.0, 4.5, 21.5, 2.0, 1.4, 0x6B4A2E, 1.0);
    }

    // ---------- Keyboard and RGB lighting ----------
    /// A colour per lamp, timed with the scene: fire flicker, bulb pattern, Santa's pass.
    pub fn kb_colors(&self, lamps: &[Lamp], out: &mut Vec<[u8; 3]>) {
        out.clear();
        let t = self.t;
        let mode = self.st.kb;
        let bright = [0.35, 0.65, 1.0][self.st.kb_bright as usize];
        let santa = self.santa_t();
        let nb = 10;
        for (li, l) in lamps.iter().enumerate() {
            let fire = |ph: f32| -> [f32; 3] {
                let i = fire_level(t, ph);
                let spark = {
                    let k = (t * 6.0).floor() + li as f32 * 17.0;
                    if hash(k) < 0.05 {
                        1.0 - (t * 6.0).fract()
                    } else {
                        0.0
                    }
                };
                let g = 18.0 + 100.0 * i + 90.0 * spark;
                [255.0 * i.max(spark), g * i.max(0.5), 10.0 * spark]
            };
            let ember = || -> [f32; 3] {
                let e = (0.5 + 0.3 * (t * 2.1 + l.t * 6.0).sin() + 0.15 * (t * 5.3 + l.t * 2.0).sin()).clamp(0.15, 1.0);
                [255.0 * e, (30.0 + 70.0 * e) * e, 0.0]
            };
            let lights = |count: usize| -> [f32; 3] {
                let idx = ((l.t * (count - 1) as f32).round() as usize).min(count - 1);
                let lv = self.bulb_level(idx, count, 0.0);
                let c = [[255.0, 30.0, 20.0], [255.0, 170.0, 30.0], [40.0, 230.0, 60.0], [60.0, 140.0, 255.0]][idx % 4];
                [c[0] * lv, c[1] * lv, c[2] * lv]
            };
            let snow = || -> [f32; 3] {
                let b = 0.55 + 0.25 * (t * 0.8 + l.t * 3.0).sin();
                let sp = (t * 1.7 + li as f32 * 2.39).sin().max(0.0).powi(24);
                [120.0 * b + 135.0 * sp, 170.0 * b + 85.0 * sp, 255.0 * b.max(sp)]
            };
            let mut c = match mode {
                2 => {
                    if l.key {
                        fire(l.t * 5.0)
                    } else {
                        ember()
                    }
                }
                3 => {
                    if l.key {
                        lights(4)
                    } else {
                        lights(nb)
                    }
                }
                4 => snow(),
                _ => {
                    if l.key {
                        fire(l.t * 5.0)
                    } else {
                        lights(nb)
                    }
                }
            };
            // while Santa crosses the screen a golden light crosses the keyboard too
            if let Some(sx) = santa {
                let g = (-((l.t - sx) / 0.13).powi(2)).exp();
                c = [c[0] + (255.0 - c[0]) * g, c[1] + (200.0 - c[1]) * g, c[2] + (80.0 - c[2]) * g];
            }
            out.push([
                (c[0] * bright).clamp(0.0, 255.0) as u8,
                (c[1] * bright).clamp(0.0, 255.0) as u8,
                (c[2] * bright).clamp(0.0, 255.0) as u8,
            ]);
        }
    }
}

/// Displays other than the main one get the snow and the frost, but not the fireplace, the
/// tree, the snowman or Santa.
fn mask(mut st: Settings, primary: bool) -> Settings {
    if !primary {
        st.fireplace = false;
        st.tree = false;
        st.snowman = false;
        st.santa = 0;
    }
    st
}

/// The tallest the snow on a pointer gets: in proportion to the pointer's size.
fn cap_tmax(sh: &Shape, s: f32) -> f32 {
    (0.26 * sh.h).clamp(4.0 * s, 12.0 * s)
}

/// How far down the pointer's top edge the snow reaches.
fn cap_depth(sh: &Shape, s: f32) -> f32 {
    (0.3 * sh.h).max(5.0 * s)
}

/// How thick the snow on the pointer is over each column of its top edge: thickest at the
/// highest point, thinning out down the slopes, softened over a few columns.
fn cap_thickness(sh: &Shape, amt: f32, s: f32) -> Vec<f32> {
    let (_, peak) = sh.peak();
    let depth = cap_depth(sh, s);
    let tmax = cap_tmax(sh, s) * amt.clamp(0.0, 1.0).powf(0.8);
    // a rounded heap on the highest point
    let raw: Vec<f32> = sh
        .top
        .iter()
        .map(|&y| if y.is_nan() { 0.0 } else { (1.0 - (y - peak) / depth).max(0.0).powf(0.8) * tmax })
        .collect();
    let k = (1.5 * s).round().max(1.0) as usize;
    let n = raw.len();
    (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(k), (i + k).min(n - 1));
            raw[a..=b].iter().sum::<f32>() / (b - a + 1) as f32
        })
        .collect()
}

// window snow rounds off towards the edges
fn edge_factor(i: usize, n: usize) -> f32 {
    let e = i.min(n.saturating_sub(1).saturating_sub(i)) as f32;
    (e / 4.0).clamp(0.15, 1.0)
}

fn taper(h: &mut [f32], cap_max: f32) {
    let n = h.len();
    for (i, v) in h.iter_mut().enumerate() {
        *v = v.min(cap_max * edge_factor(i, n));
    }
}

/// Frost on the glass in a screen corner: a thin crust of tiny needles right in the corner and
/// feather-like ice ferns growing in from the edges, fading towards the middle of the screen.
/// The corner is at (0, 0); the screen is towards +x and +y. Deterministic for a given seed.
fn draw_frost(p: &Painter, size: f32, s: f32, seed: u64, glow: bool) {
    let mut rng = Rng::new(seed);
    if glow {
        p.glow(0.0, 0.0, size * 0.85, size * 0.85, G_BLUE, 0.16);
    }
    // crust
    let crust = size * 0.3;
    for _ in 0..280 {
        let r = crust * rng.f().powf(0.7);
        let a = rng.range(0.0, PI / 2.0);
        let (x, y) = (r * a.cos(), r * a.sin());
        let na = rng.range(0.0, 2.0 * PI);
        let l = rng.range(2.0, 6.0) * s;
        let alpha = 0.1 + 0.45 * (1.0 - r / crust);
        p.line(x, y, x + na.cos() * l, y + na.sin() * l, 0.7 * s, 0xF2F8FF, alpha);
    }
    // feathers
    for i in 0..22 {
        let u = rng.f().powf(1.3) * size * 0.9;
        let (x0, y0) = if i % 2 == 0 { (u, 0.0) } else { (0.0, u) };
        let ang = PI * 0.25 + rng.range(-0.7, 0.7);
        let len = size * rng.range(0.18, 0.42) * (1.0 - 0.6 * u / size);
        frost_feather(p, &mut rng, (x0, y0), ang, len, s, size, 1);
    }
    for _ in 0..45 {
        let r = size * 0.8 * rng.f().powf(1.4);
        let a = rng.range(0.0, PI / 2.0);
        p.circle(r * a.cos(), r * a.sin(), rng.range(0.5, 1.3) * s, 0xFFFFFF, 0.55 * (1.0 - r / size));
    }
}

/// One ice feather: a fine stem with short needles on both sides, shorter towards the tip,
/// and now and then a smaller feather branching off.
#[allow(clippy::too_many_arguments)]
fn frost_feather(p: &Painter, rng: &mut Rng, from: (f32, f32), ang: f32, len: f32, s: f32, size: f32, depth: u32) {
    let seg = 3.0 * s;
    let n = (len / seg).max(1.0) as usize;
    let (mut x, mut y, mut a) = (from.0, from.1, ang);
    for i in 0..n {
        a += rng.range(-0.06, 0.06);
        let (nx, ny) = (x + a.cos() * seg, y + a.sin() * seg);
        let d = ((nx * nx + ny * ny).sqrt() / size).min(1.0);
        let alpha = 0.7 * (1.0 - d).powf(1.2);
        let t = i as f32 / n as f32;
        p.line(x, y, nx, ny, (1.1 - 0.6 * t) * s, 0xEEF7FF, alpha);
        let needle = (1.0 - t) * len * 0.16 + 1.5 * s;
        for side in [-1.0f32, 1.0] {
            let na = a + side * PI / 3.2;
            p.line(nx, ny, nx + na.cos() * needle, ny + na.sin() * needle, 0.6 * s, 0xEEF7FF, alpha * 0.8);
        }
        if depth > 0 && i % 6 == 3 && t < 0.7 {
            let side = if rng.f() < 0.5 { 1.0 } else { -1.0 };
            frost_feather(p, rng, (nx, ny), a + side * PI / 3.0, len * (1.0 - t) * 0.45, s, size, depth - 1);
        }
        x = nx;
        y = ny;
    }
}

/// Drop-shaped flame; (cx, by) is the middle of its base, y up.
fn flame(p: &Painter, cx: f32, by: f32, w: f32, h: f32, sway: f32, col: u32) {
    p.path(col, 0.95, |k| {
        let tipx = cx + sway;
        let tipy = by + h;
        k.begin(cx - w / 2.0, by);
        k.bez(cx - w / 2.0, by + h * 0.45, tipx - w * 0.1, by + h * 0.8, tipx, tipy);
        k.bez(tipx + w * 0.1, by + h * 0.8, cx + w / 2.0, by + h * 0.45, cx + w / 2.0, by);
        k.bez(cx + w / 2.0, by - w * 0.35, cx - w / 2.0, by - w * 0.35, cx - w / 2.0, by);
        k.end();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_snow_sits_on_top() {
        // an arrow 30 px tall: its tip (the hotspot) is the highest point, the edge falls away to the right
        let sh = Shape { x0: 0.0, top: (0..20).map(|i| i as f32).collect(), h: 30.0 };
        let th = cap_thickness(&sh, 1.0, 1.0);
        assert!(th[0] > 4.0 && th[0] <= 12.0);
        assert!(th[2] > th[10]);
        assert_eq!(th[19], 0.0);
        assert!(cap_thickness(&sh, 0.0, 1.0).iter().all(|&t| t == 0.0));
    }
}
