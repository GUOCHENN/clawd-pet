//! Everything Clawd can do. Each action builds one finite timeline; when it ends the pet goes
//! back to idling. Times are absolute seconds from the start of the action.

use crate::rig::{cell, Rig, Sheet, M};
use crate::scene::{Id, Origin, Scene};
use crate::sound::Sfx;
use crate::tween::{call, set, sound, to, Call, Ease, Prop, Timeline, Tween, P1_IN, P1_IO, P1_OUT, P2_IN, P2_IO, P2_OUT, P3_IN};
use std::f64::consts::PI;

/// Foot of the body: most squashes and tilts pivot here.
const FOOT: (f64, f64) = (53.0, 65.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Work area of the monitor: x, y, width, height.
    pub area: [f64; 4],
}
impl Bounds {
    pub fn clamp_x(&self, x: f64) -> f64 {
        x.min(self.area[0] + self.area[2] - self.w + 60.0).max(self.area[0] - 60.0)
    }
    pub fn clamp_y(&self, y: f64) -> f64 {
        y.min(self.area[1] + self.area[3] - self.h).max(self.area[1] - 40.0)
    }
}

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed | 1)
    }
    pub fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + self.unit() * (b - a)
    }
    pub fn side(&mut self) -> f64 {
        if self.unit() < 0.5 { -1.0 } else { 1.0 }
    }
}

pub struct Ctx<'a> {
    pub sc: &'a mut Scene,
    pub r: &'a Rig,
    pub b: Bounds,
    pub rng: &'a mut Rng,
    /// Direction a poke pushes Clawd, and the combo level 1-5.
    pub dir: Option<f64>,
    pub k: u8,
    pub stand_still: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Basic,
    Costume,
}

pub struct Def {
    pub name: &'static str,
    /// Chinese, Spanish, English
    pub label: [&'static str; 3],
    pub weight: f64,
    pub sheet: Sheet,
    pub group: Group,
    pub run: fn(&mut Ctx) -> Timeline,
}

macro_rules! def {
    ($n:literal, $zh:literal, $es:literal, $en:literal, $w:expr, $s:ident, $g:ident, $f:ident) => {
        Def { name: $n, label: [$zh, $es, $en], weight: $w, sheet: Sheet::$s, group: Group::$g, run: $f }
    };
}

pub static ACTIONS: &[Def] = &[
    def!("look", "左右张望", "Mirar alrededor", "Look around", 3.0, Walk, Basic, look),
    def!("walk", "散步", "Pasear", "Take a walk", 3.0, Walk, Basic, walk),
    def!("jump", "跳一下", "Saltar", "Jump", 2.0, Walk, Basic, jump),
    def!("stomp", "撒彩带", "Confeti", "Confetti", 1.0, Stomp, Basic, stomp),
    def!("flag", "挥旗", "Bandera", "Wave a flag", 1.0, Flag, Basic, flag),
    def!("gym", "健身", "Gimnasio", "Work out", 1.0, Gym, Basic, gym),
    def!("poke", "捉弄一下", "Pinchar", "Poke", 0.0, Walk, Basic, poke),
    def!("sleep", "睡觉", "Dormir", "Sleep", 1.0, Walk, Basic, sleep),
    def!("music", "听歌", "Escuchar música", "Listen to music", 0.6, Walk, Costume, music),
    def!("typing", "敲代码", "Programar", "Write code", 0.6, Walk, Costume, typing),
    def!("skate", "滑板", "Monopatín", "Skateboard", 0.6, Walk, Costume, skate),
    def!("detective", "侦探", "Detective", "Detective", 0.6, Walk, Costume, detective),
    def!("builder", "施工", "Obrero", "Builder", 0.6, Walk, Costume, builder),
    def!("chef", "做饭", "Cocinar", "Cook", 0.6, Walk, Costume, chef),
    def!("cowboy", "牛仔", "Vaquero", "Cowboy", 0.6, Walk, Costume, cowboy),
    def!("wizard", "魔法", "Mago", "Wizard", 0.6, Walk, Costume, wizard),
    def!("astronaut", "太空漫步", "Astronauta", "Spacewalk", 0.6, Walk, Costume, astronaut),
    def!("party", "庆祝", "De fiesta", "Party", 0.6, Walk, Costume, party),
    def!("cool", "戴墨镜", "Gafas de sol", "Shades", 0.6, Walk, Costume, cool),
    def!("santa", "圣诞老人", "Papá Noel", "Santa", 0.4, Walk, Costume, santa),
    def!("rain", "下雨撑伞", "Paraguas", "Umbrella", 0.5, Walk, Costume, rain),
    def!("fishing", "钓鱼", "Pescar", "Go fishing", 0.5, Walk, Costume, fishing),
];

pub fn find(name: &str) -> Option<&'static Def> {
    ACTIONS.iter().find(|a| a.name == name)
}

/// Weighted random pick; Santa comes far more often in December.
pub fn pick(rng: &mut Rng, december: bool) -> &'static Def {
    let w = |a: &Def| if a.name == "santa" { if december { 3.0 } else { 0.0 } } else { a.weight };
    let mut n = rng.unit() * ACTIONS.iter().map(w).sum::<f64>();
    for a in ACTIONS {
        n -= w(a);
        if n < 0.0 {
            return a;
        }
    }
    &ACTIONS[0]
}

// ---------- helpers ----------

fn body(r: &Rig) -> Tween {
    to(&[r.body])
}
fn hands(r: &Rig) -> Tween {
    to(&r.hands)
}
fn group(r: &Rig) -> Tween {
    to(&[r.group])
}
/// Accessories arrive with a drop-and-bounce...
fn pop_on(tl: &mut Timeline, parts: &[Id], t: f64) {
    tl.add(set(parts).op(1.0).at(t)).add(to(parts).from_to(Prop::Y, -40.0, 0.0).dur(0.3).ease(Ease::BounceOut).at(t));
}
/// ...and leave with a hop off the top.
fn take_off(tl: &mut Timeline, parts: &[Id], t: f64) {
    tl.add(to(parts).by(Prop::Y, -24.0).op(0.0).dur(0.3).ease(Ease::BackIn(2.0)).at(t));
}
fn swap_eyes(tl: &mut Timeline, r: &Rig, eyes: Id, t: f64) {
    tl.add(set(&[r.eyes]).css(0.0).at(t)).add(set(&[eyes]).op(1.0).at(t));
}
fn shake(tl: &mut Timeline, r: &Rig, t: f64, power: f64) {
    tl.add(to(&[r.pet]).keys(Prop::X, &[power, -power, power * 0.6, -power * 0.6, 0.0]).dur(0.2).at(t));
}
fn move_window(tl: &mut Timeline, c: &Ctx, x: f64, dur: f64, ease: Ease, t: f64) {
    tl.add(to(&[c.r.window]).x(x).dur(dur).ease(ease).at(t));
}
/// Sparkles fly out from (dx, dy) relative to their home spot at the wand tip.
fn burst(tl: &mut Timeline, c: &mut Ctx, t: f64, (dx, dy): (f64, f64), spread: f64, arc: (f64, f64)) {
    let n = c.r.sparkles.len() as f64;
    for (i, &s) in c.r.sparkles.iter().enumerate() {
        let a = arc.0 + (i as f64 + 0.5) / n * (arc.1 - arc.0) + c.rng.range(-0.2, 0.2);
        tl.add(
            to(&[s])
                .from_to(Prop::X, dx, dx + a.cos() * spread)
                .from_to(Prop::Y, dy, dy + a.sin() * spread)
                .from_to(Prop::Op, 1.0, 0.0)
                .dur(0.7)
                .ease(P2_OUT)
                .at(t),
        );
    }
}

// ---------- everyday actions ----------

fn look(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut tl = Timeline::new();
    let first = c.rng.side();
    for (t, dir) in [(0.0, first), (1.8, -first)] {
        let (rot, sy) = if dir < 0.0 {
            ([-9.0, -10.0, -11.0, -12.0], [1.32, 1.36, 1.42, 1.48])
        } else {
            ([12.0, 11.0, 10.0, 9.0], [1.48, 1.42, 1.36, 1.32])
        };
        tl.add(to(&[r.eyes]).x(4.0 * dir).dur(0.4).ease(P2_OUT).at(t))
            .add(body(r).rot(8.0 * dir).x(7.0 * dir).y(-8.0).origin(FOOT.0, FOOT.1).dur(0.4).ease(Ease::BackOut(2.0)).at(t))
            .add(hands(r).each(Prop::Y, |i| if (i == 0) == (dir < 0.0) { -10.0 } else { 6.0 }).dur(0.4).ease(Ease::BackOut(2.0)).at(t))
            // legs lean into it and stretch so their tops stay tucked under the lifted body
            .add(to(&r.legs).each(Prop::Rot, |i| rot[i]).each(Prop::Sy, |i| sy[i]).origin_pct(50.0, 100.0).dur(0.4).ease(P2_OUT).at(t));
        let u = t + 1.3;
        tl.add(to(&[r.eyes]).x(0.0).dur(0.3).ease(P2_IO).at(u))
            .add(body(r).rot(0.0).x(0.0).y(0.0).dur(0.3).ease(P2_IO).at(u))
            .add(hands(r).y(0.0).dur(0.3).at(u))
            .add(to(&r.legs).rot(0.0).sy(1.0).dur(0.3).ease(P2_IO).at(u));
    }
    tl
}

fn walk(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut dir = c.rng.side();
    let dist = c.rng.range(150.0, 380.0);
    let mut target = c.b.clamp_x(c.b.x + dir * dist);
    if (target - c.b.x).abs() < 60.0 {
        dir = -dir;
        target = c.b.clamp_x(c.b.x + dir * dist);
    }
    const STEP: f64 = 0.13;
    let go = 0.2;
    let steps = (((target - c.b.x).abs() / 110.0 / STEP).round() as usize).max(2);
    let pairs = [[r.legs[1], r.legs[3]], [r.legs[0], r.legs[2]]];
    let mut tl = Timeline::new();
    tl.add(to(&[r.eyes]).x(3.0 * dir).dur(0.2).ease(P2_OUT));
    for i in 0..steps {
        let t = go + i as f64 * STEP;
        let odd = i % 2;
        // waddle: legs lift high, body bobs and rocks, arms swing
        tl.add(set(&pairs[odd]).y(-10.0).at(t))
            .add(set(&pairs[1 - odd]).y(0.0).at(t))
            .add(body(r).y(-4.0).rot(if odd == 1 { 4.0 } else { -4.0 } + 3.0 * dir).origin(FOOT.0, FOOT.1).dur(STEP / 2.0).ease(P1_OUT).at(t))
            .add(body(r).y(0.0).dur(STEP / 2.0).ease(P1_IN).at(t + STEP / 2.0))
            .add(hands(r).each(Prop::Y, |h| if (h + i) % 2 == 1 { -5.0 } else { 4.0 }).dur(STEP).at(t));
    }
    let end = go + steps as f64 * STEP;
    tl.add(set(&r.legs).y(0.0).at(end))
        .add(body(r).y(0.0).rot(0.0).dur(0.15).at(end))
        .add(hands(r).y(0.0).dur(0.15).at(end))
        .add(to(&[r.eyes]).x(0.0).dur(0.3).at(end + 0.45));
    move_window(&mut tl, c, target, end - go, Ease::Lin, go);
    tl
}

fn jump(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut dir = c.rng.side();
    if (c.b.clamp_x(c.b.x + dir * 150.0) - c.b.x).abs() < 50.0 {
        dir = -dir; // at a screen edge, hop back inward
    }
    let j = 0.22;
    let mut tl = Timeline::new();
    tl.add(body(r).y(14.0).sx(1.12).sy(0.86).origin(FOOT.0, FOOT.1).dur(0.14).ease(P3_IN))
        .add(hands(r).y(14.0).dur(0.14).ease(P3_IN))
        .add(to(&r.legs).sy(0.55).origin_pct(50.0, 100.0).dur(0.14).ease(P3_IN))
        .add(body(r).y(-6.0).sx(0.91).sy(1.2).dur(0.15).ease(P2_OUT).at(j))
        .add(hands(r).y(-16.0).dur(0.15).ease(P2_OUT).at(j))
        .add(to(&r.legs).sy(1.0).y(4.0).dur(0.15).at(j))
        .add(group(r).y(-95.0).dur(0.45).ease(Ease::SineOut).at(j))
        .add(body(r).y(0.0).sx(1.0).sy(1.0).dur(0.2).at(j + 0.12))
        // whole-body flip in quarter turns
        .add(group(r).rot(360.0 * dir).origin(53.0, 45.0).dur(0.55).ease(Ease::Steps(4)).at(j + 0.12))
        .add(group(r).y(0.0).dur(0.24).ease(P3_IN).at(j + 0.66))
        .add(to(&r.legs).y(0.0).dur(0.2).at(j + 0.66))
        .add(set(&[r.group]).rot(0.0).at(j + 0.9))
        .add(body(r).y(10.0).sx(1.2).sy(0.72).dur(0.06).at(j + 0.9))
        .add(hands(r).y(10.0).dur(0.06).at(j + 0.9))
        .add(body(r).y(0.0).sx(1.0).sy(1.0).dur(0.45).ease(Ease::ElasticOut(1.0, 0.4)).at(j + 0.96))
        .add(hands(r).y(0.0).dur(0.25).at(j + 0.96));
    let x = c.b.clamp_x(c.b.x + dir * 150.0);
    move_window(&mut tl, c, x, 0.9, P1_IO, j);
    tl
}

fn stomp(c: &mut Ctx) -> Timeline {
    let r = c.r;
    const F: f64 = 0.125;
    let mut tl = Timeline::new();
    for beat in 0..24 {
        let t = beat as f64 * F;
        tl.add(call(Call::Frame(r.stomp.clone(), beat % 8)).at(t));
        if beat % 2 == 0 {
            tl.add(to(&[r.pet]).sy(0.86).sx(1.1).dur(0.05).at(t))
                .add(to(&[r.pet]).sy(1.1).sx(0.94).dur(0.07).at(t + 0.05))
                .add(to(&[r.pet]).sy(1.0).sx(1.0).dur(0.1).at(t + 0.12));
        }
    }
    for (which, start) in [(0, 1), (0, 9), (1, 6), (1, 14)] {
        let (id, sprites) = &r.bursts[which.min(r.bursts.len() - 1)];
        for k in 0..8 {
            tl.add(call(Call::Confetti(*id, sprites.clone(), k, which == 1)).at((start + k) as f64 * F));
        }
        tl.add(call(Call::Hide(*id)).at((start + 8) as f64 * F));
        tl.add(sound(Sfx::Pop).at((start) as f64 * F));
    }
    tl.add(call(Call::Frame(r.stomp.clone(), 0)).at(24.0 * F));
    tl
}

fn flag(c: &mut Ctx) -> Timeline {
    let r = c.r;
    const F: f64 = 0.1;
    let hand_x = [0.0, -6.0, -12.0, -14.0, -8.0, -2.0, 0.0, 0.0, -4.0, -10.0, -16.0, -18.0];
    let sway = [0.0, 0.0, -5.0, -5.0, 0.0, 4.0, 4.0, 4.0, 0.0, 0.0, -5.0, -5.0];
    let left_y = [0.0, 0.0, 4.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 4.0];
    let whole: Vec<Id> = [r.flag_inner].into_iter().chain(r.flag_feet.iter().copied()).collect();
    let mut tl = Timeline::new();
    // First pass raises the flag (frames 0-2), later passes loop from frame 3.
    let order: Vec<usize> = (0..12).chain((0..3).flat_map(|_| 3..12)).collect();
    for (i, &f) in order.iter().enumerate() {
        let t = i as f64 * F;
        tl.add(call(Call::Frame(r.flag.clone(), f)).at(t))
            .add(to(&[r.pet]).rot(-sway[f] * 1.2).dur(F).at(t))
            .add(set(&[r.flag_group]).x(hand_x[f]).at(t))
            .add(set(&whole).x(sway[f]).at(t))
            .add(set(&[r.flag_left]).y(left_y[f]).at(t));
        if f == 3 {
            tl.add(sound(Sfx::Whoosh).at(t));
        }
    }
    let end = order.len() as f64 * F;
    tl.add(call(Call::Frame(r.flag.clone(), 0)).at(end));
    tl.add(call(Call::Reset([whole, vec![r.flag_group, r.flag_left]].concat())).at(end));
    tl
}

fn gym(c: &mut Ctx) -> Timeline {
    let r = c.r;
    // 36 drawings, 48 beats: frames 12-23 play twice for the second rep.
    let seq: Vec<usize> = (0..24).chain(12..24).chain(24..36).collect();
    let mut tl = Timeline::new();
    let mut t = 0.0;
    for (i, &f) in seq.iter().enumerate() {
        tl.add(call(Call::Frame(r.gym.clone(), f)).at(t));
        if [6, 15, 21].contains(&f) {
            // strain on the effort frames
            tl.add(to(&[r.pet]).sy(0.88).sx(1.08).dur(0.08).at(t))
                .add(to(&[r.pet]).keys(Prop::X, &[-3.0, 3.0, -2.0, 2.0, 0.0]).dur(0.25).at(t))
                .add(to(&[r.pet]).sy(1.0).sx(1.0).dur(0.2).ease(Ease::BackOut(3.0)).at(t + 0.25))
                .add(sound(Sfx::Strain).at(t));
        }
        t += match f {
            _ if i == seq.len() - 1 => 1.5,
            6 | 7 => 0.27,
            15 | 21 => 0.4,
            _ => 0.085,
        };
    }
    tl.add(call(Call::Frame(r.gym.clone(), 0)).at(t));
    tl
}

/// Get hit, bounce up, land, faint with stars, shake it off. `k` (1-5) grows with quick repeated
/// clicks: higher bounce, longer faint, higher-pitched sounds.
fn poke(c: &mut Ctx) -> Timeline {
    if c.stand_still {
        return poke_standing(c);
    }
    let (r, k) = (c.r, c.k);
    let kf = k as f64;
    let away = c.dir.unwrap_or_else(|| c.rng.side());
    let hold = (1.6 + 0.35 * kf).min(3.2);
    let mut tl = Timeline::new();
    tl.add(sound(Sfx::Bonk(k)))
        .add(set(&[r.eyes]).css(0.0))
        .add(set(&[r.squint]).op(1.0))
        .add(body(r).sx(1.22).sy(0.7).rot(8.0 * away).origin(FOOT.0, FOOT.1).dur(0.06).ease(P2_OUT))
        .add(hands(r).y(-16.0).dur(0.06))
        .add(to(&r.legs).sy(0.75).origin_pct(50.0, 100.0).dur(0.06))
        .add(group(r).keys(Prop::X, &[13.0 * away, -9.0 * away, 7.0 * away, -4.0 * away, 0.0]).dur(0.26).at(0.06));
    let x = c.b.clamp_x(c.b.x + away * (30.0 + 8.0 * kf));
    move_window(&mut tl, c, x, 0.3, P2_OUT, 0.04);

    let up = 0.32;
    tl.add(sound(Sfx::Boing(k)).at(up))
        .add(body(r).sx(0.91).sy(1.18).rot(0.0).dur(0.1).at(up))
        .add(group(r).rot(-14.0 * away).origin(53.0, 50.0).dur(0.28).ease(P2_OUT).at(up))
        .add(group(r).rot(0.0).dur(0.2).ease(P2_IN).at(up + 0.34))
        .add(group(r).y(-(55.0 + 9.0 * kf)).dur(0.28).ease(P2_OUT).at(up))
        .add(to(&r.legs).sy(1.0).y(3.0).dur(0.12).at(up))
        .add(hands(r).y(-14.0).dur(0.12).at(up))
        .add(group(r).y(0.0).dur(0.2).ease(P2_IN).at(up + 0.34))
        .add(to(&r.legs).y(0.0).dur(0.15).at(up + 0.34));
    let land = up + 0.54;
    tl.add(sound(Sfx::Thud).at(land))
        .add(body(r).sx(1.24).sy(0.68).rot(0.0).dur(0.06).at(land))
        .add(hands(r).y(4.0).dur(0.06).at(land));

    let faint = land + 0.12;
    let tilt = |a: f64| -a * away;
    tl.add(sound(Sfx::Dizzy(k)).at(faint))
        .add(set(&[r.squint]).op(0.0).at(faint))
        .add(set(&[&[r.dizzy], &r.stars[..]].concat()).op(1.0).at(faint))
        .add(body(r).sx(1.0).sy(1.0).y(3.0).dur(0.2).at(faint))
        .add(group(r).rot(tilt(16.0)).origin(if away > 0.0 { 11.0 } else { 96.0 }, 86.0).dur(0.4).ease(Ease::BounceOut).at(faint))
        .add(to(&r.legs).sy(1.0).dur(0.2).at(faint))
        .add(hands(r).y(9.0).dur(0.35).at(faint))
        .add(group(r).keys(Prop::Rot, &[tilt(16.0), tilt(7.0), tilt(16.0), tilt(8.0), tilt(16.0)]).dur(hold).ease(Ease::SineInOut).at(faint + 0.4))
        .add(to(&[r.orbit]).from_to(Prop::X, 0.0, PI * 2.0 * hold).dur(hold + 0.35).ease(Ease::Lin).at(faint));

    let up = faint + hold + 0.35;
    tl.add(sound(Sfx::Recover(k)).at(up))
        .add(set(&r.stars).op(0.0).at(up))
        .add(group(r).keys(Prop::X, &[-8.0, 8.0, -6.0, 6.0, -3.0, 0.0]).dur(0.35).at(up))
        .add(group(r).rot(0.0).dur(0.5).ease(Ease::ElasticOut(1.0, 0.5)).at(up))
        .add(body(r).y(0.0).dur(0.3).at(up))
        .add(to(&r.legs).sy(1.0).dur(0.3).ease(Ease::BackOut(2.0)).at(up))
        .add(hands(r).y(0.0).dur(0.3).at(up))
        .add(set(&[r.dizzy]).op(0.0).at(up + 0.3))
        .add(set(&[r.eyes]).css(1.0).at(up + 0.3));
    tl
}

/// Stands to attention and takes it: no knockback; a combo of 3+ still leaves it seeing stars.
fn poke_standing(c: &mut Ctx) -> Timeline {
    let (r, k) = (c.r, c.k);
    let mut tl = Timeline::new();
    tl.add(sound(Sfx::Bonk(k)))
        .add(set(&[r.eyes]).css(0.0))
        .add(set(&[r.squint]).op(1.0))
        .add(hands(r).y(3.0).dur(0.05))
        .add(body(r).sx(1.08).sy(0.88).origin(FOOT.0, FOOT.1).dur(0.05).ease(P2_OUT))
        .add(body(r).sx(1.0).sy(1.0).dur(0.4).ease(Ease::ElasticOut(1.0, 0.45)).at(0.05));
    if k < 3 {
        tl.add(set(&[r.squint]).op(0.0).at(0.6)).add(set(&[r.eyes]).css(1.0).at(0.6)).add(hands(r).y(0.0).dur(0.2).at(0.6));
        return tl;
    }
    let (t, hold) = (0.35, 1.2 + 0.3 * k as f64);
    let seeing = [&[r.dizzy], &r.stars[..]].concat();
    tl.add(sound(Sfx::Dizzy(k)).at(t))
        .add(set(&[r.squint]).op(0.0).at(t))
        .add(set(&seeing).op(1.0).at(t))
        .add(body(r).keys(Prop::Rot, &[0.0, -3.0, 3.0, -2.0, 2.0, 0.0]).dur(hold).ease(Ease::SineInOut).at(t))
        .add(to(&[r.orbit]).from_to(Prop::X, 0.0, PI * 2.0 * hold).dur(hold).ease(Ease::Lin).at(t))
        .add(sound(Sfx::Recover(k)).at(t + hold))
        .add(set(&seeing).op(0.0).at(t + hold))
        .add(set(&[r.eyes]).css(1.0).at(t + hold))
        .add(hands(r).y(0.0).dur(0.2).at(t + hold));
    tl
}

fn sleep(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut tl = Timeline::new();
    let zz = 0.6;
    tl.add(set(&[r.eyes]).css(0.0).at(0.3))
        .add(set(&[r.closed]).op(1.0).at(0.3))
        .add(body(r).y(3.0).dur(0.6).ease(Ease::SineInOut))
        .add(hands(r).y(3.0).dur(0.6).ease(Ease::SineInOut))
        .add(body(r).y(5.0).dur(1.4).ease(Ease::SineInOut).yoyo(7).at(zz));
    for (i, &z) in r.zs.iter().enumerate() {
        tl.add(
            to(&[z])
                .path(Prop::Op, 0.0, &[(1.0 / 3.0, 1.0), (1.0, 0.0)])
                .path(Prop::X, 0.0, &[(1.0 / 3.0, 4.0), (1.0, 12.0)])
                .path(Prop::Y, 0.0, &[(1.0 / 3.0, -10.0), (1.0, -32.0)])
                .dur(1.8)
                .ease(Ease::Lin)
                .repeat(3, 0.6)
                .at(zz + i as f64 * 0.8),
        );
    }
    let up = zz + 11.5;
    tl.add(set(&[r.closed]).op(0.0).at(up))
        .add(set(&[r.eyes]).css(1.0).at(up))
        .add(to(&[r.body, r.hands[0], r.hands[1]]).y(0.0).dur(0.2).ease(Ease::BackOut(3.0)).at(up));
    tl
}

// ---------- costumes ----------

fn music(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut tl = Timeline::new();
    let on = r.part("headphones");
    pop_on(&mut tl, &[on], 0.0);
    swap_eyes(&mut tl, r, r.part("happyEyes"), 0.0);
    tl.add(sound(Sfx::Melody(4.2)).at(0.2));
    for i in 0..10 {
        let t = 0.3 + i as f64 * 0.4;
        let side = if i % 2 == 1 { 1.0 } else { -1.0 };
        tl.add(body(r).y(10.0).rot(10.0 * side).sy(0.84).sx(1.08).origin(FOOT.0, FOOT.1).dur(0.2).ease(P2_OUT).at(t))
            .add(body(r).y(-6.0).rot(0.0).sy(1.12).sx(0.94).dur(0.2).ease(P2_IN).at(t + 0.2))
            .add(hands(r).each(Prop::Y, |h| if (h == 0) == (side > 0.0) { -18.0 } else { 6.0 }).dur(0.2).at(t));
        if i % 4 == 3 {
            tl.add(group(r).y(-24.0).dur(0.2).yoyo(1).at(t));
        }
    }
    for (i, &n) in r.notes.iter().enumerate() {
        let side = if i % 2 == 1 { -1.0 } else { 1.0 };
        let k = 0.4 / 1.3;
        tl.add(
            to(&[n])
                .path(Prop::Op, 0.0, &[(k, 1.0), (1.0, 0.0)])
                .path(Prop::X, 0.0, &[(k, 10.0 * side), (1.0, 26.0 * side)])
                .path(Prop::Y, 0.0, &[(k, -18.0), (1.0, -60.0)])
                .dur(1.3)
                .ease(Ease::Lin)
                .repeat(2, 0.1)
                .at(0.3 + i as f64 * 0.35),
        );
    }
    tl.add(to(&[r.body, r.hands[0], r.hands[1], r.group]).y(0.0).rot(0.0).scale(1.0).dur(0.2).at(4.4));
    take_off(&mut tl, &[on], 4.5);
    tl
}

/// Pulls a desk, monitor and keyboard out from behind, types, then puts it all away.
fn typing(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (desk, monitor, keyboard, headset) = (r.part("desk"), r.part("monitor"), r.part("keyboard"), r.part("headset"));
    let (left, hand) = (r.hands[0], r.hands[1]);
    let one = Ease::Steps(1);
    let mut tl = Timeline::new();
    let grow = |id: Id, t: f64| to(&[id]).from_to(Prop::Sy, 0.0, 1.0).origin_pct(50.0, 100.0).dur(0.25).ease(Ease::Steps(4)).at(t);

    pop_on(&mut tl, &[headset], 0.0);
    tl.add(sound(Sfx::Flip).at(0.25))
        .add(set(&[desk]).op(1.0).at(0.25))
        .add(grow(desk, 0.25))
        .add(sound(Sfx::Blip).at(0.55))
        .add(set(&[monitor]).op(1.0).at(0.55))
        .add(grow(monitor, 0.55))
        // reach behind, then pull the keyboard out onto the desk
        .add(to(&[hand]).x(-4.0 * M).y(2.0 * M).dur(0.15).at(0.85))
        .add(body(r).rot(-6.0).origin(FOOT.0, FOOT.1).dur(0.15).at(0.85))
        .add(sound(Sfx::Whoosh).at(1.0))
        .add(set(&[keyboard]).op(1.0).at(1.0))
        .add(to(&[keyboard]).from_to(Prop::X, -28.0 * M, 0.0).dur(0.35).ease(Ease::BackOut(1.6)).at(1.0))
        .add(to(&[hand]).x(5.0 * M).y(2.0 * M).dur(0.3).ease(P2_OUT).at(1.0))
        .add(body(r).rot(7.0).y(2.0).dur(0.2).at(1.35))
        .add(to(&[r.eyes]).x(2.0 * M).y(M).dur(0.15).ease(Ease::Steps(2)).at(1.35));

    let mut t = 1.6;
    for i in 0..34 {
        if i == 17 {
            // stop to think: look up at the screen, hand hovers
            tl.add(to(&[r.eyes]).y(-M).dur(0.1).ease(one).at(t))
                .add(to(&[hand]).y(0.0).dur(0.1).at(t))
                .add(body(r).rot(3.0).y(0.0).dur(0.15).at(t))
                .add(to(&[r.eyes]).y(M).dur(0.1).ease(one).at(t + 0.55))
                .add(body(r).rot(7.0).y(2.0).dur(0.1).at(t + 0.55));
            t += 0.65;
        }
        tl.add(to(&[hand]).y(4.0 * M).dur(0.04).ease(one).at(t))
            .add(to(&[hand]).y(2.0 * M).dur(0.04).ease(one).at(t + 0.05))
            .add(body(r).y(if i % 2 == 1 { 4.0 } else { 2.0 }).dur(0.04).ease(one).at(t))
            .add(to(&[left]).y(if i % 4 < 2 { -M } else { 0.0 }).dur(0.04).ease(one).at(t))
            .add(sound(Sfx::Tick).at(t));
        t += 0.09;
    }
    for (i, &line) in r.code.iter().enumerate() {
        tl.add(set(&[line]).op(1.0).at(1.9 + i as f64 * 0.75));
    }
    for k in 0..12 {
        tl.add(set(&[r.cursor]).op(if k % 2 == 1 { 0.0 } else { 1.0 }).at(1.6 + k as f64 * 0.33));
    }

    // done: stretch, then put everything away
    t += 0.1;
    tl.add(to(&[r.eyes]).x(0.0).y(0.0).dur(0.1).ease(one).at(t))
        .add(body(r).rot(0.0).y(-6.0).sy(1.18).sx(0.92).dur(0.25).ease(Ease::BackOut(3.0)).at(t))
        .add(hands(r).x(0.0).y(-22.0).dur(0.25).ease(Ease::BackOut(3.0)).at(t))
        .add(sound(Sfx::Chime).at(t));
    swap_eyes(&mut tl, r, r.part("happyEyes"), t);
    t += 0.7;
    let screen: Vec<Id> = r.code.iter().copied().chain([r.cursor]).collect();
    let fold = |id: Id, t: f64| to(&[id]).sy(0.0).origin_pct(50.0, 100.0).dur(0.2).ease(Ease::Steps(4)).at(t);
    tl.add(set(&[r.part("happyEyes")]).op(0.0).at(t))
        .add(set(&[r.eyes]).css(1.0).at(t))
        .add(body(r).y(0.0).sy(1.0).sx(1.0).dur(0.2).at(t))
        .add(to(&[left]).y(0.0).dur(0.2).at(t))
        .add(to(&[hand]).x(5.0 * M).y(2.0 * M).dur(0.15).at(t))
        .add(sound(Sfx::Whoosh).at(t + 0.2))
        .add(to(&[keyboard]).x(-28.0 * M).dur(0.3).ease(P3_IN).at(t + 0.2))
        .add(to(&[hand]).x(-4.0 * M).dur(0.3).ease(P3_IN).at(t + 0.2))
        .add(body(r).rot(-6.0).dur(0.3).at(t + 0.2))
        .add(set(&[keyboard]).op(0.0).at(t + 0.5))
        .add(set(&screen).op(0.0).at(t + 0.55))
        .add(fold(monitor, t + 0.55))
        .add(fold(desk, t + 0.75))
        .add(sound(Sfx::Flip).at(t + 0.75))
        .add(to(&[hand]).x(0.0).y(0.0).dur(0.2).at(t + 0.6))
        .add(body(r).rot(0.0).y(0.0).dur(0.2).at(t + 0.6));
    take_off(&mut tl, &[headset], t + 1.0);
    tl
}

fn skate(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let board = r.part("skateboard");
    let mut dir = c.rng.side();
    let dist = c.rng.range(320.0, 520.0);
    if (c.b.clamp_x(c.b.x + dir * dist) - c.b.x).abs() < 120.0 {
        dir = -dir;
    }
    let back_leg = if dir > 0.0 { r.legs[3] } else { r.legs[0] };
    let lift = -6.0 * M; // the board is 6 cells tall
    let one = Ease::Steps(1);
    let mut tl = Timeline::new();
    tl.add(set(&[board]).op(1.0))
        .add(to(&[board]).from_to(Prop::X, -60.0 * dir, 0.0).dur(0.3).ease(P2_OUT))
        .add(group(r).y(lift - 30.0).dur(0.18).ease(P2_OUT).at(0.2))
        .add(group(r).y(lift).dur(0.15).ease(P2_IN).at(0.38))
        .add(body(r).y(12.0).dur(0.15).at(0.5))
        .add(to(&[r.eyes]).x(2.0 * M * dir).dur(0.1).ease(one).at(0.5))
        .add(to(&[back_leg]).y(-14.0).dur(0.12).yoyo(5).at(0.55))
        .add(sound(Sfx::Roll(2.8)).at(0.6))
        .add(body(r).rot(-12.0 * dir).origin(FOOT.0, FOOT.1).dur(0.3).at(0.9))
        .add(hands(r).each(Prop::Y, |i| if (i == 0) == (dir > 0.0) { 12.0 } else { -20.0 }).dur(0.3).at(0.9));
    let x = c.b.clamp_x(c.b.x + dir * dist);
    move_window(&mut tl, c, x, 2.4, P1_OUT, 0.6);
    // big ollie: the board flips under the feet
    tl.add(sound(Sfx::Boing(3)).at(3.0))
        .add(body(r).y(18.0).dur(0.08).at(2.92))
        .add(group(r).y(lift - 90.0).dur(0.3).ease(P2_OUT).at(3.0))
        .add(to(&[board]).y(-20.0).dur(0.3).ease(P2_OUT).at(3.0))
        .add(to(&[board]).sy(-1.0).origin_pct(50.0, 50.0).dur(0.3).ease(Ease::Steps(2)).yoyo(1).at(3.0))
        .add(body(r).rot(0.0).y(-8.0).dur(0.2).at(3.0))
        .add(hands(r).y(-22.0).dur(0.2).at(3.0))
        .add(group(r).y(lift).dur(0.24).ease(P2_IN).at(3.32))
        .add(to(&[board]).y(0.0).dur(0.24).ease(P2_IN).at(3.32))
        .add(sound(Sfx::Thud).at(3.56))
        .add(body(r).y(16.0).sx(1.15).sy(0.82).dur(0.06).at(3.56))
        .add(body(r).y(0.0).sx(1.0).sy(1.0).dur(0.25).ease(Ease::BackOut(3.0)).at(3.66))
        .add(hands(r).y(0.0).dur(0.2).at(3.66))
        .add(group(r).y(0.0).dur(0.15).at(3.8))
        .add(to(&[r.eyes]).x(0.0).dur(0.1).ease(one).at(3.8));
    shake(&mut tl, r, 3.56, 5.0);
    take_off(&mut tl, &[board], 3.9);
    tl
}

fn detective(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, lens, eyes, bang) = (r.part("detHat"), r.part("lens"), r.part("detEyes"), r.part("exclaim"));
    let dir = if (c.b.clamp_x(c.b.x - 160.0) - c.b.x).abs() > 100.0 { -1.0 } else { 1.0 };
    let mut tl = Timeline::new();
    pop_on(&mut tl, &[hat], 0.0);
    tl.add(set(&[lens]).op(1.0).at(0.2))
        .add(to(&[lens]).from_to(Prop::X, 30.0, 0.0).from_to(Prop::Y, 30.0, 0.0).dur(0.3).ease(Ease::BackOut(2.0)).at(0.2));
    swap_eyes(&mut tl, r, eyes, 0.4);
    // sneak along, crouched low, lens bobbing
    tl.add(body(r).y(12.0).rot(8.0 * dir).origin(FOOT.0, FOOT.1).dur(0.25).at(0.4));
    for i in 0..10 {
        let t = 0.7 + i as f64 * 0.22;
        let odd = i % 2 == 1;
        let legs = if odd { [r.legs[0], r.legs[2]] } else { [r.legs[1], r.legs[3]] };
        tl.add(to(&legs).y(-12.0).dur(0.1).yoyo(1).at(t))
            .add(body(r).y(if odd { 8.0 } else { 14.0 }).dur(0.11).at(t))
            .add(to(&[lens, eyes]).y(if odd { -4.0 } else { 4.0 }).x(if odd { -3.0 } else { 3.0 }).dur(0.11).at(t));
    }
    let x = c.b.clamp_x(c.b.x + dir * 160.0);
    move_window(&mut tl, c, x, 2.2, Ease::SineInOut, 0.7);
    // AHA!
    let (px, py) = cell(20.5, 3.5);
    tl.add(sound(Sfx::Aha).at(3.1))
        .add(set(&[bang]).op(1.0).at(3.1))
        .add(to(&[bang]).from_to(Prop::Y, 20.0, 0.0).from_to(Prop::Sx, 0.3, 1.4).from_to(Prop::Sy, 0.3, 1.4)
            .origin_pct(50.0, 100.0).dur(0.25).ease(Ease::BackOut(4.0)).at(3.1))
        .add(body(r).y(-10.0).rot(0.0).sy(1.2).sx(0.9).dur(0.15).ease(P2_OUT).at(3.1))
        .add(group(r).y(-30.0).dur(0.2).yoyo(1).ease(P2_OUT).at(3.1))
        .add(to(&[lens, eyes]).scale(1.6).origin(px, py).dur(0.15).yoyo(3).at(3.1))
        .add(body(r).y(0.0).sy(1.0).sx(1.0).dur(0.3).ease(Ease::BackOut(2.0)).at(3.55))
        .add(set(&[bang]).op(0.0).at(4.2));
    take_off(&mut tl, &[hat, lens, eyes], 4.3);
    tl
}

fn builder(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, hammer, spark, hand) = (r.part("hardhat"), r.part("hammer"), r.part("spark"), r.hands[1]);
    let grip = cell(27.5, 8.0); // where the right hand holds the handle
    c.sc.set_origin(hammer, Origin::Svg(grip.0, grip.1));
    let mut tl = Timeline::new();
    pop_on(&mut tl, &[hat], 0.0);
    tl.add(set(&[hammer]).op(1.0).at(0.15))
        .add(to(&[hammer]).from_to(Prop::Y, -60.0, 0.0).dur(0.25).ease(Ease::BounceOut).at(0.15));
    for i in 0..4 {
        let t = 0.6 + i as f64 * 0.85;
        // wind up over the shoulder in pixel steps, then SLAM down to the right
        tl.add(to(&[hammer]).rot(-60.0).dur(0.3).ease(Ease::Steps(3)).at(t))
            .add(to(&[hand]).y(-16.0).dur(0.3).at(t))
            .add(body(r).rot(-10.0).y(-6.0).sy(1.1).origin(FOOT.0, FOOT.1).dur(0.3).at(t))
            .add(to(&[hammer]).rot(115.0).dur(0.12).ease(P3_IN).at(t + 0.3))
            .add(to(&[hand]).y(8.0).dur(0.12).at(t + 0.3))
            .add(body(r).rot(12.0).y(10.0).sy(0.85).dur(0.12).ease(P3_IN).at(t + 0.3))
            .add(sound(Sfx::Clank).at(t + 0.42))
            .add(set(&[spark]).op(1.0).at(t + 0.42))
            .add(to(&[spark]).from_to(Prop::Sx, 0.4, 2.0).from_to(Prop::Sy, 0.4, 2.0).origin_pct(50.0, 50.0).dur(0.18).ease(Ease::Steps(3)).at(t + 0.42))
            .add(set(&[spark]).op(0.0).at(t + 0.62))
            .add(group(r).y(-10.0).dur(0.08).yoyo(1).at(t + 0.45))
            .add(to(&[hammer]).rot(0.0).dur(0.25).ease(Ease::Steps(3)).at(t + 0.6))
            .add(to(&[hand]).y(0.0).dur(0.2).at(t + 0.6))
            .add(body(r).rot(0.0).y(0.0).sy(1.0).dur(0.2).at(t + 0.6));
        shake(&mut tl, r, t + 0.42, 8.0);
    }
    take_off(&mut tl, &[hat, hammer], 4.1);
    tl
}

fn chef(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, pan, cake) = (r.part("chefHat"), r.part("pan"), r.part("pancake"));
    c.sc.set_origin(cake, Origin::Pct(50.0, 50.0));
    let mut tl = Timeline::new();
    pop_on(&mut tl, &[hat], 0.0);
    tl.add(set(&[pan, cake]).op(1.0).at(0.2))
        .add(to(&[pan, cake]).from_to(Prop::X, -40.0, 0.0).dur(0.25).ease(Ease::BackOut(2.0)).at(0.2));
    swap_eyes(&mut tl, r, r.part("happyEyes"), 0.2);
    tl.add(sound(Sfx::Sizzle(3.8)).at(0.3));
    for i in 0..3 {
        let t = 0.6 + i as f64 * 1.05;
        tl.add(body(r).y(8.0).sy(0.86).origin(FOOT.0, FOOT.1).dur(0.08).at(t - 0.08))
            .add(to(&[r.hands[0], pan]).y(-18.0).dur(0.08).ease(P2_OUT).at(t))
            .add(to(&[r.hands[0], pan]).y(0.0).dur(0.18).at(t + 0.08))
            .add(body(r).y(-6.0).sy(1.12).rot(-10.0).dur(0.12).at(t))
            .add(body(r).y(0.0).sy(1.0).rot(0.0).dur(0.2).at(t + 0.12))
            .add(sound(Sfx::Flip).at(t))
            .add(to(&[cake]).y(-(110.0 + i as f64 * 25.0)).dur(0.36).ease(P2_OUT).at(t))
            .add(to(&[cake]).by(Prop::Rot, 540.0).dur(0.66).ease(Ease::Steps(6)).at(t))
            .add(to(&[cake]).y(0.0).dur(0.3).ease(P2_IN).at(t + 0.36))
            .add(body(r).y(6.0).sy(0.86).dur(0.06).yoyo(1).at(t + 0.66));
    }
    tl.add(group(r).y(-40.0).dur(0.2).yoyo(1).ease(P2_OUT).at(3.8)).add(hands(r).y(-20.0).dur(0.2).yoyo(1).at(3.8));
    take_off(&mut tl, &[hat, pan, cake], 4.3);
    tl
}

fn cowboy(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, rope, lasso) = (r.part("cowboyHat"), r.part("rope"), r.part("lasso"));
    let (p, q) = (cell(29.0, -20.0), cell(12.0, -8.0));
    c.sc.set_origin(lasso, Origin::Svg(p.0, p.1));
    let mut tl = Timeline::new();
    pop_on(&mut tl, &[hat], 0.0);
    tl.add(set(&[rope, lasso]).op(1.0).at(0.3)).add(to(&[r.hands[1], rope, lasso]).y(-16.0).dur(0.2).at(0.3));
    for i in 0..6 {
        let t = 0.5 + i as f64 * 0.36;
        tl.add(to(&[lasso]).sx(-1.0).dur(0.18).ease(Ease::Steps(3)).at(t))
            .add(to(&[lasso]).sx(1.0).dur(0.18).ease(Ease::Steps(3)).at(t + 0.18))
            .add(body(r).rot(if i % 2 == 1 { 10.0 } else { -10.0 }).origin(FOOT.0, FOOT.1).dur(0.18).at(t))
            .add(group(r).y(if i % 2 == 1 { 0.0 } else { -10.0 }).dur(0.18).at(t))
            .add(sound(Sfx::Whoosh).at(t));
    }
    // throw it far, then a big "yeehaw" with the hat thrown up and caught
    tl.add(set(&[rope]).op(0.0).at(2.75))
        .add(to(&[lasso]).x(140.0).y(70.0).dur(0.4).ease(P2_OUT).at(2.75))
        .add(to(&[lasso]).op(0.0).dur(0.15).at(3.05))
        .add(to(&[r.hands[1]]).y(0.0).dur(0.2).at(2.75))
        .add(body(r).rot(12.0).dur(0.15).at(2.75))
        .add(sound(Sfx::Yeehaw).at(3.15))
        .add(body(r).rot(0.0).dur(0.2).at(3.15))
        .add(to(&[hat]).y(-70.0).origin(q.0, q.1).dur(0.4).ease(P2_OUT).at(3.15))
        .add(to(&[hat]).keys(Prop::Sx, &[1.0, 0.4, -1.0, -0.4, 1.0, 0.4, -1.0, -0.4, 1.0]).dur(0.75).ease(Ease::Steps(8)).at(3.15))
        .add(to(&[hat]).y(0.0).dur(0.35).ease(P2_IN).at(3.55))
        .add(group(r).y(-36.0).dur(0.2).yoyo(1).ease(P2_OUT).at(3.15))
        .add(hands(r).y(-20.0).dur(0.2).yoyo(1).at(3.15));
    let x = c.b.clamp_x(c.b.x + 40.0);
    move_window(&mut tl, c, x, 0.3, P2_OUT, 2.75);
    take_off(&mut tl, &[hat], 4.1);
    tl
}

fn wizard(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, wand, hand) = (r.part("wizHat"), r.part("wand"), r.hands[1]);
    let p = cell(27.0, 11.0);
    c.sc.set_origin(wand, Origin::Svg(p.0, p.1));
    let two = Ease::Steps(2);
    let mut tl = Timeline::new();
    pop_on(&mut tl, &[hat], 0.0);
    tl.add(set(&[wand]).op(1.0).at(0.2));
    swap_eyes(&mut tl, r, r.part("happyEyes"), 0.2);
    tl.add(to(&[wand]).from_to(Prop::Sx, 0.0, 1.0).from_to(Prop::Sy, 0.0, 1.0).dur(0.25).ease(Ease::Steps(3)).at(0.2));
    for i in 0..3 {
        let t = 0.6 + i as f64 * 0.85;
        tl.add(to(&[wand, hand]).y(-16.0).dur(0.15).at(t))
            .add(to(&[wand]).rot(-25.0).dur(0.15).ease(two).at(t))
            .add(body(r).rot(-12.0).y(-4.0).origin(FOOT.0, FOOT.1).dur(0.15).at(t))
            .add(to(&[wand]).rot(20.0).dur(0.15).ease(two).at(t + 0.15))
            .add(to(&[wand]).rot(0.0).dur(0.15).ease(two).at(t + 0.35))
            .add(body(r).rot(8.0).y(4.0).dur(0.15).ease(P2_IN).at(t + 0.15))
            .add(to(&[wand, hand]).y(0.0).dur(0.2).at(t + 0.3))
            .add(sound(Sfx::Chime).at(t + 0.25));
        burst(&mut tl, c, t + 0.3, (0.0, 0.0), 34.0 + i as f64 * 16.0, (0.0, PI * 2.0));
    }
    tl.add(body(r).rot(0.0).y(0.0).dur(0.2).at(3.2))
        .add(group(r).y(-50.0).dur(0.25).yoyo(1).ease(P2_OUT).at(3.25))
        .add(hands(r).y(-22.0).dur(0.25).yoyo(1).at(3.25));
    burst(&mut tl, c, 3.4, (0.0, 0.0), 80.0, (0.0, PI * 2.0));
    take_off(&mut tl, &[hat, wand], 4.0);
    tl
}

fn astronaut(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (helmet, light) = (r.part("helmet"), r.part("antennaLight"));
    let mut tl = Timeline::new();
    pop_on(&mut tl, &[helmet, light], 0.0);
    for k in 0..14 {
        tl.add(set(&[light]).op(if k % 2 == 1 { 0.0 } else { 1.0 }).at(0.3 + k as f64 * 0.3));
    }
    tl.add(sound(Sfx::Blip).at(0.4))
        .add(group(r).y(-95.0).dur(1.6).ease(Ease::SineInOut).at(0.5))
        .add(group(r).keys(Prop::Rot, &[0.0, 20.0, -16.0, 22.0, 0.0]).origin(53.0, 50.0).dur(3.6).ease(Ease::SineInOut).at(0.5))
        .add(to(&r.legs).each(Prop::Rot, |i| if i % 2 == 1 { 18.0 } else { -18.0 }).origin_pct(50.0, 57.0).dur(0.7).yoyo(4).ease(Ease::SineInOut).at(0.6))
        .add(hands(r).each(Prop::Y, |i| if i == 1 { -20.0 } else { 14.0 }).dur(0.7).yoyo(4).ease(Ease::SineInOut).at(0.6))
        .add(to(&r.legs).rot(0.0).dur(0.3).at(4.15)) // the original left the legs splayed until the end
        .add(hands(r).y(0.0).dur(0.3).at(4.15))
        .add(sound(Sfx::Blip).at(2.0))
        .add(sound(Sfx::Blip).at(3.2))
        .add(group(r).y(0.0).dur(1.4).ease(Ease::SineIn).at(2.8))
        .add(sound(Sfx::Thud).at(4.2))
        .add(body(r).sy(0.7).sx(1.18).origin(FOOT.0, FOOT.1).dur(0.08).yoyo(1).at(4.2));
    shake(&mut tl, r, 4.2, 6.0);
    take_off(&mut tl, &[helmet, light], 4.6);
    tl
}

fn party(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let fuse = r.part("fuse");
    let mut tl = Timeline::new();
    pop_on(&mut tl, &[fuse], 0.0);
    swap_eyes(&mut tl, r, r.part("happyEyes"), 0.0);
    // sparkles fizz from the top of the fuse rather than the wand tip
    let tip = ((15.0 - 45.0) * M, (-12.0 - 3.0) * M);
    for i in 0..8 {
        burst(&mut tl, c, 0.2 + i as f64 * 0.35, tip, 22.0, (-PI, 0.0));
    }
    for (i, t) in [0.5, 1.4, 2.3].into_iter().enumerate() {
        tl.add(sound(Sfx::Toot).at(t))
            .add(hands(r).y(-26.0).dur(0.12).at(t))
            .add(body(r).sy(1.2).sx(0.9).origin(FOOT.0, FOOT.1).dur(0.12).at(t))
            .add(group(r).y(-60.0 - i as f64 * 15.0).dur(0.24).ease(P2_OUT).at(t))
            .add(group(r).rot(if i == 2 { 360.0 } else { 0.0 }).origin(53.0, 45.0).dur(0.4).ease(Ease::Steps(4)).at(t))
            .add(group(r).y(0.0).dur(0.22).ease(P2_IN).at(t + 0.24))
            .add(body(r).sy(0.75).sx(1.16).dur(0.06).at(t + 0.46))
            .add(body(r).sy(1.0).sx(1.0).dur(0.2).ease(Ease::BackOut(3.0)).at(t + 0.52))
            .add(hands(r).y(0.0).dur(0.2).at(t + 0.46));
        shake(&mut tl, r, t + 0.46, 4.0);
    }
    tl.add(set(&[r.group]).rot(0.0).at(3.0));
    burst(&mut tl, c, 2.9, tip, 80.0, (-PI, 0.0));
    take_off(&mut tl, &[fuse], 3.5);
    tl
}

fn cool(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let g = r.part("glasses");
    let two = Ease::Steps(2);
    let mut tl = Timeline::new();
    tl.add(set(&[g]).op(1.0).at(0.2))
        .add(to(&[g]).from_to(Prop::Y, -200.0, 0.0).dur(0.6).ease(P3_IN).at(0.2))
        .add(set(&[r.eyes]).css(0.0).at(0.8))
        .add(sound(Sfx::Thunk).at(0.8))
        .add(body(r).y(12.0).sy(0.78).sx(1.12).origin(FOOT.0, FOOT.1).dur(0.06).yoyo(1).at(0.8))
        .add(body(r).y(6.0).rot(12.0).dur(0.3).yoyo(5).ease(two).at(1.2))
        .add(hands(r).each(Prop::Y, |i| if i == 1 { -26.0 } else { 10.0 }).dur(0.3).yoyo(5).ease(two).at(1.2))
        .add(to(&[g]).y(-40.0).op(0.0).dur(0.3).ease(Ease::BackIn(2.0)).at(3.2))
        .add(set(&[r.eyes]).css(1.0).at(3.2));
    shake(&mut tl, r, 0.8, 7.0);
    tl
}

// ---------- new in the Rust edition ----------

/// Ho ho ho: a gift drops in, wobbles, and bursts open.
fn santa(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, beard, gift, lid) = (r.part("santaHat"), r.part("beard"), r.part("giftBox"), r.part("giftLid"));
    let present = [gift, lid];
    let base = cell(40.5, 24.0);
    for id in present {
        c.sc.set_origin(id, Origin::Svg(base.0, base.1));
    }
    let mut tl = Timeline::new();
    pop_on(&mut tl, &[hat, beard], 0.0);
    swap_eyes(&mut tl, r, r.part("happyEyes"), 0.1);
    tl.add(sound(Sfx::Jingle(3.6)).at(0.2));
    // ho, ho, ho
    for i in 0..3 {
        let t = 0.5 + i as f64 * 0.3;
        tl.add(body(r).sy(1.12).y(-4.0).origin(FOOT.0, FOOT.1).dur(0.1).at(t))
            .add(body(r).sy(0.94).y(3.0).dur(0.1).at(t + 0.12));
    }
    tl.add(body(r).sy(1.0).y(0.0).dur(0.1).at(1.4))
        .add(set(&present).op(1.0).at(1.3))
        .add(to(&present).from_to(Prop::Y, -190.0, 0.0).dur(0.5).ease(Ease::BounceOut).at(1.3))
        .add(sound(Sfx::Thud).at(1.48))
        .add(body(r).rot(6.0).dur(0.15).at(1.5))
        .add(to(&present).keys(Prop::Rot, &[0.0, 8.0, -8.0, 8.0, -8.0, 0.0]).dur(0.6).at(2.0))
        .add(sound(Sfx::Aha).at(2.6))
        .add(to(&[lid]).y(-90.0).x(24.0).dur(0.4).ease(P2_OUT).at(2.6))
        .add(to(&[lid]).rot(90.0).dur(0.4).ease(Ease::Steps(2)).at(2.6))
        .add(to(&[lid]).op(0.0).dur(0.1).at(3.0))
        .add(body(r).rot(0.0).dur(0.15).at(2.6))
        .add(group(r).y(-44.0).dur(0.22).yoyo(3).ease(P2_OUT).at(2.7))
        .add(hands(r).y(-24.0).dur(0.22).yoyo(3).at(2.7));
    for i in 0..3 {
        burst(&mut tl, c, 2.6 + i as f64 * 0.4, (-5.0 * M, 5.0 * M), 60.0 + 12.0 * i as f64, (-PI, 0.0));
    }
    take_off(&mut tl, &[hat, beard, gift], 4.3);
    tl
}

/// A cloud rolls in; Clawd opens an umbrella and splashes about until the sun is back.
fn rain(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (cloud, umbrella) = (r.part("cloud"), r.part("umbrella"));
    c.sc.set_origin(umbrella, Origin::Pct(50.0, 100.0));
    let mut tl = Timeline::new();
    tl.add(set(&[cloud]).op(1.0))
        .add(to(&[cloud]).from_to(Prop::X, -130.0, 0.0).dur(0.9).ease(P2_OUT))
        .add(to(&[r.eyes]).y(-M).dur(0.1).ease(Ease::Steps(1)).at(0.5))
        .add(sound(Sfx::Rain(3.6)).at(0.8));
    for (i, &d) in r.drops.iter().enumerate() {
        let t = 0.8 + (i * 5 % 14) as f64 * 0.045;
        tl.add(set(&[d]).op(1.0).at(t))
            .add(to(&[d]).from_to(Prop::Y, 0.0, 50.0 * M).dur(0.55).ease(Ease::Lin).repeat(5, 0.02).at(t))
            .add(set(&[d]).op(0.0).at(t + 3.4));
    }
    tl.add(set(&[r.eyes]).css(0.0).at(1.1))
        .add(set(&[r.squint]).op(1.0).at(1.1))
        .add(sound(Sfx::Whoosh).at(1.45))
        .add(to(&[r.hands[1]]).y(-14.0).dur(0.15).at(1.4))
        .add(set(&[umbrella]).op(1.0).at(1.45))
        .add(to(&[umbrella]).from_to(Prop::Sx, 0.1, 1.0).from_to(Prop::Sy, 0.6, 1.0).dur(0.25).ease(Ease::Steps(4)).at(1.45))
        .add(to(&[cloud]).y(-12.0 * M).dur(0.2).at(1.45))
        .add(set(&[r.squint]).op(0.0).at(1.75))
        .add(set(&[r.eyes]).y(0.0).at(1.75));
    swap_eyes(&mut tl, r, r.part("happyEyes"), 1.75);
    for i in 0..4 {
        let t = 2.0 + i as f64 * 0.5;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        tl.add(group(r).y(-20.0).dur(0.2).yoyo(1).ease(P2_OUT).at(t))
            .add(body(r).rot(7.0 * side).origin(FOOT.0, FOOT.1).dur(0.25).at(t))
            .add(sound(Sfx::Splash).at(t + 0.4));
    }
    tl.add(body(r).rot(0.0).dur(0.2).at(4.1))
        .add(to(&[cloud]).x(150.0).dur(0.8).ease(P2_IN).at(4.2))
        .add(to(&[cloud]).op(0.0).dur(0.05).at(5.0))
        .add(sound(Sfx::Chime).at(4.6))
        .add(to(&[r.hands[1]]).y(0.0).dur(0.2).at(4.8));
    take_off(&mut tl, &[umbrella], 4.7);
    tl
}

/// Waits, gets a bite, pulls hard, and lands a fish.
fn fishing(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (rod, line, bob, fish, water) = (r.part("rod"), r.part("line"), r.part("bobber"), r.part("fish"), r.part("water"));
    let grip = cell(26.0, 8.0);
    for id in [rod, line, bob, fish] {
        c.sc.set_origin(id, Origin::Svg(grip.0, grip.1));
    }
    let tackle = [line, bob];
    let mut tl = Timeline::new();
    tl.add(set(&[water]).op(1.0).at(0.1))
        .add(to(&[water]).from_to(Prop::Sx, 0.0, 1.0).origin_pct(50.0, 50.0).dur(0.3).ease(Ease::Steps(5)).at(0.1));
    pop_on(&mut tl, &[rod], 0.1);
    tl.add(to(&[r.eyes]).x(2.0 * M).y(M).dur(0.1).ease(Ease::Steps(1)).at(0.4))
        .add(sound(Sfx::Whoosh).at(0.5))
        .add(body(r).rot(-8.0).origin(FOOT.0, FOOT.1).dur(0.15).at(0.4))
        .add(body(r).rot(4.0).dur(0.15).at(0.55))
        .add(set(&tackle).op(1.0).at(0.7))
        .add(to(&tackle).from_to(Prop::Y, -30.0, 0.0).dur(0.3).ease(P2_IN).at(0.7))
        .add(sound(Sfx::Splash).at(1.0))
        // the long wait
        .add(to(&[bob]).y(M).dur(0.5).ease(Ease::Steps(1)).yoyo(3).at(1.1))
        .add(to(&[water]).x(M).dur(0.4).ease(Ease::Steps(1)).yoyo(7).at(1.0))
        .add(set(&[r.eyes]).css(0.0).at(1.8))
        .add(set(&[r.closed]).op(1.0).at(1.8))
        .add(set(&[r.closed]).op(0.0).at(2.7))
        .add(set(&[r.eyes]).css(1.0).at(2.7))
        // a bite!
        .add(to(&[bob]).y(4.0 * M).dur(0.08).yoyo(5).at(2.7))
        .add(sound(Sfx::Blip).at(2.7))
        .add(group(r).keys(Prop::X, &[0.0, 5.0, -5.0, 5.0, -5.0, 0.0]).dur(0.8).at(2.9))
        .add(body(r).rot(-14.0).y(4.0).dur(0.3).at(2.9))
        .add(sound(Sfx::Boing(3)).at(3.7))
        .add(sound(Sfx::Splash).at(3.7))
        .add(to(&tackle).op(0.0).dur(0.05).at(3.7))
        .add(set(&[fish]).op(1.0).at(3.7))
        .add(to(&[fish]).y(-110.0).dur(0.35).ease(P2_OUT).at(3.7))
        .add(to(&[fish]).x(-70.0).dur(0.7).ease(Ease::Lin).at(3.7))
        .add(to(&[fish]).y(-104.0).dur(0.35).ease(P2_IN).at(4.05))
        .add(body(r).rot(0.0).y(0.0).dur(0.2).at(3.8))
        .add(group(r).y(-40.0).dur(0.22).yoyo(3).ease(P2_OUT).at(3.9))
        .add(hands(r).y(-24.0).dur(0.2).at(3.9))
        .add(hands(r).y(0.0).dur(0.2).at(4.9))
        .add(to(&[r.eyes]).x(0.0).y(0.0).dur(0.1).at(3.7))
        .add(sound(Sfx::Chime).at(4.2))
        .add(to(&[water]).op(0.0).dur(0.05).at(4.6));
    swap_eyes(&mut tl, r, r.part("happyEyes"), 3.9);
    take_off(&mut tl, &[rod, fish], 5.0);
    tl
}
