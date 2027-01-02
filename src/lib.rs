//! What to study next, and the record of what was done. The command line and the menu bar
//! app both work through [`command::run`].

pub mod about;
pub mod ahead;
pub mod args;
pub mod books;
pub mod colours;
pub mod command;
pub mod day;
pub mod edit;
pub mod import;
pub mod launch;
pub mod page;
pub mod pictures;
pub mod plan;
pub mod record;
pub mod shelf;
pub mod socket;
pub mod store;
pub mod today;

#[cfg(test)]
#[path = "../tests/core/mod.rs"]
mod tests;
