/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.358944
+ Revised: 	2026/12/29 12:42:58.484577
*/

//! `clavren-mcp`: an MCP server that lets Claude use a Clavren server, with an API token of its own.
//! Claude starts it without a command and talks to it over standard input and output; a person runs
//! `login` once before. What changes something needs a token made for it, and Claude Code asks the
//! user each time.
//!
//! - [`connection`]: the server's address and the token, kept protected by Windows.
//! - [`api`]: asking the server.
//! - [`asking`]: what every tool does around its own question.
//! - [`tools`]: the tools that read; [`inputs`] and [`outputs`] are their parameters and answers.
//! - [`changes`]: the tools that change something, or give a licence key out.
//! - [`keys`]: handing licence keys to the user without Claude seeing them.

mod api;
mod arguments;
mod asking;
mod changes;
mod commands;
mod connection;
mod inputs;
mod keys;
mod outputs;
mod tools;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use rmcp::ServiceExt;
use tracing_subscriber::EnvFilter;

/// Sets how much this program logs, to standard error: `error`, `warn`, `info` or `debug`.
const LOG_VAR: &str = "CLAVREN_MCP_LOG";

#[derive(Parser)]
#[command(
    version,
    about = "Lets Claude use a Clavren server. Without a command, serves Claude over standard input and output."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Connect to a Clavren server; asks for an API token made on its Account page
    Login {
        /// The server's address, such as https://licences.example.com
        address: String,
    },
    /// Say which server it is connected to, and whether the token still works
    Status,
    /// Forget the server and the token
    Logout,
}

fn main() -> ExitCode {
    start_logging();
    let result = match Cli::parse().command {
        None => serve(),
        Some(Command::Login { address }) => commands::login(&address),
        Some(Command::Status) => commands::status(),
        Some(Command::Logout) => commands::logout(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("clavren-mcp: {message}");
            ExitCode::FAILURE
        }
    }
}

/// To standard error: standard output carries the protocol. The protocol library stays at `warn`
/// whatever the level asked for, because below it it logs what the tools answer.
fn start_logging() {
    let level: tracing::Level =
        std::env::var(LOG_VAR).ok().and_then(|level| level.parse().ok()).unwrap_or(tracing::Level::INFO);
    let filter = EnvFilter::new(format!("warn,clavren_mcp={level}"));
    tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).with_ansi(false).init();
}

#[tokio::main]
async fn serve() -> Result<(), String> {
    let running = tools::Clavren.serve(rmcp::transport::stdio()).await.map_err(|error| error.to_string())?;
    running.waiting().await.map_err(|error| error.to_string())?;
    Ok(())
}
