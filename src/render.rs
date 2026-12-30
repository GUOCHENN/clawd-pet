//! Pixel-art renderer. It draws Clawd the way the character is animated in the Claude apps:
//!
//! * One grid for everything: body, props and effects all snap to the same art pixels.
//! * Poses, not transforms. Clawd is assembled from solid blocks and never rotated or resampled, so
//!   the eyes, arms and legs keep their size in every frame.
//! * Depth comes from turning: the side facing away gets a darker face, the eyes slide towards the
//!   front, the far arm and leg fall into shade.
//! * A tilt is a stair in the top of the head, while the bottom stays level.
//! * Poses change 12 times a second. Only travel (walking, jumping, falling) follows the screen.

use crate::rig::*;
use crate::scene::*;

pub const LO_W: usize = (STAGE_W / PIXEL) as usize;
pub const LO_H: usize = (STAGE_H / PIXEL) as usize;

/// A solid rectangle in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub argb: u32,
}
/// What to paint, back to front. Comparing two frames tells whether anything changed.
pub type Frame = Vec<Quad>;

/// Paints a frame into a cleared buffer. Every pixel ends up fully opaque or fully empty.
pub fn paint(frame: &[Quad], buf: &mut [u32], w: usize, h: usize) {
    buf.fill(0);
    for q in frame {
        let (x0, x1) = (q.x.clamp(0, w as i32) as usize, (q.x + q.w).clamp(0, w as i32) as usize);
        let (y0, y1) = (q.y.clamp(0, h as i32) as usize, (q.y + q.h).clamp(0, h as i32) as usize);
        if x0 < x1 {
            for y in y0..y1 {
                buf[y * w + x0..y * w + x1].fill(q.argb);
            }
        }
    }
}

fn int(v: f64) -> i32 {
    v.round() as i32
}

/// A pose stays on screen this long. A tiny margin keeps 60 Hz timers from slipping a frame.
const HOLD: f64 = 1.0 / 12.0 - 0.004;

const BODY_W: i32 = 16;
const BODY_H: i32 = 12;
const GROUND: i32 = 16;
/// Slab boundaries of the head; they never split an eye or a leg.
const CUTS: [f64; 4] = [f64::MIN, 6.0, 10.0, f64::MAX];

/// The body in whole art pixels.
struct Pose {
    x: i32,
    top: i32,
    bottom: i32,
    side: i32,
    /// -2 to 2, see `Rig::turn`.
    turn: i32,
    /// How far the left, middle and right slab of the head are raised (negative is up).
    lift: [i32; 3],
    face: Face,
    eyes: (i32, i32),
    hands: [(i32, i32); 2],
    feet: [(i32, i32); 4],
    quarter: i32,
}

impl Pose {
    fn read(anims: &[Anim], rig: &Rig) -> Pose {
        let at = |id: Id| (int(anims[id].x), int(anims[id].y));
        let ((x, down), (side, tall), (turn, tilt)) = (at(rig.body), at(rig.shape), at(rig.turn));
        // legs never disappear completely
        let bottom = (BODY_H + down).min(GROUND - 1);
        let n = tilt.abs().min(3);
        let mut lift = [0, -(n / 2), -n];
        if tilt < 0 {
            lift.reverse();
        }
        Pose {
            x,
            top: bottom - (BODY_H + tall).max(5),
            bottom,
            side,
            turn: turn.clamp(-2, 2),
            lift,
            face: Face::of(anims[rig.face].x),
            eyes: at(rig.eyes),
            hands: rig.hands.map(at),
            feet: rig.legs.map(at),
            quarter: int(anims[rig.group].rot / 90.0).rem_euclid(4),
        }
    }

    /// How far each eye slides when Clawd turns: the far one more than the near one.
    fn gaze(&self) -> [i32; 2] {
        match self.turn {
            2 => [3, 2],
            1 => [2, 1],
            -1 => [-1, -2],
            -2 => [-2, -3],
            _ => [0, 0],
        }
    }
    /// Length of an arm (0 left, 1 right).
    fn arm(&self, i: usize) -> i32 {
        (if self.turn == 0 { 4 } else { 3 }) + if i == 0 { -self.hands[0].0 } else { self.hands[1].0 }
    }
}

/// Turns art pixels into screen quads, with the character's position and quarter turns.
struct Pen<'a> {
    out: &'a mut Frame,
    px: f64,
    /// Screen position of the torso's top-left corner.
    x: f64,
    y: f64,
    quarter: i32,
}

impl Pen<'_> {
    fn block(&mut self, x: i32, y: i32, w: i32, h: i32, [r, g, b]: [u8; 3]) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (mut x, mut y, mut w, mut h) = (x, y, w, h);
        for _ in 0..self.quarter {
            // body and legs fill a 16x16 square, so quarter turns land on the grid
            (x, y, w, h) = (BODY_W - y - h, x, h, w);
        }
        let px = self.px as i32;
        let argb = u32::from_be_bytes([255, r, g, b]);
        self.out.push(Quad { x: int(self.x) + x * px, y: int(self.y) + y * px, w: w * px, h: h * px, argb });
    }
}

#[derive(Default)]
pub struct Renderer {
    /// Everybody's transforms as of the last pose change.
    held: Vec<Anim>,
    since: f64,
}

impl Renderer {
    /// Makes the next frame take on the current pose at once.
    pub fn refresh(&mut self) {
        self.held.clear();
    }

    /// Draws the scene at `px` screen pixels per art pixel. `now` is a clock in seconds.
    pub fn draw(&mut self, sc: &Scene, rig: &Rig, px: i32, now: f64) -> Frame {
        if self.held.len() != sc.nodes.len() || now - self.since >= HOLD {
            let live = || sc.nodes.iter().map(|n| n.anim);
            if self.held.len() != sc.nodes.len() || !live().eq(self.held.iter().copied()) {
                self.since = now;
                self.held.clear();
                self.held.extend(live());
            }
        }
        let pose = Pose::read(&self.held, rig);
        let mut out = Frame::new();
        let px = px as f64;
        let (x, y) = ((HOME.0 + int(self.held[rig.pet].x)) as f64 * px, HOME.1 as f64 * px);
        let g = &sc.nodes[rig.group].anim;
        for behind in [true, false] {
            for &(id, fit) in rig.parts.iter().filter(|p| (p.1 == Fit::Behind) == behind) {
                let mut pen = Pen { out: &mut out, px, x, y, quarter: 0 };
                if !matches!(fit, Fit::Stage | Fit::Behind) {
                    (pen.x, pen.y, pen.quarter) = (x + g.x * px, y + g.y * px, pose.quarter);
                }
                self.part(&mut pen, sc, id, fit, &pose);
            }
            if behind {
                clawd(&mut Pen { out: &mut out, px, x: x + g.x * px, y: y + g.y * px, quarter: pose.quarter }, &pose);
            }
        }
        out
    }

    /// An accessory or effect. It is never bent with the body: it just rides on whatever it is
    /// attached to.
    fn part(&self, pen: &mut Pen, sc: &Scene, id: Id, fit: Fit, p: &Pose) {
        let n = &sc.nodes[id];
        if n.opacity < 0.5 || n.rects.is_empty() {
            return;
        }
        let gaze = p.gaze();
        let ride = |dx: [i32; 3]| [0, 1, 2].map(|i| (p.x + dx[i], p.top + p.lift[i]));
        let slabs = match fit {
            Fit::Free | Fit::Behind | Fit::Stage => [(0, 0); 3],
            Fit::Body => ride([0; 3]),
            Fit::Face => ride([gaze[0], gaze[1], gaze[1]]),
            Fit::Left => [(p.x - p.side - (p.arm(0) - 4), p.top + p.lift[0] + p.hands[0].1); 3],
            Fit::Right => [(p.x + p.side + (p.arm(1) - 4), p.top + p.lift[2] + p.hands[1].1); 3],
        };
        let mut own = self.held[id];
        let (dx, dy) = (int(own.x + own.off_x), int(own.y + own.off_y));
        (own.x, own.y, own.off_x, own.off_y) = (0.0, 0.0, 0.0, 0.0);
        let own = own.matrix();

        let split = if matches!(fit, Fit::Body | Fit::Face) { 3 } else { 1 };
        let mut run = |x: f64, y: f64, w: f64, h: f64, rgb: [u8; 3]| {
            for i in 0..split {
                let (a, b) = if split == 1 { (x, x + w) } else { (x.max(CUTS[i]), (x + w).min(CUTS[i + 1])) };
                pen.block(int(a) + slabs[i].0 + dx, int(y) + slabs[i].1 + dy, int(b) - int(a), int(h), rgb);
            }
        };
        if own == Aff::ID {
            n.rects.iter().for_each(|r| run(r.x, r.y, r.w, r.h, r.rgb));
            return;
        }
        // turned or scaled: look up which cell of the sprite lands on each art pixel
        let Some(inv) = own.inverse() else { return };
        let b = sc.bbox(id);
        let corners = [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])].map(|(x, y)| own.apply(x, y));
        let span = |v: [f64; 4]| (v.iter().fold(f64::MAX, |a, &b| a.min(b)).floor() as i32, v.iter().fold(f64::MIN, |a, &b| a.max(b)).ceil() as i32);
        let (x0, x1) = span(corners.map(|c| c.0));
        let (y0, y1) = span(corners.map(|c| c.1));
        for y in y0..y1 {
            let color = |x: i32| {
                let (sx, sy) = inv.apply(x as f64 + 0.501, y as f64 + 0.501);
                n.rects.iter().rev().find(|r| sx >= r.x && sx < r.x + r.w && sy >= r.y && sy < r.y + r.h).map(|r| r.rgb)
            };
            for x in x0..x1 {
                if let Some(rgb) = color(x) {
                    run(x as f64, y as f64, 1.0, 1.0, rgb);
                }
            }
        }
    }
}

fn clawd(pen: &mut Pen, p: &Pose) {
    let [body, shade, ink] = [ORANGE, SHADE, INK].map(parse_hex);
    let (left, right) = (p.x - p.side, p.x + BODY_W + p.side);
    // the bottom only follows a strong tilt, and never when sitting
    let under = p.lift.map(|l| if p.bottom > BODY_H { 0 } else { (l + 1).min(0) });

    for (i, (&col, &(dx, dy))) in LEGS.iter().zip(&p.feet).enumerate() {
        let tuck = if i == 0 { (-p.side).max(0) } else if i == 3 { p.side.min(0) } else { 0 };
        let (x, top) = (p.x + col + tuck, p.bottom + under[if i < 2 { 0 } else { 2 }]);
        let foot = (GROUND + dy).max(top + 1);
        let far = (p.turn > 0 && i == 0) || (p.turn < 0 && i == 3);
        let color = if far || foot - top <= 1 { shade } else { body };
        // down from the torso, stepping sideways in whole pixels
        let n = dx.abs() + 1;
        for k in 0..n {
            let (a, b) = (top + (foot - top) * k / n, top + (foot - top) * (k + 1) / n);
            pen.block(x + k * dx.signum(), a, 2, b - a, color);
        }
    }

    for (i, (a, b)) in [(left, p.x + 6), (p.x + 6, p.x + 10), (p.x + 10, right)].into_iter().enumerate() {
        let top = p.top + p.lift[i];
        pen.block(a, top, b - a, p.bottom + under[i] - top, body);
    }
    let depth = [0, 2, 3][p.turn.unsigned_abs() as usize];
    if p.turn != 0 {
        let i = if p.turn > 0 { 0 } else { 2 };
        let (x, top) = (if i == 0 { left } else { right - depth }, p.top + p.lift[i]);
        pen.block(x, top, depth, p.bottom + under[i] - top, shade);
    }

    for i in 0..2 {
        let row = p.top + p.lift[i * 2] + 4 + p.hands[i].1;
        let far = (p.turn > 0 && i == 0) || (p.turn < 0 && i == 1);
        // raised arms swing round the corner of the head and end up like two ears
        let tuck = match p.hands[i].1 {
            ..=-7 => 5,
            -6..=-5 => 2,
            _ => 0,
        };
        let len = if tuck > 0 { 4 } else { p.arm(i) };
        let x = if i == 0 { left - len + tuck } else { right - tuck };
        pen.block(x, row, len, 4, if far && tuck == 0 { shade } else { body });
        if far && tuck == 0 {
            // the shoulder, in front of the dark side of the body
            pen.block(if i == 0 { left } else { right - depth }, row, depth, 4, body);
        }
    }

    let wide_open = p.side > 0 || p.bottom - p.top > BODY_H + 1;
    let gaze = p.gaze();
    for (i, (x, y, glyph)) in p.face.eyes(wide_open).into_iter().enumerate() {
        let x = p.x + x + gaze[i] + p.eyes.0 + if i == 0 { -p.side } else { p.side };
        // wider glyphs must not hang over the edge
        let w = glyph.first().map_or(0, |g| g.len()) as i32;
        let x = x.clamp(left, right - w);
        for (r, row) in glyph.iter().enumerate() {
            for (c, _) in row.chars().enumerate().filter(|(_, ch)| *ch == 'K') {
                pen.block(x + c as i32, p.top + p.lift[i * 2] + y + r as i32 + p.eyes.1, 1, 1, ink);
            }
        }
    }
}
