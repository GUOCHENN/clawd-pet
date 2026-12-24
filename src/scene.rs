//! A tiny retained scene graph: groups and rectangles with affine transforms.
//!
//! Every Clawd drawing is made only of `<rect>`s, so this is all of SVG we need. Transforms are
//! kept as GSAP-style components (x, y, rotation, scale, origin) so the tween engine can animate
//! them one by one and the renderer can turn small tilts into pixel-art skews.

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
    pub fn skew_x(deg: f64) -> Aff {
        Aff { c: deg.to_radians().tan(), ..Aff::ID }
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Group,
    Rect { x: f64, y: f64, w: f64, h: f64, rgb: [u8; 3] },
}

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
    /// Pixel artists lean a sprite instead of rotating it a few degrees: keep whole quarter turns,
    /// turn the rest into a horizontal skew. Returns the matrix and the skew applied (degrees).
    pub fn leaned(&self) -> (Aff, f64) {
        let quarter = (self.rot / 90.0).round() * 90.0;
        let rest = self.rot - quarter;
        if self.rot == 0.0 || rest.abs() < 0.01 {
            return (self.matrix(), 0.0);
        }
        let linear = Aff::rotate(quarter).then(Aff::skew_x(-rest)).then(Aff::scale(self.sx, self.sy));
        (self.place(linear), -rest)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Clip {
    pub rect: [f64; 4],
    /// The clip rectangle moves with this node's own transform (legs tucked under the body).
    pub follow: Option<Id>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    pub name: String,
    pub children: Vec<Id>,
    pub base: Aff,
    pub anim: Anim,
    /// `opacity` attribute (accessories, hidden faces) and CSS opacity (eyes), multiplied.
    pub opacity: f64,
    pub css_opacity: f64,
    pub shown: bool,
    pub clips: Vec<Clip>,
    /// Lean instead of rotate when this node is tilted.
    pub lean: bool,
    /// Stay square while the parent leans (faces).
    pub square: bool,
}

impl Node {
    fn new(kind: Kind) -> Node {
        Node {
            kind,
            name: String::new(),
            children: vec![],
            base: Aff::ID,
            anim: Anim::default(),
            opacity: 1.0,
            css_opacity: 1.0,
            shown: true,
            clips: vec![],
            lean: false,
            square: false,
        }
    }
}

#[derive(Default)]
pub struct Scene {
    pub nodes: Vec<Node>,
}

pub struct SvgDoc {
    pub root: Id,
    pub w: f64,
    pub h: f64,
}

pub fn parse_hex(c: &str) -> [u8; 3] {
    match c {
        "black" => return [0, 0, 0],
        "white" => return [255, 255, 255],
        _ => {}
    }
    let h = c.trim_start_matches('#');
    let v = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    [v(0), v(2), v(4)]
}

fn parse_transform(s: &str) -> Aff {
    let mut m = Aff::ID;
    for part in s.split(')') {
        let Some((name, args)) = part.split_once('(') else { continue };
        let v: Vec<f64> = args.split([' ', ',']).filter_map(|t| t.parse().ok()).collect();
        let g = |i: usize| v.get(i).copied().unwrap_or(0.0);
        let t = match name.trim().trim_start_matches(',').trim() {
            "translate" => Aff::translate(g(0), g(1)),
            "scale" => Aff::scale(g(0), v.get(1).copied().unwrap_or(g(0))),
            "rotate" => Aff::translate(g(1), g(2)).then(Aff::rotate(g(0))).then(Aff::translate(-g(1), -g(2))),
            "matrix" => Aff { a: g(0), b: g(1), c: g(2), d: g(3), e: g(4), f: g(5) },
            _ => Aff::ID,
        };
        m = m.then(t);
    }
    m
}

impl Scene {
    pub fn group(&mut self, parent: Option<Id>) -> Id {
        self.push(Node::new(Kind::Group), parent)
    }
    pub fn rect(&mut self, parent: Id, x: f64, y: f64, w: f64, h: f64, rgb: [u8; 3]) -> Id {
        self.push(Node::new(Kind::Rect { x, y, w, h, rgb }), Some(parent))
    }
    pub fn push(&mut self, n: Node, parent: Option<Id>) -> Id {
        self.nodes.push(n);
        let id = self.nodes.len() - 1;
        if let Some(p) = parent {
            self.nodes[p].children.push(id);
        }
        id
    }
    /// Moves an existing child so it is drawn just before `before`.
    pub fn move_before(&mut self, parent: Id, child: Id, before: Id) {
        let kids = &mut self.nodes[parent].children;
        kids.retain(|&k| k != child);
        let at = kids.iter().position(|&k| k == before).unwrap_or(kids.len());
        kids.insert(at, child);
    }

    pub fn load_svg(&mut self, markup: &str) -> SvgDoc {
        let doc = roxmltree::Document::parse(markup).expect("bundled SVG is valid");
        let svg = doc.root_element();
        let vb: Vec<f64> =
            svg.attribute("viewBox").unwrap_or("0 0 1 1").split_whitespace().filter_map(|v| v.parse().ok()).collect();
        let root = self.group(None);
        self.load_children(svg, root);
        SvgDoc { root, w: vb[2], h: vb[3] }
    }

    fn load_children(&mut self, el: roxmltree::Node, parent: Id) {
        for c in el.children().filter(|c| c.is_element()) {
            let num = |k: &str| c.attribute(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            let kind = match c.tag_name().name() {
                "g" => Kind::Group,
                "rect" => Kind::Rect {
                    x: num("x"),
                    y: num("y"),
                    w: num("width"),
                    h: num("height"),
                    rgb: parse_hex(c.attribute("fill").unwrap_or("black")),
                },
                _ => continue, // <defs>: the only clip path is rebuilt in rig.rs
            };
            let mut n = Node::new(kind);
            n.name = c.attribute("id").unwrap_or("").to_string();
            n.base = c.attribute("transform").map(parse_transform).unwrap_or(Aff::ID);
            n.shown = c.attribute("display") != Some("none") && !c.attribute("style").unwrap_or("").contains("display:none");
            let id = self.push(n, Some(parent));
            self.load_children(c, id);
        }
    }

    pub fn find(&self, root: Id, name: &str) -> Option<Id> {
        for &c in &self.nodes[root].children {
            if self.nodes[c].name == name {
                return Some(c);
            }
            if let Some(f) = self.find(c, name) {
                return Some(f);
            }
        }
        None
    }
    pub fn child_groups(&self, root: Id) -> Vec<Id> {
        self.nodes[root].children.iter().copied().filter(|&c| self.nodes[c].kind == Kind::Group).collect()
    }

    /// Bounding box in the node's own coordinate space (its own transform is not applied).
    pub fn bbox(&self, id: Id) -> [f64; 4] {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut add = |x: f64, y: f64| {
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        };
        match self.nodes[id].kind {
            Kind::Rect { x, y, w, h, .. } => {
                add(x, y);
                add(x + w, y + h);
            }
            Kind::Group => {
                for &c in &self.nodes[id].children {
                    let k = self.bbox(c);
                    if k[0] > k[2] {
                        continue;
                    }
                    let m = self.nodes[c].base.then(self.nodes[c].anim.matrix());
                    for (x, y) in [(k[0], k[1]), (k[2], k[1]), (k[0], k[3]), (k[2], k[3])] {
                        let p = m.apply(x, y);
                        add(p.0, p.1);
                    }
                }
            }
        }
        b
    }

    /// Changes the pivot without moving the drawing, as GSAP's smoothOrigin does.
    pub fn set_origin(&mut self, id: Id, origin: Origin) {
        let m = self.nodes[id].anim.matrix();
        let (nx, ny) = match origin {
            Origin::Svg(x, y) => match m.inverse() {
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

    pub fn show_only(&mut self, frames: &[Id], idx: usize) {
        for (i, &f) in frames.iter().enumerate() {
            self.nodes[f].shown = i == idx;
        }
    }
    pub fn reset(&mut self, id: Id) {
        self.nodes[id].anim = Anim::default();
        self.nodes[id].css_opacity = 1.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Origin {
    /// A point in the SVG's coordinate system (GSAP `svgOrigin`).
    Svg(f64, f64),
    /// Percent of the element's bounding box (GSAP `transformOrigin`).
    Pct(f64, f64),
}
