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

    /// The first day of its month.
    pub fn first(self) -> Self {
        let (.., day) = self.civil();
        Self(self.0 - day + 1)
    }

    /// The first day of the month `months` later, or earlier if it is less than nothing.
    pub fn month(self, months: i64) -> Self {
        let (year, month, _) = self.civil();
        let month = year * 12 + month as i64 - 1 + months;
        Self::from_civil(month.div_euclid(12), month.rem_euclid(12) + 1, 1)
    }

    /// `25`.
    pub fn number(self) -> i64 {
        self.civil().2
    }

    /// `December 2026`.
    pub fn month_name(self) -> String {
        let (year, month, _) = self.civil();
        format!("{} {year}", MONTHS[month - 1])
    }

    /// Whether its date alone could be taken for another year's.
    fn far(self, today: Self) -> bool {
        (self.0 - today.0).abs() > 180
    }

    /// How it is called from another day: `today`, `tomorrow`, `Friday` within a week, or its date,
    /// with the year when that is far away.
    pub fn near(self, today: Self) -> String {
        match self.0 - today.0 {
            0 => "Today".into(),
            1 => "Tomorrow".into(),
            -1 => "Yesterday".into(),
            2..=6 => self.weekday_name().into(),
            _ if self.far(today) => format!("{} {}", self.short(), self.civil().0),
            _ => format!("{} {}", &self.weekday_name()[..3], self.short()),
        }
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
    pub fn week(self, today: Self) -> String {
        let last = Self(self.0 + 6);
        let ((_, month, day), (year, other, _)) = (self.civil(), last.civil());
        let mut week = if month == other {
            format!("{day} to {}", last.short())
        } else {
            format!("{} to {}", self.short(), last.short())
        };
        if last.far(today) {
            week += &format!(" {year}");
        }
        week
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
        assert_eq!(friday.monday().week(friday), "21 to 27 Dec");
        assert_eq!(friday.monday().monday(), friday.monday());
        assert_eq!(Day(friday.monday().0 + 7).week(friday), "28 Dec to 3 Jan");
    }

    #[test]
    fn months_go_on_over_the_end_of_a_year() {
        let friday = Day::parse("2026-12-25").unwrap();
        assert_eq!(friday.first().to_string(), "2026-12-01");
        assert_eq!(friday.month(0), friday.first());
        assert_eq!(friday.month(1).to_string(), "2027-01-01");
        assert_eq!(friday.month(-12).to_string(), "2025-12-01");
        assert_eq!(friday.month(2).month_name(), "February 2027");
        assert_eq!(friday.number(), 25);
    }

    #[test]
    fn a_day_close_by_goes_by_its_name() {
        let friday = Day::parse("2026-12-25").unwrap();
        let names = [-1, 0, 1, 3, 7].map(|later| Day(friday.0 + later).near(friday));
        assert_eq!(
            names,
            ["Yesterday", "Today", "Tomorrow", "Monday", "Fri 1 Jan"]
        );
        // Years of study: a date alone could be any year's.
        let names = [-180, -181, 400].map(|later| Day(friday.0 + later).near(friday));
        assert_eq!(names, ["Sun 28 Jun", "27 Jun 2026", "29 Jan 2028"]);
        let week = Day(friday.monday().0 - 7 * 52).week(friday);
        assert_eq!(week, "22 to 28 Dec 2025");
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
