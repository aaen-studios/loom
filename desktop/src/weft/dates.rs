//! A date, a time, a date and time or a month as the desktop shows it in a field, and
//! as the person types it there (docs/weft-ir.md, "Fields"). The value stays ISO
//! (`2026-12-19`, `14:30`, `2026-12-19T14:30`, `2026-12`); this only says it in words,
//! reads words typed back, and lays out the picker's month.

use chrono::{Datelike, Duration, NaiveDate, NaiveTime};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// An ISO date.
pub fn day(iso: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(iso.get(..10)?, "%Y-%m-%d").ok()
}

/// An ISO time, with or without its seconds.
pub fn time(iso: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(iso, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(iso, "%H:%M:%S"))
        .ok()
}

/// An ISO month: its year and month.
pub fn month(iso: &str) -> Option<(i32, u32)> {
    let (y, m) = iso.split_once('-')?;
    let (y, m) = (y.parse::<i32>().ok()?, m.parse::<u32>().ok()?);
    (y > 0 && (1..=12).contains(&m) && iso.len() == 7).then_some((y, m))
}

/// A month's name.
pub fn month_name(m: u32) -> &'static str {
    MONTHS[(m.clamp(1, 12) - 1) as usize]
}

/// A day in words: "Sat 19 Dec", with its year when it isn't this one.
fn day_words(d: NaiveDate, today: NaiveDate) -> String {
    if d.year() == today.year() {
        d.format("%a %-d %b").to_string()
    } else {
        d.format("%a %-d %b %Y").to_string()
    }
}

/// What a field of `kind` shows for its ISO value: "Sat 19 Dec", "15:30",
/// "Sat 19 Dec, 15:30" or "December 2026". A value that isn't ISO shows as it is.
pub fn words(kind: &str, iso: &str, today: NaiveDate) -> String {
    let shown = match kind {
        "date" => day(iso).map(|d| day_words(d, today)),
        "time" => time(iso).map(|t| t.format("%H:%M").to_string()),
        "datetime" => iso.split_once('T').and_then(|(d, t)| {
            Some(format!(
                "{}, {}",
                day_words(day(d)?, today),
                time(t)?.format("%H:%M")
            ))
        }),
        "month" => month(iso).map(|(y, m)| format!("{} {y}", month_name(m))),
        _ => None,
    };
    shown.unwrap_or_else(|| iso.to_string())
}

/// What a date range's field shows: "Sat 19 Dec – Tue 22 Dec".
pub fn span_words(from: &str, to: &str, today: NaiveDate) -> String {
    match (from.is_empty(), to.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("{} –", words("date", from, today)),
        _ => format!(
            "{} – {}",
            words("date", from, today),
            words("date", to, today)
        ),
    }
}

/// A month by its name or the start of it ("dec", "December"), or its number.
fn month_of(word: &str) -> Option<u32> {
    if let Ok(n) = word.parse::<u32>() {
        return (1..=12).contains(&n).then_some(n);
    }
    let w = word.to_lowercase();
    if w.len() < 3 {
        return None;
    }
    MONTHS
        .iter()
        .position(|m| m.to_lowercase().starts_with(&w))
        .map(|i| i as u32 + 1)
}

/// Words typed in a date's field, as the ISO date they say: ISO, "19.12.2026",
/// "19/12", "19 Dec", "Sat 19 Dec 2026" or "December 19". A day with no year is in
/// this one.
fn read_day(typed: &str, today: NaiveDate) -> Option<NaiveDate> {
    let t = typed.trim();
    if let Some(d) = day(t).filter(|_| t.len() == 10) {
        return Some(d);
    }
    let parts: Vec<&str> = t
        .split(|c: char| c.is_whitespace() || c == '.' || c == '/' || c == ',' || c == '-')
        .filter(|p| !p.is_empty())
        // A weekday's name says nothing the date doesn't.
        .filter(|p| p.parse::<u32>().is_ok() || month_of(p).is_some())
        .collect();
    let (d, m, y) = match parts.as_slice() {
        [a, b] => match (a.parse::<u32>(), b.parse::<u32>()) {
            (Ok(d), _) => (d, month_of(b)?, today.year()),
            (Err(_), Ok(d)) => (d, month_of(a)?, today.year()),
            _ => return None,
        },
        [a, b, c] => {
            let y = c.parse::<i32>().ok()?;
            match a.parse::<u32>() {
                Ok(d) => (d, month_of(b)?, y),
                Err(_) => (b.parse::<u32>().ok()?, month_of(a)?, y),
            }
        }
        _ => return None,
    };
    let y = if y < 100 { 2000 + y } else { y };
    NaiveDate::from_ymd_opt(y, m, d)
}

/// Words typed in a time's field: "15:30", "15.30", "1530" or "9".
fn read_time(typed: &str) -> Option<NaiveTime> {
    let t = typed.trim().replace('.', ":");
    if let Some(time) = time(&t) {
        return Some(time);
    }
    let digits: String = t.chars().filter(char::is_ascii_digit).collect();
    if digits.len() != t.len() {
        return None;
    }
    match digits.len() {
        1 | 2 => NaiveTime::from_hms_opt(digits.parse().ok()?, 0, 0),
        3 | 4 => {
            let (h, m) = digits.split_at(digits.len() - 2);
            NaiveTime::from_hms_opt(h.parse().ok()?, m.parse().ok()?, 0)
        }
        _ => None,
    }
}

/// Words typed in a field of `kind`, as the ISO value they say, or none when they
/// don't say one (the instance then says what's wrong with them).
pub fn read(kind: &str, typed: &str, today: NaiveDate) -> Option<String> {
    let t = typed.trim();
    match kind {
        "date" => read_day(t, today).map(|d| d.format("%Y-%m-%d").to_string()),
        "time" => read_time(t).map(|t| t.format("%H:%M").to_string()),
        "datetime" => {
            // ISO's `T` only after an ISO day: "Tue 22 Dec, 15:00" has one in its words.
            let iso = t.len() > 10 && t.as_bytes()[10] == b'T';
            let (d, at) = if iso { t.split_at(10) } else { ("", "") };
            let (d, at) = if iso {
                (d, &at[1..])
            } else {
                t.rsplit_once(',').or_else(|| t.rsplit_once(' '))?
            };
            let (d, at) = (read_day(d, today)?, read_time(at)?);
            Some(format!("{}T{}", d.format("%Y-%m-%d"), at.format("%H:%M")))
        }
        "month" => {
            if month(t).is_some() {
                return Some(t.to_string());
            }
            let parts: Vec<&str> = t
                .split(|c: char| c.is_whitespace() || c == '.' || c == '/' || c == '-')
                .filter(|p| !p.is_empty())
                .collect();
            let (m, y) = match parts.as_slice() {
                [m] => (month_of(m)?, today.year()),
                [m, y] => (month_of(m)?, y.parse::<i32>().ok()?),
                _ => return None,
            };
            Some(format!("{y:04}-{m:02}"))
        }
        _ => None,
    }
}

/// Words typed in a date range's field: its two days, by "–", " - " or " to ".
pub fn read_span(typed: &str, today: NaiveDate) -> Option<(String, String)> {
    let t = typed.trim();
    let (a, b) = t
        .split_once('–')
        .or_else(|| t.split_once(" - "))
        .or_else(|| t.split_once(" to "))?;
    let (from, to) = (read("date", a, today)?, read("date", b, today)?);
    Some((from, to))
}

/// The 42 days a month's grid shows, six weeks from the Monday on or before its 1st.
pub fn grid(year: i32, month: u32) -> Vec<NaiveDate> {
    let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let start = first - Duration::days(first.weekday().num_days_from_monday() as i64);
    (0..42).map(|i| start + Duration::days(i)).collect()
}

/// The month before or after (`by`) one.
pub fn shift(year: i32, month: u32, by: i32) -> (i32, u32) {
    let n = year * 12 + month as i32 - 1 + by;
    (n.div_euclid(12), n.rem_euclid(12) as u32 + 1)
}

/// Whether day `d` can be picked, between `min` and `max` (ISO, or empty) and on the
/// field's `step` in days, counted from `min`, or from 1970-01-01.
pub fn allowed(d: NaiveDate, min: &str, max: &str, step: f64) -> bool {
    let lo = day(min);
    if lo.is_some_and(|lo| d < lo) || day(max).is_some_and(|hi| d > hi) {
        return false;
    }
    let step = step.round() as i64;
    if step <= 1 {
        return true;
    }
    let base = lo.unwrap_or(NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or_default());
    (d - base).num_days().rem_euclid(step) == 0
}

/// The hours and minutes a time's picker offers at its `step` in seconds: every
/// hour, and the minutes the step lands on (every minute where it doesn't say).
pub fn clock(step: f64) -> (Vec<u32>, Vec<u32>) {
    let step = if step > 1.0 { step.round() as u32 } else { 60 };
    let hours: Vec<u32> = if step >= 3600 && step % 3600 == 0 {
        (0..24).step_by((step / 3600) as usize).collect()
    } else {
        (0..24).collect()
    };
    let minutes: Vec<u32> = if step >= 3600 {
        vec![0]
    } else {
        (0..60).step_by((step / 60).max(1) as usize).collect()
    };
    (hours, minutes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 3).unwrap()
    }

    #[test]
    fn says_each_kind_in_words() {
        let t = today();
        assert_eq!(words("date", "2026-12-19", t), "Sat 19 Dec");
        assert_eq!(words("date", "2027-01-02", t), "Sat 2 Jan 2027");
        assert_eq!(words("time", "15:30", t), "15:30");
        assert_eq!(
            words("datetime", "2026-12-19T15:00", t),
            "Sat 19 Dec, 15:00"
        );
        assert_eq!(words("month", "2026-12", t), "December 2026");
        assert_eq!(
            span_words("2026-12-19", "2026-12-22", t),
            "Sat 19 Dec – Tue 22 Dec"
        );
        // Not ISO: as it is.
        assert_eq!(words("date", "soon", t), "soon");
    }

    #[test]
    fn reads_what_was_typed_back() {
        let t = today();
        for typed in [
            "2026-12-19",
            "19.12.2026",
            "19/12/26",
            "19 Dec",
            "Sat 19 Dec",
            "December 19 2026",
            "19.12",
        ] {
            assert_eq!(
                read("date", typed, t).as_deref(),
                Some("2026-12-19"),
                "{typed}"
            );
        }
        assert_eq!(read("date", "31 Feb", t), None);
        assert_eq!(read("date", "soon", t), None);
        assert_eq!(read("time", "15.30", t).as_deref(), Some("15:30"));
        assert_eq!(read("time", "930", t).as_deref(), Some("09:30"));
        assert_eq!(read("time", "25:00", t), None);
        assert_eq!(
            read("datetime", "Sat 19 Dec, 15:00", t).as_deref(),
            Some("2026-12-19T15:00")
        );
        // A Tuesday's words have a T, which isn't ISO's.
        assert_eq!(
            read("datetime", "Tue 22 Dec, 16:00", t).as_deref(),
            Some("2026-12-22T16:00")
        );
        assert_eq!(
            read("datetime", "2026-12-22T16:00", t).as_deref(),
            Some("2026-12-22T16:00")
        );
        assert_eq!(read("month", "Dec 2026", t).as_deref(), Some("2026-12"));
        assert_eq!(read("month", "2026-12", t).as_deref(), Some("2026-12"));
        assert_eq!(
            read_span("Sat 19 Dec – Tue 22 Dec", t),
            Some(("2026-12-19".into(), "2026-12-22".into()))
        );
    }

    #[test]
    fn lays_a_month_out_from_monday() {
        let g = grid(2026, 12);
        assert_eq!(g.len(), 42);
        // 1 December 2026 is a Tuesday: the grid starts on Monday 30 November.
        assert_eq!(g[0], NaiveDate::from_ymd_opt(2026, 11, 30).unwrap());
        assert_eq!(shift(2026, 12, 1), (2027, 1));
        assert_eq!(shift(2026, 1, -1), (2025, 12));
    }

    #[test]
    fn picks_only_what_the_field_allows() {
        let d = |s: &str| day(s).unwrap();
        assert!(!allowed(d("2026-12-01"), "2026-12-03", "", 1.0));
        assert!(allowed(d("2026-12-03"), "2026-12-03", "2026-12-31", 1.0));
        assert!(!allowed(d("2027-01-01"), "", "2026-12-31", 1.0));
        // Every seventh day from the least.
        assert!(allowed(d("2026-12-10"), "2026-12-03", "", 7.0));
        assert!(!allowed(d("2026-12-11"), "2026-12-03", "", 7.0));
        assert_eq!(clock(900.0).1, vec![0, 15, 30, 45]);
        assert_eq!(clock(0.0).1.len(), 60);
        assert_eq!(clock(7200.0).0.len(), 12);
    }
}
