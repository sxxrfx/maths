import Foundation
import UserNotifications

/// One macOS notification to post: when, and what it says.
struct PlannedReminder: Equatable {
    var id: String
    var title: String
    var body: String
    /// `YYYY-MM-DD` of the day it fires on, at the reminder time.
    var day: String
}

/// Posts macOS notifications for study days and deadlines.
final class Reminders: NSObject, UNUserNotificationCenterDelegate {
    static let shared = Reminders()

    /// Notification Center needs an app bundle; the bare binary used for snapshots has none.
    static var available: Bool { Bundle.main.bundleIdentifier != nil }

    /// macOS keeps at most 64 pending notifications for an app.
    private static let limit = 60
    static let daysAhead = 14

    weak var store: Store?
    private var scheduled: [PlannedReminder] = []
    private var scheduledTime = -1

    func start(store: Store) {
        guard Self.available else { return }
        self.store = store
        UNUserNotificationCenter.current().delegate = self
        refresh()
    }

    /// Asks macOS for permission. `done` gets false when the user or the system says no.
    func requestPermission(_ done: @escaping (Bool) -> Void) {
        guard Self.available else { return done(false) }
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { granted, _ in
            DispatchQueue.main.async { done(granted) }
        }
    }

    /// How many notifications are waiting and when the next one fires.
    func pending(_ done: @escaping (Int, Date?) -> Void) {
        guard Self.available else { return done(0, nil) }
        UNUserNotificationCenter.current().getPendingNotificationRequests { requests in
            let next = requests.compactMap { ($0.trigger as? UNCalendarNotificationTrigger)?.nextTriggerDate() }.min()
            DispatchQueue.main.async { done(requests.count, next) }
        }
    }

    /// Replaces what is pending with what the store and the settings now call for.
    func refresh() {
        guard Self.available, let store else { return }
        let prefs = Preferences.shared
        let planned = prefs.notify
            ? Self.plan(dashboard: store.dashboard, month: store.thisMonth, ahead: store.monthAhead, prefs: prefs) : []
        if prefs.notify { askIfNeeded() }
        guard planned != scheduled || prefs.notifyTime != scheduledTime else { return report() }
        scheduled = planned
        scheduledTime = prefs.notifyTime
        let center = UNUserNotificationCenter.current()
        center.removeAllPendingNotificationRequests()
        for reminder in planned {
            guard let date = Days.date(reminder.day) else { continue }
            var when = Calendar.current.dateComponents([.year, .month, .day], from: date)
            when.hour = prefs.notifyTime / 60
            when.minute = prefs.notifyTime % 60
            let content = UNMutableNotificationContent()
            content.title = reminder.title
            content.body = reminder.body
            content.sound = .default
            center.add(UNNotificationRequest(
                identifier: reminder.id, content: content,
                trigger: UNCalendarNotificationTrigger(dateMatching: when, repeats: false)))
        }
        Diagnostics.log("reminders scheduled \(planned.count)")
        report()
    }

    private var asked = false

    /// Turning notifications on from the command line skips the settings window, so macOS is asked here too.
    private func askIfNeeded() {
        guard !asked else { return }
        asked = true
        let center = UNUserNotificationCenter.current()
        center.getNotificationSettings { settings in
            guard settings.authorizationStatus == .notDetermined else { return }
            center.requestAuthorization(options: [.alert, .sound]) { _, _ in
                DispatchQueue.main.async {
                    // What was added before the answer was dropped by macOS.
                    self.scheduled = []
                    self.scheduledTime = -1
                    self.refresh()
                    self.report()
                }
            }
        }
    }

    /// Leaves a line that `maths app show` prints: how many reminders wait, or why none do.
    private func report() {
        let center = UNUserNotificationCenter.current()
        center.getNotificationSettings { settings in
            center.getPendingNotificationRequests { requests in
                let text: String
                if !Preferences.shared.notify {
                    text = "off"
                } else {
                    switch settings.authorizationStatus {
                    case .denied: text = "not allowed: turn them on for MathsBar in System Settings, Notifications"
                    case .notDetermined: text = "waiting for you to answer the macOS prompt"
                    default:
                        let next = requests.compactMap { ($0.trigger as? UNCalendarNotificationTrigger)?.nextTriggerDate() }.min()
                        let formatter = DateFormatter()
                        formatter.locale = Locale(identifier: "en_GB")
                        formatter.dateFormat = "EEE d MMM HH:mm"
                        text = "\(requests.count) scheduled" + (next.map { ", next \(formatter.string(from: $0))" } ?? "")
                    }
                }
                UserDefaults.standard.set(text, forKey: "remindersStatus")
            }
        }
    }

    /// "Proofs & Logic (2 blocks), Linear Algebra": each subject once, in the day's order.
    static func subjects(_ names: [String]) -> String {
        var order: [String] = []
        var count: [String: Int] = [:]
        for name in names {
            if count[name] == nil { order.append(name) }
            count[name, default: 0] += 1
        }
        return order.map { (count[$0] ?? 1) > 1 ? "\($0) (\(count[$0] ?? 1) blocks)" : $0 }.joined(separator: ", ")
    }

    /// The notifications for the next two weeks: one per study day, and each deadline ahead and on the day.
    static func plan(
        dashboard: Dashboard?, month: MonthCalendar?, ahead: MonthCalendar? = nil, prefs: Preferences
    ) -> [PlannedReminder] {
        guard let dashboard, let today = Days.date(dashboard.date) else { return [] }
        let calendar = Calendar.current
        let minutesNow = calendar.component(.hour, from: Date()) * 60 + calendar.component(.minute, from: Date())
        func day(_ offset: Int, from text: String) -> String? {
            Days.date(text).flatMap { calendar.date(byAdding: .day, value: offset, to: $0) }.map(Days.text)
        }
        let last = calendar.date(byAdding: .day, value: daysAhead, to: today).map(Days.text) ?? dashboard.date
        /// Today's reminder is dropped once its time has gone by.
        func fires(_ date: String) -> Bool {
            date <= last && (date > dashboard.date || (date == dashboard.date && prefs.notifyTime > minutesNow))
        }
        var reminders: [PlannedReminder] = []

        if prefs.notifyStudy {
            // Both months show the days around their edges, so a day can come twice.
            var seen = Set<String>()
            let days = ((month?.days ?? []) + (ahead?.days ?? [])).filter { seen.insert($0.date).inserted }
            for item in days where fires(item.date) {
                let open = item.planned.filter { planned in !item.sessions.contains { $0.block == planned.block } }
                guard !open.isEmpty, item.change?.kind != "skip" else { continue }
                reminders.append(PlannedReminder(
                    id: "study \(item.date)",
                    title: "\(open.count) block\(open.count == 1 ? "" : "s") to study today",
                    body: subjects(open.map { $0.subjectName ?? "Review" }), day: item.date))
            }
        }

        func deadline(id: String, dueOn: String, what: String, detail: String) {
            if fires(dueOn) {
                reminders.append(PlannedReminder(id: "\(id) due", title: "\(what) today", body: detail, day: dueOn))
            }
            if prefs.remindAhead > 0, let early = day(-prefs.remindAhead, from: dueOn), fires(early) {
                reminders.append(PlannedReminder(
                    id: "\(id) ahead", title: "\(what) in \(prefs.remindAhead) day\(prefs.remindAhead == 1 ? "" : "s")",
                    body: detail, day: early))
            }
        }
        if prefs.remindTests {
            for test in dashboard.tests {
                guard let due = test.dueOn else { continue }
                deadline(id: "test \(test.id)", dueOn: due, what: "Test", detail: test.title)
            }
        }
        if prefs.remindHomework {
            for item in dashboard.homework {
                deadline(
                    id: "homework \(item.id)", dueOn: item.dueOn, what: "Homework due",
                    detail: "\(item.subjectName) \(item.unitLabel), \(item.open) exercise\(item.open == 1 ? "" : "s") left")
            }
        }
        return Array(reminders.sorted { ($0.day, $0.id) < ($1.day, $1.id) }.prefix(limit))
    }

    /// Shows the banner even while the panel is open.
    func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .sound])
    }
}
