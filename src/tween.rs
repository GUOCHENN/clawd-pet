//! A small animation engine with GSAP timeline semantics: absolute start times, lazy start values,
//! yoyo / repeat, keyframes, relative values and the same easing curves.

use crate::scene::{Id, Origin, Scene};
use crate::sound::Sfx;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    Lin,
    In(i32),
    Out(i32),
    InOut(i32),
    SineIn,
    SineOut,
    SineInOut,
    BackIn(f64),
    BackOut(f64),
    BounceOut,
    ElasticOut(f64, f64),
    Steps(u32),
}

// GSAP names: power1 = quadratic, power2 = cubic, power3 = quartic
pub const P1_IN: Ease = Ease::In(2);
pub const P1_OUT: Ease = Ease::Out(2);
pub const P1_IO: Ease = Ease::InOut(2);
pub const P2_IN: Ease = Ease::In(3);
pub const P2_OUT: Ease = Ease::Out(3);
pub const P2_IO: Ease = Ease::InOut(3);
pub const P3_IN: Ease = Ease::In(4);

impl Ease {
    pub fn at(self, p: f64) -> f64 {
        let p = p.clamp(0.0, 1.0);
        if p >= 1.0 {
            return 1.0;
        }
        match self {
            Ease::Lin => p,
            Ease::In(n) => p.powi(n),
            Ease::Out(n) => 1.0 - (1.0 - p).powi(n),
            Ease::InOut(n) if p < 0.5 => (p * 2.0).powi(n) / 2.0,
            Ease::InOut(n) => 1.0 - ((1.0 - p) * 2.0).powi(n) / 2.0,
            Ease::SineIn => 1.0 - (p * PI / 2.0).cos(),
            Ease::SineOut => (p * PI / 2.0).sin(),
            Ease::SineInOut => -((PI * p).cos() - 1.0) / 2.0,
            Ease::BackIn(o) => 1.0 - Ease::BackOut(o).at_raw(1.0 - p),
            Ease::BackOut(_) => self.at_raw(p),
            Ease::BounceOut => {
                const N1: f64 = 1.0 / 2.75;
                if p < N1 {
                    7.5625 * p * p
                } else if p < 2.0 * N1 {
                    7.5625 * (p - 1.5 / 2.75).powi(2) + 0.75
                } else if p < 2.5 * N1 {
                    7.5625 * (p - 2.25 / 2.75).powi(2) + 0.9375
                } else {
                    7.5625 * (p - 2.625 / 2.75).powi(2) + 0.984375
                }
            }
            Ease::ElasticOut(amp, period) => {
                let p1 = amp.max(1.0);
                let p2 = period / amp.min(1.0);
                let p3 = p2 / (2.0 * PI) * (1.0 / p1).asin();
                p1 * 2f64.powf(-10.0 * p) * ((p - p3) * 2.0 * PI / p2).sin() + 1.0
            }
            Ease::Steps(n) => ((n + 1) as f64 * p).floor() / n as f64,
        }
    }
    fn at_raw(self, p: f64) -> f64 {
        match self {
            Ease::BackOut(o) => {
                let q = p - 1.0;
                q * q * ((o + 1.0) * q + o) + 1.0
            }
            _ => self.at(p),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prop {
    X,
    Y,
    Rot,
    Sx,
    Sy,
    /// `opacity` attribute
    Op,
    /// CSS opacity
    Css,
}

impl Scene {
    pub fn get(&self, id: Id, p: Prop) -> f64 {
        let n = &self.nodes[id];
        match p {
            Prop::X => n.anim.x,
            Prop::Y => n.anim.y,
            Prop::Rot => n.anim.rot,
            Prop::Sx => n.anim.sx,
            Prop::Sy => n.anim.sy,
            Prop::Op => n.opacity,
            Prop::Css => n.css_opacity,
        }
    }
    pub fn put(&mut self, id: Id, p: Prop, v: f64) {
        let n = &mut self.nodes[id];
        match p {
            Prop::X => n.anim.x = v,
            Prop::Y => n.anim.y = v,
            Prop::Rot => n.anim.rot = v,
            Prop::Sx => n.anim.sx = v,
            Prop::Sy => n.anim.sy = v,
            Prop::Op => n.opacity = v,
            Prop::Css => n.css_opacity = v,
        }
    }
}

#[derive(Clone)]
struct Track {
    prop: Prop,
    target: Id,
    from: Option<f64>,
    relative: bool,
    /// (progress 0-1, value, ease of the segment that ends here)
    keys: Vec<(f64, f64, Ease)>,
    start: f64,
    end: f64,
}

#[derive(Clone, Debug)]
pub enum Call {
    Sound(Sfx),
    /// Show one frame of a frame-by-frame drawing.
    Frame(Vec<Id>, usize),
    /// Place and show one confetti sprite: burst group, sprites, frame, mirrored?
    Confetti(Id, Vec<Id>, usize, bool),
    Hide(Id),
    Reset(Vec<Id>),
}

#[derive(Clone)]
pub struct Tween {
    targets: Vec<Id>,
    at: f64,
    dur: f64,
    ease: Ease,
    repeat: u32,
    delay: f64,
    yoyo: bool,
    origin: Option<Origin>,
    tracks: Vec<Track>,
    call: Option<Call>,
    ready: bool,
    done: bool,
}

/// Starts describing a tween of some targets; finish with `.at(t)` inside `Timeline::add`.
pub fn to(targets: &[Id]) -> Tween {
    Tween {
        targets: targets.to_vec(),
        at: 0.0,
        dur: 0.5,
        ease: P1_OUT,
        repeat: 0,
        delay: 0.0,
        yoyo: false,
        origin: None,
        tracks: vec![],
        call: None,
        ready: false,
        done: false,
    }
}
/// An instant change.
pub fn set(targets: &[Id]) -> Tween {
    to(targets).dur(0.0)
}
pub fn call(c: Call) -> Tween {
    Tween { call: Some(c), ..to(&[]).dur(0.0) }
}
pub fn sound(s: Sfx) -> Tween {
    call(Call::Sound(s))
}

impl Tween {
    pub fn at(mut self, t: f64) -> Self {
        self.at = t;
        self
    }
    pub fn dur(mut self, d: f64) -> Self {
        self.dur = d;
        self
    }
    pub fn ease(mut self, e: Ease) -> Self {
        self.ease = e;
        self
    }
    /// Plays forth and back `n` extra times.
    pub fn yoyo(mut self, n: u32) -> Self {
        self.yoyo = true;
        self.repeat = n;
        self
    }
    pub fn repeat(mut self, n: u32, delay: f64) -> Self {
        self.repeat = n;
        self.delay = delay;
        self
    }
    pub fn origin(mut self, x: f64, y: f64) -> Self {
        self.origin = Some(Origin::Svg(x, y));
        self
    }
    pub fn origin_pct(mut self, x: f64, y: f64) -> Self {
        self.origin = Some(Origin::Pct(x, y));
        self
    }
    fn track(mut self, prop: Prop, f: impl Fn(usize) -> (Option<f64>, Vec<(f64, f64, Ease)>, bool)) -> Self {
        for (i, &target) in self.targets.iter().enumerate() {
            let (from, keys, relative) = f(i);
            self.tracks.push(Track { prop, target, from, relative, keys, start: 0.0, end: 0.0 });
        }
        self
    }
    pub fn p(self, prop: Prop, v: f64) -> Self {
        self.track(prop, |_| (None, vec![(1.0, v, Ease::Lin)], false))
    }
    pub fn each(self, prop: Prop, f: impl Fn(usize) -> f64) -> Self {
        self.track(prop, |i| (None, vec![(1.0, f(i), Ease::Lin)], false))
    }
    pub fn from_to(self, prop: Prop, a: f64, b: f64) -> Self {
        self.track(prop, |_| (Some(a), vec![(1.0, b, Ease::Lin)], false))
    }
    pub fn by(self, prop: Prop, d: f64) -> Self {
        self.track(prop, |_| (None, vec![(1.0, d, Ease::Lin)], true))
    }
    /// Evenly spaced keyframes, eased in and out between each pair like GSAP's array keyframes.
    pub fn keys(mut self, prop: Prop, vals: &[f64]) -> Self {
        self.ease = Ease::Lin;
        let n = (vals.len() - 1) as f64;
        self.track(prop, |_| (None, vals.iter().enumerate().map(|(i, &v)| (i as f64 / n, v, P1_IO)).collect(), false))
    }
    /// Keyframes at explicit fractions with linear segments, starting from `from`.
    pub fn path(self, prop: Prop, from: f64, pts: &[(f64, f64)]) -> Self {
        self.track(prop, |_| (Some(from), pts.iter().map(|&(p, v)| (p, v, Ease::Lin)).collect(), false))
    }
    pub fn x(self, v: f64) -> Self {
        self.p(Prop::X, v)
    }
    pub fn y(self, v: f64) -> Self {
        self.p(Prop::Y, v)
    }
    pub fn rot(self, v: f64) -> Self {
        self.p(Prop::Rot, v)
    }
    pub fn sx(self, v: f64) -> Self {
        self.p(Prop::Sx, v)
    }
    pub fn sy(self, v: f64) -> Self {
        self.p(Prop::Sy, v)
    }
    pub fn scale(self, v: f64) -> Self {
        self.sx(v).sy(v)
    }
    pub fn op(self, v: f64) -> Self {
        self.p(Prop::Op, v)
    }
    pub fn css(self, v: f64) -> Self {
        self.p(Prop::Css, v)
    }

    fn total(&self) -> f64 {
        self.dur * (self.repeat + 1) as f64 + self.delay * self.repeat as f64
    }

    fn init(&mut self, sc: &mut Scene) {
        self.ready = true;
        if let Some(o) = self.origin {
            for &t in &self.targets {
                sc.set_origin(t, o);
            }
        }
        for tr in &mut self.tracks {
            tr.start = tr.from.unwrap_or_else(|| sc.get(tr.target, tr.prop));
            let last = tr.keys.last().map_or(0.0, |k| k.1);
            tr.end = if tr.relative { tr.start + last } else { last };
        }
    }

    fn render(&mut self, local: f64, sc: &mut Scene, out: &mut Vec<(f64, Sfx)>) {
        if !self.ready {
            self.init(sc);
        }
        let total = self.total();
        self.done = local >= total;
        if let Some(c) = &self.call {
            run_call(c, self.at, sc, out);
            return;
        }
        let p = if self.dur <= 0.0 {
            1.0
        } else {
            let cycle = self.dur + self.delay;
            let mut i = (local / cycle).floor().max(0.0) as u32;
            let mut t = local - i as f64 * cycle;
            if i > self.repeat || self.done {
                i = self.repeat;
                t = self.dur;
            }
            let p = (t / self.dur).min(1.0);
            if self.yoyo && i % 2 == 1 {
                1.0 - p
            } else {
                p
            }
        };
        let r = self.ease.at(p);
        for tr in &self.tracks {
            let v = if tr.keys.len() == 1 {
                tr.start + (tr.end - tr.start) * r
            } else {
                let (mut pa, mut va) = (0.0, tr.start);
                let mut v = tr.keys[tr.keys.len() - 1].1;
                for &(pb, vb, e) in &tr.keys {
                    if r < pb {
                        v = va + (vb - va) * e.at((r - pa) / (pb - pa));
                        break;
                    }
                    (pa, va) = (pb, vb);
                }
                v
            };
            sc.put(tr.target, tr.prop, v);
        }
    }
}

fn run_call(c: &Call, at: f64, sc: &mut Scene, out: &mut Vec<(f64, Sfx)>) {
    match c {
        Call::Sound(s) => out.push((at, *s)),
        Call::Frame(frames, i) => sc.show_only(frames, *i),
        Call::Confetti(group, sprites, k, mirror) => {
            const LIFT: [f64; 8] = [-65.0, -72.0, -76.0, -70.0, -58.0, -42.0, -22.0, 0.0];
            sc.show_only(sprites, *k);
            let n = &mut sc.nodes[*group];
            n.shown = true;
            n.base = crate::scene::Aff::translate(if *mirror { 41.0 } else { 88.0 }, 30.0 + LIFT[*k]);
            if *mirror {
                n.base = n.base.then(crate::scene::Aff::scale(-1.0, 1.0));
            }
        }
        Call::Hide(id) => sc.nodes[*id].shown = false,
        Call::Reset(ids) => ids.iter().for_each(|&i| sc.reset(i)),
    }
}

#[derive(Default, Clone)]
pub struct Timeline {
    items: Vec<Tween>,
    pub time: f64,
    end: f64,
    looped: bool,
    sorted: bool,
}

impl Timeline {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn looping() -> Self {
        Timeline { looped: true, ..Self::default() }
    }
    pub fn add(&mut self, t: Tween) -> &mut Self {
        self.end = self.end.max(t.at + t.total());
        self.items.push(t);
        self.sorted = false;
        self
    }
    pub fn end(&self) -> f64 {
        self.end
    }
    pub fn finished(&self) -> bool {
        !self.looped && self.time >= self.end
    }

    /// Applies the "from" pose of every from-to tween at once, so things that will drop in later
    /// already wait at their starting point.
    pub fn prime(&mut self, sc: &mut Scene) {
        for t in &self.items {
            // pivots first, while things still have their natural size
            if let (Some(o), true) = (t.origin, t.tracks.iter().any(|tr| tr.from.is_some())) {
                t.targets.iter().for_each(|&id| sc.set_origin(id, o));
            }
            for tr in t.tracks.iter().filter(|tr| tr.prop != Prop::Op) {
                if let Some(v) = tr.from {
                    sc.put(tr.target, tr.prop, v);
                }
            }
        }
    }

    /// Advances to `now`, returning the sounds passed on the way with their exact times.
    pub fn seek(&mut self, now: f64, sc: &mut Scene) -> Vec<(f64, Sfx)> {
        if !self.sorted {
            self.items.sort_by(|a, b| a.at.total_cmp(&b.at));
            self.sorted = true;
        }
        let mut out = vec![];
        self.time = now;
        let mut t = now;
        if self.looped && self.end > 0.0 && now >= self.end {
            t = now % self.end;
            self.time = t;
            self.items.iter_mut().for_each(|i| (i.ready, i.done) = (false, false));
        }
        for i in &mut self.items {
            if i.at > t + 1e-9 {
                break;
            }
            if !i.done {
                i.render(t - i.at, sc, &mut out);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eases_hit_both_ends() {
        for e in [Ease::Lin, P1_IN, P2_OUT, P3_IN, P2_IO, Ease::SineInOut, Ease::BackIn(2.0), Ease::BackOut(3.0), Ease::BounceOut,
            Ease::ElasticOut(1.0, 0.4), Ease::Steps(3)]
        {
            assert!(e.at(0.0).abs() < 1e-3, "{e:?} starts at {}", e.at(0.0));
            assert_eq!(e.at(1.0), 1.0, "{e:?}");
        }
        assert_eq!(Ease::Steps(4).at(0.5), 0.5);
    }

    #[test]
    fn later_tweens_start_from_where_things_are() {
        let mut sc = Scene::default();
        let g = sc.group(None);
        let mut tl = Timeline::new();
        tl.add(to(&[g]).x(10.0).dur(1.0).ease(Ease::Lin)).add(to(&[g]).x(0.0).dur(1.0).ease(Ease::Lin).at(1.0));
        tl.seek(0.5, &mut sc);
        assert_eq!(sc.nodes[g].anim.x, 5.0);
        tl.seek(1.5, &mut sc); // jumps over the boundary: first tween must land before the second reads it
        assert_eq!(sc.nodes[g].anim.x, 5.0);
        tl.seek(9.0, &mut sc);
        assert_eq!(sc.nodes[g].anim.x, 0.0);
        assert!(tl.finished());
    }

    #[test]
    fn yoyo_returns_home_and_relative_adds() {
        let mut sc = Scene::default();
        let g = sc.group(None);
        let mut tl = Timeline::new();
        tl.add(to(&[g]).y(8.0).dur(0.1).yoyo(1)).add(to(&[g]).by(Prop::Rot, 540.0).dur(0.2));
        tl.seek(5.0, &mut sc);
        assert_eq!((sc.nodes[g].anim.y, sc.nodes[g].anim.rot), (0.0, 540.0));
    }

    #[test]
    fn growing_from_nothing_ends_in_place() {
        let mut sc = Scene::default();
        let g = sc.group(None);
        sc.rect(g, 10.0, 20.0, 10.0, 10.0, [0; 3]);
        let mut tl = Timeline::new();
        tl.add(to(&[g]).from_to(Prop::Sy, 0.0, 1.0).origin_pct(50.0, 100.0).dur(0.2).at(0.5));
        tl.prime(&mut sc);
        tl.seek(1.0, &mut sc);
        assert_eq!(sc.nodes[g].anim.matrix().apply(10.0, 20.0), (10.0, 20.0));
    }

    #[test]
    fn changing_the_origin_does_not_move_the_drawing() {
        let mut sc = Scene::default();
        let g = sc.group(None);
        sc.rect(g, 0.0, 0.0, 10.0, 10.0, [0; 3]);
        sc.nodes[g].anim.rot = 33.0;
        sc.nodes[g].anim.sx = 1.3;
        let before = sc.nodes[g].anim.matrix().apply(3.0, 4.0);
        sc.set_origin(g, Origin::Svg(53.0, 65.0));
        let after = sc.nodes[g].anim.matrix().apply(3.0, 4.0);
        assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-9);
    }
}
