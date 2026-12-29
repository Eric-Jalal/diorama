use diorama_model::{Tally, calendar, clock, length, moment, utc};

#[test]
fn a_moment_is_written_as_its_day_and_its_time() {
    assert_eq!(utc(0), "1970-01-01 00:00:00");
    assert_eq!(utc(1_798_545_602_118), "2026-12-29 12:00:02");
    assert_eq!(utc(951_782_400_000), "2000-02-29 00:00:00", "a leap day of a year that ends a century");
    assert_eq!(utc(1_709_251_199_999), "2024-02-29 23:59:59");
    assert_eq!(utc(4_107_542_400_000), "2100-03-01 00:00:00", "2100 has no leap day");
    assert_eq!(utc(-1000), "1969-12-31 23:59:59", "before 1970 too");
    assert_eq!(clock(1_798_545_602_118), "12:00:02");
    assert_eq!(calendar(1_798_545_602_118), [2026, 12, 29, 12, 0, 2]);
}

#[test]
fn a_moment_is_read_as_it_is_usually_written() {
    assert_eq!(moment("2026-12-29T12:00:02.118Z"), Some(1_798_545_602_118));
    assert_eq!(moment("2026-12-29T12:00:02Z"), Some(1_798_545_602_000));
    assert_eq!(moment("2026-12-29 12:00"), Some(1_798_545_600_000), "a space, no seconds, no zone: UTC");
    assert_eq!(moment("2026-12-29T14:00:02.118+02:00"), Some(1_798_545_602_118), "an offset is taken off");
    assert_eq!(moment("2026-12-29T06:30:02.118-05:30"), Some(1_798_545_602_118));
    assert_eq!(moment("1969-12-31T23:59:59Z"), Some(-1000));
    // Every day of four centuries, from 1770 to 2170, reads back as it was written.
    for day in -73_049..73_049 {
        let at = day * 86_400_000 + 45_296_000;
        assert_eq!(moment(&utc(at)), Some(at), "{}", utc(at));
    }
    assert_eq!(moment("2024-02-29T00:00:00Z"), Some(1_709_164_800_000), "a leap day is a day");
    let wrong = [
        "",
        "yesterday",
        "2026-12-29",
        "2026-13-01T00:00:00Z",
        "2026-12-29T25:00:00Z",
        "12:00:02",
        "2026-02-30T00:00:00Z",
        "2026-11-31T00:00:00Z",
        "2025-02-29T00:00:00Z",
    ];
    for wrong in wrong {
        assert_eq!(moment(wrong), None, "{wrong}");
    }
}

#[test]
fn a_length_of_time_is_read_with_its_unit() {
    assert_eq!(
        (length("90s"), length("15m"), length("2h"), length("1d")),
        (Some(90_000), Some(900_000), Some(7_200_000), Some(86_400_000))
    );
    for wrong in ["", "15", "m", "0m", "-5m", "1.5h", "2w"] {
        assert_eq!(length(wrong), None, "{wrong}");
    }
}

#[test]
fn a_tally_says_when_it_ends_and_what_there_was_in_all() {
    let tally = Tally {
        what: "lines".into(),
        from: 1_798_545_600_000,
        step: 15_000,
        steps: 3,
        of: vec![("a".into(), vec![0, 4, 1]), ("b".into(), vec![2, 0, 0])],
        ..Tally::default()
    };
    assert_eq!(tally.to(), 1_798_545_645_000);
    assert_eq!(tally.all(), [2, 4, 1]);
    // A source may be any program: what it says of itself is not believed past reason.
    let wild = Tally { from: i64::MAX - 5, step: i64::MAX, steps: u32::MAX, ..Tally::default() };
    assert_eq!((wild.to(), wild.len(), wild.all().len()), (i64::MAX, Tally::STEPS, Tally::STEPS));
    assert!(Tally::default().is_empty() && !wild.is_empty());
}
