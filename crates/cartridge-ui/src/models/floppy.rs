//! A 3.5" diskette, what an app stands as on the Apps shelf: 90 by 94 mm, 3.3 mm thick, its top
//! right corner cut off, a metal shutter across its top with the disc showing through its window,
//! and a paper label under it with the app's sign and name.
//!
//! It is drawn 2.67 pixels to the millimetre, 240 by 251. The label is drawn here, not scanned:
//! white paper under a coloured band, the app's sign on the band and its name on the paper.

use std::sync::OnceLock;

use crate::cart::{Board, CartFace, Spec};
use crate::silhouette::{depth_map, rasterise_detail, rasterise_svg, Detail};
use crate::text;

const SVG: &str = include_str!("../../assets/floppy.svg");
const DETAIL_SVG: &str = include_str!("../../assets/floppy_detail.svg");

/// How thick the diskette is, as a share of its width: 3.3 mm of 90.
pub const THICK: f32 = 0.037;

/// How big the diskette stands on the shelf, as a share of its own size.
pub const SHELF_SCALE: f32 = 1.0;

pub const W: u32 = 240;
pub const H: u32 = 251;

/// The paper label, in the face's pixels: `x, y, w, h`.
pub const LABEL: (u32, u32, u32, u32) = (24, 110, 192, 134);

/// The metal shutter across the top, and the window in it the disc shows through.
pub const SHUTTER: (u32, u32, u32, u32) = (58, 0, 124, 92);
pub const WINDOW: (u32, u32, u32, u32) = (120, 14, 30, 64);

/// The coloured band across the label's top, which the app's sign stands on.
const BAND_H: u32 = 30;

const RIM: u32 = 4;
const CORNER: f32 = 6.0;
const CUT: f32 = 10.0;

/// Its outline, clockwise from the top left: the corners rounded but for the top right, which is
/// cut off as a diskette's is so it goes into the drive one way only.
pub(crate) fn outline() -> (Vec<(f32, f32)>, (f32, f32)) {
    let (w, h, r) = (W as f32, H as f32, CORNER);
    let mut points = Vec::new();
    let arc = |points: &mut Vec<(f32, f32)>, cx: f32, cy: f32, from: f32| {
        for k in 0..=3 {
            let a = (from + 30.0 * k as f32).to_radians();
            points.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    };
    arc(&mut points, r, r, 180.0);
    points.push((w - CUT, 0.0));
    points.push((w, CUT));
    arc(&mut points, w - r, h - r, 0.0);
    arc(&mut points, r, h - r, 90.0);
    (points, (w, h))
}

pub fn silhouette(w: u32, h: u32) -> Vec<u8> {
    rasterise_svg(SVG, w, h).unwrap_or_else(|| vec![255; (w * h) as usize])
}

fn mask() -> &'static [u8] {
    static MASK: OnceLock<Vec<u8>> = OnceLock::new();
    MASK.get_or_init(|| silhouette(W, H))
}

fn depth() -> &'static [u8] {
    static DEPTH: OnceLock<Vec<u8>> = OnceLock::new();
    DEPTH.get_or_init(|| depth_map(mask(), W as usize, H as usize))
}

fn detail() -> &'static Detail {
    static DETAIL: OnceLock<Detail> = OnceLock::new();
    DETAIL.get_or_init(|| rasterise_detail(DETAIL_SVG, W, H).unwrap_or_else(|| Detail::blank(W, H)))
}

pub(crate) fn spec() -> Spec {
    Spec {
        w: W,
        h: H,
        label: LABEL,
        label_round: 0,
        mask: mask(),
        depth: depth(),
        detail: detail(),
        max_h: (LABEL.3 - BAND_H - 16) as f32,
        rim: RIM,
        board: Board {
            x: (2.0, 2.0),
            top: 0.1,
            pins: (0.15, 0.85),
            contacts_from: 0.9,
            traces_from: 0.8,
        },
    }
}

/// Which sign an app's label carries.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sign {
    /// An hourglass: the time played.
    Hourglass,
    /// A battery: the battery's log.
    Battery,
    /// A folder: the file manager.
    Folder,
}

pub fn sign_of(stem: &str) -> Sign {
    match stem {
        "Playtime" => Sign::Hourglass,
        "Battery" => Sign::Battery,
        _ => Sign::Folder,
    }
}

/// The band's colour, an app's own, as its plastic is.
pub fn band_colour(stem: &str) -> [u8; 3] {
    match stem {
        "Playtime" => [0x2f, 0x6f, 0xc4],
        "Battery" => [0x3a, 0x9a, 0x4f],
        _ => [0xd0, 0x7a, 0x24],
    }
}

const PAPER: [u8; 3] = [0xf4, 0xf1, 0xe8];
const INK: [u8; 3] = [0x26, 0x28, 0x30];
const RULE: [u8; 3] = [0xc8, 0xd2, 0xe0];

/// The label, `LABEL`'s size: white paper ruled in faint blue under a band of the app's colour,
/// the app's sign in white on the band and its name in dark ink on the paper.
pub fn label(stem: &str, title: &str) -> Vec<u8> {
    let (_, _, lw, lh) = LABEL;
    let band = band_colour(stem);
    let mut rgba = vec![0u8; (lw * lh * 4) as usize];
    for y in 0..lh {
        for x in 0..lw {
            let c = if y < BAND_H {
                band
            } else if y > BAND_H + 8 && (y - BAND_H) % 18 == 0 {
                RULE
            } else {
                PAPER
            };
            rgba[((y * lw + x) * 4) as usize..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    draw_sign(&mut rgba, lw, sign_of(stem), (lw / 2, BAND_H / 2));
    if let Some(font) = text::label_font() {
        let (bw, bh) = (lw - 20, lh - BAND_H - 14);
        let layout = text::fit_box_fine(font, title, bw as f32, bh as f32, 2, 40.0, 12.0);
        let cover = text::coverage(bw, bh, &layout);
        for y in 0..bh {
            for x in 0..bw {
                let a = cover[(y * bw + x) as usize] as u32;
                if a == 0 {
                    continue;
                }
                let i = (((BAND_H + 7 + y) * lw + 10 + x) * 4) as usize;
                for c in 0..3 {
                    rgba[i + c] =
                        ((INK[c] as u32 * a + rgba[i + c] as u32 * (255 - a)) / 255) as u8;
                }
            }
        }
    }
    rgba
}

/// The app's sign, 22 pixels tall, in white, centred on `(cx, cy)`.
fn draw_sign(rgba: &mut [u8], w: u32, sign: Sign, (cx, cy): (u32, u32)) {
    let mut put = |x: i32, y: i32| {
        let (x, y) = (cx as i32 + x, cy as i32 + y);
        if x < 0 || y < 0 || x >= w as i32 {
            return;
        }
        let i = ((y as u32 * w + x as u32) * 4) as usize;
        if i + 3 < rgba.len() {
            rgba[i..i + 3].copy_from_slice(&[0xff, 0xff, 0xff]);
        }
    };
    match sign {
        Sign::Hourglass => {
            for y in -11..=11i32 {
                // the glass narrows to its waist and widens again, sand in its lower half
                let half = if y.abs() >= 10 {
                    9
                } else {
                    1 + y.abs() * 7 / 10
                };
                for x in -half..=half {
                    let edge = x.abs() == half || y.abs() >= 10;
                    let sand = y > 3 && x.abs() < half;
                    if edge || sand {
                        put(x, y);
                    }
                }
            }
        }
        Sign::Battery => {
            for y in -7..=7i32 {
                for x in -13..=11i32 {
                    let edge = x.abs() == 13 || x == 11 || y.abs() == 7;
                    let fill = x > -11 && x < 4 && y.abs() < 5;
                    if edge || fill {
                        put(x, y);
                    }
                }
            }
            for y in -3..=3 {
                for x in 12..=14 {
                    put(x, y);
                }
            }
        }
        Sign::Folder => {
            for y in -8..=8i32 {
                for x in -13..=13i32 {
                    let tab = y < -5 && x < -2;
                    if y >= -5 || tab {
                        put(x, y);
                    }
                }
            }
        }
    }
}

/// The metal shutter over the face, the disc dark through its window, and its slide's groove.
pub fn paint(face: &mut CartFace) {
    let (sx, sy, sw, sh) = SHUTTER;
    let (wx, wy, ww, wh) = WINDOW;
    for y in sy..sy + sh {
        for x in sx..sx + sw {
            // brushed metal: lighter at the top, a faint streak every few pixels across
            let k = (y - sy) as i32 * 40 / sh as i32;
            let streak = if (x * 7 + y / 3) % 11 == 0 { 8 } else { 0 };
            let mut c = [0xc4 - k + streak, 0xc8 - k + streak, 0xcf - k + streak];
            let edge = x == sx || x == sx + sw - 1 || y == sy + sh - 1;
            if edge {
                c = c.map(|v| v - 50);
            }
            let window = x >= wx && x < wx + ww && y >= wy && y < wy + wh;
            if window {
                // the disc's brown film, darker towards the window's edge
                let rim = (x - wx)
                    .min(wx + ww - 1 - x)
                    .min(y - wy)
                    .min(wy + wh - 1 - y);
                let d = (rim.min(4) * 6) as i32;
                c = [0x3a + d, 0x2c + d, 0x24 + d];
            }
            let i = ((y * face.w + x) * 4) as usize;
            face.rgba[i..i + 4].copy_from_slice(&[
                c[0].clamp(0, 255) as u8,
                c[1].clamp(0, 255) as u8,
                c[2].clamp(0, 255) as u8,
                255,
            ]);
        }
    }
}
