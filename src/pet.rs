//! Clawd's mind: idling, picking actions, reacting to pokes and drags, chasing the cursor.
//! Knows nothing about Windows; `win.rs` feeds it input and shows its frames.

use crate::actions::{self, Bounds, Ctx, Def, Rng};
use crate::render::{Frame, Renderer};
use crate::rig::{Rig, Sheet, M, STAGE_H, STAGE_W};
use crate::scene::Scene;
use crate::settings::Settings;
use crate::sound::Sfx;
use crate::tween::{set, to, Ease, Prop, Timeline, P1_IN, P1_OUT, P2_OUT};
use std::f64::consts::PI;

/// Frames per second, as in a classic pixel game.
pub const FPS: f64 = 12.0;
const STEP: f64 = 1.0 / 60.0;

pub struct Pet {
    pub sc: Scene,
    pub rig: Rig,
    renderer: Renderer,
    pub rng: Rng,
    pub sheet: Sheet,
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
        let renderer = Renderer::new(&sc);
        let mut p = Pet {
            sc, rig, renderer, rng: Rng::new(seed), sheet: Sheet::Walk, bounds, settings,
            current: None, ambient: vec![], blink_in: 1.5, glance_in: 3.0, next_in: None,
            dragging: false, paused: false, combo: 0, since_poke: 99.0, running: None, fall: None, focus: None,
            focus_done: false, december: false, clock: 0.0,
        };
        p.idle();
        p.schedule();
        p
    }

    pub fn frame(&mut self) -> Frame {
        self.renderer.draw(&self.sc, &self.rig, self.sheet)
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
        self.sheet = Sheet::Walk;
    }

    fn idle(&mut self) {
        self.rest();
        let mut breathe = Timeline::looping();
        breathe.add(set(&[self.rig.body]).y(0.0)).add(set(&[self.rig.body]).y(M).at(0.45)).add(set(&[self.rig.body]).y(0.0).at(1.65)).add(to(&[]).dur(0.0).at(2.4));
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
        self.sheet = def.sheet;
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
        // held up: legs dangle, hands drop
        let r = &self.rig;
        let mut tl = Timeline::looping();
        tl.add(to(&r.legs).each(Prop::Rot, |i| if i % 2 == 1 { 8.0 } else { -8.0 }).y(3.0).origin_pct(50.0, 57.0).dur(0.3).ease(Ease::SineInOut))
            .add(to(&r.legs).each(Prop::Rot, |i| if i % 2 == 1 { -8.0 } else { 8.0 }).dur(0.3).ease(Ease::SineInOut).at(0.3))
            .add(to(&r.hands).y(4.0).dur(0.2));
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
                let twice = self.rng.unit() < 0.25;
                for t in if twice { vec![0.0, 0.3] } else { vec![0.0] } {
                    let (e, c) = ([self.rig.eyes], [self.rig.closed]);
                    tl.add(set(&e).css(0.0).at(t)).add(set(&c).op(1.0).at(t));
                    tl.add(set(&e).css(1.0).at(t + 0.15)).add(set(&c).op(0.0).at(t + 0.15));
                }
                self.ambient.push(tl);
                self.blink_in = self.rng.range(2.0, 5.0);
            }
            if self.glance_in <= 0.0 && !self.settings.follow {
                let x = [-2.0, 0.0, 2.0][(self.rng.unit() * 3.0) as usize];
                let mut tl = Timeline::new();
                tl.add(to(&[self.rig.eyes]).x(x).dur(0.15).ease(P2_OUT));
                self.ambient.push(tl);
                self.glance_in = self.rng.range(3.0, 7.0);
            }
        }
    }

    fn land(&mut self) {
        let mut tl = Timeline::new();
        let b = [self.rig.body];
        tl.add(to(&b).sy(0.7).sx(1.2).origin(53.0, 65.0).dur(0.06)).add(to(&b).sy(1.0).sx(1.0).dur(0.35).ease(Ease::BackOut(3.0)).at(0.1));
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
            // skid to a stop
            self.idle();
            let mut tl = Timeline::new();
            tl.add(to(&[self.rig.group]).rot(-5.0 * dir).origin(53.0, 86.0).dur(0.1).yoyo(1));
            self.ambient.push(tl);
        } else {
            let eyes = &mut self.sc.nodes[self.rig.eyes].anim;
            eyes.x = ((cx - fx) / 30.0).clamp(-4.0, 4.0);
            eyes.y = ((cy - (fy - 110.0)) / 30.0).clamp(-3.0, 3.0);
        }
    }

    fn start_run(&mut self, dir: f64) {
        if self.running == Some(dir) {
            return;
        }
        self.rest();
        self.running = Some(dir);
        let r = &self.rig;
        let (a, b) = ([r.legs[0], r.legs[2]], [r.legs[1], r.legs[3]]);
        let mut tl = Timeline::looping();
        for (t, up, down, s) in [(0.0, a, b, 1.0), (0.1, b, a, -1.0)] {
            tl.add(set(&up).y(-12.0).at(t))
                .add(set(&down).y(0.0).at(t))
                .add(to(&[r.body]).y(-6.0).dur(0.05).ease(P1_OUT).at(t))
                .add(to(&[r.body]).y(0.0).dur(0.05).ease(P1_IN).at(t + 0.05))
                .add(to(&r.hands).each(Prop::Y, |h| if (h == 1) == (s > 0.0) { -8.0 } else { 6.0 }).dur(0.1).at(t));
        }
        let mut lean = Timeline::new();
        lean.add(to(&[r.group]).rot(8.0 * dir).origin(53.0, 86.0).dur(0.15)).add(to(&[r.eyes]).x(4.0 * dir).y(0.0).dur(0.15));
        self.ambient = vec![tl, lean];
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
                let t = a + i as f64 * PI;
                self.sc.put(s, Prop::X, 50.0 + t.cos() * 28.0);
                self.sc.put(s, Prop::Y, -8.0 + t.sin() * 6.0);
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
    use crate::render::{LO_H, LO_W};

    fn pet() -> Pet {
        Pet::new(Settings { auto: false, ..Settings::default() }, offscreen_bounds(), 7)
    }

    #[test]
    fn every_action_ends_in_the_exact_rest_pose() {
        let mut p = pet();
        let rest = p.frame();
        assert!(rest.iter().filter(|&&c| c != 0).count() > 400, "Clawd is visible");
        for a in ACTIONS {
            p.run(a.name, None, 3);
            let (dur, mut t, mut peak) = (p.duration(), 0.0, 0);
            assert!((0.5..20.0).contains(&dur), "{} lasts {dur}", a.name);
            while p.action().is_some() {
                p.advance(1.0 / FPS, None);
                peak = peak.max(p.frame().iter().zip(&rest).filter(|(a, b)| a != b).count());
                t += 1.0 / FPS;
                assert!(t < dur + 1.0, "{} never ends", a.name);
            }
            assert!(peak > 60, "{} barely moves ({peak} pixels)", a.name);
            assert_eq!(p.frame(), rest, "{} leaves something behind", a.name);
        }
    }

    #[test]
    fn frames_use_only_opaque_or_empty_pixels() {
        let mut p = pet();
        p.run("wizard", None, 1);
        for _ in 0..40 {
            p.advance(1.0 / FPS, None);
            let f = p.frame();
            assert_eq!(f.len(), LO_W * LO_H);
            assert!(f.iter().all(|c| matches!(c >> 24, 0 | 255)));
        }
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
        for _ in 0..200 {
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
        assert!(!p.sc.nodes[p.rig.timer].children.is_empty());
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
        for _ in 0..24 {
            p.advance(1.0 / FPS, None);
        }
        assert_eq!(p.bounds.y, 740.0);
    }
}
