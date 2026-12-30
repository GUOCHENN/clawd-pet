//! Renders actions to files without a window: PNG poses and looping GIFs for READMEs and tests.

use crate::pet::{offscreen_bounds, Pet};
use crate::render::{paint, LO_H, LO_W};
use crate::settings::Settings;
use std::fs::File;
use std::path::Path;

/// Smooth enough to show the glide between poses, and a delay GIFs can express exactly (0.04 s).
const FPS: f64 = 25.0;

fn pet(name: &str) -> Result<Pet, String> {
    let mut p = Pet::new(Settings { auto: false, ..Settings::default() }, offscreen_bounds(), 42);
    if name != "idle" && !p.run(name, Some(1.0), 3) {
        return Err(format!("unknown action: {name}"));
    }
    Ok(p)
}

fn rgba(p: &mut Pet, k: usize) -> Vec<u8> {
    let mut buf = vec![0; LO_W * LO_H * k * k];
    paint(&p.frame(k as i32), &mut buf, LO_W * k, LO_H * k);
    buf.iter().flat_map(|c| c.rotate_left(8).to_be_bytes()).collect()
}

pub fn png(name: &str, time: f64, k: usize, out: &Path) -> Result<(), String> {
    let mut p = pet(name)?;
    for _ in 0..(time * 60.0).round() as usize {
        p.frame(k as i32); // poses are held between frames, so play through them
        p.advance(1.0 / 60.0, None);
    }
    let file = File::create(out).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), (LO_W * k) as u32, (LO_H * k) as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.write_header().and_then(|mut w| w.write_image_data(&rgba(&mut p, k))).map_err(|e| e.to_string())
}

pub fn gif(name: &str, k: usize, out: &Path) -> Result<usize, String> {
    let mut p = pet(name)?;
    let end = if name == "idle" { 4.0 } else { p.duration() };
    let frames = (end * FPS).ceil() as usize;
    let err = |e: gif::EncodingError| e.to_string();
    let file = File::create(out).map_err(|e| e.to_string())?;
    let (w, h) = ((LO_W * k) as u16, (LO_H * k) as u16);
    let mut enc = gif::Encoder::new(std::io::BufWriter::new(file), w, h, &[]).map_err(err)?;
    enc.set_repeat(gif::Repeat::Infinite).map_err(err)?;
    for i in 0..frames {
        let mut f = gif::Frame::from_rgba_speed(w, h, &mut rgba(&mut p, k), 10);
        // GIF time is in 1/100 s: spread the rounding so the total stays right
        let at = |i: usize| (i as f64 * 100.0 / FPS).round() as u16;
        f.delay = at(i + 1) - at(i);
        f.dispose = gif::DisposalMethod::Background;
        enc.write_frame(&f).map_err(err)?;
        p.advance(1.0 / FPS, None);
    }
    Ok(frames)
}
