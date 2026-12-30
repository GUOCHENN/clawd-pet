//! Everything Clawd can do. Each action builds one finite timeline; when it ends the pet goes
//! back to idling. Times are absolute seconds from the start of the action.
//!
//! Clawd is animated pose to pose: a `P` says where every part is, in whole art pixels, and `beats`
//! shows a list of them one after another. Key poses are held long enough to read; the way from
//! one to the next takes a single frame (`F`) or two.

use crate::rig::{Face, Rig};
use crate::scene::{Id, Origin, Scene};
use crate::sound::Sfx;
use crate::tween::{set, sound, to, Ease, Prop, Timeline, Tween, P1_OUT, P2_IN, P2_OUT};
use std::f64::consts::PI;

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
    pub group: Group,
    pub run: fn(&mut Ctx) -> Timeline,
}

macro_rules! def {
    ($n:literal, $zh:literal, $es:literal, $en:literal, $w:expr, $g:ident, $f:ident) => {
        Def { name: $n, label: [$zh, $es, $en], weight: $w, group: Group::$g, run: $f }
    };
}

pub static ACTIONS: &[Def] = &[
    def!("look", "左右张望", "Mirar alrededor", "Look around", 3.0, Basic, look),
    def!("wave", "打招呼", "Saludar", "Wave hello", 2.0, Basic, wave),
    def!("walk", "散步", "Pasear", "Take a walk", 3.0, Basic, walk),
    def!("jump", "跳一下", "Saltar", "Jump", 2.0, Basic, jump),
    def!("stomp", "撒彩带", "Confeti", "Confetti", 1.0, Basic, stomp),
    def!("flag", "挥旗", "Bandera", "Wave a flag", 1.0, Basic, flag),
    def!("gym", "健身", "Gimnasio", "Work out", 1.0, Basic, gym),
    def!("poke", "捉弄一下", "Pinchar", "Poke", 0.0, Basic, poke),
    def!("sleep", "睡觉", "Dormir", "Sleep", 1.0, Basic, sleep),
    def!("music", "听歌", "Escuchar música", "Listen to music", 0.6, Costume, music),
    def!("typing", "敲代码", "Programar", "Write code", 0.6, Costume, typing),
    def!("skate", "滑板", "Monopatín", "Skateboard", 0.6, Costume, skate),
    def!("detective", "侦探", "Detective", "Detective", 0.6, Costume, detective),
    def!("builder", "施工", "Obrero", "Builder", 0.6, Costume, builder),
    def!("chef", "做饭", "Cocinar", "Cook", 0.6, Costume, chef),
    def!("cowboy", "牛仔", "Vaquero", "Cowboy", 0.6, Costume, cowboy),
    def!("wizard", "魔法", "Mago", "Wizard", 0.6, Costume, wizard),
    def!("astronaut", "太空漫步", "Astronauta", "Spacewalk", 0.6, Costume, astronaut),
    def!("party", "庆祝", "De fiesta", "Party", 0.6, Costume, party),
    def!("cool", "戴墨镜", "Gafas de sol", "Shades", 0.6, Costume, cool),
    def!("santa", "圣诞老人", "Papá Noel", "Santa", 0.4, Costume, santa),
    def!("rain", "下雨撑伞", "Paraguas", "Umbrella", 0.5, Costume, rain),
    def!("fishing", "钓鱼", "Pescar", "Go fishing", 0.5, Costume, fishing),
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

// ---------- poses ----------

/// One frame of animation.
pub const F: f64 = 1.0 / 12.0;
const LIN: Ease = Ease::Lin;

/// A complete pose, in art pixels. See `Rig` for what each number means.
#[derive(Clone, Copy, Debug, Default)]
pub struct P {
    pub down: i32,
    pub tall: i32,
    pub wide: i32,
    pub turn: i32,
    pub tilt: i32,
    /// Arms: (longer, lower).
    pub l: (i32, i32),
    pub r: (i32, i32),
    pub feet: [(i32, i32); 4],
}
impl P {
    pub fn down(self, down: i32) -> P {
        P { down, ..self }
    }
    pub fn turn(self, turn: i32) -> P {
        P { turn, ..self }
    }
    pub fn tilt(self, tilt: i32) -> P {
        P { tilt, ..self }
    }
    pub fn arms(self, l: i32, r: i32) -> P {
        P { l: (0, l), r: (0, r), ..self }
    }
    /// The hand on the right, which holds most tools.
    pub fn hand(self, longer: i32, lower: i32) -> P {
        P { r: (longer, lower), ..self }
    }
    pub fn feet(self, x: [i32; 4]) -> P {
        P { feet: x.map(|x| (x, 0)), ..self }
    }
}
pub const STAND: P = P { down: 0, tall: 0, wide: 0, turn: 0, tilt: 0, l: (0, 0), r: (0, 0), feet: [(0, 0); 4] };
/// Gathering strength: the legs almost disappear.
const CROUCH: P = P { down: 3, ..STAND };
/// Off the ground, stretched, arms on their way up.
const LAUNCH: P = P { down: -1, tall: 2, l: (0, -5), r: (0, -5), ..STAND };
/// Arms up like two ears.
const CHEER: P = P { l: (0, -8), r: (0, -8), ..STAND };
/// Flattened, feet sliding apart.
const LAND: P = P { down: 2, tall: -1, wide: 1, l: (0, 1), r: (0, 1), feet: [(0, 0); 4], ..STAND };

/// Moves into a pose over `dur` seconds.
fn glide(tl: &mut Timeline, r: &Rig, t: f64, dur: f64, p: P) {
    let f = |v: i32| v as f64;
    let mut go = |id: Id, x: i32, y: i32| {
        tl.add(to(&[id]).x(f(x)).y(f(y)).dur(dur).ease(LIN).at(t));
    };
    go(r.body, 0, p.down);
    go(r.shape, p.wide, p.tall);
    go(r.turn, p.turn, p.tilt);
    go(r.hands[0], -p.l.0, p.l.1);
    go(r.hands[1], p.r.0, p.r.1);
    p.feet.iter().zip(r.legs).for_each(|(&(x, y), id)| go(id, x, y));
}
pub fn pose(tl: &mut Timeline, r: &Rig, t: f64, p: P) {
    glide(tl, r, t, 0.0, p);
}
/// Shows poses one after another, each for its own time. Returns when the last one ends.
pub fn beats(tl: &mut Timeline, r: &Rig, t: f64, list: &[(f64, P)]) -> f64 {
    list.iter().fold(t, |t, &(dur, p)| {
        pose(tl, r, t, p);
        t + dur
    })
}
pub fn face(tl: &mut Timeline, r: &Rig, t: f64, f: Face) {
    tl.add(set(&[r.face]).x(f as i32 as f64).at(t));
}
fn gaze(tl: &mut Timeline, r: &Rig, t: f64, x: i32, y: i32) {
    tl.add(set(&[r.eyes]).x(x as f64).y(y as f64).at(t));
}
pub fn blink(tl: &mut Timeline, r: &Rig, t: f64) {
    face(tl, r, t, Face::Closed);
    face(tl, r, t + 1.5 * F, Face::Normal);
}
/// Legs treading air: straight, every other one pulled up.
pub fn paddle(n: usize) -> [(i32, i32); 4] {
    [0, 1, 2, 3].map(|i| (0, if (i + n) % 2 == 0 { 0 } else { -2 }))
}
/// One stride of four frames: down, up, up, down. `n` counts strides, `turn` faces the way.
pub fn stride(n: usize, frame: usize, turn: i32) -> P {
    let d = turn.signum();
    let p = STAND.turn(turn);
    if frame % 4 == 0 {
        return p;
    }
    // two legs carry Clawd while the other two swing forward through the air
    let feet = [0, 1, 2, 3].map(|i| if (i + n) % 2 == 0 { (0, 0) } else if frame % 4 == 3 { (d, 0) } else { (d, -1) });
    P { feet, down: if frame % 4 == 3 { 0 } else { -1 }, ..p }
}

// ---------- helpers ----------

fn group(r: &Rig) -> Tween {
    to(&[r.group])
}
/// Crouch, leap `high` art pixels, land. Returns the moment of touchdown; the last pose shown is
/// `after`, 0.25 s later.
fn hop(tl: &mut Timeline, r: &Rig, t: f64, high: f64, air: P, after: P) -> f64 {
    let air = air.down(-2); // legs hang long
    let up = t + 2.0 * F;
    let rise = 0.16 + 0.008 * high;
    let land = up + 2.0 * rise + F;
    pose(tl, r, t, P { turn: air.turn, l: air.l, r: air.r, ..CROUCH }.arms(1, 1));
    pose(tl, r, up, P { turn: air.turn, ..LAUNCH });
    pose(tl, r, up + F, air);
    pose(tl, r, land - F, P { l: (0, air.l.1.max(-5)), r: (0, air.r.1.max(-5)), ..air });
    pose(tl, r, land, P { turn: after.turn, ..LAND });
    pose(tl, r, land + 1.5 * F, P { down: after.down + 1, ..after });
    pose(tl, r, land + 3.0 * F, after);
    tl.add(group(r).y(-high).dur(rise).ease(P1_OUT).at(up)).add(group(r).y(0.0).dur(rise).ease(Ease::In(2)).at(land - rise));
    land
}
fn show(tl: &mut Timeline, parts: &[Id], t: f64) {
    tl.add(set(parts).op(1.0).at(t));
}
fn hide(tl: &mut Timeline, parts: &[Id], t: f64) {
    tl.add(set(parts).op(0.0).at(t));
}
/// Accessories drop from above and make Clawd duck a little...
fn pop_on(tl: &mut Timeline, r: &Rig, parts: &[Id], t: f64) {
    show(tl, parts, t);
    tl.add(to(parts).from_to(Prop::Y, -10.0, 0.0).dur(2.5 * F).ease(P2_IN).at(t));
    beats(tl, r, t + 2.5 * F, &[(1.5 * F, STAND.down(2).arms(-1, -1)), (F, STAND)]);
}
/// ...and leave with a hop off the top.
fn take_off(tl: &mut Timeline, parts: &[Id], t: f64) {
    tl.add(to(parts).by(Prop::Y, -5.0).dur(2.5 * F).ease(P2_OUT).at(t));
    hide(tl, parts, t + 3.0 * F);
}
fn shake(tl: &mut Timeline, r: &Rig, t: f64) {
    for (i, x) in [1.0, -1.0, 0.0].into_iter().enumerate() {
        tl.add(set(&[r.pet]).x(x).at(t + i as f64 * F));
    }
}
fn move_window(tl: &mut Timeline, c: &Ctx, x: f64, dur: f64, ease: Ease, t: f64) {
    tl.add(to(&[c.r.window]).x(x).dur(dur).ease(ease).at(t));
}
/// Sparkles fly out from (dx, dy) relative to their home at the tip of the wand.
fn burst(tl: &mut Timeline, c: &mut Ctx, t: f64, (dx, dy): (f64, f64), spread: f64, arc: (f64, f64)) {
    let n = c.r.sparkles.len() as f64;
    for (i, &s) in c.r.sparkles.iter().enumerate() {
        let a = arc.0 + (i as f64 + 0.5) / n * (arc.1 - arc.0) + c.rng.range(-0.2, 0.2);
        let life = c.rng.range(3.0, 5.5) * F;
        tl.add(to(&[s]).from_to(Prop::X, dx, dx + a.cos() * spread).from_to(Prop::Y, dy, dy + a.sin() * spread).dur(life).ease(P1_OUT).at(t));
        show(tl, &[s], t);
        hide(tl, &[s], t + life);
    }
}
/// Which way there is room to go `dist` stage units.
fn way(c: &mut Ctx, dist: f64) -> (f64, f64) {
    let d = c.rng.side();
    let to = |d: f64| c.b.clamp_x(c.b.x + d * dist);
    if (to(d) - c.b.x).abs() < dist * 0.4 { (-d, to(-d)) } else { (d, to(d)) }
}

// ---------- everyday actions ----------

/// Turns to one side, peers, then to the other. Only the eyes move during the holds.
fn look(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut tl = Timeline::new();
    let d = c.rng.side() as i32;
    let up = |d: i32| STAND.turn(2 * d).tilt(d);
    let t = beats(&mut tl, r, 0.0, &[(F, STAND.down(1).turn(d)), (F, STAND.turn(2 * d)), (1.25, up(d)), (F, STAND.turn(d)), (F, STAND.down(1))]);
    blink(&mut tl, r, 0.8);
    let low = STAND.turn(-2 * d).down(2);
    let u = beats(&mut tl, r, t, &[(F, STAND.turn(-d)), (0.7, up(-d)), (F, STAND.turn(-2 * d)), (0.8, low)]);
    // ...what is that down there?
    gaze(&mut tl, r, t + 0.8 + F, 0, 1);
    gaze(&mut tl, r, u, 0, 0);
    let end = beats(&mut tl, r, u, &[(F, STAND.turn(-d).down(1)), (0.4, STAND)]);
    blink(&mut tl, r, end - 0.3);
    tl
}

/// Hello! Gets up on one side and waves with one arm over the head.
fn wave(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut tl = Timeline::new();
    let up = STAND.tilt(2);
    let mut t = beats(&mut tl, r, 0.0, &[(1.5 * F, CROUCH), (F, up.hand(0, -5))]);
    tl.add(sound(Sfx::Boing(2)).at(1.5 * F));
    for i in 0..5 {
        t = beats(&mut tl, r, t, &[(2.0 * F, up.arms(0, -8)), (2.0 * F, up.arms(if i % 2 == 0 { 1 } else { 0 }, -5))]);
        face(&mut tl, r, 0.5, Face::Happy);
    }
    face(&mut tl, r, t, Face::Normal);
    beats(&mut tl, r, t, &[(F, STAND.tilt(1)), (F, STAND.down(1)), (0.25, STAND)]);
    tl
}

/// Turns three quarters and scuttles off, bobbing at every stride.
fn walk(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let dist = c.rng.range(150.0, 380.0);
    let (dir, target) = way(c, dist);
    let turn = 2 * dir as i32;
    const SPEED: f64 = 130.0;
    let strides = (((target - c.b.x).abs() / SPEED / (4.0 * F)).round() as usize).max(2);
    let mut tl = Timeline::new();
    let go = beats(&mut tl, r, 0.0, &[(F, STAND.turn(turn / 2).down(1)), (0.25, STAND.turn(turn))]);
    for i in 0..strides * 4 {
        pose(&mut tl, r, go + i as f64 * F, stride(i / 4, i, turn));
    }
    let end = go + strides as f64 * 4.0 * F;
    move_window(&mut tl, c, target, end - go, LIN, go);
    beats(&mut tl, r, end, &[(F, STAND.turn(turn).down(1)), (0.35, STAND.turn(turn)), (F, STAND.turn(turn / 2)), (0.3, STAND)]);
    tl
}

/// Crouch, leap with both arms up, land wide-eyed.
fn jump(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (_, x) = way(c, 120.0);
    let mut tl = Timeline::new();
    let t = 0.1;
    let land = hop(&mut tl, r, t, 21.0, CHEER, STAND);
    tl.add(sound(Sfx::Boing(2)).at(t + 2.0 * F)).add(sound(Sfx::Thud).at(land));
    face(&mut tl, r, t + 4.0 * F, Face::Happy);
    face(&mut tl, r, land - F, Face::Normal);
    move_window(&mut tl, c, x, land - t - 2.0 * F, LIN, t + 2.0 * F);
    pose(&mut tl, r, land + 0.6, STAND);
    tl
}

/// A little dance under a rain of confetti.
fn stomp(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut tl = Timeline::new();
    face(&mut tl, r, 0.0, Face::Happy);
    let mut t = 2.0 * F;
    for i in 0..4 {
        let d = if i % 2 == 0 { 1 } else { -1 };
        let step = |down: i32, up: bool| {
            let (a, b) = if up { (-3, 1) } else { (1, -1) };
            STAND.turn(d).tilt(if up { d } else { 0 }).down(down).arms(if d > 0 { b } else { a }, if d > 0 { a } else { b })
        };
        t = beats(&mut tl, r, t, &[(2.0 * F, step(-1, true)), (2.0 * F, step(1, false).feet([-d, 0, 0, d])), (2.0 * F, step(-1, true)), (F, step(1, false))]);
        t = beats(&mut tl, r, t, &[(F, STAND.down(1))]);
    }
    for (shot, at) in [2.0 * F, t / 2.0 + F].into_iter().enumerate() {
        tl.add(sound(Sfx::Pop).at(at));
        for (i, &id) in r.confetti.iter().enumerate().filter(|(i, _)| i % 2 == shot) {
            // two cannons, one on each side, firing across
            let left = i % 4 < 2;
            let x0 = if left { -16.0 } else { 31.0 };
            let x1 = x0 + if left { c.rng.range(4.0, 34.0) } else { -c.rng.range(4.0, 34.0) };
            let top = c.rng.range(-20.0, -8.0);
            let fall = c.rng.range(0.9, 1.5);
            show(&mut tl, &[id], at);
            tl.add(to(&[id]).from_to(Prop::X, x0, x1).dur(0.6).ease(P1_OUT).at(at))
                .add(to(&[id]).from_to(Prop::Y, 14.0, top).dur(0.35).ease(P1_OUT).at(at))
                .add(to(&[id]).y(14.0).dur(fall).ease(LIN).at(at + 0.4));
            hide(&mut tl, &[id], at + 0.5 + fall);
        }
    }
    let land = hop(&mut tl, r, t, 13.0, CHEER, STAND);
    face(&mut tl, r, land + 0.4, Face::Normal);
    tl
}

/// Holds a chequered flag high and swings it with the whole body.
fn flag(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let cloth = ["flag0", "flag1", "flag2", "flag3"].map(|n| r.part(n));
    let mut tl = Timeline::new();
    // bends down for it and comes up waving
    let t = beats(&mut tl, r, 0.0, &[(F, STAND.down(1).hand(0, 2)), (2.0 * F, CROUCH.hand(0, 3)), (F, STAND.down(-1).hand(0, -3))]);
    let n = 40;
    for i in 0..n {
        let at = 3.0 * F + i as f64 * F;
        hide(&mut tl, &cloth, at);
        show(&mut tl, &[cloth[i % 4]], at);
    }
    let end = 3.0 * F + n as f64 * F;
    hide(&mut tl, &cloth, end);
    face(&mut tl, r, t, Face::Happy);
    let mut u = t;
    for i in 0..4 {
        tl.add(sound(Sfx::Whoosh).at(u));
        let a = STAND.tilt(1).down(-1).arms(0, -3);
        let b = STAND.down(1).arms(-3, -1);
        u = beats(&mut tl, r, u, &[(3.0 * F, a), (F, STAND.arms(-1, -2)), (3.0 * F, b), (F, STAND.arms(-1, -2))]);
        if i == 1 {
            tl.add(group(r).y(-4.0).dur(0.16).ease(P1_OUT).yoyo(1).at(u));
        }
    }
    beats(&mut tl, r, end - 2.0 * F, &[(2.0 * F, STAND.down(2).hand(0, 1)), (F, STAND.down(1))]);
    face(&mut tl, r, end, Face::Normal);
    pose(&mut tl, r, end + F, STAND);
    pose(&mut tl, r, end + 0.3, STAND);
    tl
}

/// Clean, strain, press, hold it up shaking, and drop it.
fn gym(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (band, bar) = (r.part("headband"), r.part("barbell"));
    let mut tl = Timeline::new();
    pop_on(&mut tl, r, &[band], 0.0);
    show(&mut tl, &[bar], 0.25);
    tl.add(to(&[bar]).from_to(Prop::Y, -34.0, 0.0).dur(3.0 * F).ease(P2_IN).at(0.25)).add(sound(Sfx::Thud).at(0.5));
    shake(&mut tl, r, 0.5);
    let bar_to = |tl: &mut Timeline, t: f64, y: f64| {
        tl.add(set(&[bar]).y(y).at(t));
    };
    let grab = CROUCH.arms(2, 2);
    let mut t = beats(&mut tl, r, 0.8, &[(F, STAND.down(1).arms(1, 1)), (3.0 * F, grab)]);
    for rep in 0..2 {
        // the strain: nothing moves but a tremble
        face(&mut tl, r, t, Face::Squint);
        tl.add(sound(Sfx::Strain).at(t));
        t = beats(&mut tl, r, t, &[(2.0 * F, grab), (F, grab.tilt(1)), (2.0 * F, grab), (F, grab.tilt(-1))]);
        // up to the chest...
        bar_to(&mut tl, t, -5.0);
        t = beats(&mut tl, r, t, &[(F, CROUCH), (4.0 * F, STAND.down(1).arms(-1, -1))]);
        // ...and over the head
        bar_to(&mut tl, t, -10.0);
        bar_to(&mut tl, t + F, -16.0);
        tl.add(sound(Sfx::Boing(3)).at(t));
        t = beats(&mut tl, r, t, &[(F, LAUNCH), (3.0 * F, P { tall: 1, ..CHEER })]);
        face(&mut tl, r, t - 3.0 * F, if rep == 0 { Face::Closed } else { Face::Happy });
        for i in 0..5 {
            let s = if i % 2 == 0 { -14.0 } else { -15.0 };
            bar_to(&mut tl, t, s);
            t = beats(&mut tl, r, t, &[(1.5 * F, CHEER.down(if i % 2 == 0 { 1 } else { 0 }))]);
        }
        // let go
        bar_to(&mut tl, t, -7.0);
        bar_to(&mut tl, t + F, 0.0);
        tl.add(sound(Sfx::Clank).at(t + F));
        shake(&mut tl, r, t + F);
        face(&mut tl, r, t, Face::Normal);
        t = beats(&mut tl, r, t, &[(F, STAND.arms(-3, -3)), (2.0 * F, LAND), (3.0 * F, STAND.down(1)), (F, grab)]);
    }
    face(&mut tl, r, t, Face::Happy);
    let land = hop(&mut tl, r, t, 10.0, CHEER, STAND);
    take_off(&mut tl, &[band, bar], land + 0.3);
    face(&mut tl, r, land + 0.6, Face::Normal);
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
    let d = away as i32;
    let mut tl = Timeline::new();
    face(&mut tl, r, 0.0, Face::Squint);
    tl.add(sound(Sfx::Bonk(k)));
    // squashed against the blow
    let lean = |p: P| p.tilt(-2 * d);
    beats(&mut tl, r, 0.0, &[(2.0 * F, lean(P { wide: 1, down: 1, tall: -1, ..STAND }.arms(-2, -2))), (2.0 * F, STAND.down(1).tilt(-d))]);
    let x = c.b.clamp_x(c.b.x + away * (30.0 + 8.0 * kf));
    move_window(&mut tl, c, x, 0.3, P2_OUT, 0.02);
    shake(&mut tl, r, 0.0);

    let (up, high) = (4.0 * F, 18.0 + 0.8 * kf); // the fifth click in a row just fits the window
    let rise = 0.27 + 0.01 * kf;
    let land = up + 2.0 * rise + 0.04;
    tl.add(sound(Sfx::Boing(k)).at(up))
        .add(group(r).y(-high).dur(rise).ease(P1_OUT).at(up))
        .add(group(r).y(0.0).dur(rise).ease(Ease::In(2)).at(land - rise))
        .add(sound(Sfx::Thud).at(land));
    let air = |n: usize| P { feet: paddle(n), ..CHEER.tilt(-d).down(-2) };
    pose(&mut tl, r, up, LAUNCH);
    for n in 0..4 {
        pose(&mut tl, r, up + F + n as f64 * (land - up - 2.0 * F) / 4.0, air(n));
    }
    pose(&mut tl, r, land - F, STAND.arms(-5, -5).down(-2));
    beats(&mut tl, r, land, &[(1.5 * F, LAND)]);

    // out cold on its feet, swaying under the stars
    let faint = land + 1.5 * F;
    let hold = (1.6 + 0.35 * kf).min(3.2);
    let sit = STAND.down(1).arms(3, 3);
    face(&mut tl, r, faint, Face::Dizzy);
    show(&mut tl, &r.stars, faint);
    tl.add(sound(Sfx::Dizzy(k)).at(faint)).add(to(&[r.orbit]).from_to(Prop::X, 0.0, PI * 2.0 * hold * 0.8).dur(hold).ease(LIN).at(faint));
    let mut t = faint;
    let sway = [1, 2, 1, 0, -1, -2, -1, 0];
    let mut i = 0;
    while t < faint + hold - 0.1 {
        t = beats(&mut tl, r, t, &[(2.0 * F, sit.tilt(-d * sway[i % 8]))]);
        i += 1;
    }
    hide(&mut tl, &r.stars, t);
    // shakes its head and gets up
    tl.add(sound(Sfx::Recover(k)).at(t));
    face(&mut tl, r, t, Face::Closed);
    let u = beats(&mut tl, r, t, &[(F, sit.turn(1)), (F, sit.turn(-1)), (F, sit.turn(1)), (F, sit.turn(-1))]);
    face(&mut tl, r, u, Face::Normal);
    beats(&mut tl, r, u, &[(1.5 * F, P { tall: 1, ..STAND }.down(-1).arms(-2, -2)), (0.2, STAND)]);
    tl
}

/// Stands to attention and takes it: no knockback; a combo of 3+ still leaves it seeing stars.
fn poke_standing(c: &mut Ctx) -> Timeline {
    let (r, k) = (c.r, c.k);
    let mut tl = Timeline::new();
    let stiff = STAND.arms(3, 3);
    face(&mut tl, r, 0.0, Face::Squint);
    tl.add(sound(Sfx::Bonk(k)));
    let t = beats(&mut tl, r, 0.0, &[(1.5 * F, P { wide: 1, tall: -1, ..stiff.down(1) }), (F, P { tall: 1, ..stiff }), (2.0 * F, stiff)]);
    if k < 3 {
        face(&mut tl, r, 0.6, Face::Normal);
        beats(&mut tl, r, 0.6, &[(0.15, STAND)]);
        return tl;
    }
    let hold = 1.2 + 0.3 * k as f64;
    face(&mut tl, r, t, Face::Dizzy);
    show(&mut tl, &r.stars, t);
    tl.add(sound(Sfx::Dizzy(k)).at(t)).add(to(&[r.orbit]).from_to(Prop::X, 0.0, PI * 2.0 * hold * 0.8).dur(hold).ease(LIN).at(t));
    for i in 0..(hold / (2.0 * F)) as usize {
        pose(&mut tl, r, t + i as f64 * 2.0 * F, stiff.tilt([1, 0, -1, 0][i % 4]));
    }
    let up = t + hold;
    tl.add(sound(Sfx::Recover(k)).at(up));
    hide(&mut tl, &r.stars, up);
    face(&mut tl, r, up, Face::Normal);
    beats(&mut tl, r, up, &[(0.2, STAND)]);
    tl
}

/// Nods off on its feet; the Zs line up one by one.
fn sleep(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut tl = Timeline::new();
    face(&mut tl, r, 0.35, Face::Closed);
    // droops, catches itself, droops for good
    let mut t = beats(&mut tl, r, 0.0, &[(0.35, STAND), (3.0 * F, STAND.tilt(1).down(1)), (4.0 * F, STAND.tilt(1).down(2)), (F, STAND)]);
    face(&mut tl, r, t - F, Face::Normal);
    t = beats(&mut tl, r, t, &[(0.5, STAND), (3.0 * F, STAND.tilt(1).down(1)), (3.0 * F, STAND.tilt(1).down(2))]);
    face(&mut tl, r, t - 6.0 * F, Face::Closed);
    face(&mut tl, r, t, Face::Asleep);
    let nap = CROUCH.tilt(1).arms(1, 1);
    for _ in 0..5 {
        hide(&mut tl, &r.zs, t);
        for (i, &z) in r.zs.iter().enumerate() {
            show(&mut tl, &[z], t + 0.3 + i as f64 * 0.45);
        }
        t = beats(&mut tl, r, t, &[(0.9, nap), (0.9, nap.down(2))]);
    }
    hide(&mut tl, &r.zs, t);
    face(&mut tl, r, t, Face::Normal);
    // up with a start
    tl.add(group(r).y(-3.0).dur(F * 1.5).ease(P1_OUT).yoyo(1).at(t));
    beats(&mut tl, r, t, &[(3.0 * F, LAUNCH), (F, LAND), (0.3, STAND)]);
    blink(&mut tl, r, t + 0.45);
    tl
}

// ---------- costumes ----------

fn music(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let mut tl = Timeline::new();
    let on = r.part("headphones");
    pop_on(&mut tl, r, &[on], 0.0);
    face(&mut tl, r, 0.3, Face::Happy);
    tl.add(sound(Sfx::Melody(4.2)).at(0.2));
    let mut t = 5.0 * F;
    for i in 0..10 {
        let d = [1, -1][i / 2 % 2];
        // nods on the beat, sways between beats
        let nod = STAND.turn(d).down(2).arms(1, 1);
        let up = STAND.turn(d).tilt(d).down(-1).arms(if d < 0 { -3 } else { 0 }, if d > 0 { -3 } else { 0 });
        t = beats(&mut tl, r, t, &[(2.0 * F, nod), (3.0 * F, up)]);
    }
    for (i, &n) in r.notes.iter().enumerate() {
        let side = if i % 2 == 1 { -1.0 } else { 1.0 };
        for k in 0..3 {
            let at = 0.5 + i as f64 * 0.33 + k as f64 * 1.33;
            show(&mut tl, &[n], at);
            tl.add(to(&[n]).path(Prop::X, 0.0, &[(0.4, 2.0 * side), (0.7, side), (1.0, 3.0 * side)]).dur(1.1).ease(LIN).at(at))
                .add(to(&[n]).from_to(Prop::Y, 0.0, -11.0).dur(1.1).ease(LIN).at(at));
            hide(&mut tl, &[n], at + 1.1);
        }
    }
    beats(&mut tl, r, t, &[(F, STAND.down(1)), (0.4, STAND)]);
    take_off(&mut tl, &[on], t + F);
    face(&mut tl, r, t + 0.35, Face::Normal);
    tl
}

/// Pulls a desk, monitor and keyboard out from behind, turns to them and types, then puts it all away.
fn typing(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (desk, monitor, keyboard, headset) = (r.part("desk"), r.part("monitor"), r.part("keyboard"), r.part("headset"));
    let mut tl = Timeline::new();
    let grow = |tl: &mut Timeline, id: Id, t: f64, a: f64, b: f64| {
        tl.add(to(&[id]).from_to(Prop::Sy, a, b).origin_pct(50.0, 100.0).dur(3.0 * F).ease(Ease::Steps(3)).at(t));
    };
    pop_on(&mut tl, r, &[headset], 0.0);
    let side = STAND.turn(2).feet([0, 0, 0, 0]);
    // up comes the desk, then the screen, then the keyboard is pulled out from behind
    tl.add(sound(Sfx::Flip).at(0.35)).add(sound(Sfx::Blip).at(0.7)).add(sound(Sfx::Whoosh).at(1.1));
    show(&mut tl, &[desk], 0.35);
    grow(&mut tl, desk, 0.35, 0.0, 1.0);
    show(&mut tl, &[monitor], 0.7);
    grow(&mut tl, monitor, 0.7, 0.0, 1.0);
    beats(&mut tl, r, 0.42, &[(F, STAND.turn(1)), (0.5, side.tilt(1))]);
    beats(&mut tl, r, 1.0, &[(2.0 * F, STAND.turn(1).hand(-2, 1)), (F, side.hand(1, 1)), (F, side.hand(3, 0))]);
    show(&mut tl, &[keyboard], 1.0 + F);
    tl.add(to(&[keyboard]).from_to(Prop::X, -8.0, 0.0).dur(3.0 * F).ease(LIN).at(1.0 + F));

    let mut t = 1.45;
    let work = side.down(1).hand(4, -2);
    for i in 0..36 {
        if i == 18 {
            // stops to think, looks up at the screen
            t = beats(&mut tl, r, t, &[(0.7, side.tilt(1).hand(2, -1))]);
            blink(&mut tl, r, t - 0.4);
        }
        // the hand hammers while the body nods along on every other key
        let up = work.down(if i % 4 < 2 { 1 } else { 0 });
        tl.add(sound(Sfx::Tick).at(t));
        t = beats(&mut tl, r, t, &[(F, up.hand(if i % 3 == 0 { 5 } else { 4 }, if i % 2 == 0 { -2 } else { -3 } - up.down + 1))]);
    }
    for (i, &line) in r.code.iter().enumerate() {
        show(&mut tl, &[line], 1.7 + i as f64 * 0.7);
    }
    for k in 0..((t - 1.5) / 0.33) as usize {
        tl.add(set(&[r.cursor]).op(((k + 1) % 2) as f64).at(1.5 + k as f64 * 0.33));
    }

    // done!
    tl.add(sound(Sfx::Chime).at(t));
    face(&mut tl, r, t, Face::Happy);
    t = beats(&mut tl, r, t, &[(F, STAND.turn(1).down(2)), (F, LAUNCH), (0.55, CHEER)]);
    face(&mut tl, r, t, Face::Normal);
    beats(&mut tl, r, t, &[(F, STAND.turn(1)), (F, side.hand(3, 0)), (F, side.hand(1, 1)), (2.0 * F, STAND.turn(1).hand(-2, 1)), (0.45, STAND.turn(1)), (0.3, STAND)]);
    tl.add(sound(Sfx::Whoosh).at(t + 2.0 * F)).add(to(&[keyboard]).x(-8.0).dur(3.0 * F).ease(LIN).at(t + 2.0 * F));
    hide(&mut tl, &[keyboard], t + 5.0 * F);
    let screen: Vec<Id> = r.code.iter().copied().chain([r.cursor]).collect();
    hide(&mut tl, &screen, t + 0.45);
    for (id, at) in [(monitor, t + 0.45), (desk, t + 0.7)] {
        grow(&mut tl, id, at, 1.0, 0.0);
        hide(&mut tl, &[id], at + 3.0 * F);
    }
    tl.add(sound(Sfx::Flip).at(t + 0.7));
    take_off(&mut tl, &[headset], t + 0.9);
    // the folded furniture must not be squashed before it first appears
    tl.add(set(&[desk, monitor]).sy(0.0).at(0.0));
    tl
}

fn skate(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let board = r.part("skateboard");
    let dist = c.rng.range(320.0, 520.0);
    let (dir, x) = way(c, dist);
    let d = dir as i32;
    let mut tl = Timeline::new();
    const DECK: f64 = -4.0;
    show(&mut tl, &[board], 0.0);
    // the board rolls in under a jump
    tl.add(set(&[board]).y(DECK))
        .add(to(&[board]).from_to(Prop::X, -20.0 * dir, 0.0).dur(4.0 * F).ease(P1_OUT))
        .add(group(r).y(-9.0).dur(0.2).ease(P1_OUT).at(2.0 * F))
        .add(group(r).y(DECK).dur(0.16).ease(Ease::In(2)).at(0.4))
        .add(sound(Sfx::Roll(2.8)).at(0.6));
    beats(&mut tl, r, 0.0, &[(2.0 * F, CROUCH), (F, LAUNCH), (2.0 * F, CHEER.turn(d)), (2.0 * F, STAND.turn(2 * d).down(2))]);
    let ride = STAND.turn(2 * d);
    let mut t = 0.62;
    for i in 0..3 {
        // push off with the back foot
        let mut p = ride.down(1);
        p.feet[if d > 0 { 0 } else { 3 }] = (-d * 2, if i == 0 { 0 } else { -1 });
        t = beats(&mut tl, r, t, &[(2.0 * F, p), (2.0 * F, ride)]);
    }
    let lean = ride.tilt(-d).down(2).arms(if d > 0 { 1 } else { -3 }, if d > 0 { -3 } else { 1 });
    for i in 0..6 {
        t = beats(&mut tl, r, t, &[(3.0 * F, lean.down(1 + i % 2))]);
    }
    move_window(&mut tl, c, x, 2.4, P1_OUT, 0.6);
    // big ollie: the board spins under the feet
    let up = t + 2.0 * F;
    let (rise, high) = (0.3, 18.0);
    let land = up + 2.0 * rise;
    let ground = |tl: &mut Timeline, y: f64, dur: f64, ease: Ease, at: f64| {
        tl.add(group(r).y(y).dur(dur).ease(ease).at(at));
    };
    ground(&mut tl, DECK - high, rise, P1_OUT, up);
    ground(&mut tl, DECK, rise, Ease::In(2), up + rise);
    tl.add(sound(Sfx::Boing(3)).at(up)).add(sound(Sfx::Thud).at(land));
    // the board follows the feet a little lower
    tl.add(to(&[board]).y(DECK - high + 4.0).dur(rise).ease(P1_OUT).at(up)).add(to(&[board]).y(DECK).dur(rise).ease(Ease::In(2)).at(up + rise));
    for i in 0..4 {
        tl.add(set(&[board]).sy(if i % 2 == 0 { -1.0 } else { 1.0 }).origin_pct(50.0, 50.0).at(up + F + i as f64 * 1.3 * F));
    }
    beats(&mut tl, r, t, &[(2.0 * F, CROUCH.turn(d)), (F, LAUNCH), (land - up - 2.0 * F, CHEER.turn(d)), (F, STAND.arms(-3, -3))]);
    face(&mut tl, r, up + F, Face::Happy);
    face(&mut tl, r, land, Face::Normal);
    shake(&mut tl, r, land);
    beats(&mut tl, r, land, &[(2.0 * F, LAND), (3.0 * F, STAND.down(1)), (0.5, STAND)]);
    // hops off and the board rolls away
    let off = land + 5.0 * F;
    ground(&mut tl, 0.0, 0.16, Ease::In(2), off);
    tl.add(to(&[board]).x(30.0 * dir).dur(4.0 * F).ease(LIN).at(off));
    hide(&mut tl, &[board], off + 4.0 * F);
    tl
}

fn detective(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, lens, bang) = (r.part("detHat"), r.part("lens"), r.part("exclaim"));
    let mut tl = Timeline::new();
    pop_on(&mut tl, r, &[hat], 0.0);
    show(&mut tl, &[lens], 0.45);
    tl.add(to(&[lens]).from_to(Prop::Y, 9.0, 0.0).dur(2.0 * F).ease(LIN).at(0.45));
    face(&mut tl, r, 0.6, Face::Lens);
    // sneaks along, crouched low, freezing at every other step
    let go = 0.8;
    let mut t = go;
    let x = c.b.clamp_x(c.b.x + if c.b.clamp_x(c.b.x - 130.0) < c.b.x - 100.0 { -130.0 } else { 130.0 });
    let d = (x - c.b.x).signum();
    for i in 0..5 {
        let feet = |s: i32| if i % 2 == 0 { [(s, -1), (0, 0), (s, -1), (0, 0)] } else { [(0, 0), (s, -1), (0, 0), (s, -1)] };
        let low = STAND.down(2);
        move_window(&mut tl, c, c.b.x + (x - c.b.x) * (i + 1) as f64 / 5.0, 2.0 * F, LIN, t);
        t = beats(&mut tl, r, t, &[(F, P { feet: feet(d as i32), ..STAND.down(1).arms(0, 1) }), (F, P { feet: feet(d as i32), ..STAND.down(1).arms(0, 1) }), (3.0 * F, low)]);
    }
    // AHA!
    t += 0.15;
    show(&mut tl, &[bang], t);
    tl.add(sound(Sfx::Aha).at(t)).add(to(&[bang]).from_to(Prop::Y, 6.0, 0.0).dur(2.0 * F).ease(P2_OUT).at(t));
    face(&mut tl, r, t, Face::Normal);
    hide(&mut tl, &[lens], t);
    let land = hop(&mut tl, r, t, 11.0, CHEER, STAND);
    tl.add(sound(Sfx::Thud).at(land));
    hide(&mut tl, &[bang], land + 0.5);
    take_off(&mut tl, &[hat], land + 0.6);
    tl
}

fn builder(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, hammer, spark) = (r.part("hardhat"), r.part("hammer"), r.part("spark"));
    c.sc.set_origin(hammer, Origin::At(19.0, 6.0)); // where the hand holds the handle
    let mut tl = Timeline::new();
    pop_on(&mut tl, r, &[hat], 0.0);
    show(&mut tl, &[hammer], 0.4);
    tl.add(to(&[hammer]).from_to(Prop::Y, -14.0, 0.0).dur(2.0 * F).ease(LIN).at(0.4));
    let mut t = beats(&mut tl, r, 0.4 + 2.0 * F, &[(2.0 * F, STAND.down(1).hand(0, 1)), (2.0 * F, STAND)]);
    for i in 0..4 {
        // heave it up, hang there, SLAM
        let up = STAND.down(-1).tilt(1).turn(1).arms(1, -3);
        let slam = CROUCH.turn(1).tilt(-1).hand(2, 2);
        let hit = t + 6.0 * F;
        face(&mut tl, r, t, Face::Squint);
        for (at, deg) in [(hit - F, 45.0), (hit, 90.0), (hit + 5.0 * F, 45.0), (hit + 6.0 * F, 0.0)] {
            tl.add(set(&[hammer]).rot(deg).at(at));
        }
        tl.add(sound(Sfx::Clank).at(hit));
        for (k, size) in [0.6, 1.0].into_iter().enumerate() {
            tl.add(set(&[spark]).scale(size).origin_pct(50.0, 50.0).at(hit + k as f64 * F));
        }
        show(&mut tl, &[spark], hit);
        hide(&mut tl, &[spark], hit + 2.0 * F);
        shake(&mut tl, r, hit);
        face(&mut tl, r, hit + 2.0 * F, if i == 3 { Face::Happy } else { Face::Normal });
        t = beats(&mut tl, r, t, &[(F, STAND.turn(1).down(1)), (4.0 * F, up), (F, STAND.turn(1).hand(2, -2)), (4.0 * F, slam), (F, CROUCH.turn(1).hand(1, 1)), (2.0 * F, STAND)]);
    }
    beats(&mut tl, r, t, &[(0.6, STAND.arms(-1, 0))]);
    take_off(&mut tl, &[hat, hammer], t + 0.2);
    face(&mut tl, r, t + 0.45, Face::Normal);
    pose(&mut tl, r, t + 0.6, STAND);
    tl
}

fn chef(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, pan, cake) = (r.part("chefHat"), r.part("pan"), r.part("pancake"));
    c.sc.set_origin(cake, Origin::Pct(50.0, 50.0));
    let mut tl = Timeline::new();
    pop_on(&mut tl, r, &[hat], 0.0);
    show(&mut tl, &[pan, cake], 0.4);
    tl.add(to(&[pan, cake]).from_to(Prop::X, 8.0, 0.0).dur(2.0 * F).ease(LIN).at(0.4)).add(sound(Sfx::Sizzle(3.8)).at(0.4));
    let mut t = beats(&mut tl, r, 0.4, &[(2.0 * F, STAND.turn(-1)), (4.0 * F, STAND.turn(-2))]);
    for i in 0..3 {
        let toss = t + 2.0 * F;
        let rise = 0.3 + 0.04 * i as f64;
        let down = toss + 2.0 * rise;
        tl.add(sound(Sfx::Flip).at(toss))
            .add(to(&[cake]).y(-(16.0 + 4.0 * i as f64)).dur(rise).ease(P1_OUT).at(toss))
            .add(to(&[cake]).y(0.0).dur(rise).ease(Ease::In(2)).at(toss + rise))
            .add(to(&[cake]).by(Prop::Rot, 360.0).dur(2.0 * rise).ease(Ease::Steps(4)).at(toss));
        let side = STAND.turn(-2);
        let watch = side.tilt(-1).arms(0, 0);
        beats(&mut tl, r, t, &[(2.0 * F, side.down(2).arms(1, 0)), (F, side.down(-1).tilt(-1).arms(-3, 0)), (down - toss - F, watch), (1.5 * F, side.down(2).arms(1, 0)), (F, side)]);
        gaze(&mut tl, r, toss + F, 0, -1);
        gaze(&mut tl, r, down, 0, 0);
        t = down + 4.0 * F;
    }
    face(&mut tl, r, t - 2.0 * F, Face::Happy);
    let land = hop(&mut tl, r, t, 9.0, STAND.arms(-3, -8), STAND);
    take_off(&mut tl, &[hat, pan, cake], land + 0.35);
    face(&mut tl, r, land + 0.6, Face::Normal);
    tl
}

fn cowboy(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, rope, lasso) = (r.part("cowboyHat"), r.part("rope"), r.part("lasso"));
    let mut tl = Timeline::new();
    c.sc.set_origin(lasso, Origin::Pct(50.0, 50.0));
    pop_on(&mut tl, r, &[hat], 0.0);
    show(&mut tl, &[rope, lasso], 0.45);
    let mut t = 0.45;
    for i in 0..7 {
        // the loop narrows and widens as it goes round
        for (k, w) in [1.0, 0.75, 0.5, 0.75].into_iter().enumerate() {
            tl.add(set(&[lasso]).sx(w).at(t + k as f64 * F));
        }
        tl.add(sound(Sfx::Whoosh).at(t));
        let d = if i % 2 == 0 { 1 } else { -1 };
        t = beats(&mut tl, r, t, &[(2.0 * F, STAND.tilt(d).arms(1, -2)), (2.0 * F, STAND.down(1).arms(0, -1))]);
    }
    // throws it, then a big "yeehaw"
    hide(&mut tl, &[rope], t);
    tl.add(set(&[lasso]).sx(1.0).at(t)).add(to(&[lasso]).x(14.0).y(26.0).dur(4.0 * F).ease(LIN).at(t));
    hide(&mut tl, &[lasso], t + 5.0 * F);
    t = beats(&mut tl, r, t, &[(4.0 * F, STAND.turn(2).tilt(-1).hand(3, 0)), (2.0 * F, STAND.turn(1))]);
    face(&mut tl, r, t, Face::Happy);
    tl.add(sound(Sfx::Yeehaw).at(t));
    tl.add(to(&[hat]).y(-9.0).dur(0.3).ease(P1_OUT).at(t + 3.0 * F)).add(to(&[hat]).y(0.0).dur(0.25).ease(Ease::In(2)).at(t + 3.0 * F + 0.3));
    let land = hop(&mut tl, r, t, 13.0, CHEER, STAND);
    take_off(&mut tl, &[hat], land + 0.6);
    face(&mut tl, r, land + 0.7, Face::Normal);
    tl
}

fn wizard(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, wand) = (r.part("wizHat"), r.part("wand"));
    let mut tl = Timeline::new();
    pop_on(&mut tl, r, &[hat], 0.0);
    show(&mut tl, &[wand], 0.45);
    let mut t = beats(&mut tl, r, 0.45, &[(4.0 * F, STAND.turn(1))]);
    for i in 0..3 {
        // draws the wand back, holds, flicks
        let back = STAND.turn(1).tilt(1).down(-1).arms(1, -3);
        let flick = STAND.turn(2).down(2).hand(2, 2);
        face(&mut tl, r, t, Face::Closed);
        let hit = t + 6.0 * F;
        tl.add(sound(Sfx::Chime).at(hit));
        face(&mut tl, r, hit, Face::Happy);
        burst(&mut tl, c, hit, (0.0, 0.0), 8.0 + i as f64 * 3.0, (0.0, PI * 2.0));
        t = beats(&mut tl, r, t, &[(F, STAND.turn(1).down(1)), (4.0 * F, back), (F, STAND.turn(2).hand(1, 0)), (4.0 * F, flick), (F, STAND.turn(1))]);
    }
    let land = hop(&mut tl, r, t, 12.0, STAND.arms(-8, -3), STAND);
    burst(&mut tl, c, t + 4.0 * F, (0.0, 0.0), 14.0, (0.0, PI * 2.0));
    take_off(&mut tl, &[hat, wand], land + 0.4);
    face(&mut tl, r, land + 0.65, Face::Normal);
    tl
}

fn astronaut(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (helmet, light) = (r.part("helmet"), r.part("antennaLight"));
    let mut tl = Timeline::new();
    pop_on(&mut tl, r, &[helmet], 0.0);
    for k in 0..14 {
        tl.add(set(&[light]).op((k % 2) as f64).at(0.4 + k as f64 * 0.3));
    }
    hide(&mut tl, &[light], 4.5);
    tl.add(sound(Sfx::Blip).at(0.4)).add(sound(Sfx::Blip).at(2.0)).add(sound(Sfx::Blip).at(3.2));
    // drifts up and back down, paddling slowly
    let (go, land) = (0.6, 4.4);
    tl.add(group(r).y(-14.0).dur(1.8).ease(Ease::SineInOut).at(go)).add(group(r).y(0.0).dur(1.4).ease(Ease::SineIn).at(land - 1.4)).add(sound(Sfx::Thud).at(land));
    let mut t = beats(&mut tl, r, go - F, &[(F, STAND.down(2))]);
    let swim = [(1, 0, -4, 1), (2, 1, -2, 0), (1, 1, 0, -2), (0, 0, 1, -4), (-1, -1, 0, -2), (-2, -1, -2, 0)];
    for i in 0.. {
        if t > land - 2.5 * F {
            break;
        }
        let (turn, tilt, l, rr) = swim[i % 6];
        let s = if i % 2 == 0 { 1 } else { -1 };
        t = beats(&mut tl, r, t, &[(3.5 * F, P { feet: [(-s, 0), (0, -1), (s, -1), (0, 0)], ..STAND.turn(turn).tilt(tilt).arms(l, rr) })]);
    }
    beats(&mut tl, r, land, &[(2.0 * F, LAND), (2.0 * F, STAND.down(1)), (0.7, STAND)]);
    shake(&mut tl, r, land);
    blink(&mut tl, r, land + 0.4);
    take_off(&mut tl, &[helmet], land + 0.55);
    tl
}

fn party(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let hat = r.part("partyHat");
    let mut tl = Timeline::new();
    pop_on(&mut tl, r, &[hat], 0.0);
    face(&mut tl, r, 0.3, Face::Happy);
    // sparkles fizz from the top of the hat rather than the wand tip
    let tip = (7.0 - 23.0, -9.0 + 4.0);
    let mut t = 0.45;
    for i in 0..3 {
        tl.add(sound(Sfx::Toot).at(t + 2.0 * F));
        let high = 12.0 + 3.0 * i as f64;
        let land = hop(&mut tl, r, t, high, CHEER, STAND);
        if i == 2 {
            // the last one is a full somersault
            let up = t + 3.0 * F;
            for k in 1..=4 {
                tl.add(set(&[r.group]).rot(90.0 * (k % 4) as f64).at(up + (k - 1) as f64 * 1.2 * F));
            }
        }
        for k in 0..2 {
            burst(&mut tl, c, t + k as f64 * 5.5 * F, tip, 5.0, (-PI, 0.0));
        }
        shake(&mut tl, r, land);
        t = land + 4.0 * F;
    }
    burst(&mut tl, c, t, tip, 17.0, (-PI, 0.0));
    beats(&mut tl, r, t, &[(0.5, CHEER), (0.4, STAND)]);
    take_off(&mut tl, &[hat], t + 0.5);
    face(&mut tl, r, t + 0.7, Face::Normal);
    tl
}

fn cool(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let g = r.part("glasses");
    let mut tl = Timeline::new();
    show(&mut tl, &[g], 0.35);
    tl.add(to(&[g]).from_to(Prop::Y, -34.0, 0.0).dur(6.0 * F).ease(LIN).at(0.35));
    gaze(&mut tl, r, 0.35, 0, -1);
    let hit = 0.35 + 6.0 * F;
    gaze(&mut tl, r, hit, 0, 0);
    face(&mut tl, r, hit, Face::None);
    tl.add(sound(Sfx::Thunk).at(hit));
    shake(&mut tl, r, hit);
    let mut t = beats(&mut tl, r, hit, &[(2.0 * F, LAND), (5.0 * F, STAND)]);
    for i in 0..3 {
        // strikes a pose to each side
        let d = if i % 2 == 0 { 1 } else { -1 };
        let (a, b) = if d > 0 { (1, -5) } else { (-5, 1) };
        t = beats(&mut tl, r, t, &[(F, STAND.down(2)), (7.0 * F, STAND.turn(d).tilt(d).arms(a, b))]);
    }
    beats(&mut tl, r, t, &[(F, STAND.down(1)), (0.6, STAND)]);
    take_off(&mut tl, &[g], t + 0.2);
    face(&mut tl, r, t + 0.3, Face::Normal);
    tl
}

/// Ho ho ho: a gift drops in, wobbles, and bursts open.
fn santa(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (hat, beard, gift, lid) = (r.part("santaHat"), r.part("beard"), r.part("giftBox"), r.part("giftLid"));
    let present = [gift, lid];
    c.sc.set_origin(lid, Origin::Pct(50.0, 50.0));
    let mut tl = Timeline::new();
    pop_on(&mut tl, r, &[hat, beard], 0.0);
    face(&mut tl, r, 0.3, Face::Happy);
    tl.add(sound(Sfx::Jingle(3.6)).at(0.2));
    // ho, ho, ho
    let mut t = 0.5;
    for _ in 0..3 {
        t = beats(&mut tl, r, t, &[(1.5 * F, P { tall: 1, ..STAND }.arms(-1, -1)), (2.0 * F, STAND.down(1).arms(1, 1))]);
    }
    show(&mut tl, &present, t);
    let hit = t + 4.0 * F;
    tl.add(to(&present).from_to(Prop::Y, -34.0, 0.0).dur(4.0 * F).ease(P1_OUT).ease(Ease::In(2)).at(t)).add(sound(Sfx::Thud).at(hit));
    shake(&mut tl, r, hit);
    beats(&mut tl, r, t, &[(4.0 * F, STAND.turn(1).tilt(1)), (2.0 * F, LAND), (3.0 * F, STAND.turn(1)), (8.0 * F, STAND.turn(2).down(1))]);
    // something inside wants out
    let open = hit + 14.0 * F;
    for (k, x) in [1.0, -1.0, 0.0, 1.0, -1.0, 0.0].into_iter().enumerate() {
        tl.add(set(&present).x(x).at(hit + (7 + k) as f64 * F));
    }
    tl.add(sound(Sfx::Aha).at(open))
        .add(to(&[lid]).y(-20.0).x(4.0).dur(5.0 * F).ease(P1_OUT).at(open))
        .add(to(&[lid]).by(Prop::Rot, 180.0).dur(5.0 * F).ease(Ease::Steps(2)).at(open));
    hide(&mut tl, &[lid], open + 5.5 * F);
    let first = hop(&mut tl, r, open, 11.0, CHEER, STAND);
    let last = hop(&mut tl, r, first + 3.0 * F, 11.0, CHEER, STAND);
    for i in 0..3 {
        burst(&mut tl, c, open + i as f64 * 5.0 * F, (5.0, 9.0), 14.0 + 3.0 * i as f64, (-PI, 0.0));
    }
    hide(&mut tl, &[gift], last + 0.5);
    take_off(&mut tl, &[hat, beard], last + 0.45);
    face(&mut tl, r, last + 0.7, Face::Normal);
    tl
}

/// A cloud rolls in; Clawd opens an umbrella and splashes about until the sun is back.
fn rain(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (cloud, umbrella) = (r.part("cloud"), r.part("umbrella"));
    c.sc.set_origin(umbrella, Origin::At(17.0, 4.0));
    let mut tl = Timeline::new();
    show(&mut tl, &[cloud], 0.0);
    tl.add(to(&[cloud]).from_to(Prop::X, -46.0, 0.0).dur(0.9).ease(P1_OUT)).add(sound(Sfx::Rain(3.6)).at(0.8));
    gaze(&mut tl, r, 0.4, 0, -1);
    pose(&mut tl, r, 0.4, STAND.tilt(-1));
    for (i, &d) in r.drops.iter().enumerate() {
        let t = 0.8 + (i * 5 % 14) as f64 * 0.045;
        show(&mut tl, &[d], t);
        tl.add(to(&[d]).from_to(Prop::Y, 0.0, 34.0).dur(0.55).ease(LIN).repeat(5, 0.02).at(t));
        hide(&mut tl, &[d], t + 3.4);
    }
    // brr!
    gaze(&mut tl, r, 1.0, 0, 0);
    face(&mut tl, r, 1.0, Face::Squint);
    for i in 0..4 {
        pose(&mut tl, r, 1.0 + i as f64 * F, STAND.down(2).tilt(if i % 2 == 0 { 1 } else { -1 }).arms(1, 1));
    }
    let open = 1.0 + 4.0 * F;
    tl.add(sound(Sfx::Whoosh).at(open)).add(to(&[umbrella]).from_to(Prop::Sx, 0.2, 1.0).dur(3.0 * F).ease(Ease::Steps(3)).at(open)).add(to(&[cloud]).y(-8.0).dur(2.0 * F).ease(LIN).at(open));
    show(&mut tl, &[umbrella], open);
    let mut t = beats(&mut tl, r, open, &[(2.0 * F, STAND.down(1).hand(0, -2)), (3.0 * F, STAND)]);
    face(&mut tl, r, open + 2.0 * F, Face::Happy);
    for i in 0..4 {
        // jumps from puddle to puddle, turning each time
        let d = if i % 2 == 0 { 1 } else { -1 };
        let land = hop(&mut tl, r, t, 3.0, STAND.turn(d).arms(-3, -1), STAND.turn(d));
        tl.add(sound(Sfx::Splash).at(land));
        t = land + 2.0 * F;
    }
    t = beats(&mut tl, r, t, &[(0.35, STAND)]);
    tl.add(to(&[cloud]).x(46.0).dur(0.8).ease(Ease::In(2)).at(t - 0.4)).add(sound(Sfx::Chime).at(t));
    hide(&mut tl, &[cloud], t + 0.4);
    beats(&mut tl, r, t, &[(0.4, STAND.arms(0, -2)), (0.3, STAND)]);
    take_off(&mut tl, &[umbrella], t + 0.3);
    face(&mut tl, r, t + 0.5, Face::Normal);
    tl
}

/// Waits, gets a bite, pulls hard, and lands a fish.
fn fishing(c: &mut Ctx) -> Timeline {
    let r = c.r;
    let (rod, line, bob, fish, water) = (r.part("rod"), r.part("line"), r.part("bobber"), r.part("fish"), r.part("water"));
    let mut tl = Timeline::new();
    show(&mut tl, &[water], 0.1);
    tl.add(to(&[water]).from_to(Prop::Sx, 0.0, 1.0).origin_pct(50.0, 50.0).dur(3.0 * F).ease(Ease::Steps(3)).at(0.1));
    show(&mut tl, &[rod], 0.4);
    let sit = STAND.turn(1).down(1);
    // casts
    beats(&mut tl, r, 0.1, &[(0.3, STAND.turn(1)), (3.0 * F, STAND.turn(1).tilt(1).arms(0, -3)), (F, STAND.turn(1).down(2).hand(0, 1)), (3.6, sit)]);
    tl.add(sound(Sfx::Whoosh).at(0.65)).add(sound(Sfx::Splash).at(1.0));
    show(&mut tl, &[line, bob], 0.74);
    tl.add(to(&[bob]).from_to(Prop::Y, -12.0, -1.0).dur(3.0 * F).ease(LIN).at(0.74));
    // the long wait
    for k in 0..9 {
        tl.add(set(&[water]).x((k % 2) as f64).at(1.0 + k as f64 * 0.35)).add(set(&[bob]).y(if k % 2 == 0 { 0.0 } else { -1.0 }).at(1.1 + k as f64 * 0.35));
    }
    face(&mut tl, r, 1.9, Face::Closed);
    pose(&mut tl, r, 1.9, sit.tilt(1));
    // a bite!
    let bite = 3.0;
    face(&mut tl, r, bite, Face::Normal);
    tl.add(sound(Sfx::Blip).at(bite));
    for k in 0..4 {
        tl.add(set(&[bob]).y((k % 2 + 1) as f64).at(bite + k as f64 * F));
    }
    let pull = beats(&mut tl, r, bite, &[(4.0 * F, P { tall: 2, ..STAND.turn(1) })]);
    face(&mut tl, r, pull, Face::Squint);
    let mut t = pull;
    for i in 0..5 {
        t = beats(&mut tl, r, t, &[(1.5 * F, CROUCH.turn(1).tilt(1 + i % 2).hand(0, 1 - i % 2).feet([-1, 0, 0, 1]))]);
    }
    tl.add(sound(Sfx::Boing(3)).at(t)).add(sound(Sfx::Splash).at(t));
    hide(&mut tl, &[line, bob], t);
    show(&mut tl, &[fish], t);
    // out it flies, over the head and round again
    tl.add(to(&[fish]).y(-26.0).dur(4.0 * F).ease(P1_OUT).at(t))
        .add(to(&[fish]).x(-20.0).dur(8.0 * F).ease(LIN).at(t))
        .add(to(&[fish]).y(-19.0).dur(4.0 * F).ease(Ease::In(2)).at(t + 4.0 * F));
    face(&mut tl, r, t, Face::Normal);
    beats(&mut tl, r, t, &[(2.0 * F, LAUNCH), (6.0 * F, STAND.arms(-5, -3))]);
    // caught, held up high
    t += 8.0 * F;
    face(&mut tl, r, t, Face::Happy);
    tl.add(sound(Sfx::Chime).at(t));
    for i in 0..4 {
        let y = (i % 2) as f64;
        tl.add(set(&[fish]).y(-19.0 + y).at(t));
        t = beats(&mut tl, r, t, &[(2.0 * F, CHEER.down(i % 2))]);
    }
    hide(&mut tl, &[water, rod], t);
    beats(&mut tl, r, t, &[(0.3, CHEER), (0.3, STAND)]);
    take_off(&mut tl, &[fish], t + 0.1);
    face(&mut tl, r, t + 0.4, Face::Normal);
    tl
}
