// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/03 13:04:41.397543
//+ Revised: 	2026/11/22 00:10:48.314926
// -----------------------------------------------------------------------------

//! Repository tasks, run as `cargo xtask <task>` (the aliases are in `.cargo/config.toml`).
//!
//! `dev` (also `cargo dev`): everything needed to try Clavren locally, in one command. It starts
//! the local database (`scripts/local-db.ps1`), builds the dashboard when its sources changed,
//! creates the first admin when there is none, then runs the server until Ctrl+C. A database it
//! started is stopped again on the way out; one that was already running is left alone.
//! Configuration comes from `.cargo/config.toml`, like any `cargo run`.
//!
//! `release`: builds, checks and packs the release bundle into `target/dist/` (see
//! `docs/development.md` § Building a release). `release-notes <version>`: prints that version's
//! section of `CHANGELOG.md`, the notes the release jobs put on the draft release.
//!
//! `check-links`: every relative link, image and anchor in the Markdown files resolves.
//! `check-changelog`: `CHANGELOG.md` keeps its format. Both run in `scripts/ci.sh`.

mod admin;
mod dashboard;
mod database;
mod docs_task;
mod git;
mod interrupt;
mod process;
mod release_task;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    tracing_subscriber::fmt().with_env_filter(EnvFilter::new("info")).with_target(false).init();
    if let Err(message) = interrupt::install() {
        tracing::error!(target: "xtask", "{message}");
        return ExitCode::FAILURE;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run_task(args.first().map_or("", String::as_str), args.get(1).map(String::as_str)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!(target: "xtask", "{message}");
            ExitCode::FAILURE
        }
    }
}

const TASKS: &str = "dev, release, release-notes, check-links, check-changelog";

fn run_task(task: &str, argument: Option<&str>) -> Result<(), String> {
    match task {
        "dev" => dev(&repository_root()),
        "release" => release_task::release(&repository_root()),
        "release-notes" => release_task::print_notes(&repository_root(), argument),
        "check-links" => docs_task::check_links(&repository_root()),
        "check-changelog" => docs_task::check_changelog(&repository_root()),
        _ => Err(format!("unknown task {task:?}; the tasks are: {TASKS}")),
    }
}

fn dev(root: &Path) -> Result<(), String> {
    let _database = database::LocalDatabase::ensure(root)?;
    dashboard::build_if_stale(&root.join("web/admin"))?;
    process::cargo_build(root)?;
    admin::create_first_if_none(root)?;
    tracing::info!(target: "xtask", "starting the server; stop it with Ctrl+C");
    process::cargo_run(root, "clavren", &[])
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}
