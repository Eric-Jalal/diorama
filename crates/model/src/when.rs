//! When things happened: a count through a stretch of time, and moments read and written.
//! Moments here are milliseconds since the beginning of 1970, in UTC.

use crate::Key;
use serde::{Deserialize, Serialize};

/// How much there was of something through a stretch of time: for each thing it was of, a
/// count for every step of the stretch. A source that knows when things happened says so
/// with one of these; each one it sends takes the place of the one before.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    /// What is counted, in a few words.
    pub what: String,
    /// When the first step begins.
    pub from: i64,
    /// How long a step is, in milliseconds, and how many there are.
    pub step: i64,
    pub steps: u32,
    /// For each thing, its count in each step.
    pub of: Vec<(Key, Vec<u32>)>,
    /// What was made of what was counted: for each thing that was found in it, as a fault is
    /// found among lines, how many times it was found in each step. These are counts of
    /// another kind and are not added to the others.
    #[serde(default)]
    pub found: Vec<(Key, Vec<u32>)>,
    /// The stretch itself, from a moment to another. The steps cover it: the first may begin
    /// before it and the last end after it.
    #[serde(default)]
    pub stretch: (i64, i64),
    /// Whether the stretch ends now and moves on with time.
    #[serde(default)]
    pub follows: bool,
    /// Whether all there was is counted. If not, there was at least this much.
    #[serde(default)]
    pub whole: bool,
    /// What else there is to say of it, in a line.
    #[serde(default)]
    pub note: String,
}

impl Tally {
    /// How many steps are taken of a tally at most: a source may be any program, and one that
    /// says it has more steps than a screen has points is not believed.
    pub const STEPS: usize = 4096;

    /// When the steps end.
    pub fn to(&self) -> i64 {
        self.from.saturating_add(self.step.saturating_mul(i64::from(self.steps)))
    }

    /// How many steps it has, as far as they are taken.
    pub fn len(&self) -> usize {
        (self.steps as usize).min(Tally::STEPS)
    }

    pub fn is_empty(&self) -> bool {
        self.steps == 0
    }

    /// The counts of every thing together, step by step.
    pub fn all(&self) -> Vec<u64> {
        let mut sum = vec![0u64; self.len()];
        for (_, counts) in &self.of {
            for (total, count) in sum.iter_mut().zip(counts) {
                *total += u64::from(*count);
            }
        }
        sum
    }
}

const DAY: i64 = 86_400_000;

/// The year, month and day of a day counted from the beginning of 1970.
fn date(day: i64) -> (i64, i64, i64) {
    let shifted = day + 719_468;
    let (era, of_era) = (shifted.div_euclid(146_097), shifted.rem_euclid(146_097));
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

/// The day, counted from the beginning of 1970, of a year, a month and a day.
fn day(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let (era, year_of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    era * 146_097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + of_year - 719_468
}

/// A moment as its year, month, day, hour, minute and second.
pub fn calendar(moment: i64) -> [i64; 6] {
    let (year, month, day) = date(moment.div_euclid(DAY));
    let second = moment.rem_euclid(DAY) / 1000;
    [year, month, day, second / 3600, second / 60 % 60, second % 60]
}

/// A moment as `2026-12-29 12:00:02`.
pub fn utc(moment: i64) -> String {
    let [year, month, day, hour, minute, second] = calendar(moment);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

/// The time of day of a moment, as `12:00:02`.
pub fn clock(moment: i64) -> String {
    let [.., hour, minute, second] = calendar(moment);
    format!("{hour:02}:{minute:02}:{second:02}")
}

/// Reads a moment written as `2026-12-29T12:00:02Z`: with `T` or a space, with or without
/// seconds and a fraction of them, and with `Z`, an offset as `+02:00`, or neither.
pub fn moment(text: &str) -> Option<i64> {
    let text = text.trim();
    let (day_text, time_text) = text.split_once(['T', 't', ' '])?;
    let mut parts = day_text.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, of_month) = (parts.next()??, parts.next()??, parts.next()??);
    // Where the time ends and the offset begins: at `Z`, or at the sign of an offset.
    let cut = time_text.find(['Z', 'z', '+', '-']).unwrap_or(time_text.len());
    let (time, zone) = time_text.split_at(cut);
    let mut parts = time.splitn(3, ':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next().map_or(Some(0.0), |part| part.parse().ok())?;
    let offset = match zone {
        "" | "Z" | "z" => 0,
        _ => {
            let (hours, minutes) = zone[1..].split_once(':')?;
            let minutes = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
            if zone.starts_with('-') { -minutes } else { minutes }
        }
    };
    // A day the month does not have is no day: the thirtieth of February is not the second
    // of March.
    let sound = (1..=12).contains(&month)
        && (1..=31).contains(&of_month)
        && date(day(year, month, of_month)) == (year, month, of_month)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0.0..61.0).contains(&seconds);
    sound.then(|| {
        day(year, month, of_month) * DAY + (hour * 60 + minute - offset) * 60_000 + (seconds * 1000.0).round() as i64
    })
}

/// Reads a length of time written as `90s`, `15m`, `2h` or `1d`, in milliseconds.
pub fn length(text: &str) -> Option<i64> {
    let text = text.trim();
    let unit = text.chars().last()?;
    let each = match unit {
        's' => 1000,
        'm' => 60_000,
        'h' => 3_600_000,
        'd' => DAY,
        _ => return None,
    };
    let count: i64 = text[..text.len() - 1].parse().ok()?;
    (count > 0).then(|| count.checked_mul(each)).flatten()
}
