//! `rainmachine` — CLI for the RainMachine sprinkler controller REST API.

mod client;
mod commands;
mod config;
mod output;

use anyhow::Result;
use clap::{Parser, Subcommand};

use client::Client;
use config::Config;

#[derive(Parser)]
#[command(
    name = "rainmachine",
    version,
    about = "CLI for the RainMachine sprinkler controller"
)]
struct Cli {
    /// Output raw JSON instead of formatted tables.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List all zones (id, name, active, state).
    Zones,
    /// Zone operations: detail, start, stop.
    Zone {
        #[command(subcommand)]
        action: ZoneAction,
    },
    /// List all programs (id, name, active, next run, status).
    Programs,
    /// Program operations: detail, start, stop.
    Program {
        #[command(subcommand)]
        action: ProgramAction,
    },
    /// Show the current watering queue.
    Queue,
    /// Show watering log details (scheduled vs real duration per zone).
    Log {
        /// Number of days of history to fetch.
        #[arg(long, default_value_t = 7)]
        days: u32,
    },
    /// Show global and currently-active restrictions.
    Restrictions,
    /// Show weather mixer (forecast) data.
    Mixer,
    /// Show daily watering stats.
    Stats,
    /// Emergency stop: stop all zones and programs.
    StopAll,
}

#[derive(Subcommand)]
enum ZoneAction {
    /// Show details for a zone.
    Show { id: u32 },
    /// Start watering a zone for the given number of minutes.
    Start { id: u32, minutes: u32 },
    /// Stop a running zone.
    Stop { id: u32 },
}

#[derive(Subcommand)]
enum ProgramAction {
    /// Show details for a program (per-zone durations, frequency, adjustment).
    Show { id: u32 },
    /// Start a program now.
    Start { id: u32 },
    /// Stop a running program.
    Stop { id: u32 },
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let config = Config::load()?;
    let mut client = Client::new(config)?;
    let json = cli.json;

    match cli.command {
        Command::Zones => commands::zones(&mut client, json),
        Command::Zone { action } => match action {
            ZoneAction::Show { id } => commands::zone_detail(&mut client, id, json),
            ZoneAction::Start { id, minutes } => commands::zone_start(&mut client, id, minutes),
            ZoneAction::Stop { id } => commands::zone_stop(&mut client, id),
        },
        Command::Programs => commands::programs(&mut client, json),
        Command::Program { action } => match action {
            ProgramAction::Show { id } => commands::program_detail(&mut client, id, json),
            ProgramAction::Start { id } => commands::program_start(&mut client, id),
            ProgramAction::Stop { id } => commands::program_stop(&mut client, id),
        },
        Command::Queue => commands::queue(&mut client, json),
        Command::Log { days } => commands::log(&mut client, days, json),
        Command::Restrictions => commands::restrictions(&mut client, json),
        Command::Mixer => commands::mixer(&mut client, json),
        Command::Stats => commands::stats(&mut client, json),
        Command::StopAll => commands::stop_all(&mut client),
    }
}
