/// Builds a SQL predicate that selects rows whose UTC ISO-8601 `column` falls
/// inside the local calendar day range `?1`..`?2` (inclusive, `YYYY-MM-DD`).
///
/// `?1` and `?2` are local dates; the predicate converts the local midnights to
/// UTC and compares against the stored UTC timestamps.
pub(crate) fn local_day_range(column: &str) -> String {
    format!(
        "{column} >= strftime('%Y-%m-%dT%H:%M:%fZ', ?1 || ' 00:00:00', 'utc') \
         AND {column} < strftime('%Y-%m-%dT%H:%M:%fZ', ?2 || ' 00:00:00', '+1 day', 'utc')"
    )
}

pub(crate) fn validate_range(start: &str, end: &str) -> Result<(), crate::error::AppError> {
    fn ordinal(value: &str) -> Option<i64> {
        let bytes = value.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        if !bytes[..4].iter().all(u8::is_ascii_digit)
            || !bytes[5..7].iter().all(u8::is_ascii_digit)
            || !bytes[8..10].iter().all(u8::is_ascii_digit)
        {
            return None;
        }
        let year = value[0..4].parse::<i64>().ok()?;
        let month = value[5..7].parse::<i64>().ok()?;
        let day = value[8..10].parse::<i64>().ok()?;
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let month_days = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if year == 0
            || !(1..=12).contains(&month)
            || day < 1
            || day > month_days[(month - 1) as usize]
        {
            return None;
        }
        let adjusted_year = year - i64::from(month <= 2);
        let era = adjusted_year / 400;
        let year_of_era = adjusted_year - era * 400;
        let adjusted_month = month + if month > 2 { -3 } else { 9 };
        let day_of_year = (153 * adjusted_month + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        Some(era * 146_097 + day_of_era)
    }

    match (ordinal(start), ordinal(end)) {
        (Some(first), Some(last)) if first <= last && last - first <= 3660 => Ok(()),
        _ => Err(crate::error::AppError::validation(
            "Date range must contain valid local dates and span no more than ten years.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::validate_range;

    #[test]
    fn validates_leap_days_and_year_boundaries() {
        assert!(validate_range("2024-02-29", "2024-03-01").is_ok());
        assert!(validate_range("2023-02-29", "2023-03-01").is_err());
        assert!(validate_range("2026-12-31", "2027-01-01").is_ok());
        assert!(validate_range("2027-01-01", "2026-12-31").is_err());
        assert!(validate_range("2020-01-01", "2031-01-01").is_err());
    }

    #[test]
    fn local_day_predicate_uses_inclusive_start_and_exclusive_next_midnight() {
        let connection = rusqlite::Connection::open_in_memory().expect("sqlite opens");
        connection
            .execute("CREATE TABLE events(created_at TEXT NOT NULL)", [])
            .unwrap();
        let bounds: (String, String) = connection
            .query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', '2024-02-29 00:00:00', 'utc'),
                    strftime('%Y-%m-%dT%H:%M:%fZ', '2024-03-01 00:00:00', 'utc')",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("local UTC boundaries");
        let previous: String = connection
            .query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, '-1 second')",
                [&bounds.0],
                |row| row.get(0),
            )
            .unwrap();
        let before_end: String = connection
            .query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, '-1 second')",
                [&bounds.1],
                |row| row.get(0),
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO events VALUES (?1), (?2), (?3)",
                rusqlite::params![previous, bounds.0, before_end],
            )
            .unwrap();
        let predicate = super::local_day_range("created_at");
        let count: i64 = connection
            .query_row(
                &format!("SELECT COUNT(*) FROM events WHERE {predicate}"),
                ["2024-02-29", "2024-02-29"],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 2);
    }
}
