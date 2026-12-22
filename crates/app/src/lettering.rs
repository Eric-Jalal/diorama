//! How the kind and the name of a thing are set on the plate its shape gives it.

use diorama_render::{Board, Frame, Script};

/// The size of the kind's letters beside the name's.
const SMALL: f32 = 0.62;
/// The room inside the kind's chip at each end, in its own ems.
const PAD: f32 = 0.45;
/// The room between the chip and the name, in the name's ems.
const GAP: f32 = 0.42;
/// Two lines of letters, one above the other, need this many ems of height.
const TWO: f32 = 2.1;
/// Letters are never made larger than this part of the plate's height, so that a short name does
/// not shout beside a long one, nor smaller than `LEAST` of it: a name that would need them
/// smaller is cut short.
const MOST: f32 = 0.46;
const LEAST: f32 = 0.19;

#[derive(Clone, Debug, PartialEq)]
pub struct Lettering {
    /// The length of an em of the name, in the board's measure.
    pub em: f32,
    /// The kind stands above the name, not before it.
    pub stacked: bool,
    pub name: String,
}

/// The largest setting of a kind and a name that fits a plate: on one line if that is not much
/// smaller than on two, and cut short with an ellipsis if the name is too long for either.
pub fn lettering(script: &Script, wide: f32, tall: f32, kind: &str, name: &str, most: f32) -> Lettering {
    let chip = SMALL * (script.width(kind) + 2.0 * PAD);
    let long = script.width(name);
    let one = (most * tall).min(wide / (chip + GAP + long));
    let two = (tall / TWO).min(wide / chip.max(long));
    let least = LEAST * tall;
    if one >= least && one >= 0.87 * two {
        return Lettering { em: one, stacked: false, name: name.to_string() };
    }
    if two >= least {
        return Lettering { em: two, stacked: true, name: name.to_string() };
    }
    let em = least.min(wide / chip);
    Lettering { em, stacked: true, name: script.fitted(name, wide / em) }
}

/// How long a kind on its chip and a name after it are on one line, in ems of the name.
pub fn line(script: &Script, kind: &str, name: &str) -> f32 {
    SMALL * (script.width(kind) + 2.0 * PAD) + GAP + script.width(name)
}

/// How large letters may be, as a part of the plate's height. On a broad face they are held back,
/// so a short name does not shout. A strip (a rack's header, the rail of an open unit) or a plate
/// that carries nothing else (a floor, a board of its own) is there for the name, which may fill it.
pub fn most(alone: bool, wide: f32, tall: f32) -> f32 {
    if alone {
        0.72
    } else if wide > 6.0 * tall {
        0.64
    } else {
        MOST
    }
}

pub struct Inks {
    pub name: [f32; 4],
    pub chip: [f32; 4],
    pub kind: [f32; 4],
    /// A dark plate behind the writing, for a board that hangs in the air.
    pub backing: Option<[f32; 4]>,
    pub centred: bool,
    /// How large the letters may be, as a part of the plate's height.
    pub most: f32,
    /// The kind is written without a chip behind it, in the chip's colour: for writing that is
    /// bent round a shore, where a straight chip would not follow.
    pub bare: bool,
}

/// A kind and a name as they are set on a board: how large, and where.
struct Block {
    set: Lettering,
    chip: [f32; 2],
    wide: f32,
    tall: f32,
    left: f32,
    low: f32,
}

fn block(script: &Script, board: &Board, kind: &str, name: &str, inks: &Inks) -> Block {
    let set = lettering(script, board.wide, board.tall, kind, name, inks.most);
    let (em, small) = (set.em, set.em * SMALL);
    let chip = [small * (script.width(kind) + 2.0 * PAD), small * 1.3];
    let long = script.width(&set.name) * em;
    let capital = script.capital;
    let (wide, tall) = match set.stacked {
        false => (chip[0] + GAP * em + long, (capital * em).max(chip[1])),
        true => (chip[0].max(long), capital * em + 0.32 * em + chip[1]),
    };
    let left = if inks.centred { (board.wide - wide) / 2.0 } else { 0.0 };
    Block { set, chip, wide, tall, left, low: (board.tall - tall) / 2.0 }
}

/// How far the backing of writing reaches beyond it, in ems of the name.
const MARGIN: f32 = 0.45;

/// The room a kind and a name take on a board, with the margin of the plate behind them: from
/// the board's corner to the right and up, then how wide and how tall.
pub fn room(script: &Script, board: &Board, kind: &str, name: &str, inks: &Inks) -> [f32; 4] {
    let block = block(script, board, kind, name, inks);
    let margin = MARGIN * block.set.em;
    [block.left - margin, block.low - margin, block.wide + 2.0 * margin, block.tall + 2.0 * margin]
}

/// Writes a kind on a chip and a name beside or under it.
pub fn letter(frame: &mut Frame, script: &Script, board: &Board, kind: &str, name: &str, inks: &Inks) {
    let Block { set, chip, wide, tall, left, low } = block(script, board, kind, name, inks);
    let (em, small) = (set.em, set.em * SMALL);
    let capital = script.capital;
    if let Some(color) = inks.backing {
        let margin = MARGIN * em;
        let area = [left - margin, low - margin, wide + 2.0 * margin, tall + 2.0 * margin];
        frame.plate(board, area, 0.5 * em, color);
    }
    let (chip_low, name_at) = match set.stacked {
        false => (low + (tall - chip[1]) / 2.0, [left + chip[0] + GAP * em, low + (tall - capital * em) / 2.0]),
        true => (low + tall - chip[1], [left, low]),
    };
    if !inks.bare {
        frame.plate(board, [left, chip_low, chip[0], chip[1]], 0.3 * chip[1], inks.chip);
    }
    let kind_low = chip_low + (chip[1] - capital * small) / 2.0;
    let ink = if inks.bare { inks.chip } else { inks.kind };
    frame.write(script, board, left + PAD * small, kind_low, small, kind, ink);
    frame.write(script, board, name_at[0], name_at[1], em, &set.name, inks.name);
}

#[cfg(test)]
mod tests {
    use super::*;
    use diorama_render::Field;
    use glam::Vec3;

    fn script() -> Script {
        Field::build().script
    }

    #[test]
    fn a_short_name_is_set_on_one_line_as_large_as_the_plate_allows() {
        let script = script();
        let set = lettering(&script, 10.0, 1.0, "NODE", "node-a", MOST);
        assert_eq!((set.stacked, set.name.as_str()), (false, "node-a"));
        assert!((set.em - MOST).abs() < 1e-6, "the height of the plate decides: {}", set.em);
        assert!(
            (lettering(&script, 10.0, 1.0, "NODE", "node-a", most(true, 10.0, 1.0)).em - 0.72).abs() < 1e-6,
            "alone, it fills"
        );
        assert_eq!((most(false, 10.0, 1.0), most(false, 3.0, 1.0)), (0.64, MOST), "a strip is filled more than a face");
        let needed = SMALL * (script.width("NODE") + 2.0 * PAD) + GAP + script.width("node-a");
        let wide = 0.94 * MOST * needed;
        let narrow = lettering(&script, wide, 1.0, "NODE", "node-a", MOST);
        assert!(!narrow.stacked && narrow.em < set.em, "then its width does: {}", narrow.em);
        assert!((narrow.em * needed - wide).abs() < 1e-4, "and the line fills the plate");
        assert!(lettering(&script, 0.6 * wide, 1.0, "NODE", "node-a", MOST).stacked, "narrower still, it is stacked");
    }

    #[test]
    fn a_long_name_on_a_tall_plate_goes_under_its_kind() {
        let script = script();
        let set = lettering(&script, 2.0, 1.0, "CONTAINER", "config-reloader", MOST);
        assert!(set.stacked && set.name == "config-reloader");
        assert!(set.em * script.width("config-reloader") <= 2.0 + 1e-5);
        assert!(set.em <= 1.0 / TWO + 1e-6);
    }

    #[test]
    fn a_name_too_long_for_its_plate_is_cut_and_keeps_letters_one_can_read() {
        let script = script();
        let set = lettering(&script, 1.0, 0.5, "POD", "api-4q5zgcpc5-n8v7m-with-a-very-long-tail", MOST);
        assert!(set.name.ends_with('…') && set.name.starts_with("api-"), "{}", set.name);
        assert!((set.em - LEAST * 0.5).abs() < 1e-6, "letters stay at the least size: {}", set.em);
        assert!(set.em * script.width(&set.name) <= 1.0 + 1e-5);
    }

    #[test]
    fn the_writing_stays_on_its_plate() {
        let script = script();
        let board = Board { corner: Vec3::new(2.0, 1.0, 0.0), right: Vec3::X, up: Vec3::Y, wide: 3.0, tall: 0.5 };
        let inks = Inks {
            name: [1.0; 4],
            chip: [0.5; 4],
            kind: [0.0; 4],
            backing: None,
            centred: false,
            most: MOST,
            bare: false,
        };
        for (kind, name) in
            [("POD", "web-1"), ("CONTAINER", "config-reloader"), ("POD", "api-4q5zgcpc5-n8v7m-and-more-and-more")]
        {
            let mut frame = Frame::default();
            letter(&mut frame, &script, &board, kind, name, &inks);
            assert!(frame.labels.len() > kind.len(), "{name}: a chip, the kind and the name");
            assert!(frame.labels[0].round >= 0.0, "the chip is drawn before what is written on it");
            let ink: Vec<_> = frame.labels.iter().filter(|label| label.round < 0.0).collect();
            let middle = |label: &&diorama_render::Label| label.corner[0] + label.wide / 2.0;
            assert!(
                ink.iter().all(|label| middle(label) > 2.0 && middle(label) < 5.0),
                "{name}: letters run off the plate"
            );
            let height = |label: &&diorama_render::Label| label.corner[1] + label.tall / 2.0;
            assert!(
                ink.iter().all(|label| height(label) > 1.0 && height(label) < 1.5),
                "{name}: letters above or below"
            );
        }
        let mut frame = Frame::default();
        let hung = Inks { backing: Some([0.0, 0.0, 0.0, 0.7]), centred: true, ..inks };
        letter(&mut frame, &script, &board, "SERVICE", "api", &hung);
        let (backing, chip) = (frame.labels[0], frame.labels[1]);
        assert!(backing.wide > chip.wide && backing.corner[0] < chip.corner[0], "the backing lies behind and around");
        let (left, right) = (backing.corner[0] - 2.0, 5.0 - backing.corner[0] - backing.wide);
        assert!((left - right).abs() < 1e-4, "and is centred on the board: {left} and {right}");
    }
}
