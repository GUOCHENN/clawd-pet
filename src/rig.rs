//! Clawd's body and everything it can wear or hold.
//!
//! One unit is one art pixel, on the same grid as Clawd in the Claude apps: the torso is 16x12
//! (x 0-15, y 0-11), the arms are 4x4 blocks at y 4-7 on both sides, the eyes are 2x2 at x 2 and 12,
//! and four legs, 2 wide, reach the ground at y 16. Accessories are ASCII drawings on that very
//! grid, so no part of the picture is ever finer than another.

use crate::scene::*;
use std::collections::HashMap;

/// Stage size in logical units; one art pixel is `PIXEL` units.
pub const STAGE_W: f64 = 360.0;
pub const STAGE_H: f64 = 300.0;
pub const PIXEL: f64 = 6.0;

/// Art pixel of the stage where the torso's top-left corner rests; the feet touch the bottom edge.
pub const HOME: (i32, i32) = (22, 34);

pub const ORANGE: &str = "#d87756";
/// The side of the body that turns away from the light.
pub const SHADE: &str = "#bf694d";
pub const INK: &str = "#141413";

fn pal(ch: char) -> Option<[u8; 3]> {
    Some(parse_hex(match ch {
        'K' => INK,
        'W' => "#ffffff",
        'l' => "#cfd6da",
        'G' => "#9aa0a6",
        'g' => "#5f6368",
        'z' => "#8b8b8b",
        'B' => "#2b5797",
        'b' => "#a9d3ea",
        'Y' => "#f4c542",
        'O' => "#d9962b",
        'N' => "#5c3a1e",
        'n' => "#7d5230",
        'T' => "#c9974f",
        'P' => "#4b4aa8",
        'V' => "#2f2d72",
        'R' => "#d94c3d",
        'M' => "#5a1f2f",
        'I' => "#3b3f9e",
        'C' => ORANGE,
        'F' => "#ffdf80",
        'E' => "#4fae7b",
        'D' => "#2a2d3a",
        _ => return None,
    }))
}

// ---- small generators ----

fn ring(w: usize, h: usize, ch: char) -> Vec<String> {
    let (wf, hf) = (w as f64 / 2.0, h as f64 / 2.0);
    let inside = |x: f64, y: f64, k: f64| ((x + 0.5 - wf) / (wf - k)).powi(2) + ((y + 0.5 - hf) / (hf - k)).powi(2) <= 1.0;
    let dot = |x: usize, y: usize| if inside(x as f64, y as f64, 0.0) && !inside(x as f64, y as f64, 1.2) { ch } else { '.' };
    (0..h).map(|y| (0..w).map(|x| dot(x, y)).collect()).collect()
}
/// Left half -> full row, mirrored about the centre.
fn sym(halves: &[&str]) -> Vec<String> {
    halves.iter().map(|h| h.chars().chain(h.chars().rev()).collect()).collect()
}
fn rows(r: &[&str]) -> Vec<String> {
    r.iter().map(|s| s.to_string()).collect()
}
fn times(n: usize, r: &str) -> Vec<String> {
    vec![r.to_string(); n]
}
fn paint(row: &mut String, at: usize, with: &str) {
    row.replace_range(at..at + with.len(), with);
}

/// Four drawings of a chequered flag; the wave runs along the cloth in whole pixels.
fn flag(frame: usize) -> Vec<String> {
    const WAVE: [usize; 8] = [0, 0, 1, 1, 1, 1, 0, 0];
    let mut r = vec![".".repeat(15); 22];
    r.iter_mut().for_each(|s| paint(s, 0, "KK"));
    for x in 0..12 {
        for y in 0..8 {
            let c = if (x / 2 + y / 2) % 2 == 0 { "K" } else { "l" };
            paint(&mut r[y + WAVE[(x + 8 - frame * 2) % 8]], x + 2, c);
        }
    }
    r
}

/// How something follows Clawd.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// Follows jumps only.
    Free,
    /// Stays put whatever Clawd does, in front or behind.
    Stage,
    Behind,
    /// Sits on the head or body, stepping with it when it tilts.
    Body,
    /// Also shifts with the eyes when Clawd turns.
    Face,
    /// In the left or right hand.
    Left,
    Right,
}

fn sprites() -> Vec<(&'static str, Fit, i32, i32, Vec<String>)> {
    use Fit::*;
    // thin enough to leave both eyes free when Clawd turns
    let phones = |a: &str, b: &str| {
        let half = ["......aaaaa", "...aaaaaaaa", "..aaa......", "..aa.......", "baa........", "baa........", "baa........", ".aa........"];
        sym(&half.map(|r| r.replace('a', a).replace('b', b)).iter().map(String::as_str).collect::<Vec<_>>())
    };
    vec![
        // ---- behind ----
        ("desk", Behind, 21, 7, [rows(&["NNNNNNNNNNNNNNNN", "nnnnnnnnnnnnnnnn"]), times(7, ".NN..........NN.")].concat()),
        ("monitor", Behind, 25, -4, [
            rows(&["gggggggggggg"]), times(6, "gDDDDDDDDDDg"), rows(&["gggggggggggg", "....gggg....", "....gggg....", "..gggggggg.."]),
        ].concat()),
        ("keyboard", Behind, 20, 5, rows(&["GWGWGWG", "ggggggg"])),
        ("barbell", Behind, -10, 7, sym(&[
            "..KKK.............", "..KKK.............", "KKKKK.............", "KKKKK.............", "KKKKKGGGGGGGGGGGGG",
            "KKKKK.............", "KKKKK.............", "..KKK.............", "..KKK.............",
        ])),
        // ---- worn ----
        ("headphones", Body, -3, -2, phones("B", "b")),
        ("headset", Body, -3, -2, {
            let mut r = phones("g", "G");
            r.extend(rows(&["..g", "...ggK"]));
            r
        }),
        ("detHat", Body, -3, -6, sym(&[".....KKKKKK", "....KKKKKKK", "....KKKKKKK", "....NNNNNNN", "KKKKKKKKKKK", ".KKKKKKKKKK"])),
        ("exclaim", Body, 7, -15, rows(&["RR", "RR", "RR", "RR", "RR", "..", "RR", "RR"])),
        ("hardhat", Body, -3, -6, sym(&["......YYYYO", "....YYYYYYO", "...YYYYYYYO", "...YYYYYYYO", "YYYYYYYYYYY", "OOOOOOOOOOO"])),
        ("chefHat", Body, -1, -10, sym(&[
            "....lllll", "..llWWWWW", ".lWWWWWWW", "lWWWWWlWW", "lWWWWWlWW", ".lWWWWlWW", "..lWWWWWW", "..lllllll", "..lWWWWWW", "..lWWWWWW",
        ])),
        ("cowboyHat", Body, -8, -8, sym(&[
            "..........NNNN..", ".........NNNNNNN", ".........NNNNNNN", ".........NNNNNNN", ".........KKKKKKK", "NN......NNNNNNNN",
            "NNNNNNNNNNNNNNNN", "..nnnnnnnnnnnnnn",
        ])),
        ("wizHat", Body, -3, -14, rows(&[
            "YY....................", ".PP...................", "..PPP.................", "...PPPP...............", ".....PPPWP............",
            "......PPPPPP..........", ".....PPPPPPPP.........", ".....PPWPPPPPP........", "....PPPPPPPPPPP.......", "....PPPPPPWPPPPP......",
            "...PPPPPPPPPPPPPP.....", "...YYYYYYYYYYYYYYYY...", "PPPPPPWPPPPPPPPWPPPPPP", ".VVVVVVVVVVVVVVVVVVVV.",
        ])),
        ("helmet", Body, -3, -9, {
            let mut r = sym(&["..........R", "..........G", "......GGGGG", "....GG.....", "...G.......", "..G........"]);
            r.extend(sym(&[".G........."; 7]));
            r.extend(sym(&["lllllllllll", "GGGGGGGGGGG"]));
            paint(&mut r[4], 14, "bb");
            paint(&mut r[5], 16, "b");
            paint(&mut r[6], 17, "b");
            r
        }),
        ("antennaLight", Body, 6, -10, rows(&[".FF.", "FFFF", ".FF."])),
        ("partyHat", Body, 3, -8, rows(&["....YY....", "....PP....", "...PPYY...", "...YYPP...", "..PPPPYY..", "..PYYPPP..", ".YYPPPPYY.", "RRRRRRRRRR"])),
        ("santaHat", Body, -3, -9, rows(&[
            "..............RRR.ll..", "........RRRRRRRRRlWWl.", "......RRRRRRRRRRRlWWl.", "....RRRRRRRRRRRRR.ll..", "...RRRRRRRRRRRRRR.....",
            "..RRRRRRRRRRRRRRRR....", "..RRRRRRRRRRRRRRRRR...", ".WWWWWWWWWWWWWWWWWWWW.", ".llllllllllllllllllll.",
        ])),
        ("beard", Body, 0, 5, sym(&["..WWWWW.", "WWWWWWWW", "lWWWWWWW", ".lWWWWWW", "..lWWWWW", "....lWWW"])),
        ("headband", Body, -3, 0, rows(&["R..RRRRRRRRRRRRRRRR", ".RRRRRRRRRRRRRRRRRR"])),
        ("glasses", Face, -1, 1, rows(&["KKKKKKKKKKKKKKKKKK", ".KWWKKK....KWWKKK.", ".KWKKKK....KWKKKK.", "..KKKK......KKKK.."])),
        // ---- held ----
        ("lens", Right, 8, -2, {
            let mut r = ring(10, 10, 'I');
            paint(&mut r[2], 3, "b");
            paint(&mut r[3], 2, "b");
            paint(&mut r[8], 7, "NN.");
            r[9].push('.');
            paint(&mut r[9], 8, "NN");
            r.push(".........NN".into());
            r
        }),
        // a sledgehammer taller than Clawd
        ("hammer", Right, 14, -11, [
            rows(&["gggggggggg", "gllGGGGGGg", "gGGGGGGGGg", "gGGGGGGGGg", "gggggggggg"]), times(13, "....NN...."), times(2, "....KK...."),
        ].concat()),
        ("rope", Right, 18, -11, times(16, "T")),
        ("lasso", Right, 8, -18, ring(21, 8, 'T')),
        ("wand", Right, 18, -6, rows(&[
            "......Y...", ".....YYY..", "...YYYWYYY", "....YYYYY.", "....YY.YY.", "...K......", "..KK......", ".KK.......", ".K........", "K.........", "K.........",
        ])),
        ("umbrella", Right, 2, -17, [
            sym(&["..............K", "..........BBBBB", ".......BBBBBbBB", ".....BBBBbBBbBB", "...BBBBBBbBBbBB", "..BBBBBbBBBBbBB", ".BBBBBBbBBBBbBB", ".B..BBB..BBB..N"]),
            times(16, "..............NN.............."),
        ].concat()),
        ("rod", Right, 18, -9, (0..14).map(|i| format!("{}{}", ".".repeat(13 - i), if i > 10 { "K" } else { "N" })).collect()),
        ("line", Right, 32, -9, times(23, "l")),
        ("bobber", Right, 31, 13, rows(&[".R.", "RRR", "WWW"])),
        ("flag0", Right, 18, -15, flag(0)),
        ("flag1", Right, 18, -15, flag(1)),
        ("flag2", Right, 18, -15, flag(2)),
        ("flag3", Right, 18, -15, flag(3)),
        ("pan", Left, -18, 4, rows(&["gggggggggg....", "gGGGGGGGGgNNNN", ".gggggggg....."])),
        ("pancake", Left, -17, 2, rows(&[".YYYYYY.", "OOOOOOOO"])),
        // ---- around ----
        ("skateboard", Stage, -4, 15, rows(&[
            "M......................M", "MMMMMMMMMMMMMMMMMMMMMMMM", ".MMMMMMMMMMMMMMMMMMMMMM.", "...YY..............YY...", "...YY..............YY...",
        ])),
        ("spark", Free, 30, 8, rows(&["F..F..F", ".F.F.F.", "..WWW..", "FFWWWFF", "..WWW..", ".F.F.F.", "F..F..F"])),
        ("fish", Stage, 27, 10, rows(&["..BBBB..B", ".BBBBBBBB", "BKBbbBBBB", ".BBBBBBBB", "..BBBB..B"])),
        ("giftBox", Stage, 23, 8, [times(3, "EEEEEYYEEEEE"), times(1, "YYYYYYYYYYYY"), times(4, "EEEEEYYEEEEE")].concat()),
        ("giftLid", Stage, 22, 4, rows(&["...YYY..YYY...", "....YYYYYY....", "EEEEEEYYEEEEEE", "EEEEEEYYEEEEEE"])),
        ("cloud", Stage, -6, -26, sym(&["........GGGG..", "....GGGGGGGGGG", "..GGGllGGGGGGG", "GGGGllGGGGGGGG", ".GGGGGGGGGGGGG", "...ggggg.ggggg"])),
        ("water", Stage, 24, 13, rows(&["..bb...bb...b.", "bbbbbbbbbbbbbb", "BBBBBBBBBBBBBB"])),
    ]
}

const NOTE: [&str; 6] = ["..KKK", "..K.K", "..K..", "..K..", "KKK..", "KKK.."];
const SPARKLE: [&str; 3] = [".Y.", "YFY", ".Y."];
const STAR: [&str; 3] = [".Y.", "YYY", ".Y."];
const DROP: [&str; 2] = ["B", "b"];
const ZED: [&str; 5] = ["zzzz", "..zz", ".zz.", "zz..", "zzzz"];
const CONFETTI: [&[&str]; 5] = [&["RR"], &["Y", "Y"], &["BB"], &["E", "E"], &["PP"]];
const CODE_LINES: [(i32, i32, &str); 5] = [(26, -3, "YYY.bbbb"), (27, -2, "bbb.CCC"), (27, -1, "FF.YYYY"), (27, 0, "EEE.bb"), (26, 1, "YYY")];

const DIGITS: [[&str; 5]; 11] = [
    ["KKK", "K.K", "K.K", "K.K", "KKK"],
    [".K.", "KK.", ".K.", ".K.", "KKK"],
    ["KKK", "..K", "KKK", "K..", "KKK"],
    ["KKK", "..K", ".KK", "..K", "KKK"],
    ["K.K", "K.K", "KKK", "..K", "..K"],
    ["KKK", "K..", "KKK", "..K", "KKK"],
    ["KKK", "K..", "KKK", "K.K", "KKK"],
    ["KKK", "..K", ".K.", ".K.", ".K."],
    ["KKK", "K.K", "KKK", "K.K", "KKK"],
    ["KKK", "K.K", "KKK", "..K", "KKK"],
    ["...", ".K.", "...", ".K.", "..."],
];

/// Clawd's expressions. There is never a mouth: the eyes say it all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Normal,
    /// Nothing drawn, for when something covers the eyes.
    None,
    Closed,
    Happy,
    Asleep,
    Squint,
    Dizzy,
    /// One eye shut, the other huge behind a magnifying glass.
    Lens,
}
impl Face {
    const ALL: [Face; 8] = [Face::Normal, Face::None, Face::Closed, Face::Happy, Face::Asleep, Face::Squint, Face::Dizzy, Face::Lens];
    pub fn of(v: f64) -> Face {
        Face::ALL[(v.round().max(0.0) as usize).min(7)]
    }
    /// Both eyes as (x, y, drawing), measured from the head's top-left corner.
    pub fn eyes(self, wide_open: bool) -> [(i32, i32, &'static [&'static str]); 2] {
        match self {
            Face::Normal if wide_open => [(2, 2, &["KK", "KK", "KK", "KK"]), (12, 2, &["KK", "KK", "KK", "KK"])],
            Face::Normal => [(2, 2, &["KK", "KK"]), (12, 2, &["KK", "KK"])],
            Face::None => [(2, 2, &[]), (12, 2, &[])],
            Face::Closed => [(2, 3, &["KKK"]), (11, 3, &["KKK"])],
            Face::Happy => [(1, 2, &[".KK.", "K..K"]), (11, 2, &[".KK.", "K..K"])],
            Face::Asleep => [(2, 3, &["K.K", "KKK"]), (11, 3, &["K.K", "KKK"])],
            Face::Squint => [(2, 2, &["KK.", "..K", "KK."]), (11, 2, &[".KK", "K..", ".KK"])],
            Face::Dizzy => [(2, 2, &["K.K", ".K.", "K.K"]), (11, 2, &["K.K", ".K.", "K.K"])],
            Face::Lens => [(2, 3, &["KKK"]), (11, 1, &["KKKK", "KKKK", "KKKK", "KKKK"])],
        }
    }
}

/// Fills a node with an ASCII drawing, one rectangle per run of a colour.
fn draw(sc: &mut Scene, id: Id, mx: i32, my: i32, grid: &[String]) {
    for (ry, row) in grid.iter().enumerate() {
        let chars: Vec<char> = row.chars().collect();
        let mut x = 0;
        while x < chars.len() {
            let len = chars[x..].iter().take_while(|&&c| c == chars[x]).count();
            if let Some(rgb) = pal(chars[x]) {
                sc.rect(id, (mx + x as i32) as f64, (my + ry as i32) as f64, len as f64, 1.0, rgb);
            }
            x += len;
        }
    }
}

/// Columns of the four legs, left to right.
pub const LEGS: [i32; 4] = [0, 4, 10, 14];

/// Nodes the timelines drive. The first group carries poses, in whole art pixels.
pub struct Rig {
    /// `x` slides the torso sideways, `y` lowers it over the legs.
    pub body: Id,
    /// `x` is how much wider each side is, `y` how much taller the torso is.
    pub shape: Id,
    /// `x` turns Clawd: -2 far left, 0 front, 2 far right. `y` tilts: positive lifts the right side.
    pub turn: Id,
    /// `x` is the `Face`.
    pub face: Id,
    /// `x`, `y` shift the gaze.
    pub eyes: Id,
    /// `x` stretches an arm, `y` lowers it; from -4 it climbs over the head.
    pub hands: [Id; 2],
    /// Sideways step and lift of each foot.
    pub legs: [Id; 4],

    /// Whole character: `x`, `y` fly smoothly, `rot` turns in quarters.
    pub group: Id,
    /// `x` rattles everything.
    pub pet: Id,
    /// `x` drives the OS window during an action.
    pub window: Id,
    /// `x` is the angle of the dizzy stars.
    pub orbit: Id,

    /// Everything that can be shown, back to front.
    pub parts: Vec<(Id, Fit)>,
    names: HashMap<&'static str, Id>,
    pub zs: Vec<Id>,
    pub stars: Vec<Id>,
    pub notes: Vec<Id>,
    pub sparkles: Vec<Id>,
    pub drops: Vec<Id>,
    pub confetti: Vec<Id>,
    pub code: Vec<Id>,
    pub cursor: Id,
    pub timer: Id,
}

impl Rig {
    pub fn part(&self, name: &str) -> Id {
        self.names[name]
    }

    pub fn build(sc: &mut Scene) -> Rig {
        let mut names = HashMap::new();
        let mut parts = vec![];
        let mut add = |sc: &mut Scene, fit: Fit, x: i32, y: i32, grid: &[String]| {
            let id = sc.group();
            draw(sc, id, x, y, grid);
            sc.nodes[id].opacity = 0.0;
            parts.push((id, fit));
            id
        };
        for (name, fit, x, y, grid) in sprites() {
            names.insert(name, add(sc, fit, x, y, &grid));
        }
        let code = CODE_LINES.iter().map(|&(x, y, r)| add(sc, Fit::Behind, x, y, &rows(&[r]))).collect();
        let cursor = add(sc, Fit::Behind, 30, 1, &rows(&["W"]));
        let notes = [(18, -6), (-7, -7), (20, -2), (-9, -3)].map(|(x, y)| add(sc, Fit::Free, x, y, &rows(&NOTE))).to_vec();
        let sparkles = (0..9).map(|_| add(sc, Fit::Right, 23, -5, &rows(&SPARKLE))).collect();
        let stars = (0..3).map(|_| add(sc, Fit::Body, 0, 0, &rows(&STAR))).collect();
        let zs = [(13, -7), (19, -10), (25, -13)].map(|(x, y)| add(sc, Fit::Stage, x, y, &rows(&ZED))).to_vec();
        let drops = (0..14).map(|i| add(sc, Fit::Stage, -5 + i * 2, -20, &rows(&DROP))).collect();
        let confetti = (0..20).map(|i| add(sc, Fit::Stage, 0, 0, &rows(CONFETTI[i % 5]))).collect();
        let timer = add(sc, Fit::Free, 0, 0, &[]);
        sc.nodes[timer].opacity = 1.0;
        Rig {
            body: sc.group(),
            shape: sc.group(),
            turn: sc.group(),
            face: sc.group(),
            eyes: sc.group(),
            hands: [sc.group(), sc.group()],
            legs: [sc.group(), sc.group(), sc.group(), sc.group()],
            group: sc.group(),
            pet: sc.group(),
            window: sc.group(),
            orbit: sc.group(),
            parts, names, zs, stars, notes, sparkles, drops, confetti, code, cursor, timer,
        }
    }

    /// Back to the rest pose, with everything put away.
    pub fn reset(&self, sc: &mut Scene) {
        for id in 0..sc.nodes.len() {
            sc.nodes[id].anim = Anim::default();
            if self.parts.iter().any(|p| p.0 == id && id != self.timer) {
                sc.nodes[id].opacity = 0.0;
            }
        }
    }

    /// Shows a focus countdown ("24:59") over Clawd's head (above any headset), or clears it.
    pub fn set_timer(&self, sc: &mut Scene, text: Option<&str>) {
        sc.nodes[self.timer].rects.clear();
        let Some(text) = text else { return };
        let [ink, paper] = ['K', 'W'].map(|c| pal(c).unwrap());
        let w = text.len() as i32 * 4 - 1;
        let (mut x, y) = (8 - w / 2, -13);
        let mut rect = |x: i32, y: i32, w: i32, h: i32, rgb| sc.rect(self.timer, x as f64, y as f64, w as f64, h as f64, rgb);
        rect(x - 3, y - 2, w + 6, 9, ink);
        rect(x - 2, y - 3, w + 4, 11, ink);
        rect(x - 2, y - 2, w + 4, 9, paper);
        for ch in text.chars() {
            for (ry, row) in DIGITS[ch.to_digit(10).unwrap_or(10) as usize].iter().enumerate() {
                for (rx, _) in row.chars().enumerate().filter(|(_, c)| *c == 'K') {
                    rect(x + rx as i32, y + ry as i32, 1, 1, ink);
                }
            }
            x += 4;
        }
    }
}
