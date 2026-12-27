use time::{
    OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339, macros::format_description,
};

pub(super) fn parse_posted_at(value: &str) -> Result<OffsetDateTime, time::error::Parse> {
    OffsetDateTime::parse(value, &Rfc3339)
}

pub(super) fn format_posted_at(value: OffsetDateTime) -> String {
    let value = value.to_offset(UtcOffset::UTC);
    let seconds = value
        .format(format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]"
        ))
        .expect("a timestamp has a date and time");
    // Keep the existing SQLite timestamp format and its 0, 3, 6 or 9 fractional digits.
    match value.nanosecond() {
        0 => format!("{seconds}+00:00"),
        ns if ns % 1_000_000 == 0 => format!("{seconds}.{:03}+00:00", ns / 1_000_000),
        ns if ns % 1_000 == 0 => format!("{seconds}.{:06}+00:00", ns / 1_000),
        ns => format!("{seconds}.{ns:09}+00:00"),
    }
}

pub(super) fn format_export_time(value: OffsetDateTime) -> String {
    value
        .to_offset(UtcOffset::UTC)
        .format(format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
        ))
        .expect("an export timestamp has a date and time")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac02_ac15_historical_timestamp_encodings_are_preserved() {
        for value in [
            "2026-07-17T08:00:00+00:00",
            "2026-07-17T08:00:00.125+00:00",
            "2026-07-17T08:00:00.125013+00:00",
            "2026-07-17T08:00:00.125013009+00:00",
        ] {
            assert_eq!(format_posted_at(parse_posted_at(value).unwrap()), value);
        }
        let prior = parse_posted_at("2026-07-17T13:45:00.125013009+05:45").unwrap();
        assert_eq!(format_export_time(prior), "2026-07-17T08:00:00.125Z");
        assert_eq!(
            parse_posted_at("2026-07-17T08:00:00Z")
                .unwrap()
                .nanosecond(),
            0
        );
    }
}
