//! Chiptune sound effects, synthesized on the fly: there are no audio files. The audio device is
//! only open while something is playing.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

pub const RATE: u32 = 44_100;

/// Numbers are the combo level 1-5 (higher plays higher) or a duration in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sfx {
    Bonk(u8),
    Boing(u8),
    Thud,
    Dizzy(u8),
    Recover(u8),
    Tick,
    Chime,
    Melody(f32),
    Roll(f32),
    Sizzle(f32),
    Flip,
    Clank,
    Whoosh,
    Yeehaw,
    Aha,
    Blip,
    Toot,
    Thunk,
    Pop,
    Strain,
    Jingle(f32),
    Rain(f32),
    Splash,
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Square,
    Triangle,
    Saw,
}

struct Mix(Vec<f32>);

impl Mix {
    /// One oscillator sweeping from -> to Hz with a fast attack and an exponential decay.
    fn tone(&mut self, w: Wave, from: f32, to: f32, dur: f32, vol: f32, at: f32) -> &mut Self {
        let start = (at * RATE as f32) as usize;
        let n = (dur * RATE as f32) as usize;
        self.fit(start + n);
        let mut phase = 0.0f32;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let f = from * (to / from).powf(t / dur);
            let dt = f / RATE as f32;
            let s = match w {
                Wave::Sine => (phase * std::f32::consts::TAU).sin(),
                Wave::Square => (if phase < 0.5 { 1.0 } else { -1.0 }) + blep(phase, dt) - blep((phase + 0.5) % 1.0, dt),
                Wave::Triangle => 1.0 - 4.0 * ((phase + 0.25) % 1.0 - 0.5).abs(),
                Wave::Saw => 2.0 * phase - 1.0 - blep(phase, dt),
            };
            let gain = if t < 0.005 {
                1e-4 * (vol / 1e-4).powf(t / 0.005)
            } else {
                vol * (1e-4 / vol).powf((t - 0.005) / (dur - 0.005))
            };
            self.0[start + i] += s * gain;
            phase = (phase + dt) % 1.0;
        }
        self
    }

    /// A burst of low-passed white noise (impacts, wheels, rain).
    fn noise(&mut self, dur: f32, vol: f32, cutoff: f32, at: f32) -> &mut Self {
        let start = (at * RATE as f32) as usize;
        let n = (dur * RATE as f32) as usize;
        self.fit(start + n);
        // biquad low-pass, Q = 1 dB like the Web Audio default
        let w = std::f32::consts::TAU * cutoff / RATE as f32;
        let alpha = w.sin() / (2.0 * 10f32.powf(1.0 / 20.0));
        let (cos, a0) = (w.cos(), 1.0 + alpha);
        let (b0, b1) = ((1.0 - cos) / 2.0 / a0, (1.0 - cos) / a0);
        let (a1, a2) = (-2.0 * cos / a0, (1.0 - alpha) / a0);
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        let mut seed = 0x9E37_79B9u32 ^ (n as u32).wrapping_mul(2_654_435_761);
        for i in 0..n {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let x = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let y = b0 * x + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, x, y1, y);
            self.0[start + i] += y * vol * (1e-4 / vol).powf(i as f32 / n as f32);
        }
        self
    }

    fn fit(&mut self, n: usize) {
        if self.0.len() < n {
            self.0.resize(n, 0.0);
        }
    }
}

/// Rounds off waveform jumps so high square notes don't alias.
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

pub fn render(s: Sfx) -> Vec<f32> {
    use Wave::*;
    let up = |k: u8| 1.0 + (k as f32 - 1.0) * 0.12;
    let mut m = Mix(vec![]);
    match s {
        Sfx::Bonk(k) => m.tone(Square, 620.0 * up(k), 140.0, 0.13, 0.12, 0.0).noise(0.06, 0.25, 1800.0, 0.0),
        Sfx::Boing(k) => {
            m.tone(Sine, 160.0 * up(k), 760.0 * up(k), 0.28, 0.22, 0.0).tone(Triangle, 320.0 * up(k), 1100.0 * up(k), 0.2, 0.06, 0.03)
        }
        Sfx::Thud => m.noise(0.12, 0.35, 500.0, 0.0).tone(Sine, 120.0, 50.0, 0.12, 0.25, 0.0),
        Sfx::Dizzy(k) => {
            for i in 0..6 {
                let d = i as f32 * 110.0;
                m.tone(Triangle, (1200.0 - d) * up(k), (900.0 - d) * up(k), 0.09, 0.08, i as f32 * 0.11);
            }
            &mut m
        }
        Sfx::Recover(k) => m.tone(Square, 300.0 * up(k), 600.0 * up(k), 0.07, 0.07, 0.0).tone(Square, 450.0 * up(k), 900.0 * up(k), 0.08, 0.07, 0.08),
        Sfx::Tick => m.tone(Square, 1800.0, 1200.0, 0.025, 0.035, 0.0),
        Sfx::Chime => {
            for (i, f) in [880.0, 1109.0, 1319.0, 1760.0].into_iter().enumerate() {
                m.tone(Triangle, f, f, 0.14, 0.07, i as f32 * 0.07);
            }
            &mut m
        }
        Sfx::Melody(dur) => {
            const SEQ: [f32; 8] = [523.0, 659.0, 784.0, 659.0, 698.0, 880.0, 1047.0, 880.0];
            for i in 0..(dur / 0.2).ceil() as usize {
                m.tone(Square, SEQ[i % 8], SEQ[i % 8], 0.17, 0.03, i as f32 * 0.2);
            }
            &mut m
        }
        Sfx::Jingle(dur) => {
            // "Jingle Bells" (1857, public domain): note, beats
            const SEQ: [(f32, f32); 11] = [(659., 1.), (659., 1.), (659., 2.), (659., 1.), (659., 1.), (659., 2.), (659., 1.),
                (784., 1.), (523., 1.5), (587., 0.5), (659., 4.)];
            let mut t = 0.0;
            for (f, beats) in SEQ {
                let d = beats * 0.22;
                if t < dur {
                    m.tone(Triangle, f, f, d * 0.9, 0.08, t).tone(Square, f * 2.0, f * 2.0, 0.08, 0.012, t);
                }
                t += d;
            }
            &mut m
        }
        Sfx::Roll(dur) => m.noise(dur, 0.09, 350.0, 0.0),
        Sfx::Sizzle(dur) => m.noise(dur, 0.04, 6000.0, 0.0),
        Sfx::Rain(dur) => m.noise(dur, 0.05, 3000.0, 0.0),
        Sfx::Splash => m.noise(0.18, 0.12, 2400.0, 0.0).tone(Sine, 500.0, 220.0, 0.1, 0.05, 0.0),
        Sfx::Flip => m.tone(Sine, 300.0, 900.0, 0.12, 0.12, 0.0),
        Sfx::Clank => m.tone(Square, 1400.0, 900.0, 0.08, 0.07, 0.0).tone(Triangle, 2600.0, 2200.0, 0.15, 0.05, 0.0).noise(0.05, 0.2, 4000.0, 0.0),
        Sfx::Whoosh => m.noise(0.2, 0.1, 900.0, 0.0).tone(Sine, 200.0, 420.0, 0.2, 0.04, 0.0),
        Sfx::Yeehaw => m.tone(Square, 500.0, 900.0, 0.18, 0.06, 0.0).tone(Square, 900.0, 600.0, 0.25, 0.06, 0.18),
        Sfx::Aha => m.tone(Square, 600.0, 600.0, 0.08, 0.06, 0.0).tone(Square, 900.0, 900.0, 0.14, 0.06, 0.09),
        Sfx::Blip => m.tone(Sine, 900.0, 1400.0, 0.06, 0.06, 0.0).tone(Sine, 1400.0, 900.0, 0.06, 0.06, 0.1),
        Sfx::Toot => m.tone(Saw, 440.0, 520.0, 0.22, 0.05, 0.0).tone(Saw, 660.0, 700.0, 0.3, 0.05, 0.22),
        Sfx::Thunk => m.tone(Sine, 300.0, 90.0, 0.12, 0.25, 0.0).noise(0.05, 0.2, 1200.0, 0.0),
        Sfx::Pop => m.noise(0.05, 0.18, 2500.0, 0.0).tone(Sine, 500.0, 1200.0, 0.06, 0.06, 0.0),
        Sfx::Strain => m.tone(Triangle, 180.0, 130.0, 0.2, 0.08, 0.0),
    };
    m.0
}

enum Msg {
    Play(Sfx, f64),
    Stop,
    Volume(f32),
}

pub struct Player {
    tx: Sender<Msg>,
}

impl Player {
    pub fn start(volume: f32) -> Player {
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new().name("audio".into()).spawn(move || mixer(rx, volume));
        Player { tx }
    }
    pub fn play(&self, s: Sfx, delay: f64) {
        let _ = self.tx.send(Msg::Play(s, delay));
    }
    pub fn stop_all(&self) {
        let _ = self.tx.send(Msg::Stop);
    }
    pub fn set_volume(&self, v: f32) {
        let _ = self.tx.send(Msg::Volume(v));
    }
}

const BLOCK: usize = 441 * 2; // 20 ms

fn mixer(rx: Receiver<Msg>, mut volume: f32) {
    let mut live: Vec<(Vec<f32>, isize)> = vec![];
    let mut out: Option<crate::win::WaveOut> = None;
    let mut quiet = 0;
    loop {
        // asleep until there is something to do; while playing, the device paces the loop
        let first = if out.is_none() && live.is_empty() {
            match rx.recv() {
                Ok(m) => Some(m),
                Err(_) => return,
            }
        } else {
            match rx.recv_timeout(Duration::ZERO) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            }
        };
        for m in first.into_iter().chain(rx.try_iter()) {
            match m {
                Msg::Play(s, delay) => live.push((render(s), -((delay * RATE as f64) as isize))),
                Msg::Stop => live.clear(),
                Msg::Volume(v) => volume = v,
            }
        }
        if out.is_none() && !live.is_empty() {
            out = crate::win::WaveOut::open(RATE, BLOCK);
            if out.is_none() {
                live.clear(); // no sound card: stay silent
                continue;
            }
        }
        let Some(dev) = &mut out else { continue };
        let mut block = [0.0f32; BLOCK];
        for (data, pos) in &mut live {
            for (i, b) in block.iter_mut().enumerate() {
                if let Some(s) = usize::try_from(*pos + i as isize).ok().and_then(|p| data.get(p)) {
                    *b += s;
                }
            }
            *pos += BLOCK as isize;
        }
        live.retain(|(d, p)| *p < d.len() as isize);
        dev.write(&block.map(|s| ((s * volume).clamp(-1.0, 1.0) * 32767.0) as i16));
        quiet = if live.is_empty() { quiet + 1 } else { 0 };
        if quiet > 50 {
            out = None;
            quiet = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_is_audible_and_does_not_clip() {
        let all = [Sfx::Bonk(5), Sfx::Boing(5), Sfx::Thud, Sfx::Dizzy(5), Sfx::Recover(5), Sfx::Tick, Sfx::Chime, Sfx::Melody(4.2),
            Sfx::Roll(2.8), Sfx::Sizzle(3.8), Sfx::Flip, Sfx::Clank, Sfx::Whoosh, Sfx::Yeehaw, Sfx::Aha, Sfx::Blip, Sfx::Toot,
            Sfx::Thunk, Sfx::Pop, Sfx::Strain, Sfx::Jingle(3.6), Sfx::Rain(3.6), Sfx::Splash];
        for s in all {
            let peak = render(s).iter().fold(0.0f32, |a, b| a.max(b.abs()));
            assert!(peak > 0.005 && peak < 1.0, "{s:?} peaks at {peak}");
        }
    }
}
