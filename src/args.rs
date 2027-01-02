//! Splits a command's words into values and `--options`.

use crate::store::{Result, refuse};

/// Options that stand alone; every other `--option` takes the next word.
const FLAGS: [&str; 10] = [
    "finish", "passed", "failed", "again", "quiet", "replace", "light", "dark", "window", "undo",
];

/// Takes these options out of a command's words and says whether one was there. What follows
/// another option is its value, such as a note, and stays.
pub fn take_out(words: &mut Vec<String>, options: &[&str]) -> bool {
    let before = words.len();
    let mut kept = 0;
    let mut value = false;
    words.retain(|word| {
        if std::mem::take(&mut value) {
            return true;
        }
        if options.contains(&&**word) {
            return false;
        }
        kept += 1;
        // The first word is the command itself.
        let name = word.strip_prefix("--").filter(|_| kept > 1);
        value = name.is_some_and(|name| !FLAGS.contains(&name));
        true
    });
    words.len() < before
}

#[derive(Debug, Default)]
pub struct Args {
    values: std::collections::VecDeque<String>,
    options: Vec<(String, String)>,
}

impl Args {
    pub fn parse(words: &[String]) -> Result<Self> {
        let mut args = Self::default();
        let mut words = words.iter();
        while let Some(word) = words.next() {
            match word.strip_prefix("--") {
                Some(name) if FLAGS.contains(&name) => {
                    args.options.push((name.into(), String::new()))
                }
                Some(name) => match words.next() {
                    Some(value) => args.options.push((name.into(), value.clone())),
                    None => return refuse(format!("--{name} needs a value")),
                },
                None => args.values.push_back(word.clone()),
            }
        }
        Ok(args)
    }

    /// The next value, or a sentence saying what is missing.
    pub fn need(&mut self, what: &str) -> Result<String> {
        self.values
            .pop_front()
            .map_or_else(|| refuse(format!("Say {what}.")), Ok)
    }

    pub fn take(&mut self) -> Option<String> {
        self.values.pop_front()
    }

    pub fn rest(&mut self) -> Vec<String> {
        self.values.drain(..).collect()
    }

    pub fn option(&mut self, name: &str) -> Option<String> {
        let at = self.options.iter().position(|(option, _)| option == name)?;
        Some(self.options.remove(at).1)
    }

    pub fn flag(&mut self, name: &str) -> bool {
        self.option(name).is_some()
    }

    pub fn number(&mut self, name: &str) -> Result<Option<i64>> {
        self.option(name).map(|text| number(&text)).transpose()
    }

    /// Refuses whatever the command did not ask for, so a mistyped option is never ignored.
    pub fn finish(self) -> Result<()> {
        if let Some((name, _)) = self.options.first() {
            return refuse(format!("This command has no --{name}."));
        }
        match self.values.front() {
            Some(extra) => refuse(format!("Nothing here takes \"{extra}\".")),
            None => Ok(()),
        }
    }
}

pub fn number(text: &str) -> Result<i64> {
    text.parse()
        .or_else(|_| refuse(format!("{text} is not a whole number")))
}
