// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/02 14:53:29.968620
//+ Revised: 	2026/11/22 00:10:42.344335
// -----------------------------------------------------------------------------

//! The Clavren server. Configuration comes from `CLAVREN_*` environment variables (see
//! `docs/development.md`); it runs until SIGTERM or Ctrl+C. `--version` (or `-V`) prints the version
//! and nothing is read or started.

use std::process::ExitCode;

use clavren::config::Config;
use clavren::logging;
use clavren::startup::{Server, shutdown_signal};
use clavren::version::{self, SERVER_USAGE, ServerArgs};

/// What a command line `clavren` doesn't understand exits with.
const USAGE_ERROR: u8 = 2;

fn main() -> ExitCode {
    match version::parse_server_args(std::env::args().skip(1)) {
        ServerArgs::Run => {}
        ServerArgs::Version => {
            println!("{}", version::version_line());
            return ExitCode::SUCCESS;
        }
        ServerArgs::Unknown(argument) => {
            eprintln!("clavren: {argument:?} isn't an option; {SERVER_USAGE}");
            return ExitCode::from(USAGE_ERROR);
        }
    }
    // Logging comes first, so every later failure is logged; if it can't start, stderr is all
    // there is.
    if let Err(error) = logging::init(&logging::filter_from_env()) {
        eprintln!("clavren: {error}");
        return ExitCode::FAILURE;
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!(target: "clavren::startup", "{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let config = Config::from_env().map_err(|error| error.to_string())?;
    let runtime = tokio::runtime::Runtime::new().map_err(|error| format!("could not start the runtime: {error}"))?;
    runtime.block_on(async {
        let server = Server::prepare(&config).await.map_err(|error| error.to_string())?;
        server.serve(shutdown_signal()).await.map_err(|error| error.to_string())
    })
}
