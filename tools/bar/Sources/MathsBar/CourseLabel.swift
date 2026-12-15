import Foundation

/// Shortens a citation's course note to the course's code, name and term.
///
/// The catalogue keeps how each book was found after the course name, e.g. `MATH 373 Algebraic
/// Number Theory, S19, listed course text ("available online"); … (Yale "Recent Textbooks"
/// spreadsheet …)`. Lists show `MATH 373 Algebraic Number Theory, S19`; the full note stays in
/// the tooltip.
enum CourseLabel {
    private static let season =
        #"\b(?:Fall|Spring|Autumn|Winter|Summer|Michaelmas|Hilary|Trinity|Lent|HS|FS)(?:\s+(?:term|semester|quarter))?(?:\s+\d{4}(?:[-/]\d{2,4})?)?\b"#
    /// A season, a year (`2019`, `2024-25`), or Yale's term codes (`S07, F07`). Years inside ETH
    /// numbers such as `401-2003-00L` don't count.
    private static let term = regex(
        season
            + #"|(?<![-\d.])\b(?:19|20)\d{2}(?![-\d])(?:/\d{2,4})?\b"#
            + #"|(?<![-\d.])\b(?:19|20)\d{2}-\d{2}(?![\d-])"#
            + #"|\b[SFW]\d{2}(?:(?:,| and|-)\s*[SFW]\d{2})*\b"#)
    private static let seasonOnly = regex(season)
    /// Where the note turns from the course to how the book is used.
    private static let notes = regex(
        #"(?:;|: the\b|, (?:the|a|an|one|first|second|third|listed|course|instructor|recommended|required|suggested|term not stated|all semesters|with|as referenced|current|Dr|PhD|qualifying|literature|main text|graduate|undergraduate|first-year|archived|archive|lecture|lectures|taught|headed|homework|[A-Z]\.(?: ?[A-Z]\.)* [A-Z][a-z]+)\b)"#)
    private static let sections = regex(#", [Ss]ections? \d+(?:(?:,| and) \d+)*"#)
    /// A year right after `MATH` is a course number (MATH 2010), not a term.
    private static let number = regex(#"(?:MATH|Math|MAT|Course|course|No\.)\s*$"#)

    static func short(_ note: String) -> String {
        let note = sections.stringByReplacingMatches(in: note, range: whole(note), withTemplate: "")
        let text = withoutParentheses(note)
        var head = text
        var when = ""
        let found = term.matches(in: text, range: whole(text)).lazy
            .compactMap { Range($0.range, in: text) }
            .first { range in
                let before = String(text[..<range.lowerBound])
                return number.firstMatch(in: before, range: whole(before)) == nil
            }
        if let found {
            head = String(text[..<found.lowerBound])
            when = String(text[found])
        } else if let open = note.firstIndex(of: "(") {
            // `MATH 228 (Fall 2008; …)`: the term is in the first aside.
            let aside = String(note[note.index(after: open)...].prefix { $0 != "(" && $0 != ")" })
            if let match = seasonOnly.firstMatch(in: aside, range: whole(aside)), let range = Range(match.range, in: aside) {
                when = String(aside[range])
            }
        }
        if let cut = notes.firstMatch(in: head, range: whole(head)), let range = Range(cut.range, in: head) {
            head = String(head[..<range.lowerBound])
        }
        head = head.trimmingCharacters(in: CharacterSet(charactersIn: " ,;:"))
        if head.isEmpty { return when.isEmpty ? note : when }
        return when.isEmpty ? head : "\(head), \(when)"
    }

    /// Drops every `( … )` aside, nested ones too, and the spaces they leave.
    private static func withoutParentheses(_ text: String) -> String {
        var kept = ""
        var depth = 0
        for character in text {
            if character == "(" { depth += 1; continue }
            if character == ")", depth > 0 { depth -= 1; continue }
            if depth == 0 { kept.append(character) }
        }
        kept = kept.replacingOccurrences(of: #"\s{2,}"#, with: " ", options: .regularExpression)
        kept = kept.replacingOccurrences(of: #"\s+([,;:])"#, with: "$1", options: .regularExpression)
        return kept.trimmingCharacters(in: .whitespaces)
    }

    private static func regex(_ pattern: String) -> NSRegularExpression {
        // The patterns are fixed, so a bad one fails on the first launch, not for some notes.
        try! NSRegularExpression(pattern: pattern)
    }

    private static func whole(_ text: String) -> NSRange { NSRange(text.startIndex..., in: text) }
}
