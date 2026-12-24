//! Preferences and lifetime stats, kept in %APPDATA%\clawd-pet\settings.json.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub auto: bool,
    pub sound: bool,
    pub volume: f32,
    pub stand_still: bool,
    pub follow: bool,
    pub gravity: bool,
    pub hide_on_fullscreen: bool,
    /// Screen pixels per art pixel at 100% scaling.
    pub size: u32,
    /// 0 Chinese, 1 Spanish, 2 English; absent = the Windows display language.
    pub language: Option<usize>,
    /// Last position (logical units), so Clawd wakes up where you left it.
    pub home: Option<(f64, f64)>,
    pub pokes: u64,
    pub steps: f64,
    pub focus_sessions: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            auto: true, sound: true, volume: 1.0, stand_still: false, follow: false, gravity: false, hide_on_fullscreen: true,
            size: 4, language: None, home: None, pokes: 0, steps: 0.0, focus_sessions: 0,
        }
    }
}

fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("clawd-pet").join("settings.json"))
}

impl Settings {
    pub fn load() -> Settings {
        let mut s: Settings =
            path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        s.size = s.size.clamp(2, 10);
        s.volume = s.volume.clamp(0.0, 1.0);
        s
    }
    pub fn save(&self) {
        let Some(p) = path() else { return };
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        // write aside and swap in, so a crash never leaves a half-written file
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap()).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
}
