//! How far apart two colours are to the eye: with full colour vision, and with one of the three
//! kinds of cone missing. Nothing is drawn with this. It is here so that a test can hold the
//! colours that carry meaning to being told apart, and say where a colour alone does not do it.
//!
//! A colour is taken as light, turned into what an eye without one kind of cone would see by
//! the matrices of Machado, Oliveira and Fernandes (2009) for a complete loss, and measured
//! in Oklab, where equal distances look about equally large. Distances are given a hundred
//! times over: about 2 is just seen side by side, and 10 and more is plain at a glance.

use diorama_render::hex;

/// An eye: with all three kinds of cone, or without the long, the middle or the short ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Vision {
    Full,
    Protan,
    Deutan,
    Tritan,
}

impl Vision {
    pub const ALL: [Vision; 4] = [Vision::Full, Vision::Protan, Vision::Deutan, Vision::Tritan];

    /// What turns light as it is into light as this eye takes it.
    pub const fn matrix(self) -> [[f32; 3]; 3] {
        match self {
            Vision::Full => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            Vision::Protan => {
                [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]]
            }
            Vision::Deutan => {
                [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]]
            }
            Vision::Tritan => {
                [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]]
            }
        }
    }

    /// Light as this eye takes it.
    pub fn sees(self, light: [f32; 3]) -> [f32; 3] {
        self.matrix().map(|row| (row[0] * light[0] + row[1] * light[1] + row[2] * light[2]).max(0.0))
    }
}

/// Light in Oklab: how light it looks, and where it lies between green and red and between
/// blue and yellow.
pub fn oklab(light: [f32; 3]) -> [f32; 3] {
    let [red, green, blue] = light;
    let cones = [
        0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue,
        0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue,
        0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue,
    ]
    .map(f32::cbrt);
    [
        0.210_454_26 * cones[0] + 0.793_617_8 * cones[1] - 0.004_072_047 * cones[2],
        1.977_998_5 * cones[0] - 2.428_592_2 * cones[1] + 0.450_593_7 * cones[2],
        0.025_904_037 * cones[0] + 0.782_771_77 * cones[1] - 0.808_675_77 * cones[2],
    ]
}

/// How much light a paint gives off as the eye weighs it, from nothing to one: the relative
/// luminance of WCAG 2.2.
pub fn luminance(light: [f32; 3]) -> f32 {
    0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2]
}

/// How strongly text stands out from its ground, from one to one (not at all) up to
/// twenty-one to one (white on black): the contrast ratio of WCAG 2.2.
pub fn contrast(text: [f32; 3], ground: [f32; 3]) -> f32 {
    let (one, other) = (luminance(text), luminance(ground));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// How far apart two paints are to an eye, a hundred times the distance in Oklab.
pub fn apart(one: u32, other: u32, vision: Vision) -> f32 {
    let (one, other) = (oklab(vision.sees(hex(one))), oklab(vision.sees(hex(other))));
    100.0 * (0..3).map(|at| (one[at] - other[at]).powi(2)).sum::<f32>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_runs_from_one_to_twenty_one() {
        let (black, white) = ([0.0; 3], [1.0; 3]);
        assert!((contrast(white, black) - 21.0).abs() < 1e-4 && (contrast(black, white) - 21.0).abs() < 1e-4);
        assert!((contrast(white, white) - 1.0).abs() < 1e-6);
        // Mid grey 0x777777 on white is the well-known pair nearest to four and a half to one.
        assert!((contrast(hex(0x777777), white) - 4.48).abs() < 0.02);
    }
    use crate::stage::{BUILT, CHOSEN, FAILING, HEAT, MOVING, UNWELL, WELL};

    /// The colours a lamp may have, and the colours a line or a ring may have.
    const LAMPS: [(&str, u32); 4] = [("well", WELL), ("moving", MOVING), ("unwell", UNWELL), ("failing", FAILING)];
    const LINES: [(&str, u32); 6] = [
        ("calm", HEAT[0].1),
        ("yellow", HEAT[1].1),
        ("orange", HEAT[2].1),
        ("red", HEAT[3].1),
        ("built", BUILT),
        ("chosen", CHOSEN),
    ];

    /// A colour and what it is called here.
    type Named = (&'static str, u32);

    /// Every pair of a set of colours.
    fn pairs(set: &[Named]) -> Vec<(Named, Named)> {
        let mut found = Vec::new();
        for (at, one) in set.iter().enumerate() {
            found.extend(set[at + 1..].iter().map(|other| (*one, *other)));
        }
        found
    }

    #[test]
    fn white_stays_white_for_every_eye() {
        for vision in Vision::ALL {
            for row in vision.matrix() {
                assert!(
                    (row.iter().sum::<f32>() - 1.0).abs() < 1e-5,
                    "{vision:?}: a row that changes how bright white is"
                );
            }
            assert!(apart(0xFFFFFF, 0xFFFFFF, vision) < 1e-3);
        }
        assert!(apart(0xFF0000, 0x00FF00, Vision::Full) > 50.0, "red and green are far apart to a full eye");
        assert!(apart(0xFF0000, 0x00FF00, Vision::Deutan) < apart(0xFF0000, 0x00FF00, Vision::Full));
        assert!((oklab(hex(0xFFFFFF))[0] - 1.0).abs() < 1e-3 && oklab(hex(0x000000))[0].abs() < 1e-3);
    }

    #[test]
    fn with_full_colour_vision_every_meaning_has_a_colour_of_its_own() {
        for ((one, a), (other, b)) in pairs(&LAMPS) {
            assert!(apart(a, b, Vision::Full) > 20.0, "the lamps {one} and {other}: {}", apart(a, b, Vision::Full));
        }
        for ((one, a), (other, b)) in pairs(&LINES) {
            assert!(apart(a, b, Vision::Full) > 12.0, "the lines {one} and {other}: {}", apart(a, b, Vision::Full));
        }
    }

    #[test]
    fn what_is_wrong_with_how_a_world_is_built_keeps_its_colour_for_every_eye() {
        for vision in Vision::ALL {
            for (name, line) in LINES.iter().filter(|(name, _)| *name != "built") {
                let far = apart(BUILT, *line, vision);
                assert!(far > 15.0, "{vision:?}: the colour of structure is {far} from {name}");
            }
        }
    }

    #[test]
    fn where_colour_alone_does_not_tell_two_meanings_apart_is_known() {
        // Pairs nearer than 11 to an eye without one kind of cone. Each has a second cue, said in
        // docs/research/colour-vision.md; a change of colour that adds a pair must add its cue.
        let mut weak = Vec::new();
        for (set, colours) in [("lamps", &LAMPS[..]), ("lines", &LINES[..])] {
            for ((one, a), (other, b)) in pairs(colours) {
                for vision in [Vision::Protan, Vision::Deutan, Vision::Tritan] {
                    if apart(a, b, vision) < 11.0 {
                        weak.push((set, one, other, vision));
                    }
                }
            }
        }
        let known = [
            ("lamps", "well", "moving", Vision::Tritan),
            ("lamps", "well", "unwell", Vision::Protan),
            ("lamps", "well", "failing", Vision::Deutan),
            ("lines", "yellow", "chosen", Vision::Protan),
            ("lines", "yellow", "chosen", Vision::Deutan),
            ("lines", "orange", "red", Vision::Deutan),
            ("lines", "orange", "red", Vision::Tritan),
        ];
        assert_eq!(weak, known);
    }

    #[test]
    #[ignore = "prints the table for the document"]
    fn print_the_distances() {
        for (set, colours) in [("lamps", &LAMPS[..]), ("lines", &LINES[..])] {
            for ((one, a), (other, b)) in pairs(colours) {
                let far: Vec<String> =
                    Vision::ALL.iter().map(|vision| format!("{:.1}", apart(a, b, *vision))).collect();
                println!("| {set} | {one} | {other} | {} |", far.join(" | "));
            }
        }
    }
}
