//! `maths`: the single interface to the study tracker's store.
//!
//! Agent threads write through it, the menu bar app reads through it, and
//! `progress.md` is regenerated from it after every change.

mod app;
mod block;
mod calendar;
mod commands;
mod courses;
mod dashboard;
mod days;
mod db;
mod detail;
mod edit;
mod export;
mod model;
mod plan;
mod resources;
mod rules;
mod setup;

use anyhow::Result;
use clap::{Parser, Subcommand};
use serde_json::json;

use commands::{
    ExerciseCommand, LogArgs, Output, ScheduleCommand, SkillCommand, SubjectCommand, TestCommand,
    UnitCommand, VideoCommand,
};

#[derive(Debug, Parser)]
#[command(name = "maths", version, about)]
struct Cli {
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Today's blocks, what is up next, upcoming tests and weekly totals.
    #[command(visible_alias = "today")]
    Dashboard {
        /// Add every unit, exercise, skill, video and past test (JSON only).
        #[arg(long)]
        full: bool,
    },
    /// A month of study days, sessions and deadlines.
    Calendar {
        /// YYYY-MM. Defaults to the current month.
        #[arg(long)]
        month: Option<String>,
    },
    /// Record a finished study block.
    Log(LogArgs),
    /// Delete a session logged by mistake.
    Unlog { id: i64 },
    /// List, change or delete logged sessions.
    #[command(subcommand)]
    Session(edit::SessionCommand),
    /// The menu bar app's settings and the page it shows.
    #[command(subcommand)]
    App(app::AppCommand),
    /// Subjects being studied.
    #[command(subcommand)]
    Subject(SubjectCommand),
    /// Chapters and sections of a subject's book.
    #[command(subcommand)]
    Unit(UnitCommand),
    /// Assigned exercises and how each went.
    #[command(subcommand)]
    Exercise(ExerciseCommand),
    /// Lecture videos queued per subject.
    #[command(subcommand)]
    Video(VideoCommand),
    /// Upcoming tests and their results.
    #[command(subcommand)]
    Test(TestCommand),
    /// Tutor skill levels, 0 to 5.
    #[command(subcommand)]
    Skill(SkillCommand),
    /// The weekly template of days and blocks.
    #[command(subcommand)]
    Schedule(ScheduleCommand),
    /// Skip a day, study on a free day, or move a day's blocks.
    #[command(subcommand)]
    Day(days::DayCommand),
    /// Push back a block that cannot be done: its course and every later one move a block along.
    #[command(subcommand)]
    Block(block::BlockCommand),
    /// Rules for scheduling tests and making up missed days.
    #[command(subcommand)]
    Rules(rules::RulesCommand),
    /// The whole curriculum, including courses not started yet.
    #[command(subcommand)]
    Course(courses::CourseCommand),
    /// Books, lectures and notes per course, and whether a copy of each is on this Mac.
    #[command(subcommand)]
    Resource(resources::ResourceCommand),
    /// Open the day's tutor thread, videos and books, each filling its own desktop.
    Setup(setup::SetupArgs),
    /// Rewrite progress.md from the store.
    Export,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let conn = db::open()?;
    let today = db::today()?;

    let output = match cli.command {
        Command::Dashboard { full } => {
            let dash = dashboard::build(&conn, today)?;
            let mut json = serde_json::to_value(&dash)?;
            if full {
                json["detail"] = serde_json::to_value(detail::build(&conn)?)?;
            }
            Output {
                text: dash.to_text(),
                json,
            }
        }
        Command::Calendar { month } => {
            let month = month
                .as_deref()
                .map(calendar::parse_month)
                .transpose()?
                .unwrap_or(today);
            let calendar = calendar::build(&conn, month, today)?;
            Output {
                text: calendar.to_text(),
                json: serde_json::to_value(&calendar)?,
            }
        }
        Command::Export => {
            export::write(&conn, today)?;
            Output {
                text: "wrote progress.md".to_owned(),
                json: json!({ "written": "progress.md" }),
            }
        }
        command => {
            let reads_only = command.reads_only();
            let output = run(&conn, command, today)?;
            if !reads_only {
                // The change is already saved; a stale progress.md is not worth failing over.
                if let Err(error) = export::write(&conn, today) {
                    eprintln!("warning: progress.md not updated: {error:#}");
                }
            }
            output
        }
    };

    if cli.json {
        println!("{}", serde_json::to_string_pretty(&output.json)?);
    } else {
        println!("{}", output.text.trim_end());
    }
    Ok(())
}

fn run(conn: &rusqlite::Connection, command: Command, today: chrono::NaiveDate) -> Result<Output> {
    match command {
        Command::Log(args) => commands::log(conn, args, today),
        Command::Unlog { id } => commands::unlog(conn, id),
        Command::Session(command) => edit::session(conn, command),
        Command::App(command) => app::run(conn, command),
        Command::Subject(command) => commands::subject(conn, command),
        Command::Unit(command) => commands::unit(conn, command, today),
        Command::Exercise(command) => commands::exercise(conn, command, today),
        Command::Video(command) => commands::video(conn, command, today),
        Command::Test(command) => commands::test(conn, command, today),
        Command::Skill(command) => commands::skill(conn, command, today),
        Command::Schedule(command) => commands::schedule(conn, command, today),
        Command::Day(command) => days::run(conn, command, today),
        Command::Block(command) => block::run(conn, command, today),
        Command::Rules(command) => rules::run(conn, command),
        Command::Course(command) => courses::run(conn, command),
        Command::Resource(command) => resources::run(conn, command),
        Command::Setup(args) => setup::run(conn, &args, today),
        Command::Dashboard { .. } | Command::Calendar { .. } | Command::Export => {
            unreachable!("read-only views are handled before dispatch")
        }
    }
}

impl Command {
    /// True for commands that leave the store untouched.
    fn reads_only(&self) -> bool {
        matches!(
            self,
            Command::Dashboard { .. }
                | Command::Calendar { .. }
                | Command::Export
                | Command::Setup(_)
                | Command::Session(edit::SessionCommand::List { .. })
                | Command::App(app::AppCommand::Show)
                | Command::Subject(SubjectCommand::List)
                | Command::Unit(UnitCommand::List { .. })
                | Command::Exercise(ExerciseCommand::List { .. })
                | Command::Video(VideoCommand::List { .. })
                | Command::Test(TestCommand::List { .. })
                | Command::Skill(SkillCommand::List { .. })
                | Command::Schedule(ScheduleCommand::Show)
                | Command::Day(days::DayCommand::List)
                | Command::Block(block::BlockCommand::List)
                | Command::Rules(rules::RulesCommand::Show)
                | Command::Course(courses::CourseCommand::List)
                | Command::Resource(
                    resources::ResourceCommand::List { .. } | resources::ResourceCommand::Check
                )
        )
    }
}
