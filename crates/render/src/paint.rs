use crate::{Font, Quad};
use glam::Vec3;

const SCREEN: [f32; 4] = [0.0; 4];

pub struct Painter {
    pub font: Font,
    pub quads: Vec<Quad>,
    clip: Option<[f32; 4]>,
}

impl Painter {
    pub fn new(font: Font) -> Painter {
        Painter { font, quads: Vec::new(), clip: None }
    }

    pub fn clear(&mut self) {
        self.quads.clear();
        self.clip = None;
    }

    pub fn clip(&mut self, area: Option<[f32; 4]>) {
        self.clip = area;
    }

    pub fn rect(&mut self, area: [f32; 4], radius: f32, color: [f32; 4]) {
        self.push(SCREEN, area, self.font.blank, radius, color);
    }

    pub fn text(&mut self, x: f32, y: f32, text: &str, scale: f32, color: [f32; 4]) -> f32 {
        self.write(SCREEN, x.round(), y.round(), text, scale, color)
    }

    pub fn tag(&mut self, anchor: Vec3, rise: f32, text: &str, scale: f32, ink: [f32; 4], paper: [f32; 4]) {
        let (width, height) = (self.font.width(text, scale), self.font.line * scale);
        let margin = (self.font.advance * scale * 0.6).round();
        let (left, top) = ((-width / 2.0).round(), (-rise - height).round());
        let area = [left - margin, top - margin * 0.3, width + 2.0 * margin, height + margin * 0.6];
        let pin = anchor.extend(1.0).into();
        self.push(pin, area, self.font.blank, area[3] / 2.0, paper);
        self.write(pin, left, top, text, scale, ink);
    }

    fn write(&mut self, pin: [f32; 4], x: f32, y: f32, text: &str, scale: f32, color: [f32; 4]) -> f32 {
        let step = self.font.advance * scale;
        let [wide, tall] = self.font.cell.map(|side| side * scale);
        let inset = self.font.pad * scale;
        let lead = (self.font.line * scale - tall) / 2.0;
        for (at, letter) in text.chars().enumerate() {
            if let Some(window) = self.font.glyph(letter) {
                self.push(pin, [x + at as f32 * step - inset, y + lead, wide, tall], window, 0.0, color);
            }
        }
        x + text.chars().count() as f32 * step
    }

    fn push(&mut self, pin: [f32; 4], frame: [f32; 4], window: [f32; 4], radius: f32, color: [f32; 4]) {
        let (mut frame, mut window) = (frame, window);
        if let (Some(clip), true) = (self.clip, pin[3] == 0.0) {
            let low = [frame[0].max(clip[0]), frame[1].max(clip[1])];
            let high = [(frame[0] + frame[2]).min(clip[0] + clip[2]), (frame[1] + frame[3]).min(clip[1] + clip[3])];
            if high[0] <= low[0] || high[1] <= low[1] {
                return;
            }
            let part = |edge: f32, axis: usize| (edge - frame[axis]) / frame[2 + axis];
            let span = [window[2] - window[0], window[3] - window[1]];
            window = [
                window[0] + span[0] * part(low[0], 0),
                window[1] + span[1] * part(low[1], 1),
                window[0] + span[0] * part(high[0], 0),
                window[1] + span[1] * part(high[1], 1),
            ];
            frame = [low[0], low[1], high[0] - low[0], high[1] - low[1]];
        }
        self.quads.push(Quad {
            anchor: [pin[0], pin[1], pin[2]],
            pinned: pin[3],
            frame,
            window,
            color,
            radius,
            spare: [0.0; 3],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Atlas;

    const WHITE: [f32; 4] = [1.0; 4];

    #[test]
    fn text_is_one_quad_a_letter_and_spaces_are_free() {
        let mut painter = Painter::new(Atlas::build(20.0).font);
        let end = painter.text(10.2, 5.0, "pod web", 1.0, WHITE);
        assert_eq!(painter.quads.len(), 6);
        assert_eq!(end, 10.0 + 7.0 * painter.font.advance);
        assert!(painter.quads.iter().all(|quad| quad.pinned == 0.0 && quad.radius == 0.0));
        assert!(painter.quads[3].frame[0] > painter.quads[2].frame[0] + painter.font.advance * 1.5);
    }

    #[test]
    fn a_clip_cuts_what_crosses_it_and_drops_what_is_outside() {
        let mut painter = Painter::new(Atlas::build(20.0).font);
        painter.clip(Some([0.0, 0.0, 100.0, 100.0]));
        painter.rect([50.0, 50.0, 100.0, 100.0], 0.0, WHITE);
        painter.rect([200.0, 0.0, 10.0, 10.0], 0.0, WHITE);
        assert_eq!(painter.quads.len(), 1);
        assert_eq!(painter.quads[0].frame, [50.0, 50.0, 50.0, 50.0]);

        painter.clear();
        painter.clip(Some([0.0, -10.0, 1000.0, 22.0]));
        painter.text(0.0, 0.0, "A", 1.0, WHITE);
        let cut = painter.quads[0];
        painter.clear();
        painter.text(0.0, 0.0, "A", 1.0, WHITE);
        let whole = painter.quads[0];
        assert!(cut.frame[3] < whole.frame[3]);
        assert_eq!(cut.window[1], whole.window[1]);
        assert!(cut.window[3] < whole.window[3]);
    }

    #[test]
    fn a_tag_is_pinned_to_its_place_in_the_world_and_centred_over_it() {
        let mut painter = Painter::new(Atlas::build(20.0).font);
        painter.clip(Some([0.0, 0.0, 1.0, 1.0]));
        painter.tag(Vec3::new(1.0, 2.0, 3.0), 8.0, "node-a", 1.0, WHITE, [0.0, 0.0, 0.0, 0.8]);
        assert_eq!(painter.quads.len(), 7);
        let paper = painter.quads[0];
        assert_eq!((paper.anchor, paper.pinned), ([1.0, 2.0, 3.0], 1.0));
        assert!((paper.frame[0] + paper.frame[2] / 2.0).abs() <= 1.0);
        assert!(paper.frame[1] + paper.frame[3] <= -8.0 + paper.frame[3] * 0.2);
        assert!(paper.radius > 0.0);
    }
}
