//! Pixel art: aircraft from above, parcels and the intruder.
//!
//! `#` is painted, `o` is glass, and `+` is a light that blinks. Only the left half is drawn here,
//! up to the column in the middle. The right half is its mirror image.

use gpui::{Bounds, Hsla, Pixels, Window, fill, point, px, size};

use crate::game::Class;

/// The aircraft point north.
const HEAVY: [&str; 19] = [
    ".........#",
    "........##",
    "........#o",
    "........##",
    "........##",
    "........##",
    ".......###",
    "......####",
    "....######",
    "..########",
    ".#########",
    "+##.##.###",
    "....#...##",
    "........##",
    "........##",
    ".......###",
    ".....#####",
    ".....##.##",
    ".........#",
];

const MEDIUM: [&str; 17] = [
    "........#",
    ".......##",
    ".......#o",
    ".......##",
    ".......##",
    "......###",
    "....#####",
    "...######",
    ".########",
    "+##.#.###",
    ".......##",
    ".......##",
    ".......##",
    "......###",
    ".....####",
    ".....#.##",
    "........#",
];

const JET: [&str; 15] = [
    ".......#", ".......#", "......##", "......#o", "......#o", "......##", ".....###", "....####",
    "...#####", "..######", ".#######", "+###.###", ".....###", "....##.#", "....#...",
];

const GIANT: [&str; 25] = [
    "............#",
    "...........##",
    "...........##",
    "...........#o",
    "...........##",
    "...........##",
    "...........##",
    "..........###",
    ".........####",
    ".......######",
    "......#######",
    "....#########",
    "...##########",
    ".############",
    "+#####.######",
    "###....######",
    "#..........##",
    "...........##",
    "...........##",
    "..........###",
    ".........####",
    ".......######",
    ".......##..##",
    "...........##",
    "............#",
];

const PARCEL: [&str; 11] = [
    "######", "##....", "#.#...", "#..#..", "#...#.", "#....#", "#...#.", "#..#..", "#.#...",
    "##....", "######",
];

const INTRUDER: [&str; 11] = [
    "........##",
    "......####",
    ".....##ooo",
    "....##oooo",
    "...#######",
    ".#########",
    "##########",
    "+##+##+##+",
    ".#########",
    "....######",
    ".......+..",
];

/// The side of a pixel of a sprite.
const PIXEL: f32 = 2.0;

/// The colors of a drawing.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    pub body: Hsla,
    pub glass: Hsla,
    /// The color of its lights while they are on.
    pub light: Option<Hsla>,
    /// Whether light falls on it from the top left.
    pub shaded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    Body,
    Lit,
    Dark,
    Glass,
    Light,
}

type Art = &'static [&'static str];

fn art(class: Class) -> Art {
    match class {
        Class::Heavy => &HEAVY,
        Class::Medium => &MEDIUM,
        Class::Jet => &JET,
        Class::Giant => &GIANT,
    }
}

/// Half the side of the drawing.
pub fn reach(class: Class) -> f32 {
    art(class).len() as f32 * PIXEL / 2.0
}

/// Half the pixels across and down a square that holds the drawing in any direction.
fn span(art: Art) -> i32 {
    let (across, down) = (art[0].len() as f32 - 1.0, (art.len() / 2) as f32);
    across.hypot(down).ceil() as i32
}

/// Runs of pixels from the middle: column, row, length and what they are. Turned to a heading.
fn runs(art: Art, heading: f64) -> Vec<(i32, i32, i32, Cell)> {
    let (sin, cos) = heading.to_radians().sin_cos();
    let (middle, half) = (art[0].len() as i32 - 1, (art.len() / 2) as i32);
    let at = |x: i32, y: i32| {
        // Where this pixel of the turned picture comes from.
        let (x, y) = (f64::from(x), f64::from(y));
        let from_x = (x * cos + y * sin).round() as i32;
        let from_y = (y * cos - x * sin).round() as i32 + half;
        let row = art.get(usize::try_from(from_y).ok()?)?;
        let column = usize::try_from(middle - from_x.abs()).ok()?;
        match row.as_bytes()[column] {
            b'.' => None,
            found => Some(found),
        }
    };
    let span = span(art);
    let mut runs: Vec<(i32, i32, i32, Cell)> = Vec::new();
    for y in -span..=span {
        for x in -span..=span {
            let cell = match at(x, y) {
                None => continue,
                Some(b'o') => Cell::Glass,
                Some(b'+') => Cell::Light,
                Some(_) if at(x - 1, y).is_none() || at(x, y - 1).is_none() => Cell::Lit,
                Some(_) if at(x + 1, y).is_none() || at(x, y + 1).is_none() => Cell::Dark,
                Some(_) => Cell::Body,
            };
            match runs.last_mut() {
                Some((from, row, length, same))
                    if *row == y && *from + *length == x && *same == cell =>
                {
                    *length += 1;
                }
                _ => runs.push((x, y, 1, cell)),
            }
        }
    }
    runs
}

fn draw(
    art: Art,
    pixel: f32,
    heading: f64,
    middle: gpui::Point<Pixels>,
    paint: Paint,
    window: &mut Window,
) {
    let body = paint.body;
    let shade = |by: f32| Hsla {
        l: (body.l + by).clamp(0.0, 1.0),
        ..body
    };
    for (x, y, length, cell) in runs(art, heading) {
        let color = match cell {
            Cell::Glass => paint.glass,
            Cell::Lit if paint.shaded => shade(0.08),
            Cell::Dark if paint.shaded => shade(-0.16),
            Cell::Light => paint.light.unwrap_or(body),
            _ => body,
        };
        let offset = point(px((x as f32 - 0.5) * pixel), px((y as f32 - 0.5) * pixel));
        let area = size(px(length as f32 * pixel), px(pixel));
        window.paint_quad(fill(Bounds::new(middle + offset, area), color));
    }
}

/// Draw an aircraft around `middle`.
pub fn aircraft(
    class: Class,
    heading: f64,
    middle: gpui::Point<Pixels>,
    paint: Paint,
    window: &mut Window,
) {
    draw(art(class), PIXEL, heading, middle, paint, window);
}

pub fn parcel(middle: gpui::Point<Pixels>, paint: Paint, window: &mut Window) {
    draw(&PARCEL, PIXEL, 0.0, middle, paint, window);
}

/// `pixel` is the side of one of its pixels: the mothership has large ones.
pub fn intruder(
    pixel: f32,
    tilt: f64,
    middle: gpui::Point<Pixels>,
    paint: Paint,
    window: &mut Window,
) {
    draw(&INTRUDER, pixel, tilt, middle, paint, window);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aircraft_turn_their_nose_and_keep_their_size() {
        for class in [Class::Heavy, Class::Medium, Class::Jet, Class::Giant] {
            let art = art(class);
            assert!(art.iter().all(|row| row.len() == art[0].len()));
            // The glass sits near the nose.
            let glass = |heading| {
                let mut runs = runs(art, heading).into_iter();
                let (x, y, ..) = runs.find(|(.., cell)| *cell == Cell::Glass).unwrap();
                (x.signum(), y.signum())
            };
            assert_eq!(glass(0.0).1, -1);
            assert_eq!(glass(90.0).0, 1);
            assert_eq!(glass(180.0).1, 1);
            assert_eq!(glass(270.0).0, -1);
            let count = |heading| {
                let runs = runs(art, heading).into_iter();
                f64::from(runs.map(|(_, _, length, _)| length).sum::<i32>())
            };
            assert_eq!(count(0.0), count(90.0));
            assert!((count(0.0) / count(37.0) - 1.0).abs() < 0.15);
        }
        for art in [&PARCEL[..], &INTRUDER[..]] {
            assert!(art.iter().all(|row| row.len() == art[0].len()));
        }
    }
}
