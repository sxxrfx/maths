import Foundation

/// Mirrors `maths dashboard --full --json`. Decoded with snake_case conversion.
struct Dashboard: Decodable, Equatable {
    var date: String
    var weekday: String
    var blocks: [Block]
    /// Set when today was skipped, added or moved.
    var change: DayChange?
    /// Today's blocks pushed back, whose courses moved to the next block.
    var pushed: [Int]?
    /// Where easing in stands, while it still limits the plan.
    var ramp: Ramp?
    var nextStudyDay: String?
    /// The first day from today on with nothing planned.
    var nextFreeDay: String?
    /// Recent study days with blocks left unfinished, oldest first.
    var missed: [MissedDay]
    var rules: Rules
    var subjects: [SubjectProgress]
    var videos: [VideoItem]
    var tests: [TestItem]
    var homework: [HomeworkItem]
    var week: Week
    var streakDays: Int
    /// The day of the first logged session. Study days before it are not missed.
    var startedOn: String?
    var detail: Detail?
    /// Books and files that are needed and not here.
    var resources: [ResourceProblem]?
}

/// Every course's books and lectures, and what is missing.
struct Library: Decodable, Equatable {
    var folder: String
    /// Files put here are filed by `maths resource scan`.
    var inbox: String
    var summary: Summary
    var problems: [ResourceProblem]
    var courses: [CourseResources]

    struct Summary: Decodable, Equatable {
        var chosen: Int
        var have: Int
        var online: Int
        var missing: Int
        var soon: Int
    }
}

struct ResourceProblem: Decodable, Equatable, Identifiable {
    var courseId: String
    var courseTitle: String
    var resourceId: Int?
    /// `missing` (needed now) or `soon` (the course is up next).
    var level: String
    var what: String
    var text: String

    var id: String { "\(courseId) \(what) \(resourceId ?? 0)" }
}

struct CourseResources: Decodable, Equatable, Identifiable {
    var id: String
    var title: String
    var phase: Int
    var phaseTitle: String
    var strand: String
    /// `now`, `next`, `later` or `done`.
    var status: String
    var subjectId: String?
    var folder: String
    var resources: [Resource]
    /// Only for a course being studied.
    var checks: [ResourceCheck]
}

struct Resource: Decodable, Equatable, Identifiable {
    var id: Int
    /// `book`, `video`, `notes` or `other`.
    var kind: String
    var author: String
    var title: String
    var edition: String
    /// `gentle`, `standard` or `demanding`.
    var level: String?
    /// `main`, `alternative`, `problems` or `reference`.
    var use: String
    var why: String
    var url: String?
    var file: String?
    /// `have`, `online`, `lost` or `none`.
    var state: String
    var chosen: Bool
    /// The book the course's plan follows.
    var plan: Bool
    /// `missing` or `soon`.
    var warning: String?
    var usedAt: [Citation]

    var name: String { author.isEmpty ? title : "\(author), \(title)" }
    var isBook: Bool { kind == "book" }
}

/// A department that assigns a book.
struct Citation: Decodable, Equatable, Identifiable {
    var university: String
    var course: String
    var url: String

    var id: String { university }
    /// The course's code, name and term; `course` goes on to say how the book was found.
    var label: String { CourseLabel.short(course) }
}

/// One thing a course being studied should have.
struct ResourceCheck: Decodable, Equatable, Identifiable {
    var what: String
    var ok: Bool
    /// `warn` blocks studying, `note` only makes it less convenient.
    var level: String
    var text: String

    var id: String { what }
}

/// Easing in: one block a day the first week, one more each week until every block is back.
struct Ramp: Decodable, Equatable {
    /// The Monday it started.
    var from: String
    /// The week it is in, from 1; 0 before it starts.
    var week: Int
    /// Weeks until every block is back.
    var weeks: Int
    /// The Monday every block is back.
    var fullFrom: String
}

/// A day that departs from the weekly plan: `skip` or `extra`.
struct DayChange: Decodable, Equatable {
    var kind: String
    /// For a move: where the blocks went (on a skip) or came from (on an extra day).
    var otherDay: String?
    var note: String
}

struct MissedDay: Decodable, Equatable, Identifiable {
    var date: String
    var weekday: String
    var planned: Int
    var done: Int
    var id: String { date }
}

/// Mirrors `maths rules show --json`.
struct Rules: Decodable, Equatable {
    /// Study-free days between finishing a chapter and its test.
    var testGap: Int
    /// A review test after every this many chapters; 0 is none.
    var reviewEvery: Int
    /// Days a test stays open after its date before it counts as overdue.
    var testWindow: Int
    var autoTests: Bool
    /// How many days back an unfinished day is still offered for making up.
    var missedDays: Int
}

/// Mirrors `maths course list --json`.
struct Course: Decodable, Equatable, Identifiable {
    var id: String
    var title: String
    var phase: Int
    var phaseTitle: String
    var strand: String
    var harvard: String
    var book: String
    var note: String
    var subjectId: String?
    /// `now`, `next`, `later` or `done`.
    var status: String
    var unitsDone: Int
    var unitsTotal: Int
}

struct Block: Decodable, Equatable, Identifiable {
    var block: Int
    var kind: String
    var subjectId: String?
    var subjectName: String?
    var done: Bool
    var minutesLogged: Int
    var reading: UnitRef?
    var exercisesOpen: Int
    /// Exercises assigned for the section being read, and how many are not yet attempted.
    var unitExercises: Int
    var unitExercisesLeft: Int
    var unitExercisesDue: String?
    /// One watched today, else the section's video, else the next in the queue.
    var video: VideoItem?
    var videoWatched: Bool
    var id: Int { block }
}

struct UnitRef: Decodable, Equatable {
    var label: String
    var title: String
    /// Ticked as read, though its exercises may still be open.
    var read: Bool
}

struct SubjectProgress: Decodable, Equatable, Identifiable {
    var id: String
    var name: String
    var book: String
    var coverUrl: String?
    var role: String
    var unitsDone: Int
    var unitsTotal: Int
    var currentUnit: UnitRef?
    var exercisesTotal: Int
    var exercisesUnaided: Int
    var exercisesHint: Int
    var exercisesUnsolved: Int
    var exercisesOpen: Int
    var skillLevel: Double?
    var minutesTotal: Int
    var minutesWeek: Int
}

struct VideoItem: Decodable, Equatable, Identifiable {
    var id: Int
    var subjectId: String
    var subjectName: String
    var title: String
    var url: String
    var minutes: Int?
    var thumbnailUrl: String?
    /// The section it belongs to, when it is tied to one.
    var unitLabel: String?
}

struct TestItem: Decodable, Equatable, Identifiable {
    var id: Int
    var subjectId: String?
    var subjectName: String?
    var title: String
    var kind: String
    var dueOn: String?
    var daysLeft: Int?
    /// The chapter it covers, when a rule scheduled or dated it.
    var chapter: String?
    /// True when a rule added it.
    var auto: Bool
    /// The last day it can be taken before it counts as overdue.
    var openUntil: String?
    /// `undated`, `scheduled`, `open` or `overdue`.
    var state: String
}

struct HomeworkItem: Decodable, Equatable, Identifiable {
    var subjectId: String
    var subjectName: String
    var unitLabel: String
    var unitTitle: String
    var dueOn: String
    var daysLeft: Int?
    var open: Int
    var total: Int
    var id: String { "\(subjectId) \(unitLabel) \(dueOn)" }
}

struct Week: Decodable, Equatable {
    var minutes: Int
    var targetMinutes: Int
    var blocksDone: Int
    var blocksPlanned: Int
    var days: [WeekDay]
}

struct WeekDay: Decodable, Equatable, Identifiable {
    var day: String
    var date: String
    var minutes: Int
    var planned: Bool
    var today: Bool
    /// `skip` or `extra` when the day departs from the weekly plan.
    var change: String?
    var id: String { date }
}

struct Detail: Decodable, Equatable {
    var subjects: [SubjectDetail]
    var pastTests: [PastTest]
}

struct SubjectDetail: Decodable, Equatable, Identifiable {
    var id: String
    var units: [UnitDetail]
    var skills: [SkillLevel]
    var videos: [VideoDetail]
}

struct UnitDetail: Decodable, Equatable, Identifiable {
    var label: String
    var title: String
    var chapter: String
    var status: String
    var doneOn: String?
    var read: Bool
    var exercises: [ExerciseDetail]
    var id: String { label }

    /// The deadline shared by the unit's exercises, if any has one.
    var dueOn: String? { exercises.compactMap(\.dueOn).min() }
}

struct ExerciseDetail: Decodable, Equatable, Identifiable {
    var label: String
    var difficulty: String
    var status: String
    var dueOn: String?
    var id: String { label }
}

struct SkillLevel: Decodable, Equatable, Identifiable {
    var name: String
    var level: Int
    var id: String { name }
}

struct VideoDetail: Decodable, Equatable, Identifiable {
    var id: Int
    var title: String
    var url: String
    var minutes: Int?
    var status: String
    var unitLabel: String?
    var thumbnailUrl: String?
}

struct PastTest: Decodable, Equatable, Identifiable {
    var id: Int
    var subjectId: String?
    var title: String
    var kind: String
    var status: String
    var score: String?
    var takenOn: String?
}

/// Mirrors `maths calendar --json`.
struct MonthCalendar: Decodable, Equatable {
    var month: String
    var title: String
    var days: [CalendarDay]
}

struct CalendarDay: Decodable, Equatable, Identifiable {
    var date: String
    var day: Int
    var inMonth: Bool
    var today: Bool
    var minutes: Int
    var planned: [PlannedBlock]
    var change: DayChange?
    /// Blocks pushed back, whose courses moved to the next block.
    var pushed: [Int]?
    var sessions: [SessionItem]
    var tests: [DayTest]
    var homework: [DayHomework]
    var id: String { date }
}

struct PlannedBlock: Decodable, Equatable, Identifiable {
    var block: Int
    var kind: String
    var subjectId: String?
    var subjectName: String?
    var id: Int { block }
}

struct SessionItem: Decodable, Equatable, Identifiable {
    var id: Int
    var subjectId: String?
    var subjectName: String?
    var kind: String
    var block: Int?
    var minutes: Int
    var note: String
}

struct DayTest: Decodable, Equatable, Identifiable {
    var id: Int
    var title: String
    var subjectId: String?
    var status: String
}

struct DayHomework: Decodable, Equatable, Identifiable {
    var subjectId: String
    var subjectName: String
    var unitLabel: String
    var open: Int
    var total: Int
    var id: String { "\(subjectId) \(unitLabel)" }

    var finished: Bool { open == 0 }
    /// `Calculus 1, 4 of 6 left`, or `Calculus 1, all 6 done`.
    var summary: String {
        finished ? "\(subjectName) \(unitLabel), all \(total) done" : "\(subjectName) \(unitLabel), \(open) of \(total) left"
    }
}

/// Mirrors `maths setup --json`.
struct SetupPlan: Decodable, Equatable {
    var day: String
    var weekday: String
    var isToday: Bool
    /// The subject whose tutor thread opens.
    var focus: String?
    var subjects: [SetupSubject]
    var prompt: String?
    var missing: [String]
    var steps: [SetupStep]
    /// desktops, left, right or none.
    var layout: String?
    /// How many desktops the main display has, when they can be read.
    var desktops: Int?
    /// The browser the videos and books open in.
    var browser: String?
    /// The Ardia profile they open in, and every profile Ardia has.
    var profile: String?
    var profiles: [String]?
}

struct SetupSubject: Decodable, Equatable, Identifiable {
    var id: String
    var name: String
    var book: String
    var unit: SetupUnit?
    var bookUrl: String?
    /// A book the browser cannot show, such as an EPUB: it opens in its own app.
    var bookApp: String?
    var thread: String?
    var videos: [SetupVideo]
    var done: Bool
}

struct SetupUnit: Decodable, Equatable {
    var label: String
    var title: String
    var page: Int?
}

struct SetupVideo: Decodable, Equatable, Identifiable {
    var id: Int
    var title: String
    var url: String
}

struct SetupStep: Decodable, Equatable {
    var step: String
    var ok: Bool
    var detail: String
}

/// Mirrors `maths schedule show --json`.
struct ScheduleSlot: Decodable, Equatable {
    var day: String
    var block: Int
    var kind: String
    var subjectId: String?
}

/// Mirrors `maths subject list --json`.
struct SubjectInfo: Decodable, Equatable, Identifiable {
    var id: String
    var name: String
    var book: String
    var status: String
    var bookFile: String?
    var thread: String?
    var units: Int
    var unitsWithPage: Int
}

/// Formats minutes as `3h 20m`, or `45m` under an hour.
func hours(_ minutes: Int) -> String {
    minutes < 60 ? "\(minutes)m" : String(format: "%dh %02dm", minutes / 60, minutes % 60)
}

/// Conversions between the store's `YYYY-MM-DD` strings and dates.
enum Days {
    private static let iso: DateFormatter = formatter("yyyy-MM-dd")
    private static let short: DateFormatter = formatter("EEE d MMM")
    private static let long: DateFormatter = formatter("EEEE d MMMM")
    private static let monthKey: DateFormatter = formatter("yyyy-MM")
    private static let dayAndMonth: DateFormatter = formatter("d MMMM")
    private static let weekdayLong: DateFormatter = formatter("EEEE")
    private static let weekdayBrief: DateFormatter = formatter("EEE")

    private static func formatter(_ format: String) -> DateFormatter {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_GB")
        formatter.dateFormat = format
        return formatter
    }

    static func date(_ text: String) -> Date? { iso.date(from: text) }
    static func text(_ date: Date) -> String { iso.string(from: date) }

    /// `Thu 17 Dec`.
    static func short(_ text: String) -> String { date(text).map(short.string(from:)) ?? text }

    /// `Thursday 17 December`.
    static func long(_ text: String) -> String { date(text).map(long.string(from:)) ?? text }

    /// `Thursday`.
    /// "15 December", for under a heading that already names the weekday.
    static func dayMonth(_ text: String) -> String { date(text).map(dayAndMonth.string(from:)) ?? text }

    static func weekday(_ text: String) -> String { date(text).map(weekdayLong.string(from:)) ?? text }

    /// `Thu`.
    static func weekdayShort(_ text: String) -> String { date(text).map(weekdayBrief.string(from:)) ?? text }

    /// The day `days` after the one `text` names.
    static func shift(_ text: String, by days: Int) -> String {
        guard let start = date(text), let moved = Calendar.current.date(byAdding: .day, value: days, to: start)
        else { return text }
        return self.text(moved)
    }

    /// The day of the month, `17`.
    static func dayNumber(_ text: String) -> String { String(Int(text.suffix(2)) ?? 0) }

    /// The `YYYY-MM` key `months` away from the one `month` names.
    static func month(_ month: String, shiftedBy months: Int) -> String {
        guard let start = monthKey.date(from: month),
              let moved = Calendar.current.date(byAdding: .month, value: months, to: start)
        else { return month }
        return monthKey.string(from: moved)
    }

    /// `today`, `tomorrow`, `in 3 days`, `2 days overdue`.
    static func relative(_ daysLeft: Int) -> String {
        switch daysLeft {
        case 0: "today"
        case 1: "tomorrow"
        case -1: "1 day overdue"
        case ..<0: "\(-daysLeft) days overdue"
        default: "in \(daysLeft) days"
        }
    }
}
