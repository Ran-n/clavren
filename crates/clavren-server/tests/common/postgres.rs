/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:50.622103
+ Revised: 	2026/12/28 14:23:38.764788
*/

//! The PostgreSQL client programs the backup tests run, as `deploy/clavren-backup.sh` and
//! `deploy/clavren-restore.sh` do, and the test cluster's database URLs.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A PostgreSQL client program: from `PATH`, or the newest Windows install.
pub fn pg_tool(name: &str) -> PathBuf {
    let on_path = Command::new(name).arg("--version").output().is_ok_and(|output| output.status.success());
    if on_path {
        return PathBuf::from(name);
    }
    let mut installed: Vec<PathBuf> = std::fs::read_dir(r"C:\Program Files\PostgreSQL")
        .into_iter()
        .flatten()
        .flatten()
        .map(|version| version.path().join("bin").join(format!("{name}.exe")))
        .filter(|path| path.exists())
        .collect();
    installed.sort();
    installed.pop().unwrap_or_else(|| panic!("{name} not found: put PostgreSQL's bin folder on PATH"))
}

/// Runs `program`, failing the test with its stderr when it fails; returns its stdout.
pub fn run(program: &Path, args: &[&str]) -> String {
    let output = Command::new(program).args(args).output().unwrap();
    assert!(output.status.success(), "{} failed: {}", program.display(), String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The URL of database `name` in the test cluster.
pub fn database_url(name: &str) -> String {
    let server = std::env::var("DATABASE_URL").unwrap();
    let (server, _) = server.rsplit_once('/').unwrap();
    format!("{server}/{name}")
}

/// Git's bash on Windows: plain `bash` there is WSL's, which has no PostgreSQL programs and fails
/// while it is starting.
pub fn bash() -> PathBuf {
    if !cfg!(windows) {
        return "bash".into();
    }
    let git = Command::new("git").arg("--exec-path").output().expect("git is installed");
    let folder = PathBuf::from(String::from_utf8(git.stdout).unwrap().trim());
    let mut candidates = folder.ancestors().map(|above| above.join("bin/bash.exe"));
    candidates.find(|bash| bash.is_file()).expect("Git for Windows has bash")
}
