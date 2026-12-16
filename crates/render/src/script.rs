//! The typeface for what is written on things in the world.
//!
//! The HUD's letters are drawn once at the size they are shown. A name on a rack is seen from any
//! distance, so its letters are kept as a distance field: each texel says how far it is from the
//! edge of the letter, and the edge can be found again, sharp, at any size.

use std::collections::HashMap;
use std::sync::Arc;

const FACE: &[u8] = include_bytes!("../assets/Geist-SemiBold.ttf");
const EXTRA: &str = "·…→←↑↓×°";
/// The size letters are drawn at before their distances are taken, in pixels an em.
const DRAWN: f32 = 56.0;
/// How far from a letter's edge, in those pixels, the distance is still kept.
const SPREAD: usize = 7;
const ACROSS: usize = 1024;
const FAR: f32 = 1e20;

/// One letter: where it is in the field, and where its quad lies from the pen, in ems.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    /// Left, top, right and bottom of its cell in the field, from 0 to 1.
    pub window: [f32; 4],
    /// The lower left corner of its quad, from the pen on the baseline.
    pub low: [f32; 2],
    pub size: [f32; 2],
    pub advance: f32,
}

#[derive(Clone)]
pub struct Script {
    letters: Arc<HashMap<char, Letter>>,
    /// How tall a capital is, in ems.
    pub capital: f32,
    space: f32,
}

impl Script {
    pub fn letter(&self, letter: char) -> Option<Letter> {
        if letter == ' ' {
            return None;
        }
        self.letters.get(&letter).or_else(|| self.letters.get(&'?')).copied()
    }

    pub fn advance(&self, letter: char) -> f32 {
        self.letter(letter).map_or(self.space, |letter| letter.advance)
    }

    /// How wide a line of text is, in ems.
    pub fn width(&self, text: &str) -> f32 {
        text.chars().map(|letter| self.advance(letter)).sum()
    }

    /// As much of the text as fits in `room` ems, ending in an ellipsis if some was left out.
    pub fn fitted(&self, text: &str, room: f32) -> String {
        if self.width(text) <= room {
            return text.to_string();
        }
        let dots = self.advance('…');
        let mut kept = String::new();
        let mut used = 0.0;
        for letter in text.chars() {
            used += self.advance(letter);
            if used + dots > room {
                break;
            }
            kept.push(letter);
        }
        kept.push('…');
        kept
    }
}

pub struct Field {
    pub pixels: Vec<u8>,
    pub size: [u32; 2],
    pub script: Script,
}

impl Field {
    pub fn build() -> Field {
        let face = fontdue::Font::from_bytes(FACE, fontdue::FontSettings::default()).expect("the bundled font parses");
        let wanted = ('!'..='~').chain(EXTRA.chars()).filter(|&letter| face.lookup_glyph_index(letter) != 0);
        let drawn: Vec<(char, fontdue::Metrics, Vec<u8>)> = wanted
            .map(|letter| {
                let (metrics, coverage) = face.rasterize(letter, DRAWN);
                (letter, metrics, coverage)
            })
            .collect();
        let mut places = Vec::with_capacity(drawn.len());
        let (mut left, mut top, mut row) = (0, 0, 0);
        for (_, metrics, _) in &drawn {
            let (wide, tall) = (metrics.width + 2 * SPREAD, metrics.height + 2 * SPREAD);
            if left + wide > ACROSS {
                (left, top, row) = (0, top + row, 0);
            }
            places.push((left, top));
            left += wide;
            row = row.max(tall);
        }
        let size = [ACROSS, (top + row).max(1)];
        let mut pixels = vec![0u8; size[0] * size[1]];
        let mut letters = HashMap::new();
        for ((letter, metrics, coverage), (left, top)) in drawn.iter().zip(places) {
            let (wide, tall) = (metrics.width + 2 * SPREAD, metrics.height + 2 * SPREAD);
            let cell = distances(coverage, metrics.width, metrics.height);
            for y in 0..tall {
                let start = (top + y) * size[0] + left;
                pixels[start..start + wide].copy_from_slice(&cell[y * wide..(y + 1) * wide]);
            }
            let part = |at: usize, of: usize| at as f32 / of as f32;
            letters.insert(
                *letter,
                Letter {
                    window: [
                        part(left, size[0]),
                        part(top, size[1]),
                        part(left + wide, size[0]),
                        part(top + tall, size[1]),
                    ],
                    low: [(metrics.xmin as f32 - SPREAD as f32) / DRAWN, (metrics.ymin as f32 - SPREAD as f32) / DRAWN],
                    size: [wide as f32 / DRAWN, tall as f32 / DRAWN],
                    advance: metrics.advance_width / DRAWN,
                },
            );
        }
        let script = Script {
            letters: Arc::new(letters),
            capital: face.metrics('H', DRAWN).height as f32 / DRAWN,
            space: face.metrics(' ', DRAWN).advance_width / DRAWN,
        };
        Field { pixels, size: [size[0] as u32, size[1] as u32], script }
    }

    /// How many ems of distance the whole range of a texel covers: twice the spread.
    pub const fn range() -> f32 {
        2.0 * SPREAD as f32 / DRAWN
    }
}

/// The distance field of one letter: 128 on its edge, more inside, less outside, a spread wide
/// all round.
fn distances(coverage: &[u8], wide: usize, tall: usize) -> Vec<u8> {
    let (across, down) = (wide + 2 * SPREAD, tall + 2 * SPREAD);
    let covered = |x: usize, y: usize| {
        let inside = x >= SPREAD && y >= SPREAD && x < SPREAD + wide && y < SPREAD + tall;
        if inside { coverage[(y - SPREAD) * wide + (x - SPREAD)] } else { 0 }
    };
    let mut to_ink = vec![FAR; across * down];
    let mut to_paper = vec![FAR; across * down];
    for y in 0..down {
        for x in 0..across {
            if covered(x, y) > 127 {
                to_ink[y * across + x] = 0.0;
            } else {
                to_paper[y * across + x] = 0.0;
            }
        }
    }
    spread(&mut to_ink, across, down);
    spread(&mut to_paper, across, down);
    (0..across * down)
        .map(|at| {
            let part = covered(at % across, at / across) as f32 / 255.0;
            let signed = if part > 0.02 && part < 0.98 {
                part - 0.5
            } else if part >= 0.98 {
                to_paper[at].sqrt() - 0.5
            } else {
                0.5 - to_ink[at].sqrt()
            };
            (128.0 + signed / SPREAD as f32 * 127.0).round().clamp(0.0, 255.0) as u8
        })
        .collect()
}

/// Turns a grid that is 0 on the marked cells and far elsewhere into the squared distance to the
/// nearest marked cell, one pass along each axis (Felzenszwalb and Huttenlocher).
fn spread(grid: &mut [f32], across: usize, down: usize) {
    let longest = across.max(down);
    let (mut line, mut out) = (vec![0.0; longest], vec![0.0; longest]);
    for x in 0..across {
        (0..down).for_each(|y| line[y] = grid[y * across + x]);
        along(&line[..down], &mut out[..down]);
        (0..down).for_each(|y| grid[y * across + x] = out[y]);
    }
    for y in 0..down {
        line[..across].copy_from_slice(&grid[y * across..(y + 1) * across]);
        along(&line[..across], &mut out[..across]);
        grid[y * across..(y + 1) * across].copy_from_slice(&out[..across]);
    }
}

/// One row of it: under each place, the lowest of the parabolas that stand on the marked cells.
fn along(heights: &[f32], out: &mut [f32]) {
    let count = heights.len();
    let mut stands = vec![0usize; count];
    let mut from = vec![0.0f32; count + 1];
    let mut last = 0;
    (from[0], from[1]) = (f32::NEG_INFINITY, f32::INFINITY);
    for at in 1..count {
        let meet = loop {
            let other = stands[last];
            let meet = ((heights[at] + (at * at) as f32) - (heights[other] + (other * other) as f32))
                / (2.0 * at as f32 - 2.0 * other as f32);
            if meet > from[last] {
                break meet;
            }
            last -= 1;
        };
        last += 1;
        (stands[last], from[last], from[last + 1]) = (at, meet, f32::INFINITY);
    }
    let mut part = 0;
    for (at, slot) in out.iter_mut().enumerate() {
        while from[part + 1] < at as f32 {
            part += 1;
        }
        let nearest = stands[part];
        *slot = (at as f32 - nearest as f32).powi(2) + heights[nearest];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_along_a_line_are_to_the_nearest_mark() {
        let mut out = [0.0; 9];
        along(&[FAR, FAR, 0.0, FAR, FAR, FAR, FAR, 0.0, FAR], &mut out);
        assert_eq!(out, [4.0, 1.0, 0.0, 1.0, 4.0, 4.0, 1.0, 0.0, 1.0]);
        let mut out = [0.0; 4];
        along(&[FAR, FAR, FAR, 0.0], &mut out);
        assert_eq!(out, [9.0, 4.0, 1.0, 0.0]);
        along(&[0.0, FAR, FAR, FAR], &mut out);
        assert_eq!(out, [0.0, 1.0, 4.0, 9.0]);
    }

    #[test]
    fn a_dot_of_ink_is_bright_in_the_middle_and_fades_to_nothing() {
        let ink = [255u8; 16];
        let field = distances(&ink, 4, 4);
        let across = 4 + 2 * SPREAD;
        let at = |x: usize, y: usize| field[y * across + x];
        assert!(at(SPREAD + 2, SPREAD + 2) > 140, "inside is above the edge value");
        assert!(at(SPREAD - 1, SPREAD + 2) < 128 && at(SPREAD - 1, SPREAD + 2) > 100, "just outside is just below");
        assert!(at(SPREAD - 3, SPREAD + 2) < at(SPREAD - 1, SPREAD + 2), "and it falls with distance");
        assert!(at(0, 0) < 8, "a spread away there is nothing");
    }

    #[test]
    fn the_field_holds_every_letter_with_its_measures() {
        let field = Field::build();
        let script = &field.script;
        assert_eq!(field.pixels.len() as u32, field.size[0] * field.size[1]);
        assert!(script.capital > 0.6 && script.capital < 0.8, "a capital is about 0.7 em: {}", script.capital);
        assert!(script.letter(' ').is_none() && script.advance(' ') > 0.15);
        assert_eq!(script.letter('\u{1F600}'), script.letter('?'));
        assert!(script.advance('i') < script.advance('m'), "the face is not monospaced");
        assert!((script.width("pod") - script.advance('p') - script.advance('o') - script.advance('d')).abs() < 1e-6);
        for letter in ('!'..='~').chain("→…".chars()) {
            let found = script.letter(letter).unwrap();
            let [left, top, right, bottom] = found.window;
            let edge = |part: f32, of: u32| (part * of as f32).round() as u32;
            let inked = (edge(top, field.size[1])..edge(bottom, field.size[1]))
                .flat_map(|y| (edge(left, field.size[0])..edge(right, field.size[0])).map(move |x| (x, y)))
                .filter(|&(x, y)| field.pixels[(y * field.size[0] + x) as usize] > 128)
                .count();
            assert!(inked > 4, "{letter} has no ink");
            assert!(found.size[0] > 0.0 && found.size[1] > 0.0 && found.advance > 0.0);
        }
    }

    #[test]
    fn text_too_long_for_its_room_ends_in_an_ellipsis() {
        let script = Field::build().script;
        assert_eq!(script.fitted("api", 10.0), "api");
        let cut = script.fitted("api-7c698c8f4c-4ftcp", 5.0);
        assert!(cut.ends_with('…') && cut.starts_with("api-7c") && cut.chars().count() < 20, "{cut}");
        assert!(script.width(&cut) <= 5.0);
        assert_eq!(script.fitted("abcdef", 0.1), "…");
    }
}
