//! Ordered, single-batch vector overlay. Coordinates use a virtual 1600 x 900
//! canvas at 16:9. The same CPU paths feed native and browser renderers.
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, vec2};
use std::f32::consts::TAU;
pub type Color = [u8; 4];
pub const PAPER: Color = [255, 241, 205, 255];
pub const WHITE: Color = [255, 251, 232, 255];
pub const FOAM: Color = [116, 246, 223, 255];
pub const CORAL: Color = [255, 116, 86, 255];
pub const GOLD: Color = [250, 203, 121, 255];
pub const BRONZE: Color = [192, 135, 72, 255];
pub const INK: Color = [7, 18, 31, 255];
pub const BLUE: Color = [15, 38, 55, 255];
pub const GREY: Color = [173, 189, 188, 255];
pub fn fade(mut c: Color, t: f32) -> Color {
    c[3] = (c[3] as f32 * t).round() as u8;
    c
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Point {
    pos: [f32; 2],
    uv: [f32; 2],
    rgba: Color,
    kind: f32,
}
#[derive(Clone, Copy, Default)]
struct Glyph {
    advance: f32,
    lo: Vec2,
    hi: Vec2,
    uv0: Vec2,
    uv1: Vec2,
}
fn glyph(c: char) -> Glyph {
    const METRICS: &[u8] = include_bytes!("../assets/compass.bin");
    let point = if c == '　' { ' ' } else { c } as u32;
    let mut a = 0;
    let mut b = METRICS.len() / 40;
    while a < b {
        let i = (a + b) / 2;
        let data = &METRICS[i * 40..][..40];
        let code = u32::from_le_bytes(data[..4].try_into().unwrap());
        if code == point {
            let n = |idx: usize| f32::from_le_bytes(data[idx * 4..idx * 4 + 4].try_into().unwrap());
            return Glyph {
                advance: if c == '　' { 0.73 } else { n(1) },
                lo: vec2(n(2), -n(3)),
                hi: vec2(n(4), -n(5)),
                uv0: vec2(n(6), n(7)),
                uv1: vec2(n(8), n(9)),
            };
        } else if code < point {
            a = i + 1;
        } else {
            b = i;
        }
    }
    if c == '?' {
        Glyph::default()
    } else {
        glyph('?')
    }
}
pub fn polar(angle: f32) -> Vec2 {
    vec2(angle.sin(), -angle.cos())
}
/// Hit boxes are registered next to the text they belong to. Input is
/// normalized to the canvas, so the same hit test works at all UI scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Key(crate::play::Key),
    Song(u8),
    Menu(usize),
    Adjust(usize, i8),
}
#[derive(Clone, Copy)]
struct Hit {
    action: Action,
    center: Vec2,
    half: Vec2,
}
impl Hit {
    fn contains(self, point: Vec2) -> bool {
        (self.center - point).abs().cmple(self.half).all()
    }
}
pub struct Ink {
    pub page: crate::play::Page,
    pub safe_bottom: f32,
    hits: Vec<Hit>,
    cursor: Option<Vec2>,
    pub w: f32,
    pub h: f32,
    scale: Vec2,
    buf: Vec<Point>,
    pub alpha: f32,
    min_size: f32,
    unit: f32,
}
impl Default for Ink {
    fn default() -> Self {
        Self {
            page: crate::play::Page::Sail,
            safe_bottom: 0.,
            hits: vec![],
            cursor: None,
            w: 0.,
            h: 0.,
            scale: Vec2::ONE,
            buf: Vec::new(),
            alpha: 1.,
            min_size: 0.,
            unit: 1.,
        }
    }
}
impl Ink {
    pub fn begin(&mut self, w: u32, h: u32, ui: u8) {
        self.buf.clear();
        self.hits.clear();
        self.alpha = 1.;
        let base = (h as f32 / 900.).min(w as f32 / 1312.);
        let scale = base * ui as f32 * 0.1;
        self.unit = scale.max(0.0001);
        self.safe_bottom = 0.;
        self.min_size = 0.;
        self.w = w as f32 / scale;
        self.h = h as f32 / scale;
        self.scale = vec2(self.w.recip(), self.h.recip());
    }
    /// Target a 13-pixel reading size at 540p. Denser pages have smaller
    /// labels and adjust individual text runs to the available column width.
    pub fn readable(&mut self, sailing: bool) {
        self.min_size = (13. / self.unit).min(if sailing { 21.7 } else { 20.5 });
    }
    pub fn zone(&mut self, center: Vec2, size: Vec2, action: Action) -> bool {
        let hit = Hit {
            action,
            center,
            half: size * 0.5,
        };
        let hover = self.cursor.is_some_and(|q| hit.contains(q * self.size()));
        self.hits.push(hit);
        hover
    }
    pub fn cursor(&mut self, q: Vec2) -> Option<Action> {
        self.cursor =
            (q.is_finite() && q.min_element() >= 0. && q.max_element() <= 1.).then_some(q);
        let mouse = self.cursor? * self.size();
        self.hits
            .iter()
            .rev()
            .find(|h| h.contains(mouse))
            .map(|h| h.action)
    }
    pub fn bottom(&self) -> f32 {
        self.h - self.safe_bottom
    }
    pub fn size(&self) -> Vec2 {
        vec2(self.w, self.h)
    }
    pub fn center(&self) -> Vec2 {
        self.size() * 0.5
    }
    pub fn vertices(&self) -> &[Point] {
        &self.buf
    }
    fn pt(&self, p: Vec2, c: Color) -> Point {
        Point {
            pos: (p * self.scale).to_array(),
            uv: [0.; 2],
            rgba: fade(c, self.alpha),
            kind: 0.,
        }
    }
    pub fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color) {
        self.buf
            .extend_from_slice(&[self.pt(a, color), self.pt(b, color), self.pt(c, color)]);
    }
    fn quad(&mut self, p: [Point; 4]) {
        self.buf
            .extend_from_slice(&[p[0], p[1], p[2], p[2], p[3], p[0]]);
    }
    pub fn shape(&mut self, points: &[Vec2], color: Color) {
        for i in 2..points.len() {
            self.tri(points[0], points[i - 1], points[i], color);
        }
    }
    pub fn rect(&mut self, p: Vec2, size: Vec2, c: Color) {
        self.grad(p, size, c, c, false);
    }
    pub fn grad(&mut self, p: Vec2, size: Vec2, from: Color, to: Color, across: bool) {
        self.quad([
            self.pt(p, from),
            self.pt(p + Vec2::X * size.x, if across { to } else { from }),
            self.pt(p + size, to),
            self.pt(p + Vec2::Y * size.y, if across { from } else { to }),
        ]);
    }
    fn textured(&mut self, lo: Vec2, hi: Vec2, a: Vec2, b: Vec2, c: Color, kind: f32) {
        let p = |x: Vec2, y: Vec2| Point {
            pos: (x * self.scale).to_array(),
            uv: y.to_array(),
            rgba: fade(c, self.alpha),
            kind,
        };
        self.quad([
            p(lo, a),
            p(vec2(hi.x, lo.y), vec2(b.x, a.y)),
            p(hi, b),
            p(vec2(lo.x, hi.y), vec2(a.x, b.y)),
        ]);
    }
    pub fn painting(&mut self, n: u32, pos: Vec2, size: Vec2, alpha: f32) {
        let center = vec2((n % 2) as f32, (n / 2) as f32) * 0.5 + Vec2::splat(0.25);
        let fit = size / size.max_element() * 0.249;
        self.textured(
            pos,
            pos + size,
            center - fit,
            center + fit,
            fade([255; 4], alpha),
            2.,
        );
    }
    pub fn line(&mut self, a: Vec2, b: Vec2, w: f32, c: Color) {
        let dir = (b - a).normalize_or_zero();
        if dir == Vec2::ZERO {
            return;
        }
        let extent = w * 0.5 + 0.86 / self.unit;
        let edge = dir.perp() * extent;
        let point = |p, d| self.stroke(p, d, w, c);
        self.quad([
            point(a - edge, -extent),
            point(b - edge, -extent),
            point(b + edge, extent),
            point(a + edge, extent),
        ]);
    }
    fn stroke(&self, p: Vec2, d: f32, w: f32, c: Color) -> Point {
        Point {
            pos: (p * self.scale).to_array(),
            uv: [d * self.unit, 0.5 * w * self.unit],
            rgba: fade(c, self.alpha),
            kind: 3.,
        }
    }
    pub fn path(&mut self, pts: &[Vec2], width: f32, color: Color) {
        for l in pts.windows(2) {
            self.line(l[0], l[1], width, color);
        }
    }
    pub fn outline(&mut self, pos: Vec2, size: Vec2, w: f32, c: Color) {
        self.path(
            &[
                pos,
                pos + Vec2::X * size.x,
                pos + size,
                pos + Vec2::Y * size.y,
                pos,
            ],
            w,
            c,
        );
    }
    pub fn arc(&mut self, p: Vec2, r: f32, from: f32, to: f32, w: f32, c: Color) {
        let n = ((to - from).abs() * r.sqrt() * 1.67).ceil().clamp(3., 180.) as usize;
        let mut v = polar(from);
        for j in 1..=n {
            let u = polar(from + (to - from) * j as f32 / n as f32);
            let extent = w * 0.5 + 0.86 / self.unit;
            let a = (r - extent).max(0.);
            let b = r + extent;
            let point = |dir: Vec2, k: f32| self.stroke(p + dir * k, k - r, w, c);
            self.quad([point(v, a), point(v, b), point(u, b), point(u, a)]);
            v = u;
        }
    }
    pub fn circle(&mut self, p: Vec2, r: f32, w: f32, c: Color) {
        self.arc(p, r, 0., TAU, w, c);
    }
    pub fn disc(&mut self, p: Vec2, r: f32, c: Color) {
        let radius = (r * self.unit).max(0.01);
        let edge = Vec2::splat(1. + 0.85 / radius);
        self.textured(p - edge * r, p + edge * r, -edge, edge, c, 4.);
    }
    pub fn star(&mut self, p: Vec2, outer: f32, inner: f32, c: Color) {
        for i in 0..4 {
            let dir = polar(i as f32 * TAU * 0.25);
            self.tri(
                p + dir.perp() * inner,
                p - dir.perp() * inner,
                p + dir * outer,
                c,
            );
        }
    }
    pub fn diamond(&mut self, p: Vec2, r: f32, w: f32, c: Color) {
        self.path(
            &[
                p - Vec2::Y * r,
                p + Vec2::X * r,
                p + Vec2::Y * r,
                p - Vec2::X * r,
                p - Vec2::Y * r,
            ],
            w,
            c,
        );
    }
    pub fn arrow(&mut self, p: Vec2, dir: Vec2, size: f32, c: Color) {
        let tip = p + dir * size;
        let end = p - dir * size * 0.68;
        for side in [-1., 1.] {
            self.tri(
                tip,
                p - dir * size * 0.28,
                end + dir.perp() * side * size * 0.64,
                c,
            );
        }
    }
    pub fn width(s: &str, px: f32, spacing: f32) -> f32 {
        s.chars()
            .map(|c| glyph(c).advance * px + spacing)
            .sum::<f32>()
            - spacing
    }
    fn draw_run(&mut self, at: Vec2, px: f32, s: &str, c: Color, spacing: f32) {
        let mut pos = at + Vec2::Y * px * 0.375;
        for ch in s.chars() {
            let g = glyph(ch);
            if g.hi != g.lo {
                self.textured(pos + g.lo * px, pos + g.hi * px, g.uv0, g.uv1, c, 1.);
            }
            pos.x += g.advance * px + spacing;
        }
    }
    pub fn letters(&mut self, p: Vec2, px: f32, s: &str, c: Color, spacing: f32, anchor: f32) {
        let px = px.max(self.min_size);
        let base = p - Vec2::X * Self::width(s, px, spacing) * anchor;
        if c[3] > 0 {
            let dark = fade(INK, 0.79 * c[3] as f32 / 255.);
            self.draw_run(base + vec2(0.75, 1.95), px, s, dark, spacing);
            self.draw_run(base, px, s, c, spacing);
        }
    }
    pub fn left(&mut self, p: Vec2, px: f32, s: &str, c: Color) {
        self.letters(p, px, s, c, 0.7, 0.);
    }
    pub fn label(&mut self, p: Vec2, px: f32, s: &str, c: Color) {
        self.letters(p, px, s, c, 0.7, 0.5);
    }
    pub fn right(&mut self, p: Vec2, px: f32, s: &str, c: Color) {
        self.letters(p, px, s, c, 0.7, 1.);
    }
    pub fn keycap(&mut self, p: Vec2, s: &str, c: Color) {
        let size = vec2((Self::width(s, 15., 0.5) + 16.).max(28.), 26.);
        let a = p - 0.5 * size;
        self.rect(a, size, fade(INK, 0.8));
        self.outline(a, size, 1.15, fade(c, 0.77));
        self.label(p - Vec2::Y * 0.7, 15., s, c);
    }
    pub fn rule(&mut self, p: Vec2, width: f32) {
        for s in [-1., 1.] {
            let a = p + Vec2::X * s * 9.;
            self.grad(
                a,
                vec2(s * (width * 0.5 - 9.), 1.2),
                fade(GOLD, 0.92),
                fade(GOLD, 0.03),
                true,
            );
        }
        self.diamond(p, 5.3, 1.25, GOLD);
        self.star(p, 3.6, 1.1, PAPER);
    }
}
