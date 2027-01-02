//! What each course of the path is about and what it builds on, from the map the plan was made
//! with. What is particular to somebody's own course is its `note` in the record.

const COURSES: &str = include_str!("courses.txt");

/// A course's id, the ids of those it builds on, and what it is about.
fn all() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    COURSES.lines().filter_map(|line| {
        let (id, rest) = line.split_once(" | ")?;
        let (needs, words) = rest.split_once("| ")?;
        Some((id, needs.trim(), words))
    })
}

/// What a course is about.
pub fn words(course: &str) -> Option<&'static str> {
    all()
        .find(|(id, ..)| *id == course)
        .map(|(.., words)| words)
}

/// The courses it builds on.
pub fn needs(course: &str) -> Vec<&'static str> {
    let own = all().find(|(id, ..)| *id == course);
    own.map_or_else(Vec::new, |(_, needs, _)| needs.split_whitespace().collect())
}

/// The courses that build on it.
pub fn opens(course: &str) -> Vec<&'static str> {
    let on_it = |needs: &str| needs.split(' ').any(|id| id == course);
    let opens = all().filter(|(_, needs, _)| on_it(needs));
    opens.map(|(id, ..)| id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_leads_to_every_course() {
        assert_eq!(all().count(), COURSES.lines().count());
        let mut ready: Vec<&str> = Vec::new();
        for _ in all() {
            for (id, needs, words) in all() {
                assert!(words.ends_with('.'), "{id}");
                if !ready.contains(&id) && needs.split_whitespace().all(|id| ready.contains(&id)) {
                    ready.push(id);
                }
            }
        }
        assert_eq!(ready.len(), all().count());
        assert_eq!(needs("real-analysis"), ["calc", "proofs"]);
        assert!(opens("real-analysis").contains(&"topology"));
        assert_eq!(words("nothing"), None);
    }
}
