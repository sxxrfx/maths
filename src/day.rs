//! Calendar days as a count, so that adding and comparing them is plain arithmetic.

use std::fmt;

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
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

/// Days since 1 January 1970.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(pub i64);

impl Day {
    /// Reads `YYYY-MM-DD`, refusing days that do not exist.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
            return None;
        }
        let parsed = Self::from_civil(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
        // A day such as 30 February lands on another date, so it does not print back the same.
        (parsed.to_string() == text).then_some(parsed)
    }

    // Both conversions follow Howard Hinnant's public domain "chrono-compatible" date algorithms.
    fn from_civil(year: i64, month: i64, day: i64) -> Self {
        let year = if month <= 2 { year - 1 } else { year };
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        Self(era * 146_097 + day_of_era - 719_468)
    }

    fn civil(self) -> (i64, usize, i64) {
        let days = self.0 + 719_468;
        let era = days.div_euclid(146_097);
        let day_of_era = days.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        (year, usize::try_from(month).unwrap_or(1), day)
    }

    /// 0 for Monday to 6 for Sunday.
    pub fn weekday(self) -> usize {
        usize::try_from((self.0 + 3).rem_euclid(7)).unwrap_or(0)
    }

    pub fn weekday_name(self) -> &'static str {
        WEEKDAYS[self.weekday()]
    }

    /// The Monday of its week.
    pub fn monday(self) -> Self {
        Self(self.0 - (self.0 + 3).rem_euclid(7))
    }

    /// `25 Dec`.
    pub fn short(self) -> String {
        let (_, month, day) = self.civil();
        format!("{day} {}", &MONTHS[month - 1][..3])
    }

    /// The week that starts on this day: `21 to 27 Dec`, `28 Dec to 3 Jan`.
    pub fn week(self) -> String {
        let last = Self(self.0 + 6);
        let ((_, month, day), (_, other, _)) = (self.civil(), last.civil());
        if month == other {
            format!("{day} to {}", last.short())
        } else {
            format!("{} to {}", self.short(), last.short())
        }
    }

    /// `Friday 25 December`.
    pub fn long(self) -> String {
        let (_, month, day) = self.civil();
        format!("{} {day} {}", self.weekday_name(), MONTHS[month - 1])
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.civil();
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

/// `1 h 15 min`, `52 min`.
pub fn duration(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_read_back_as_written() {
        for text in [
            "1970-01-01",
            "2000-02-29",
            "2026-12-25",
            "2027-01-01",
            "2100-02-28",
        ] {
            assert_eq!(Day::parse(text).unwrap().to_string(), text);
        }
        assert_eq!(Day::parse("1970-01-01"), Some(Day(0)));
        assert_eq!(
            Day::parse("2026-12-25").unwrap().long(),
            "Friday 25 December"
        );
    }

    #[test]
    fn a_week_is_named_by_its_ends() {
        let friday = Day::parse("2026-12-25").unwrap();
        assert_eq!(friday.monday().week(), "21 to 27 Dec");
        assert_eq!(friday.monday().monday(), friday.monday());
        assert_eq!(Day(friday.monday().0 + 7).week(), "28 Dec to 3 Jan");
    }

    #[test]
    fn days_that_do_not_exist_are_refused() {
        for text in [
            "2026-02-30",
            "2027-02-29",
            "2026-13-01",
            "2026-1-1",
            "today",
            "",
            "2026-12-25-1",
        ] {
            assert_eq!(Day::parse(text), None, "{text}");
        }
    }

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration(75), "1 h 15 min");
        assert_eq!(duration(60), "1 h");
        assert_eq!(duration(0), "0 min");
    }
}
