use std::collections::HashMap;
use std::sync::Arc;

const FACE: &[u8] = include_bytes!("../assets/GeistMono-Regular.ttf");
const EXTRA: &str = "·…→←↑↓▲▼●○×°";
const ACROSS: u32 = 16;
const PAD: u32 = 1;

#[derive(Clone)]
pub struct Font {
    pub advance: f32,
    pub line: f32,
    pub cell: [f32; 2],
    pub pad: f32,
    pub blank: [f32; 4],
    glyphs: Arc<HashMap<char, [f32; 4]>>,
}

impl Font {
    pub fn glyph(&self, letter: char) -> Option<[f32; 4]> {
        if letter == ' ' {
            return None;
        }
        self.glyphs.get(&letter).or_else(|| self.glyphs.get(&'?')).copied()
    }

    pub fn width(&self, text: &str, scale: f32) -> f32 {
        text.chars().count() as f32 * self.advance * scale
    }
}

pub struct Atlas {
    pub pixels: Vec<u8>,
    pub size: [u32; 2],
    pub font: Font,
}

impl Atlas {
    pub fn build(px: f32) -> Atlas {
        let face = fontdue::Font::from_bytes(FACE, fontdue::FontSettings::default()).expect("the bundled font parses");
        let lines = face.horizontal_line_metrics(px).expect("the bundled font has line metrics");
        let advance = face.metrics('M', px).advance_width;
        let letters: Vec<char> = (' '..='~')
            .chain(EXTRA.chars())
            .filter(|&letter| letter == ' ' || face.lookup_glyph_index(letter) != 0)
            .collect();
        let ascent = lines.ascent.round() as i32;
        let cell = [advance.ceil() as u32 + 2 * PAD, (lines.ascent - lines.descent).ceil() as u32 + 2 * PAD];
        let rows = (letters.len() as u32 + 1).div_ceil(ACROSS);
        let size = [ACROSS * cell[0], rows * cell[1]];
        let mut pixels = vec![0u8; (size[0] * size[1]) as usize];
        let corner = |slot: u32| [(slot % ACROSS) * cell[0], (slot / ACROSS) * cell[1]];
        let window = |[x, y]: [u32; 2]| {
            let (low, high) = ([x as f32, y as f32], [(x + cell[0]) as f32, (y + cell[1]) as f32]);
            [low[0] / size[0] as f32, low[1] / size[1] as f32, high[0] / size[0] as f32, high[1] / size[1] as f32]
        };
        let mut glyphs = HashMap::new();
        for (slot, &letter) in letters.iter().enumerate() {
            let origin = corner(slot as u32);
            let (metrics, coverage) = face.rasterize(letter, px);
            let left = PAD as i32 + metrics.xmin;
            let top = PAD as i32 + ascent - metrics.height as i32 - metrics.ymin;
            for row in 0..metrics.height as i32 {
                for column in 0..metrics.width as i32 {
                    let (x, y) = (left + column, top + row);
                    if x >= 0 && y >= 0 && x < cell[0] as i32 && y < cell[1] as i32 {
                        let at = (origin[1] + y as u32) * size[0] + origin[0] + x as u32;
                        pixels[at as usize] = coverage[(row * metrics.width as i32 + column) as usize];
                    }
                }
            }
            glyphs.insert(letter, window(origin));
        }
        let origin = corner(letters.len() as u32);
        for y in 0..cell[1] {
            let start = ((origin[1] + y) * size[0] + origin[0]) as usize;
            pixels[start..start + cell[0] as usize].fill(255);
        }
        let middle = window(origin);
        let blank = [(middle[0] + middle[2]) / 2.0, (middle[1] + middle[3]) / 2.0];
        let font = Font {
            advance,
            line: lines.new_line_size.ceil(),
            cell: [cell[0] as f32, cell[1] as f32],
            pad: PAD as f32,
            blank: [blank[0], blank[1], blank[0], blank[1]],
            glyphs: Arc::new(glyphs),
        };
        Atlas { pixels, size, font }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_atlas_holds_every_letter_and_a_solid_cell() {
        let atlas = Atlas::build(26.0);
        let font = &atlas.font;
        assert_eq!(atlas.pixels.len() as u32, atlas.size[0] * atlas.size[1]);
        assert!(font.advance > 10.0 && font.line > 26.0);
        assert!(font.glyph(' ').is_none());
        assert_eq!(font.glyph('\u{1F600}'), font.glyph('?'));
        assert_ne!(font.glyph('a'), font.glyph('b'));
        assert_eq!(font.width("pod-7", 1.0), 5.0 * font.advance);
        let ink = |window: [f32; 4]| {
            let [left, top, right, bottom] = [
                window[0] * atlas.size[0] as f32,
                window[1] * atlas.size[1] as f32,
                window[2] * atlas.size[0] as f32,
                window[3] * atlas.size[1] as f32,
            ]
            .map(|edge| edge.round() as u32);
            (top..bottom)
                .flat_map(|y| (left..right).map(move |x| (x, y)))
                .filter(|&(x, y)| atlas.pixels[(y * atlas.size[0] + x) as usize] > 128)
                .count()
        };
        for letter in ('!'..='~').chain("→●".chars()) {
            assert!(ink(font.glyph(letter).unwrap()) > 3, "{letter} has no ink");
        }
        let (x, y) = ((font.blank[0] * atlas.size[0] as f32) as u32, (font.blank[1] * atlas.size[1] as f32) as u32);
        assert_eq!(atlas.pixels[(y * atlas.size[0] + x) as usize], 255);
    }
}
