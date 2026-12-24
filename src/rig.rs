//! Builds Clawd: the four source drawings, extra faces, and every accessory.
//!
//! Accessories are pixel art written as ASCII grids. Clawd is 12x8 "big" pixels (`C` SVG units);
//! accessories use the art-pixel grid `M = C / 3`. Sprite positions (mx, my) are in those cells,
//! measured from the body's top-left corner: the body spans mx 0-23 and my 0-17, the arms
//! mx -6..-1 / 24..29 at my 6-11, the eyes mx 3-5 / 18-20 at my 3-5, and the ground is at my 24.

use crate::scene::*;
use std::collections::HashMap;

pub const C: f64 = 10.625;
pub const M: f64 = C / 3.0;
const BODY_X: f64 = 11.0;

/// Stage size in logical units; one art pixel is `PIXEL` units.
pub const STAGE_W: f64 = 360.0;
pub const STAGE_H: f64 = 300.0;
pub const PIXEL: f64 = 4.0;
/// SVG units -> stage units.
pub const SCALE: f64 = PIXEL / M;

const ORANGE: &str = "#DD775B";

fn pal(ch: char) -> Option<[u8; 3]> {
    Some(parse_hex(match ch {
        'K' => "#1d1d1f",
        'W' => "#ffffff",
        'l' => "#cfd6da",
        'G' => "#9aa0a6",
        'g' => "#5f6368",
        'B' => "#2b5797",
        'b' => "#bfe3f2",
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
        'F' => "#ffe9a8",
        'E' => "#6fcf97",
        'D' => "#2a2d3a",
        _ => return None,
    }))
}
pub const PALETTE_KEYS: &str = "KWlGgBbYONnTPVRMICFED";
pub fn palette_color(ch: char) -> [u8; 3] {
    pal(ch).unwrap_or([0, 0, 0])
}

// ---- small generators for round and symmetric shapes ----

fn ring(w: usize, h: usize, thick: f64, ch: char) -> Vec<String> {
    let (wf, hf) = (w as f64 / 2.0, h as f64 / 2.0);
    (0..h)
        .map(|y| {
            (0..w)
                .map(|x| {
                    let (dx, dy) = (x as f64 + 0.5 - wf, y as f64 + 0.5 - hf);
                    let inside = |rx: f64, ry: f64| (dx / rx).powi(2) + (dy / ry).powi(2) <= 1.0;
                    if inside(wf, hf) && !inside(wf - thick, hf - thick) { ch } else { '.' }
                })
                .collect()
        })
        .collect()
}
/// Left half -> full row, mirrored about the centre (keeps hats and headphones symmetric).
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

fn lens_rows() -> Vec<String> {
    let mut r = ring(15, 15, 2.0, 'I');
    paint(&mut r[3], 4, "bb");
    paint(&mut r[4], 3, "b");
    r.iter_mut().for_each(|s| *s = format!("{s:.<24}"));
    for i in 0..9 {
        r.push(format!("{}NN", ".".repeat(12 + i)));
    }
    paint(&mut r[13], 12, "II");
    r
}

#[derive(Clone, Copy, PartialEq)]
enum On {
    /// moves with the torso
    Body,
    /// moves with the whole character
    Group,
    /// like Group, but drawn behind the body
    Behind,
    /// stays put when Clawd jumps
    Stage,
}

fn sprites() -> Vec<(&'static str, On, i32, i32, Vec<String>)> {
    use On::*;
    let cups = |a: &str, b: &str| [times(4, a), times(3, b)].concat();
    vec![
        ("headphones", Body, -6, -10, {
            let mut h = rows(&["...........BBBBBBB", "........BBBBBBBBBB", ".....BBBB.........", "....BBB...........",
                "...BBB............", "..BBB.............", "..BB..............", ".BBBBB............"]);
            h.extend(cups("BbBBBBB...........", "BBBBBBB..........."));
            h.push(".BBBBB............".into());
            sym(&h.iter().map(|s| s.as_str()).collect::<Vec<_>>())
        }),
        ("headset", Body, -6, -10, {
            let mut h = rows(&["...........lllllll", "........llllllllll", ".....llll.........", "....lll...........",
                "...lll............", "..lll.............", "..ll..............", ".lllll............"]);
            h.extend(cups("lGlllll...........", "lllllll..........."));
            h.push(".lllll............".into());
            let mut r = sym(&h.iter().map(|s| s.as_str()).collect::<Vec<_>>());
            r.extend(rows(&[".......ll", "........ll", ".........lllK"]));
            r
        }),
        // typing station, pulled out from behind Clawd
        ("desk", Behind, 31, 11, {
            let mut r = rows(&["NNNNNNNNNNNNNNNNNNNNNNNN", "nnnnnnnnnnnnnnnnnnnnnnnn"]);
            r.extend(times(11, ".NN..................NN."));
            r
        }),
        ("monitor", Behind, 35, -5, {
            let mut r = rows(&["gggggggggggggggggg"]);
            r.extend(times(11, "gDDDDDDDDDDDDDDDDg"));
            r.extend(rows(&["gggggggggggggggggg", ".......gggg.......", ".......gggg.......", ".....gggggggg....."]));
            r
        }),
        ("keyboard", Behind, 32, 9, rows(&["gWgWgWgWgWgWgWgWgWgWgg", "gggggggggggggggggggggg"])),
        ("skateboard", Group, -8, 24, rows(&[
            "M......................................M", "MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM",
            ".MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM.", ".....gggg......................gggg.....",
            "....YOOY........................YOOY....", "....YYYY........................YYYY....",
        ])),
        ("detHat", Body, -5, -11, sym(&[
            ".........KKKKKKK.", "........KKKKKKKKK", "........KKKKKKKKK", "........KKKKKKKKK", "........KKKKKKKKK",
            "........NNNNNNNNN", "........NNNNNNNNN", "KKKKKKKKKKKKKKKKK", ".KKKKKKKKKKKKKKKK",
        ])),
        // one eye squinting, the other blown up behind the lens
        ("detEyes", Body, 3, 1, rows(&[
            "...............KKKKKK", "...............KKKKKK", "...............KKKKKK", "KKK............KKKKKK",
            "...............KKKKKK", "...............KKKKKK",
        ])),
        ("lens", Body, 13, -4, lens_rows()),
        ("exclaim", Body, 10, -20, rows(&["RRR", "RRR", "RRR", "RRR", "RRR", "RRR", "...", "RRR", "RRR"])),
        ("hardhat", Body, -5, -11, sym(&[
            "...........OOOOOO", ".........OOYYYYOY", "........OYYYYYOYY", ".......OYYYYYYOYO", ".......OYYYYYYOOO",
            ".......OYYYYYYOYO", ".......OYYYYYYOYY", ".......OYYYYYYOYY", "OOOOOOOOOOOOOOOOO", ".YYYYYYYYYYYYYYYY",
        ])),
        // a sledgehammer taller than Clawd, gripped in the right hand
        ("hammer", Body, 20, -17, {
            let mut r = rows(&[".gggggggggggggg.", "gGGGGGGGGGGGGGGg", "gGllGGGGGGGGGGGg", "gGllGGGGGGGGGGGg", "gGGGGGGGGGGGGGGg",
                "gGGGGGGGGGGGGGGg", "gGGGGGGGGGGGGGGg", ".gggggggggggggg."]);
            r.extend(times(15, "......NNN......."));
            r.extend(times(3, "......KKK......."));
            r
        }),
        ("spark", Body, 43, 13, rows(&[
            "...F...F...", "....F.F....", "F...WWW...F", ".F.WWWWW.F.", "..WWWWWWW..", ".F.WWWWW.F.", "F...WWW...F", "....F.F....", "...F...F...",
        ])),
        ("chefHat", Body, -2, -20, {
            let mut h = rows(&["..........WWWW", "......WWWWWWWW", "...WWWWWWWlWWW", ".WWWWWWWWlWWWW", "WWWWWWWWWWWWWW",
                "WWWWWWlWWWWWWW", "WWWWWWWWWWWWWW", "WWWWWWWWWWWWWW", ".WWWWWWWWWWWWW", "..WWWWWWWWWWWW"]);
            h.extend(times(4, "...WWWWWWWWWWW"));
            h.push("...lllllllllll".into());
            h.extend(times(6, "...WWWWWWWWWWW"));
            sym(&h.iter().map(|s| s.as_str()).collect::<Vec<_>>())
        }),
        ("pan", Body, -27, 5, rows(&[
            ".gggggggggggggg..........", "ggGGGGGGGGGGGGgg.........", "gggggggggggggggggNNNNNNNN", ".gggggggggggggg..NNNNNNNN",
        ])),
        ("pancake", Body, -25, 1, rows(&["...OOOOOOOO...", ".OOYYYYYYYYOO.", "OYYYYYYYYYYYYO", ".OOOOOOOOOOOO."])),
        ("cowboyHat", Body, -12, -14, sym(&[
            "................NNNNNNN.", "...............NNNNNNNNN", "...............NNNNnnnnn", "..............NNNNNNNNNN",
            "..............NNNnnnnnnn", "..............NNNNNNNNNN", "..............KKKKKKKKKK", "..............KKKKKKKKKK",
            "NNN...........NNNNNNNNNN", "NNNN........NNNNNNNNNNNN", "NNNNNNNNNNNNNNNNNNNNNNNN", ".nnnnnnnnnnnnnnnnnnnnnnn",
            "...NNNNNNNNNNNNNNNNNNNNN",
        ])),
        ("rope", Body, 27, -14, times(20, "TT")),
        ("lasso", Body, 12, -27, ring(34, 14, 2.0, 'T')),
        ("wizHat", Body, -6, -24, rows(&[
            "YY", "YYY", ".PPP", "..PPPP", "...PPPPP", ".....PPPPP", ".......PPPPPW", ".........PPPPPP", "..........PPPWPPP",
            "..........PPPPPPPPP", ".........PPPPPPPPPPW", "........PPWPPPPPPPPPPP", "........PPPPPPPPWPPPPPPP",
            ".......PPPPPPPPPPPPPPPPPPP", ".......PPPPWPPPPPPPPPPWPPPP", "......PPPPPPPPPPPPPPPPPPPPPP",
            "......PPPPPPPPPWPPPPPPPPPPPPP", ".....PPPWPPPPPPPPPPPPPPPWPPPPP", ".....VVVVVVVVVVVVVVVVVVVVVVVVV",
            ".....VVVVVVVVVVVVVVVVVVVVVVVVV", "PPPPPPPPWPPPPPPPPPWPPPPPPPPPWPPPPP", ".PPPPPPPPPPPPPPPPPPPPPPPPPPPPPPPP",
        ])),
        ("wand", Body, 27, 0, rows(&[
            ".................Y...", "................YYY..", "..............YYYWYYY", "...............YYYYY.", "..............KKYYYY.",
            "............KK.Y...Y.", "..........KK.........", "........KK...........", "......KK.............", "....KK...............",
            "..KK.................", "KK...................",
        ])),
        ("helmet", Body, -4, -14, {
            let mut h = rows(&["...............R", "..............RR", "...............R", "...............l", "...............l",
                "...............l", "...........WWWWW", "........WWW.....", "......WW........", ".....W..........", "....W...........",
                "...W............"]);
            h.extend(times(12, "..W............."));
            h.extend(times(2, ".lllllllllllllll"));
            let mut r = sym(&h.iter().map(|s| s.as_str()).collect::<Vec<_>>());
            paint(&mut r[9], 24, "bb");
            paint(&mut r[10], 25, "bb");
            r
        }),
        ("antennaLight", Body, 10, -14, rows(&[".F.", "FWF", ".F."])),
        ("fuse", Body, 14, -9, rows(&[".CC.", "CCC.", ".CCC", "..CC", ".CC.", "CC..", "CCC.", ".CCC", ".CCC"])),
        ("glasses", Body, -2, 1, rows(&[
            "KKKKKKKKKKKKKKKKKKKKKKKKKKKK", "KKKKKKKKKKKKKKKKKKKKKKKKKKKK", ".KKWWKKKKKK......KKWWKKKKKK.",
            ".KWWKKKKKKK......KWWKKKKKKK.", ".KWKKKKKKKK......KWKKKKKKKK.", "..KKKKKKKK........KKKKKKKK..", "...KKKKKK..........KKKKKK...",
        ])),
        ("happyEyes", Body, 2, 3, rows(&[".KKK...........KKK.", "K...K.........K...K"])),
        // ---- new in the Rust edition ----
        ("santaHat", Body, -4, -15, rows(&[
            ".........................WWW....", ".............RRRRRRRR...WWWWW...", "..........RRRRRRRRRRRRR.WWWWW...",
            "........RRRRRRRRRRRRRRRRRWWW....", ".......RRRRRRRRRRRRRRRRRRR......", "......RRRRRRRRRRRRRRRRRRR.......",
            ".....RRRRRRRRRRRRRRRRRRRR.......", "....RRRRRRRRRRRRRRRRRRRRRR......", "....RRRRRRRRRRRRRRRRRRRRRRR.....",
            "...RRRRRRRRRRRRRRRRRRRRRRRR.....", "...RRRRRRRRRRRRRRRRRRRRRRRR.....", ".WWWWWWWWWWWWWWWWWWWWWWWWWWWWW..",
            "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW.", "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW.", ".WWWWWWWWWWWWWWWWWWWWWWWWWWWWW..",
        ])),
        ("beard", Body, -1, 9, sym(&[
            "...WWWWWWWWWW", ".WWWWWWWWWWWW", ".WWWWWWWWMMMM", ".WWWWWWWWWWWW", "..WWWWWWWWWWW", "...WWWWWWWWWW", ".....WWWWWWWW", "........WWWWW",
        ])),
        ("giftBox", Stage, 32, 11, {
            let mut r = times(5, "EEEEEEEYYYEEEEEEE");
            r.extend(times(2, "YYYYYYYYYYYYYYYYY"));
            r.extend(times(5, "EEEEEEEYYYEEEEEEE"));
            r.insert(0, ".................".into());
            r
        }),
        ("giftLid", Stage, 31, 6, rows(&[
            "....YYY...YYY......", "...Y...YYY...Y.....", "....YYYYYYYYY......", "EEEEEEEEYYYEEEEEEEE", "EEEEEEEEYYYEEEEEEEE", "EEEEEEEEYYYEEEEEEEE",
        ])),
        ("umbrella", Body, 3, -30, {
            let mut r = sym(&["...................K", "...............BBBBB", "...........BBBBBBbBB", "........BBBBBBBBBbbB", "......BBBBBbBBBBBbbB",
                "....BBBBBBbbBBBBBbbB", "...BBBBBBBbbBBBBBbbb", "..BBBBBBBbbbBBBBBbbb", ".BBBBBBBBbbbBBBBbbbb", ".BB..BBB..BBB..BB..K"]);
            r.extend(times(27, "...................NN..................."));
            r
        }),
        ("cloud", Stage, -12, -36, sym(&[
            "..............GGGGGGG...", ".........GGGGGGGGGGGGGGG", ".......GGGllGGGGGGGGGGGG", "...GGGGGGllGGGGGGGGGGGGG", "..GGGllGGGGGGGGGGGGGGGGG",
            ".GGGGGGGGGGGGGGGGGGGGGGG", "..GGGGGGGGGGGGGGGGGGGGGG", "....ggggggg..ggggggggg..",
        ])),
        ("rod", Body, 26, -12, (0..20).map(|i| format!("{}{}", ".".repeat(20 - i), if i > 15 { "KK" } else { "N" })).collect()),
        ("line", Body, 46, -11, times(33, "l")),
        ("bobber", Body, 45, 21, rows(&[".R.", "RRR", "WWW", ".W."])),
        ("fish", Body, 41, 16, rows(&["...BBBBB...B", "..BBBBBBB.BB", ".BKBBbbBBBBB", "BBBBBbbBBBB.", ".BBBBBBBBBBB", "..BBBBBBB.BB", "...BBBBB...B"])),
        ("water", Stage, 36, 23, rows(&["..bbb...bbb...bbb...", "bbbbbbbbbbbbbbbbbbbb", "BBBBBBBBBBBBBBBBBBBB"])),
    ]
}

const NOTE: [&str; 7] = ["..KKKK", "..K..K", "..K..K", "..K...", "KKK...", "KKK...", "KK...."];
const SPARKLE: [&str; 5] = ["..F..", ".FWF.", "FWWWF", ".FWF.", "..F.."];
const DROP: [&str; 3] = ["B", "B", "b"];
const CODE_LINES: [(i32, i32, &str); 4] =
    [(37, -3, "YYYYY.bbbbbbb"), (38, -1, "bbbbbb.CCCC"), (38, 1, "FFFF.YYYYYYY"), (37, 3, "EEEEEEE.bbbb")];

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

/// Draws an ASCII grid as run-length rectangles inside a new, hidden group.
fn sprite(sc: &mut Scene, parent: Id, mx: f64, my: f64, grid: &[String]) -> Id {
    let g = sc.group(Some(parent));
    for (ry, row) in grid.iter().enumerate() {
        let chars: Vec<char> = row.chars().collect();
        let mut x = 0;
        while x < chars.len() {
            let len = chars[x..].iter().take_while(|&&c| c == chars[x]).count();
            if let Some(rgb) = pal(chars[x]) {
                let (px, py) = (BODY_X + (mx + x as f64) * M, (my + ry as f64) * M);
                sc.rect(g, px, py, len as f64 * M + 0.4, M + 0.4, rgb);
            }
            x += len;
        }
    }
    sc.nodes[g].opacity = 0.0;
    g
}

fn dots(sc: &mut Scene, parent: Id, cells: &[(f64, f64)]) -> Id {
    let g = sc.group(Some(parent));
    for &(x, y) in cells {
        sc.rect(g, x, y, M, M, parse_hex(if cells.len() == 5 { "#F2C94C" } else { ORANGE }));
    }
    sc.nodes[g].opacity = 0.0;
    g
}

/// Centre of an art-pixel cell in SVG units, for pivots.
pub fn cell(mx: f64, my: f64) -> (f64, f64) {
    (BODY_X + mx * M, my * M)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheet {
    Walk,
    Flag,
    Gym,
    Stomp,
}

/// Where a drawing sits on the stage so its pixel grid lines up with the art-pixel grid.
pub struct Placement {
    pub root: Id,
    pub x0: f64,
    pub y0: f64,
}

pub struct Rig {
    /// Whole-pet squash and sway; its pivot is the point between the feet.
    pub pet: Id,
    /// `x` drives the OS window during an action.
    pub window: Id,
    /// `x` is the angle of the dizzy stars.
    pub orbit: Id,
    pub group: Id,
    pub body: Id,
    pub eyes: Id,
    pub closed: Id,
    pub squint: Id,
    pub dizzy: Id,
    pub legs: Vec<Id>,
    pub hands: Vec<Id>,
    pub zs: Vec<Id>,
    pub stars: Vec<Id>,
    pub notes: Vec<Id>,
    pub sparkles: Vec<Id>,
    pub drops: Vec<Id>,
    pub code: Vec<Id>,
    pub cursor: Id,
    pub timer: Id,
    pub parts: HashMap<&'static str, Id>,
    pub gym: Vec<Id>,
    pub stomp: Vec<Id>,
    pub bursts: Vec<(Id, Vec<Id>)>,
    pub flag_inner: Id,
    pub flag_feet: Vec<Id>,
    pub flag_group: Id,
    pub flag_left: Id,
    pub flag: Vec<Id>,
    pub place: HashMap<Sheet, Placement>,
}

impl Rig {
    pub fn part(&self, name: &str) -> Id {
        self.parts[name]
    }

    pub fn build(sc: &mut Scene) -> Rig {
        let (pet, window, orbit) = (sc.group(None), sc.group(None), sc.group(None));
        let walk = sc.load_svg(include_str!("../assets/walk.svg"));
        let flag = sc.load_svg(include_str!("../assets/anim-28.svg"));
        let gym = sc.load_svg(include_str!("../assets/anim-30.svg"));
        let stomp = sc.load_svg(include_str!("../assets/anim-31.svg"));

        let mut place = HashMap::new();
        for (key, d) in [(Sheet::Walk, &walk), (Sheet::Flag, &flag), (Sheet::Gym, &gym), (Sheet::Stomp, &stomp)] {
            // The walk rig's grid starts at x = -10.25, the left arm of the official 12x8 sprite.
            let gx = if key == Sheet::Walk { -10.25 * SCALE } else { 0.0 };
            let x0 = ((STAGE_W / 2.0 - d.w * SCALE / 2.0 + gx) / PIXEL).round() * PIXEL - gx;
            let y0 = ((STAGE_H - 4.0 - d.h * SCALE) / PIXEL).round() * PIXEL;
            place.insert(key, Placement { root: d.root, x0, y0 });
        }

        let group = sc.find(walk.root, "Group 2").unwrap();
        let body = sc.find(group, "body").unwrap();
        let eyes = sc.child_groups(body)[0];
        let hands = vec![sc.find(body, "left-hand").unwrap(), sc.find(body, "right-hand").unwrap()];
        let leg_layer = sc.child_groups(group)[0];
        let legs = sc.nodes[leg_layer].children.clone(); // leg4, leg3, leg2, leg1

        let s = |r: &[&str]| rows(r);
        let squint = sprite(sc, body, 3.0, 2.0, &[]);
        // > < squeezed eyes, one art pixel per step
        for (i, dx) in [0.0, 1.0, 2.0, 1.0, 0.0].into_iter().enumerate() {
            let y = (2.0 + i as f64) * M;
            sc.rect(squint, BODY_X + (3.0 + dx) * M, y, M + 0.4, M + 0.4, palette_color('K'));
            sc.rect(squint, BODY_X + (20.0 - dx) * M, y, M + 0.4, M + 0.4, palette_color('K'));
        }
        let dizzy = sprite(sc, body, 3.0, 3.0, &s(&["K.K............K.K", ".K..............K.", "K.K............K.K"]));
        let closed = sprite(sc, body, 3.0, 4.0, &s(&["KKK............KKK"]));

        const STAR: [(f64, f64); 5] = [(2.0, 0.0), (0.0, 2.0), (2.0, 2.0), (4.0, 2.0), (2.0, 4.0)];
        const Z: [(f64, f64); 9] =
            [(0., 0.), (1., 0.), (2., 0.), (2., 1.), (1., 2.), (0., 3.), (0., 4.), (1., 4.), (2., 4.)];
        let stars = (0..2).map(|_| dots(sc, group, &STAR.map(|(x, y)| (x * M / 2.0, y * M / 2.0)))).collect();
        let zs = (0..3).map(|_| dots(sc, walk.root, &Z.map(|(x, y)| (92.0 + x * M, -6.0 + y * M)))).collect();

        // Legs run far up behind the body and are clipped to the area below its bottom edge. The
        // clip follows the body, so however it lifts or tilts each leg meets it at full width.
        for &l in &legs {
            if let Kind::Rect { y, h, .. } = &mut sc.nodes[l].kind {
                (*y, *h) = (30.0, 56.0);
            }
        }
        sc.nodes[leg_layer].clips = vec![
            Clip { rect: [-20.0, -50.0, 160.0, 136.0], follow: None },
            Clip { rect: [-300.0, 62.0, 700.0, 400.0], follow: Some(body) },
        ];

        // Arms stick out two Clawd pixels on each side, as in the official sprite; the source
        // drawings have them one pixel short.
        for root in [walk.root, stomp.root, flag.root] {
            widen_arms(sc, root, root == flag.root);
        }

        let flag_inner = sc.child_groups(flag.root)[0];
        let flag_group = sc.child_groups(flag_inner).into_iter().find(|&g| sc.nodes[g].name.is_empty()).unwrap();
        let flag_feet =
            sc.nodes[flag.root].children.iter().copied().filter(|&c| sc.nodes[c].name.starts_with("dleg")).collect();
        let stomp_groups = sc.child_groups(stomp.root);
        let (named, unnamed): (Vec<Id>, Vec<Id>) = stomp_groups.into_iter().partition(|&g| !sc.nodes[g].name.is_empty());

        let mut parts = HashMap::new();
        for (name, on, mx, my, grid) in sprites() {
            let id = sprite(sc, match on { On::Body => body, On::Stage => walk.root, _ => group }, mx as f64, my as f64, &grid);
            if on == On::Behind {
                sc.move_before(group, id, body);
            }
            parts.insert(name, id);
        }
        let behind = |sc: &mut Scene, mx: i32, my: i32, row: &str| {
            let id = sprite(sc, group, mx as f64, my as f64, &rows(&[row]));
            sc.move_before(group, id, body);
            id
        };
        let code = CODE_LINES.iter().map(|&(x, y, r)| behind(sc, x, y, r)).collect();
        let cursor = behind(sc, 37, 5, "WW");
        let notes = [(27, -8), (-9, -10), (30, -2), (-12, -3)]
            .map(|(x, y)| sprite(sc, group, x as f64, y as f64, &rows(&NOTE)))
            .to_vec();
        let sparkles = (0..9).map(|_| sprite(sc, body, 45.0, 3.0, &rows(&SPARKLE))).collect();
        let drops = (0..14).map(|i| sprite(sc, walk.root, -10.0 + i as f64 * 3.3, -28.0, &rows(&DROP))).collect();
        let timer = sc.group(Some(walk.root));

        for id in [body, group] {
            sc.nodes[id].lean = true;
        }
        for id in [eyes, closed, squint, dizzy, parts["happyEyes"], parts["detEyes"], parts["glasses"]] {
            sc.nodes[id].square = true;
        }

        let rig = Rig {
            pet, window, orbit, group, body, eyes, closed, squint, dizzy, legs, hands, zs, stars, notes, sparkles, drops,
            code, cursor, timer, parts,
            gym: sc.child_groups(gym.root),
            stomp: named,
            bursts: unnamed.into_iter().map(|b| (b, sc.child_groups(b))).collect(),
            flag_inner,
            flag_feet,
            flag_group,
            flag_left: sc.find(flag_inner, "left-hand").unwrap(),
            flag: sc.child_groups(flag_group),
            place,
        };
        sc.show_only(&rig.gym, 0);
        sc.show_only(&rig.stomp, 0);
        sc.show_only(&rig.flag, 0);
        rig.bursts.iter().for_each(|b| sc.nodes[b.0].shown = false);
        rig
    }

    /// Everything that starts hidden: accessories, extra faces, effects.
    fn hidden(&self) -> Vec<Id> {
        let mut v: Vec<Id> = self.parts.values().copied().collect();
        for list in [&self.zs, &self.stars, &self.notes, &self.sparkles, &self.drops, &self.code] {
            v.extend(list);
        }
        v.extend([self.cursor, self.squint, self.dizzy, self.closed]);
        v
    }

    /// Back to the rest pose.
    pub fn reset(&self, sc: &mut Scene) {
        for id in [self.pet, self.group, self.body, self.eyes, self.orbit].iter().chain(&self.legs).chain(&self.hands) {
            sc.reset(*id);
        }
        for id in self.hidden() {
            sc.reset(id);
            sc.nodes[id].opacity = 0.0;
        }
        for id in [self.flag_group, self.flag_inner, self.flag_left].iter().chain(&self.flag_feet) {
            sc.reset(*id);
        }
        self.bursts.iter().for_each(|b| sc.nodes[b.0].shown = false);
    }

    /// Shows a focus countdown ("24:59") over Clawd's head (above any headset), or clears it.
    pub fn set_timer(&self, sc: &mut Scene, text: Option<&str>) {
        sc.nodes[self.timer].children.clear();
        let Some(text) = text else { return };
        let w = text.len() as f64 * 4.0 - 1.0;
        let (mut x, y) = (12.0 - w / 2.0, -20.0);
        let px = |c: f64| BODY_X + c * M;
        sc.rect(self.timer, px(x - 2.0), (y - 2.0) * M, (w + 4.0) * M, 9.0 * M, palette_color('W'));
        sc.rect(self.timer, px(x - 1.0), (y - 3.0) * M, (w + 2.0) * M, 11.0 * M, palette_color('W'));
        for ch in text.chars() {
            let d = ch.to_digit(10).map_or(10, |d| d as usize);
            for (ry, row) in DIGITS[d].iter().enumerate() {
                for (rx, _) in row.chars().enumerate().filter(|(_, c)| *c == 'K') {
                    sc.rect(self.timer, px(x + rx as f64), (y + ry as f64) * M, M + 0.2, M + 0.2, palette_color('K'));
                }
            }
            x += 4.0;
        }
    }
}

fn widen_arms(sc: &mut Scene, root: Id, is_flag: bool) {
    for c in sc.nodes[root].children.clone() {
        let (left, right) = (sc.nodes[c].name == "left-hand", sc.nodes[c].name == "right-hand");
        if let Kind::Rect { x, w, h, .. } = &mut sc.nodes[c].kind {
            let plain = (20.0..=23.0).contains(w) && (20.0..=24.0).contains(h);
            if plain && (left || (right && !is_flag)) {
                if left {
                    *x -= 10.25;
                }
                *w += 10.25;
            }
        }
        widen_arms(sc, c, is_flag);
    }
}
