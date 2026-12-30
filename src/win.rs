//! The Windows side: a per-pixel transparent window, tray icon, menu, fullscreen watch, audio out.
//!
//! Windows lets clicks through wherever a layered window's alpha is zero, so only Clawd's own
//! pixels react to the mouse and no cursor polling is needed.

use crate::actions::{Bounds, Group, ACTIONS};
use crate::pet::Pet;
use crate::render::{paint, Frame, LO_H, LO_W};
use crate::rig::{PIXEL, STAGE_H, STAGE_W};
use crate::settings::Settings;
use crate::sound::Player;
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

const CLASS: &str = "ClawdPetWindow";
const WM_TRAY: u32 = WM_APP + 1;
/// Sent by a second copy of the program: come home and be visible.
const WM_HOME: u32 = WM_APP + 2;
const TICK: usize = 1;
const WATCH: usize = 2;

struct App {
    hwnd: HWND,
    pet: Pet,
    player: Player,
    /// Physical pixels per art pixel.
    px: i32,
    /// The picture on screen and the art-pixel size it was painted at.
    shown: Option<(Frame, i32)>,
    at: (i32, i32),
    canvas: Option<Canvas>,
    last: Instant,
    press: Option<Press>,
    hidden: bool,
    saved: Settings,
    /// Started with `--action`: a one-off show that leaves the saved settings alone.
    demo: bool,
    beats: u32,
    taskbar_created: u32,
}

/// One bitmap, kept for as long as Clawd's size stays the same.
struct Canvas {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: usize,
    h: usize,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Option<Canvas> {
        unsafe {
            let mut bi: BITMAPINFO = zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..zeroed()
            };
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                return None;
            }
            Some(Canvas { dc, bmp, old: SelectObject(dc, bmp), bits: bits as *mut u32, w, h })
        }
    }
    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: the bitmap owns exactly w * h pixels and lives as long as self
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.w * self.h) }
    }
    /// Alpha is 0 or 255 everywhere, so the pixels already count as premultiplied.
    fn show(&self, hwnd: HWND, (x, y): (i32, i32)) {
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let size = SIZE { cx: self.w as i32, cy: self.h as i32 };
        unsafe {
            UpdateLayeredWindow(hwnd, null_mut(), &POINT { x, y }, &size, self.dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

struct Press {
    from: POINT,
    x: f64,
    y: f64,
    moved: bool,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Runs `f` on the app unless it is already in use (a message arriving inside a Win32 call).
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

// ---------- text ----------

const T_FOCUS: [&str; 3] = ["专注计时", "Temporizador de concentración", "Focus timer"];
const T_MIN: [&str; 3] = ["分钟", "minutos", "minutes"];
const T_STOP: [&str; 3] = ["停止计时", "Detener", "Stop"];
const T_COSTUME: [&str; 3] = ["装扮动作", "Disfraces", "Costumes"];
const T_AUTO: [&str; 3] = ["自动随机动作", "Acciones al azar", "Random actions"];
const T_SOUND: [&str; 3] = ["声音", "Sonido", "Sound"];
const T_STILL: [&str; 3] = ["挨打要立正（不躲闪）", "Aguantar el golpe", "Stand still when poked"];
const T_FOLLOW: [&str; 3] = ["跟随鼠标", "Seguir al ratón", "Follow the mouse"];
const T_GRAVITY: [&str; 3] = ["重力（松手会掉下来）", "Gravedad (cae al soltarlo)", "Gravity (falls when dropped)"];
const T_FULL: [&str; 3] = ["全屏游戏/视频时自动隐藏", "Esconderse a pantalla completa", "Hide during fullscreen apps"];
const T_BOOT: [&str; 3] = ["开机自动启动", "Iniciar con Windows", "Start with Windows"];
const T_SIZE: [&str; 3] = ["大小", "Tamaño", "Size"];
const T_SIZES: [[&str; 3]; 4] =
    [["小", "Pequeño", "Small"], ["标准", "Normal", "Normal"], ["大", "Grande", "Large"], ["特大", "Enorme", "Huge"]];
const SIZES: [u32; 4] = [3, 4, 6, 8];
const T_VOLUME: [&str; 3] = ["音量", "Volumen", "Volume"];
const T_LANG: [&str; 3] = ["语言 / Language", "Idioma / Language", "Language"];
const T_HOME: [&str; 3] = ["回到右下角", "Volver a la esquina", "Back to the corner"];
const T_QUIT: [&str; 3] = ["退出 Clawd", "Salir", "Quit"];
const T_DONE: [&str; 3] = ["专注完成！休息一下吧", "¡Sesión terminada! Descansa un poco", "Focus session done! Take a break"];

fn language(s: &Settings) -> usize {
    s.language.filter(|&l| l < 3).unwrap_or_else(|| match unsafe { GetUserDefaultUILanguage() } & 0x3ff {
        0x04 => 0,
        0x0a => 1,
        _ => 2,
    })
}

// ---------- screen ----------

fn work_area(hwnd: HWND) -> RECT {
    unsafe {
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi);
        mi.rcWork
    }
}

impl App {
    /// Physical pixels per logical unit.
    fn unit(&self) -> f64 {
        self.px as f64 / PIXEL
    }

    fn update_area(&mut self) {
        let (r, u) = (work_area(self.hwnd), self.unit());
        let f = |v: i32| v as f64 / u;
        self.pet.bounds.area = [f(r.left), f(r.top), f(r.right - r.left), f(r.bottom - r.top)];
    }

    /// Picks the art-pixel size for this monitor, keeping Clawd's feet where they are.
    fn rescale(&mut self) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96);
        // sizes are stored in quarters of the original art pixel, which was 1.5 times finer
        let px = ((self.pet.settings.size * dpi) as f64 * 1.5 / 96.0).round().max(1.0) as i32;
        if px != self.px {
            let k = self.px as f64 / px as f64;
            let b = &mut self.pet.bounds;
            let (fx, fy) = ((b.x + b.w / 2.0) * k, (b.y + b.h) * k);
            (b.x, b.y) = (fx - b.w / 2.0, fy - b.h);
            self.px = px;
        }
        self.update_area();
    }

    fn go_home(&mut self) {
        self.update_area();
        let b = &mut self.pet.bounds;
        b.x = b.area[0] + b.area[2] - b.w - 40.0;
        b.y = b.area[1] + b.area[3] - b.h;
        self.set_hidden(false);
        self.present(true);
    }

    fn set_hidden(&mut self, hide: bool) {
        if hide == self.hidden {
            return;
        }
        self.hidden = hide;
        self.player.stop_all();
        self.pet.set_paused(hide);
        unsafe { ShowWindow(self.hwnd, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
        self.present(true);
    }

    fn tick(&mut self) {
        let dt = self.last.elapsed().as_secs_f64().min(0.25); // after sleep, carry on calmly
        self.last = Instant::now();
        if self.hidden {
            return;
        }
        let cursor = unsafe {
            let mut p: POINT = zeroed();
            (GetCursorPos(&mut p) != 0).then(|| (p.x as f64 / self.unit(), p.y as f64 / self.unit()))
        };
        for (s, delay) in self.pet.advance(dt, cursor) {
            if self.pet.settings.sound {
                self.player.play(s, delay);
            }
        }
        if std::mem::take(&mut self.pet.focus_done) {
            self.balloon(T_DONE[language(&self.pet.settings)]);
        }
        self.present(false);
    }

    /// Shows the current frame. Does nothing when neither picture nor position changed, and only
    /// moves the window when the picture is the same.
    fn present(&mut self, force: bool) {
        let frame = self.pet.frame(self.px);
        let b = self.pet.bounds;
        let at = ((b.x * self.unit()).round() as i32, (b.y * self.unit()).round() as i32);
        let same = !force && self.shown.as_ref().is_some_and(|(f, px)| *px == self.px && *f == frame);
        if same {
            if at != self.at {
                self.at = at;
                unsafe { SetWindowPos(self.hwnd, null_mut(), at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
            }
            return;
        }
        let (w, h) = (LO_W * self.px as usize, LO_H * self.px as usize);
        if self.canvas.as_ref().is_none_or(|c| (c.w, c.h) != (w, h)) {
            self.canvas = None; // free the old one first
            self.canvas = Canvas::new(w, h);
        }
        let Some(canvas) = &mut self.canvas else { return };
        paint(&frame, canvas.pixels(), w, h);
        canvas.show(self.hwnd, at);
        self.shown = Some((frame, self.px));
        self.at = at;
    }

    /// Once a second: hide for fullscreen apps, stay on top, follow monitor changes, save.
    fn watch(&mut self) {
        let hide = self.pet.settings.hide_on_fullscreen && fullscreen_app();
        self.set_hidden(hide);
        self.rescale();
        self.pet.december = unsafe {
            let mut t: SYSTEMTIME = zeroed();
            GetLocalTime(&mut t);
            t.wMonth == 12
        };
        if !self.hidden {
            unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
        self.beats += 1;
        if self.beats % 60 == 0 {
            self.save();
        }
    }

    fn save(&mut self) {
        let b = self.pet.bounds;
        self.pet.settings.home = Some((b.x.round(), b.y.round()));
        if !self.demo && self.pet.settings != self.saved {
            self.pet.settings.save();
            self.saved = self.pet.settings.clone();
        }
    }

    // ---------- tray ----------

    fn tray_data(&self) -> NOTIFYICONDATAW {
        unsafe {
            let mut d: NOTIFYICONDATAW = zeroed();
            d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            d.hWnd = self.hwnd;
            d.uID = 1;
            d
        }
    }
    fn add_tray(&self) {
        let mut d = self.tray_data();
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = unsafe { LoadIconW(GetModuleHandleW(null()), 1 as _) };
        copy_text(&mut d.szTip, "Clawd");
        unsafe { Shell_NotifyIconW(NIM_ADD, &d) };
    }
    fn balloon(&self, text: &str) {
        let mut d = self.tray_data();
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_USER | NIIF_NOSOUND;
        copy_text(&mut d.szInfoTitle, "Clawd");
        copy_text(&mut d.szInfo, text);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
    }
}

fn copy_text(dst: &mut [u16], s: &str) {
    let max = dst.len() - 1;
    for (d, c) in dst[..max].iter_mut().zip(s.encode_utf16()) {
        *d = c;
    }
}

/// True when the foreground window covers its whole monitor and has no title bar.
fn fullscreen_app() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let mut name = [0u16; 64];
        let n = GetClassNameW(h, name.as_mut_ptr(), 64).max(0) as usize;
        let class = String::from_utf16_lossy(&name[..n]);
        if pid == GetCurrentProcessId() || ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class.as_str()) {
            return false;
        }
        if GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION {
            return false;
        }
        let mut r: RECT = zeroed();
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetWindowRect(h, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

// ---------- start with Windows ----------

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn autostart() -> bool {
    let mut n = 0;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide("Clawd").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), &mut n) == 0 }
}
fn set_autostart(on: bool) {
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return };
            let v = wide(&format!("\"{}\"", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide("Clawd").as_ptr(), REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide("Clawd").as_ptr());
        }
    }
}

// ---------- menu ----------

struct Menu(HMENU);
impl Menu {
    fn new() -> Menu {
        Menu(unsafe { CreatePopupMenu() })
    }
    fn item(&self, id: usize, text: &str, checked: bool) {
        unsafe { AppendMenuW(self.0, MF_STRING | if checked { MF_CHECKED } else { 0 }, id, wide(text).as_ptr()) };
    }
    fn sub(&self, text: &str, m: Menu) {
        unsafe { AppendMenuW(self.0, MF_POPUP, m.0 as usize, wide(text).as_ptr()) };
    }
    fn line(&self) {
        unsafe { AppendMenuW(self.0, MF_SEPARATOR, 0, null()) };
    }
}

fn show_menu(hwnd: HWND) {
    let Some((s, focusing)) = with(|a| (a.pet.settings.clone(), a.pet.focusing())) else { return };
    let l = language(&s);
    let m = Menu::new();
    let costumes = Menu::new();
    for (i, a) in ACTIONS.iter().enumerate() {
        if a.group == Group::Costume { &costumes } else { &m }.item(100 + i, a.label[l], false);
    }
    m.sub(T_COSTUME[l], costumes);
    m.line();
    let focus = Menu::new();
    for (i, n) in [15, 25, 50].into_iter().enumerate() {
        focus.item(20 + i, &format!("{n} {}", T_MIN[l]), false);
    }
    if focusing {
        focus.item(23, T_STOP[l], false);
    }
    m.sub(T_FOCUS[l], focus);
    m.item(1, T_AUTO[l], s.auto);
    m.item(3, T_STILL[l], s.stand_still);
    m.item(4, T_FOLLOW[l], s.follow);
    m.item(5, T_GRAVITY[l], s.gravity);
    m.line();
    m.item(2, T_SOUND[l], s.sound);
    let vol = Menu::new();
    for i in 1..=4 {
        vol.item(30 + i, &format!("{}%", i * 25), (s.volume * 4.0).round() as usize == i);
    }
    m.sub(T_VOLUME[l], vol);
    let size = Menu::new();
    for (i, t) in T_SIZES.iter().enumerate() {
        size.item(40 + i, t[l], s.size == SIZES[i]);
    }
    m.sub(T_SIZE[l], size);
    let lang = Menu::new();
    for (i, t) in ["中文", "Español", "English"].into_iter().enumerate() {
        lang.item(50 + i, t, l == i);
    }
    m.sub(T_LANG[l], lang);
    m.item(6, T_FULL[l], s.hide_on_fullscreen);
    let boot = autostart();
    m.item(7, T_BOOT[l], boot);
    m.line();
    m.item(8, T_HOME[l], false);
    m.item(9, T_QUIT[l], false);

    let id = unsafe {
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd); // otherwise a click elsewhere would not close the menu
        let id = TrackPopupMenu(m.0, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, null());
        DestroyMenu(m.0);
        id as usize
    };
    if id == 7 {
        set_autostart(!boot);
    }
    if id == 9 {
        unsafe { DestroyWindow(hwnd) };
        return;
    }
    with(|a| {
        let s = &mut a.pet.settings;
        match id {
            1 => s.auto = !s.auto,
            2 => {
                s.sound = !s.sound;
                a.player.stop_all();
            }
            3 => s.stand_still = !s.stand_still,
            4 => s.follow = !s.follow,
            5 => s.gravity = !s.gravity,
            6 => s.hide_on_fullscreen = !s.hide_on_fullscreen,
            8 => a.go_home(),
            20..=22 => a.pet.start_focus(Some([15.0, 25.0, 50.0][id - 20])),
            23 => a.pet.start_focus(None),
            31..=34 => {
                s.volume = (id - 30) as f32 / 4.0;
                a.player.set_volume(s.volume);
                a.player.play(crate::sound::Sfx::Blip, 0.0);
            }
            40..=43 => {
                s.size = SIZES[id - 40];
                a.rescale();
            }
            50..=52 => s.language = Some(id - 50),
            100.. => {
                a.player.stop_all();
                a.pet.run(ACTIONS[id - 100].name, None, 1);
            }
            _ => return,
        }
        if id < 100 {
            a.pet.settings_changed();
        }
        a.save();
    });
}

// ---------- window ----------

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            with(|a| if wp == TICK { a.tick() } else { a.watch() });
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            unsafe { SetCapture(hwnd) };
            with(|a| {
                let mut from: POINT = unsafe { zeroed() };
                unsafe { GetCursorPos(&mut from) };
                a.press = Some(Press { from, x: a.pet.bounds.x, y: a.pet.bounds.y, moved: false });
            });
        }
        WM_MOUSEMOVE => {
            with(|a| {
                let u = a.unit();
                let Some(p) = &mut a.press else { return };
                let mut c: POINT = unsafe { zeroed() };
                unsafe { GetCursorPos(&mut c) };
                let (dx, dy) = ((c.x - p.from.x) as f64 / u, (c.y - p.from.y) as f64 / u);
                if !p.moved && dx.hypot(dy) < 4.0 {
                    return;
                }
                let (x, y) = (p.x + dx, p.y + dy);
                if !std::mem::replace(&mut p.moved, true) {
                    a.player.stop_all();
                    a.pet.start_drag();
                }
                (a.pet.bounds.x, a.pet.bounds.y) = (x, y);
                a.present(false);
            });
        }
        WM_LBUTTONUP => {
            let click = with(|a| match a.press.take() {
                Some(p) if p.moved => {
                    a.rescale();
                    a.pet.end_drag();
                    a.save();
                    false
                }
                Some(_) => {
                    let x = (lp & 0xffff) as i16 as f64 / a.unit();
                    a.player.stop_all();
                    a.pet.poke(x < STAGE_W / 2.0);
                    true
                }
                None => false,
            });
            unsafe { ReleaseCapture() };
            if click == Some(true) {
                with(|a| a.tick()); // react at once, not on the next beat
            }
        }
        WM_CAPTURECHANGED => {
            with(|a| {
                if a.press.take().is_some_and(|p| p.moved) {
                    a.pet.end_drag();
                }
            });
        }
        WM_RBUTTONUP => show_menu(hwnd),
        WM_TRAY => match lp as u32 {
            WM_LBUTTONUP => {
                with(|a| a.go_home());
            }
            WM_RBUTTONUP => show_menu(hwnd),
            _ => {}
        },
        WM_HOME => {
            with(|a| a.go_home());
        }
        WM_DISPLAYCHANGE | WM_POWERBROADCAST => {
            with(|a| {
                a.rescale();
                let b = a.pet.bounds;
                // a monitor was unplugged: come back into view
                (a.pet.bounds.x, a.pet.bounds.y) = (b.clamp_x(b.x), b.clamp_y(b.y));
                a.present(true);
            });
            return 1;
        }
        WM_ENDSESSION | WM_DESTROY => {
            with(|a| {
                a.save();
                let d = a.tray_data();
                unsafe { Shell_NotifyIconW(NIM_DELETE, &d) };
            });
            if msg == WM_DESTROY {
                unsafe { PostQuitMessage(0) };
            }
        }
        _ => {
            if with(|a| msg == a.taskbar_created && msg != 0).unwrap_or(false) {
                with(|a| a.add_tray()); // Explorer restarted
            }
            return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
        }
    }
    0
}

/// Runs the pet until it is closed. `first` plays that action at once and turns random ones off.
pub fn run(first: Option<String>) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // only one Clawd at a time: a second start calls the running one home
        CreateMutexW(null(), 0, wide("Local\\ClawdPetRust").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let other = FindWindowW(wide(CLASS).as_ptr(), null());
            if !other.is_null() {
                PostMessageW(other, WM_HOME, 0, 0);
            }
            return;
        }
        let class = wide(CLASS);
        let inst = GetModuleHandleW(null());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            hIcon: LoadIconW(inst, 1 as _),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(), wide("Clawd").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), inst, null(),
        );
        assert!(!hwnd.is_null(), "cannot create the window");

        let mut settings = Settings::load();
        if first.is_some() {
            settings.auto = false;
        }
        let mut now: SYSTEMTIME = zeroed();
        GetLocalTime(&mut now);
        let seed = std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64);
        let bounds = Bounds { x: 0.0, y: 0.0, w: STAGE_W, h: STAGE_H, area: [0.0, 0.0, 1.0, 1.0] };
        let player = Player::start(settings.volume);
        let mut app = App {
            hwnd,
            pet: Pet::new(settings.clone(), bounds, seed),
            player,
            px: PIXEL as i32,
            shown: None,
            at: (i32::MIN, 0),
            canvas: None,
            last: Instant::now(),
            press: None,
            hidden: false,
            saved: settings.clone(),
            demo: first.is_some(),
            beats: 0,
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        };
        app.pet.december = now.wMonth == 12;
        app.rescale();
        app.go_home();
        if let Some((x, y)) = settings.home {
            // wake up where you left it, if that spot still exists
            let u = app.unit();
            SetWindowPos(hwnd, null_mut(), (x * u) as i32, (y * u) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            app.rescale();
            let b = &mut app.pet.bounds;
            (b.x, b.y) = (b.clamp_x(x), b.clamp_y(y));
        }
        app.add_tray();
        if let Some(name) = &first {
            app.pet.run(name, None, 1);
        }
        app.present(true);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        APP.with(|a| *a.borrow_mut() = Some(app));
        // At rest a slow beat is enough. While Clawd moves, the loop below follows the screen's own
        // refresh; the beat still keeps things going while a menu is open.
        SetTimer(hwnd, TICK, 78, None);
        SetTimer(hwnd, WATCH, 1000, None);

        let mut msg: MSG = zeroed();
        loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return;
                }
                DispatchMessageW(&msg);
            }
            let lively = with(|a| {
                let go = !a.hidden && a.pet.lively();
                if go && a.last.elapsed().as_secs_f64() > 0.012 {
                    a.tick();
                }
                go
            });
            if lively != Some(true) {
                WaitMessage();
            } else if DwmFlush() != 0 {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
    }
}

// ---------- audio out ----------

/// Four small buffers cycled through the default playback device.
pub struct WaveOut {
    dev: HWAVEOUT,
    bufs: Vec<Box<(WAVEHDR, Vec<i16>)>>,
    next: usize,
}

impl WaveOut {
    pub fn open(rate: u32, block: usize) -> Option<WaveOut> {
        unsafe {
            let fmt = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 1,
                nSamplesPerSec: rate,
                nAvgBytesPerSec: rate * 2,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut dev = null_mut();
            if waveOutOpen(&mut dev, WAVE_MAPPER, &fmt, 0, 0, CALLBACK_NULL) != 0 {
                return None;
            }
            let bufs = (0..4)
                .map(|_| {
                    let mut b = Box::new((zeroed::<WAVEHDR>(), vec![0i16; block]));
                    b.0.lpData = b.1.as_mut_ptr() as _;
                    b.0.dwBufferLength = (block * 2) as u32;
                    waveOutPrepareHeader(dev, &mut b.0, size_of::<WAVEHDR>() as u32);
                    b.0.dwFlags |= WHDR_DONE;
                    b
                })
                .collect();
            Some(WaveOut { dev, bufs, next: 0 })
        }
    }

    /// Queues one block, waiting for a free buffer.
    pub fn write(&mut self, data: &[i16]) {
        let b = &mut self.bufs[self.next];
        for _ in 0..200 {
            // SAFETY: the driver flips WHDR_DONE from another thread
            if unsafe { std::ptr::read_volatile(&raw const b.0.dwFlags) } & WHDR_DONE != 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        b.1.copy_from_slice(data);
        b.0.dwFlags &= !WHDR_DONE;
        unsafe { waveOutWrite(self.dev, &mut b.0, size_of::<WAVEHDR>() as u32) };
        self.next = (self.next + 1) % self.bufs.len();
    }
}

impl Drop for WaveOut {
    fn drop(&mut self) {
        unsafe {
            waveOutReset(self.dev);
            for b in &mut self.bufs {
                waveOutUnprepareHeader(self.dev, &mut b.0, size_of::<WAVEHDR>() as u32);
            }
            waveOutClose(self.dev);
        }
    }
}
