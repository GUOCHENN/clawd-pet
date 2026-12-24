//! Pixel renderer. The active drawing is point-sampled onto a tiny canvas where one pixel is one
//! art pixel; every pixel is snapped to Clawd's palette with a hard alpha cut, so tilts and
//! squashes come out as stair-stepped pixel art with no blurry edges.

use crate::rig::*;
use crate::scene::*;

pub const LO_W: usize = (STAGE_W / PIXEL) as usize;
pub const LO_H: usize = (STAGE_H / PIXEL) as usize;

/// One 0xAARRGGBB value per art pixel; alpha is always 0 or 255.
pub type Frame = Vec<u32>;

pub struct Renderer {
    palette: Vec<[u8; 3]>,
    buf: Vec<[f32; 4]>,
}

#[derive(Clone)]
struct State {
    m: Aff,
    opacity: f64,
    clips: Vec<(Aff, [f64; 4])>,
    /// Skew the parent applied, which "square" children undo.
    skew: f64,
}

impl Renderer {
    /// The palette is every colour used in the drawings plus the costume colours.
    pub fn new(sc: &Scene) -> Renderer {
        let mut palette: Vec<[u8; 3]> = PALETTE_KEYS.chars().map(palette_color).collect();
        palette.extend([[0, 0, 0], [255, 255, 255]]);
        for n in &sc.nodes {
            if let Kind::Rect { rgb, .. } = n.kind {
                palette.push(rgb);
            }
        }
        palette.sort();
        palette.dedup();
        Renderer { palette, buf: vec![[0.0; 4]; LO_W * LO_H] }
    }

    fn nearest(&self, c: [f32; 3]) -> [u8; 3] {
        let d = |p: &[u8; 3]| (0..3).map(|i| (p[i] as f32 - c[i]).powi(2)).sum::<f32>();
        *self.palette.iter().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap()
    }

    pub fn draw(&mut self, sc: &Scene, rig: &Rig, sheet: Sheet) -> Frame {
        self.buf.fill([0.0; 4]);
        let place = &rig.place[&sheet];
        // whole-pet squash and sway about the point between the feet
        let (ox, oy) = (STAGE_W / 2.0, STAGE_H - 4.0);
        let m = Aff::translate(ox, oy)
            .then(sc.nodes[rig.pet].anim.matrix())
            .then(Aff::translate(-ox, -oy))
            .then(Aff::translate(place.x0, place.y0))
            .then(Aff::scale(SCALE, SCALE));
        self.node(sc, place.root, &State { m, opacity: 1.0, clips: vec![], skew: 0.0 }, sheet == Sheet::Walk);
        // neighbouring pixels are nearly always the same colour, so remember the last lookup
        let (mut last, mut found) = ([-1.0; 4], 0);
        self.buf
            .iter()
            .map(|p| {
                if p[3] < 0.5 {
                    return 0;
                }
                if *p != last {
                    let [r, g, b] = self.nearest([p[0] / p[3], p[1] / p[3], p[2] / p[3]]);
                    (last, found) = (*p, u32::from_be_bytes([255, r, g, b]));
                }
                found
            })
            .collect()
    }

    fn node(&mut self, sc: &Scene, id: Id, st: &State, lean: bool) {
        let n = &sc.nodes[id];
        let opacity = st.opacity * n.opacity * n.css_opacity;
        if !n.shown || opacity <= 0.0 {
            return;
        }
        let (own, skew) = if lean && n.lean { n.anim.leaned() } else { (n.anim.matrix(), 0.0) };
        let mut m = st.m.then(n.base).then(own);
        if n.square && st.skew != 0.0 {
            // faces lean along with the body but stay square: un-skew about their own centre
            let b = sc.bbox(id);
            if b[0] < b[2] {
                let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
                m = m.then(Aff::translate(cx, cy)).then(Aff::skew_x(-st.skew)).then(Aff::translate(-cx, -cy));
            }
        }
        match n.kind {
            Kind::Rect { x, y, w, h, rgb } => self.rect(m, [x, y, w, h], rgb, opacity as f32, &st.clips),
            Kind::Group => {
                let mut clips = st.clips.clone();
                for c in &n.clips {
                    let follow = c.follow.map_or(Aff::ID, |f| if lean { sc.nodes[f].anim.leaned().0 } else { Aff::ID });
                    if let Some(inv) = m.then(follow).inverse() {
                        clips.push((inv, c.rect));
                    }
                }
                let inner = State { m, opacity, clips, skew };
                for &c in &n.children {
                    self.node(sc, c, &inner, lean);
                }
            }
        }
    }

    fn rect(&mut self, m: Aff, r: [f64; 4], rgb: [u8; 3], alpha: f32, clips: &[(Aff, [f64; 4])]) {
        let Some(inv) = m.inverse() else { return };
        let corners = [(r[0], r[1]), (r[0] + r[2], r[1]), (r[0], r[1] + r[3]), (r[0] + r[2], r[1] + r[3])].map(|(x, y)| m.apply(x, y));
        let span = |f: fn(&(f64, f64)) -> f64, max: usize| {
            let lo = corners.iter().map(f).fold(f64::MAX, f64::min) / PIXEL;
            let hi = corners.iter().map(f).fold(f64::MIN, f64::max) / PIXEL;
            (lo.floor().max(0.0) as usize, (hi.ceil().max(0.0) as usize).min(max))
        };
        let ((x0, x1), (y0, y1)) = (span(|p| p.0, LO_W), span(|p| p.1, LO_H));
        let inside = |(x, y): (f64, f64), r: &[f64; 4]| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
        // nearly every rectangle is upright: test whole rows at once there
        let upright = clips.is_empty() && m.b == 0.0 && m.c == 0.0;
        for py in y0..y1 {
            if upright && !inside(inv.apply(corners[0].0.min(corners[1].0) + 1e-6, py as f64 * PIXEL + 2.5), &r) {
                continue;
            }
            for px in x0..x1 {
                // the sample sits just past the middle of the art pixel, like the original 4x canvas
                let (sx, sy) = (px as f64 * PIXEL + 2.5, py as f64 * PIXEL + 2.5);
                if !inside(inv.apply(sx, sy), &r) || !clips.iter().all(|(ci, cr)| inside(ci.apply(sx, sy), cr)) {
                    continue;
                }
                let p = &mut self.buf[py * LO_W + px];
                for i in 0..3 {
                    p[i] = rgb[i] as f32 * alpha + p[i] * (1.0 - alpha);
                }
                p[3] = alpha + p[3] * (1.0 - alpha);
            }
        }
    }
}
