//! Clawd's mind: idling, picking actions, reacting to pokes and drags, chasing the cursor.
//! Knows nothing about Windows; `win.rs` feeds it input and shows its frames.

use crate::actions::{self, beats, blink, paddle, pose, stride, Bounds, Ctx, Def, Rng, F, P, STAND};
use crate::render::{Frame, Renderer};
use crate::rig::{Rig, STAGE_H, STAGE_W};
use crate::scene::Scene;
use crate::settings::Settings;
use crate::sound::Sfx;
use crate::tween::{set, to, Prop, Timeline};
use std::f64::consts::PI;

const STEP: f64 = 1.0 / 60.0;

pub struct Pet {
    pub sc: Scene,
    pub rig: Rig,
    renderer: Renderer,
    pub rng: Rng,
    pub bounds: Bounds,
    pub settings: Settings,
    current: Option<(&'static Def, Timeline)>,
    ambient: Vec<Timeline>,
    blink_in: f64,
    glance_in: f64,
    next_in: Option<f64>,
    pub dragging: bool,
    pub paused: bool,
    combo: u8,
    since_poke: f64,
    running: Option<f64>,
    fall: Option<f64>,
    focus: Option<f64>,
    pub focus_done: bool,
    pub december: bool,
    clock: f64,
}

impl Pet {
    pub fn new(settings: Settings, bounds: Bounds, seed: u64) -> Pet {
        let mut sc = Scene::default();
        let rig = Rig::build(&mut sc);
        let renderer = Renderer::default();
        let mut p = Pet {
            sc, rig, renderer, rng: Rng::new(seed), bounds, settings,
            current: None, ambient: vec![], blink_in: 1.5, glance_in: 3.0, next_in: None,
            dragging: false, paused: false, combo: 0, since_poke: 99.0, running: None, fall: None, focus: None,
            focus_done: false, december: false, clock: 0.0,
        };
        p.idle();
        p.schedule();
        p
    }

    /// The current picture at `px` screen pixels per art pixel.
    pub fn frame(&mut self, px: i32) -> Frame {
        self.renderer.draw(&self.sc, &self.rig, px, self.clock)
    }
    /// Something is moving, so every screen refresh counts. Otherwise a slow beat is enough.
    pub fn lively(&self) -> bool {
        self.current.is_some() || self.dragging || self.running.is_some() || self.fall.is_some() || self.ambient.iter().any(|t| !t.looped())
    }
    #[cfg(test)]
    pub fn action(&self) -> Option<&'static str> {
        self.current.as_ref().map(|c| c.0.name)
    }
    pub fn duration(&self) -> f64 {
        self.current.as_ref().map_or(0.0, |c| c.1.end())
    }

    fn rest(&mut self) {
        self.ambient.clear();
        self.running = None;
        self.rig.reset(&mut self.sc);
        self.renderer.refresh();
    }

    fn idle(&mut self) {
        self.rest();
        // breathing: the head sinks by one pixel, the feet stay put
        let mut breathe = Timeline::looping();
        for (t, y) in [(0.0, 0.0), (1.3, -1.0), (2.1, 0.0)] {
            breathe.add(set(&[self.rig.shape]).y(y).at(t));
        }
        breathe.add(to(&[]).dur(0.0).at(2.6));
        self.ambient.push(breathe);
        self.blink_in = self.rng.range(1.0, 3.0);
        self.glance_in = self.rng.range(2.0, 4.0);
    }

    fn schedule(&mut self) {
        let s = &self.settings;
        self.next_in = (s.auto && !s.follow && !self.paused).then(|| self.rng.range(6.0, 14.0));
    }

    /// Stops whatever is going on. The caller silences sounds.
    fn interrupt(&mut self) {
        self.current = None;
        self.next_in = None;
        self.fall = None;
    }

    pub fn run(&mut self, name: &str, dir: Option<f64>, k: u8) -> bool {
        let Some(def) = actions::find(name) else { return false };
        self.interrupt();
        self.rest();
        self.sc.nodes[self.rig.window].anim.x = self.bounds.x;
        let mut ctx = Ctx {
            sc: &mut self.sc,
            r: &self.rig,
            b: self.bounds,
            rng: &mut self.rng,
            dir,
            k,
            stand_still: self.settings.stand_still,
        };
        let mut tl = (def.run)(&mut ctx);
        tl.prime(&mut self.sc);
        self.sc.nodes[self.rig.window].anim.x = self.bounds.x;
        self.current = Some((def, tl));
        true
    }

    /// A click always gets a reaction. Clicks under 1.5 s apart build a combo.
    pub fn poke(&mut self, from_left: bool) {
        self.combo = if self.since_poke < 1.5 { (self.combo + 1).min(5) } else { 1 };
        self.since_poke = 0.0;
        self.settings.pokes += 1;
        self.run("poke", Some(if from_left { 1.0 } else { -1.0 }), self.combo);
    }

    pub fn start_drag(&mut self) {
        self.interrupt();
        self.rest();
        self.dragging = true;
        // held up by both arms, legs kicking
        let mut tl = Timeline::looping();
        for n in 0..2 {
            pose(&mut tl, &self.rig, n as f64 * 3.0 * F, P { feet: paddle(n), ..STAND.arms(-5, -5).down(-2) });
        }
        tl.add(to(&[]).dur(0.0).at(6.0 * F));
        self.ambient.push(tl);
    }

    pub fn end_drag(&mut self) {
        self.dragging = false;
        self.idle();
        self.schedule();
        let floor = self.bounds.area[1] + self.bounds.area[3] - self.bounds.h;
        if self.settings.gravity && !self.settings.follow && self.bounds.y < floor - 4.0 {
            self.fall = Some(0.0);
            self.next_in = None;
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.interrupt();
        self.idle();
        self.schedule();
    }

    /// Call after changing `settings`.
    pub fn settings_changed(&mut self) {
        if !self.settings.follow && self.running.is_some() {
            self.idle();
        }
        if self.current.is_none() {
            self.schedule();
        }
    }

    pub fn start_focus(&mut self, minutes: Option<f64>) {
        self.focus = minutes.map(|m| m * 60.0);
        self.rig.set_timer(&mut self.sc, None);
    }
    pub fn focusing(&self) -> bool {
        self.focus.is_some()
    }

    /// Advances the simulation. Returns sounds with their delay from the start of this call.
    pub fn advance(&mut self, dt: f64, cursor: Option<(f64, f64)>) -> Vec<(Sfx, f64)> {
        let mut out = vec![];
        let steps = (dt / STEP).round().max(1.0) as usize;
        self.think(dt, cursor);
        for i in 0..steps {
            self.step(dt / steps as f64, i as f64 * dt / steps as f64, &mut out);
        }
        out
    }

    fn think(&mut self, dt: f64, cursor: Option<(f64, f64)>) {
        self.clock += dt;
        self.since_poke += dt;
        if let Some(left) = &mut self.focus {
            *left -= dt;
            let secs = left.max(0.0).ceil() as u32;
            let over = *left <= 0.0;
            let text = format!("{}:{:02}", secs / 60, secs % 60);
            self.rig.set_timer(&mut self.sc, (!over).then_some(&text));
            if over {
                self.focus = None;
                self.focus_done = true;
                self.settings.focus_sessions += 1;
                self.run("party", None, 1);
            }
        }
        if let Some(v) = &mut self.fall {
            let floor = self.bounds.area[1] + self.bounds.area[3] - self.bounds.h;
            *v += 2600.0 * dt;
            self.bounds.y += *v * dt;
            if self.bounds.y >= floor {
                self.bounds.y = floor;
                self.fall = None;
                self.land();
                self.schedule();
            }
        }
        if self.settings.follow && self.current.is_none() && !self.dragging && !self.paused {
            if let Some(c) = cursor {
                self.chase(c, dt);
            }
        }
        if let Some(t) = &mut self.next_in {
            *t -= dt;
            if *t <= 0.0 && self.current.is_none() && !self.dragging {
                // while focusing, Clawd works too: only quiet, on-topic actions
                let name = if self.focus.is_some() {
                    ["typing", "look", "typing"][(self.rng.unit() * 3.0) as usize]
                } else {
                    actions::pick(&mut self.rng, self.december).name
                };
                self.run(name, None, 1);
            }
        }
        let awake = self.current.is_none() && !self.dragging && self.running.is_none();
        if awake {
            self.blink_in -= dt;
            self.glance_in -= dt;
            if self.blink_in <= 0.0 {
                let mut tl = Timeline::new();
                blink(&mut tl, &self.rig, 0.0);
                if self.rng.unit() < 0.25 {
                    blink(&mut tl, &self.rig, 0.3);
                }
                self.ambient.push(tl);
                self.blink_in = self.rng.range(2.0, 5.0);
            }
            if self.glance_in <= 0.0 && !self.settings.follow {
                // mostly just the eyes; now and then the whole body turns to see
                let side = self.rng.side();
                let mut tl = Timeline::new();
                if self.rng.unit() < 0.6 {
                    tl.add(set(&[self.rig.eyes]).x(side)).add(set(&[self.rig.eyes]).x(0.0).at(0.9));
                } else {
                    for (t, x) in [(0.0, 1.0), (F, 2.0), (1.2, 1.0), (1.2 + F, 0.0)] {
                        tl.add(set(&[self.rig.turn]).x(x * side).at(t));
                    }
                }
                self.ambient.push(tl);
                self.glance_in = self.rng.range(3.0, 7.0);
            }
        }
    }

    fn land(&mut self) {
        let mut tl = Timeline::new();
        let flat = P { down: 3, wide: 1, tall: -1, ..STAND };
        beats(&mut tl, &self.rig, 0.0, &[(2.0 * F, flat), (2.0 * F, STAND.down(1)), (F, STAND)]);
        self.ambient.push(tl);
    }

    /// Runs after the cursor and stops about 110 units beside it, then just watches it.
    fn chase(&mut self, (cx, cy): (f64, f64), dt: f64) {
        let b = self.bounds;
        let (fx, fy) = (b.x + b.w / 2.0, b.y + b.h - 4.0);
        let side = if cx < fx { 1.0 } else { -1.0 };
        let (dx, dy) = (b.clamp_x(b.x + cx + side * 110.0 - fx) - b.x, b.clamp_y(b.y + cy + 70.0 - fy) - b.y);
        let d = dx.hypot(dy);
        if d > if self.running.is_some() { 12.0 } else { 45.0 } {
            let step = d.min(300.0 * dt);
            self.bounds.x += dx / d * step;
            self.bounds.y += dy / d * step;
            self.start_run(if dx >= 0.0 { 1.0 } else { -1.0 });
        } else if let Some(dir) = self.running {
            // skids to a stop
            self.idle();
            let turn = 2 * dir as i32;
            let mut tl = Timeline::new();
            beats(&mut tl, &self.rig, 0.0, &[(2.0 * F, STAND.turn(turn).tilt(turn / 2).down(2)), (F, STAND.turn(turn / 2).down(1)), (F, STAND)]);
            self.ambient.push(tl);
        } else {
            // turns to the cursor and keeps an eye on it
            let near = |v: f64, max: f64| v.clamp(-max, max).round();
            self.sc.put(self.rig.turn, Prop::X, near((cx - fx) / 70.0, 2.0));
            self.sc.put(self.rig.eyes, Prop::Y, near((cy - (fy - 80.0)) / 60.0, 1.0));
        }
    }

    fn start_run(&mut self, dir: f64) {
        if self.running == Some(dir) {
            return;
        }
        self.rest();
        self.running = Some(dir);
        let turn = 2 * dir as i32;
        let mut tl = Timeline::looping();
        // as when walking, at double speed
        for i in 0..4 {
            pose(&mut tl, &self.rig, i as f64 * F, stride(i / 2, [1, 3][i % 2], turn));
        }
        tl.add(to(&[]).dur(0.0).at(4.0 * F));
        self.ambient = vec![tl];
    }

    fn step(&mut self, dt: f64, offset: f64, out: &mut Vec<(Sfx, f64)>) {
        self.ambient.retain(|t| !t.finished());
        for t in &mut self.ambient {
            let now = t.time + dt;
            t.seek(now, &mut self.sc);
        }
        let Some((_, tl)) = &mut self.current else { return };
        let before = tl.time;
        for (at, s) in tl.seek(before + dt, &mut self.sc) {
            out.push((s, offset + (at - before).clamp(0.0, dt)));
        }
        let x = self.sc.nodes[self.rig.window].anim.x;
        if x != self.bounds.x {
            self.settings.steps += (x - self.bounds.x).abs() / 10.0;
            self.bounds.x = x;
        }
        let o = &self.sc.nodes[self.rig.orbit].anim;
        if o.x != 0.0 {
            let a = o.x;
            for (i, &s) in self.rig.stars.iter().enumerate() {
                let t = a + i as f64 * PI * 2.0 / 3.0;
                self.sc.put(s, Prop::X, 6.5 + t.cos() * 10.0);
                self.sc.put(s, Prop::Y, -5.0 + t.sin() * 2.0);
            }
        }
        if tl.finished() {
            self.current = None;
            self.idle();
            self.schedule();
        }
    }
}

/// Bounds for rendering without a screen.
pub fn offscreen_bounds() -> Bounds {
    Bounds { x: 800.0, y: 740.0, w: STAGE_W, h: STAGE_H, area: [0.0, 0.0, 1920.0, 1040.0] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::ACTIONS;
    use crate::rig::{Face, PIXEL};
    use crate::render::{paint, LO_H, LO_W};

    const FPS: f64 = 60.0;
    /// The current picture, one value per art pixel times four.
    fn shot(p: &mut Pet) -> Vec<u32> {
        let mut buf = vec![0; LO_W * LO_H * 16];
        paint(&p.frame(4), &mut buf, LO_W * 4, LO_H * 4);
        buf
    }

    fn pet() -> Pet {
        Pet::new(Settings { auto: false, ..Settings::default() }, offscreen_bounds(), 7)
    }

    #[test]
    fn every_action_ends_in_the_exact_rest_pose() {
        let mut p = pet();
        let rest = shot(&mut p);
        assert!(rest.iter().filter(|&&c| c != 0).count() > 4000, "Clawd is visible");
        for a in ACTIONS {
            p.run(a.name, None, 3);
            let (dur, mut t, mut peak) = (p.duration(), 0.0, 0);
            assert!((0.5..20.0).contains(&dur), "{} lasts {dur}", a.name);
            while p.action().is_some() {
                p.advance(1.0 / FPS, None);
                peak = peak.max(shot(&mut p).iter().zip(&rest).filter(|(a, b)| a != b).count());
                t += 1.0 / FPS;
                assert!(t < dur + 1.0, "{} never ends", a.name);
            }
            assert!(peak > 1500, "{} barely moves ({peak} pixels)", a.name);
            assert!(shot(&mut p) == rest, "{} leaves something behind", a.name);
        }
    }

    #[test]
    fn frames_use_only_opaque_or_empty_pixels() {
        let mut p = pet();
        p.run("wizard", None, 1);
        for _ in 0..40 {
            p.advance(1.0 / FPS, None);
            let f = shot(&mut p);
            assert!(f.iter().all(|c| matches!(c >> 24, 0 | 255)));
        }
    }

    /// The heart of the look: whatever Clawd does, no part of the body changes shape.
    #[test]
    fn eyes_stay_solid_blocks_in_every_frame() {
        let mut p = pet();
        for name in ["look", "walk", "jump", "wave"] {
            p.run(name, None, 1);
            while p.action().is_some() {
                let f = shot(&mut p);
                if Face::of(p.sc.nodes[p.rig.face].anim.x) == Face::Normal {
                    let cells: Vec<usize> = (0..LO_W * LO_H).filter(|c| f[(c / LO_W * 4) * LO_W * 4 + c % LO_W * 4] == 0xff14_1413).collect();
                    // two eyes of 2x2, or 2x4 when wide open (or a glyph that is about to change)
                    assert!([6, 8, 16].contains(&cells.len()), "{name}: {} eye pixels", cells.len());
                }
                p.advance(1.0 / FPS, None);
            }
        }
    }

    /// Nothing is ever finer than one art pixel, except where a jump is under way.
    #[test]
    fn everything_sits_on_the_same_grid() {
        let mut p = pet();
        for a in ACTIONS {
            p.run(a.name, None, 1);
            while p.action().is_some() {
                let g = p.sc.nodes[p.rig.group].anim;
                if g.x == 0.0 && g.y == 0.0 {
                    let f = p.frame(4);
                    assert!(f.iter().all(|q| [q.x, q.y, q.w, q.h].iter().all(|v| v % 4 == 0)), "{} leaves the grid", a.name);
                }
                p.advance(1.0 / FPS, None);
            }
        }
    }

    /// The highest jumps still fit: the top row of the window stays empty.
    #[test]
    fn jumps_never_hit_the_top_of_the_window() {
        let mut p = pet();
        for (name, k) in [("jump", 1), ("poke", 1), ("poke", 5)] {
            p.run(name, Some(1.0), k);
            while p.action().is_some() {
                let f = shot(&mut p);
                assert!(f[..LO_W * 4].iter().all(|&c| c == 0), "{name} x{k} is cut off");
                p.advance(1.0 / FPS, None);
            }
        }
    }

    #[test]
    fn walking_glides() {
        let mut p = pet();
        p.run("walk", None, 1);
        let (mut last, mut still, mut top) = (p.bounds.x, 0, 0f64);
        while p.action().is_some() {
            p.advance(1.0 / FPS, None);
            let d = (p.bounds.x - last).abs();
            still += (d == 0.0) as u32;
            top = top.max(d);
            last = p.bounds.x;
        }
        assert!(top < PIXEL, "moves less than one art pixel per refresh, not {top}");
        assert!(still < 90, "stood still for {still} refreshes");
    }

    #[test]
    fn quick_pokes_build_a_combo_and_interrupt() {
        let mut p = pet();
        for want in [1, 2, 3, 4, 5, 5] {
            p.poke(true);
            assert_eq!(p.combo, want);
            p.advance(0.3, None);
        }
        for _ in 0..200 {
            p.advance(0.1, None);
        }
        p.poke(false);
        assert_eq!(p.combo, 1);
    }

    #[test]
    fn walking_stays_on_screen() {
        let mut p = pet();
        for _ in 0..30 {
            p.run("skate", None, 1);
            while p.action().is_some() {
                p.advance(1.0 / FPS, None);
            }
            assert!(p.bounds.x >= -60.0 && p.bounds.x <= 1920.0 - 360.0 + 60.0, "x = {}", p.bounds.x);
        }
    }

    #[test]
    fn follows_the_cursor_and_then_watches() {
        let mut p = pet();
        p.settings.follow = true;
        for _ in 0..1000 {
            p.advance(1.0 / FPS, Some((200.0, 900.0)));
        }
        let feet = p.bounds.x + 180.0;
        assert!((feet - 310.0).abs() < 50.0, "stands beside the cursor, feet at {feet}");
        assert!(p.running.is_none());
    }

    #[test]
    fn focus_timer_counts_down_and_celebrates() {
        let mut p = pet();
        p.start_focus(Some(0.05));
        p.advance(1.0, None);
        assert!(!p.sc.nodes[p.rig.timer].rects.is_empty());
        for _ in 0..30 {
            p.advance(0.1, None);
        }
        assert!(p.focus_done && p.action() == Some("party"));
    }

    #[test]
    fn gravity_drops_clawd_on_the_taskbar() {
        let mut p = pet();
        p.settings.gravity = true;
        p.start_drag();
        p.bounds.y = 100.0;
        p.end_drag();
        for _ in 0..120 {
            p.advance(1.0 / FPS, None);
        }
        assert_eq!(p.bounds.y, 740.0);
    }
}
