//! Closed sets of values stored as lowercase text in the database.

use clap::ValueEnum;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Role {
    Main,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SubjectStatus {
    Active,
    Queued,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Difficulty {
    Routine,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ExerciseResult {
    /// Solved with no help; the only result that counts toward the 70% rule.
    Unaided,
    Hint,
    Unsolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TestKind {
    Diagnostic,
    Chapter,
    /// Cumulative: everything in the subject up to a chapter.
    Review,
    Tutor,
    Final,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TestOutcome {
    Passed,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SessionKind {
    Study,
    Tutor,
    Review,
}

/// The branch of mathematics a course belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Strand {
    Foundations,
    Algebra,
    Analysis,
    Geometry,
    NumberTheory,
    Probability,
    Logic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CourseStatus {
    Later,
    Next,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Day {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Day {
    pub const ALL: [Day; 7] = [
        Day::Mon,
        Day::Tue,
        Day::Wed,
        Day::Thu,
        Day::Fri,
        Day::Sat,
        Day::Sun,
    ];

    /// ISO weekday number, Monday = 1.
    pub fn number(self) -> u32 {
        self as u32 + 1
    }

    pub fn long_name(self) -> &'static str {
        match self {
            Day::Mon => "Monday",
            Day::Tue => "Tuesday",
            Day::Wed => "Wednesday",
            Day::Thu => "Thursday",
            Day::Fri => "Friday",
            Day::Sat => "Saturday",
            Day::Sun => "Sunday",
        }
    }

    pub fn short_name(self) -> &'static str {
        &self.long_name()[..3]
    }
}

impl From<chrono::Weekday> for Day {
    fn from(weekday: chrono::Weekday) -> Self {
        Day::ALL[weekday.num_days_from_monday() as usize]
    }
}

/// The lowercase name a value is stored and typed as.
pub fn name<T: ValueEnum>(value: T) -> String {
    value
        .to_possible_value()
        .expect("no enum variant here is skipped by clap")
        .get_name()
        .to_owned()
}
