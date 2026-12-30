//! A tiny scene: sprites made of rectangles, each with an affine transform.
//!
//! Everything is measured in art pixels. Transforms are kept as GSAP-style components (x, y,
//! rotation, scale, origin) so the tween engine can animate them one by one and the renderer can
//! turn them into whole-pixel poses.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aff {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Aff {
    pub const ID: Aff = Aff { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
    pub fn translate(x: f64, y: f64) -> Aff {
        Aff { e: x, f: y, ..Aff::ID }
    }
    pub fn scale(x: f64, y: f64) -> Aff {
        Aff { a: x, d: y, ..Aff::ID }
    }
    pub fn rotate(deg: f64) -> Aff {
        // exact for quarter turns, so flips stay on the pixel grid
        let (s, c) = match deg.rem_euclid(360.0) {
            r if r == 0.0 => (0.0, 1.0),
            r if r == 90.0 => (1.0, 0.0),
            r if r == 180.0 => (0.0, -1.0),
            r if r == 270.0 => (-1.0, 0.0),
            r => r.to_radians().sin_cos(),
        };
        Aff { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }
    /// `self * o`: apply `o` first, then `self`.
    pub fn then(self, o: Aff) -> Aff {
        Aff {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            e: self.a * o.e + self.c * o.f + self.e,
            f: self.b * o.e + self.d * o.f + self.f,
        }
    }
    pub fn apply(self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }
    pub fn inverse(self) -> Option<Aff> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-9 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Aff { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) })
    }
}

pub type Id = usize;

/// Animated transform components, with the same meaning as GSAP's SVG transform cache.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anim {
    pub x: f64,
    pub y: f64,
    pub rot: f64,
    pub sx: f64,
    pub sy: f64,
    pub ox: f64,
    pub oy: f64,
    /// Compensation that keeps the drawing still when its origin changes ("smooth origin").
    pub off_x: f64,
    pub off_y: f64,
}

impl Default for Anim {
    fn default() -> Self {
        Anim { x: 0.0, y: 0.0, rot: 0.0, sx: 1.0, sy: 1.0, ox: 0.0, oy: 0.0, off_x: 0.0, off_y: 0.0 }
    }
}

impl Anim {
    fn place(&self, linear: Aff) -> Aff {
        Aff::translate(self.x + self.off_x + self.ox, self.y + self.off_y + self.oy)
            .then(linear)
            .then(Aff::translate(-self.ox, -self.oy))
    }
    pub fn matrix(&self) -> Aff {
        if *self == Anim::default() {
            return Aff::ID;
        }
        self.place(Aff::rotate(self.rot).then(Aff::scale(self.sx, self.sy)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub rgb: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct Node {
    pub rects: Vec<Rect>,
    pub anim: Anim,
    pub opacity: f64,
}

#[derive(Default)]
pub struct Scene {
    pub nodes: Vec<Node>,
}

pub fn parse_hex(c: &str) -> [u8; 3] {
    let v = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).unwrap_or(0);
    [v(1), v(3), v(5)]
}

impl Scene {
    pub fn group(&mut self) -> Id {
        self.nodes.push(Node { rects: vec![], anim: Anim::default(), opacity: 1.0 });
        self.nodes.len() - 1
    }
    pub fn rect(&mut self, id: Id, x: f64, y: f64, w: f64, h: f64, rgb: [u8; 3]) {
        self.nodes[id].rects.push(Rect { x, y, w, h, rgb });
    }

    /// Bounding box before the node's own transform: x0, y0, x1, y1.
    pub fn bbox(&self, id: Id) -> [f64; 4] {
        self.nodes[id].rects.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, r| {
            [b[0].min(r.x), b[1].min(r.y), b[2].max(r.x + r.w), b[3].max(r.y + r.h)]
        })
    }

    /// Changes the pivot without moving the drawing, as GSAP's smoothOrigin does.
    pub fn set_origin(&mut self, id: Id, origin: Origin) {
        let m = self.nodes[id].anim.matrix();
        let (nx, ny) = match origin {
            Origin::At(x, y) => match m.inverse() {
                Some(inv) => inv.apply(x, y),
                None => (x, y),
            },
            Origin::Pct(px, py) => {
                let b = self.bbox(id);
                if b[0] > b[2] {
                    return;
                }
                (b[0] + (b[2] - b[0]) * px / 100.0, b[1] + (b[3] - b[1]) * py / 100.0)
            }
        };
        let a = &mut self.nodes[id].anim;
        let (dx, dy) = (nx - a.ox, ny - a.oy);
        a.off_x += dx * m.a + dy * m.c - dx;
        a.off_y += dx * m.b + dy * m.d - dy;
        a.ox = nx;
        a.oy = ny;
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Origin {
    /// An art pixel, measured like the sprites.
    At(f64, f64),
    /// Percent of the element's bounding box (GSAP `transformOrigin`).
    Pct(f64, f64),
}
