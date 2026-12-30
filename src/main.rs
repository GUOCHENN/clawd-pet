#![windows_subsystem = "windows"]
//! Clawd, a pixel-art desktop pet.
//!
//!   Clawd                          start the pet
//!   Clawd --action wizard          start with one action, no random ones
//!   Clawd --list                   list the actions
//!   Clawd --gif wizard out.gif [scale]
//!   Clawd --png wizard 1.5 out.png [scale]     the pose 1.5 s into the action

mod actions;
mod export;
mod pet;
mod render;
mod rig;
mod scene;
mod settings;
mod sound;
mod tween;
mod win;

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let result = match (arg(0), arg(1)) {
        // the Electron edition registered itself to start with Windows using this argument
        (None | Some("--autostart"), _) => {
            win::run(std::env::var("CLAWD_ACTION").ok().filter(|s| !s.is_empty()));
            return;
        }
        (Some("--action"), Some(name)) if actions::find(name).is_some() => {
            win::run(Some(name.into()));
            return;
        }
        (Some("--list"), _) => Ok(actions::ACTIONS.iter().map(|a| format!("{:<10} {}\n", a.name, a.label[2])).collect()),
        (Some("--gif"), Some(name)) if args.len() > 2 => {
            let k = arg(3).and_then(|s| s.parse().ok()).unwrap_or(4);
            export::gif(name, k, Path::new(&args[2])).map(|n| format!("{} ({n} frames)\n", args[2]))
        }
        (Some("--png"), Some(name)) if args.len() > 3 => {
            let k = arg(4).and_then(|s| s.parse().ok()).unwrap_or(4);
            let t = arg(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            export::png(name, t, k, Path::new(&args[3])).map(|_| format!("{}\n", args[3]))
        }
        _ => Err("usage: Clawd [--action NAME | --list | --gif NAME FILE [SCALE] | --png NAME SECONDS FILE [SCALE]]".into()),
    };
    // a windowed program has no console of its own; borrow the one it was started from
    unsafe { windows_sys::Win32::System::Console::AttachConsole(u32::MAX) };
    match result {
        Ok(text) => print!("{text}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
