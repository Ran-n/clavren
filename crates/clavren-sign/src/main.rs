// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.237881
//+ Revised: 	2026/11/22 00:10:52.237881
// -----------------------------------------------------------------------------

//! `clavren-sign`: makes the release keys, signs release files and checks them. See
//! `docs/development.md`, "Building a release", for how a release is signed.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use clavren_sign::keys::{self, PublicKey};
use clavren_sign::{asset, release, secret};

#[derive(Debug, Parser)]
#[command(name = "clavren-sign", version, about = "Sign Clavren release files and check their signatures")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Make a new secret key in FILE (never over an existing one) and print its public key.
    Keygen { file: PathBuf },
    /// Print the public key of the secret key in FILE (`-`: standard input), in hex and in minisign's form.
    Public { secret: String },
    /// Write `<asset>.minisig` next to each asset, signed as this checkout's version.
    Sign {
        /// The secret key's file, or `-` to paste it or pipe it in.
        secret: String,
        #[arg(required = true)]
        assets: Vec<PathBuf>,
    },
    /// Check each asset's `.b3` and `.minisig` against the built-in release keys.
    Verify {
        #[arg(required = true)]
        assets: Vec<PathBuf>,
        /// Trust this public key (minisign's form) instead of the built-in ones.
        #[arg(long)]
        key: Option<String>,
    },
    /// Print the built-in release keys in minisign's form, signing key first.
    Keys,
}

fn main() -> ExitCode {
    let filter = tracing_subscriber::EnvFilter::try_from_env("CLAVREN_LOG").unwrap_or_else(|_| "info".into());
    tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).without_time().init();
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Keygen { file } => print_public(&secret::generate(&file).map_err(text)?),
        Command::Public { secret } => print_public(&secret::public_of(&secret::read(&secret).map_err(text)?)),
        Command::Sign { secret, assets } => sign(&secret, &assets),
        Command::Verify { assets, key } => verify(&assets, key.as_deref()),
        Command::Keys => {
            keys::built_in().map_err(text)?.iter().for_each(|key| println!("{}", key.to_minisign()));
            Ok(())
        }
    }
}

fn print_public(key: &PublicKey) -> Result<(), String> {
    println!("{}\n{}", key.to_hex(), key.to_minisign());
    Ok(())
}

fn sign(secret: &str, assets: &[PathBuf]) -> Result<(), String> {
    let key = secret::read(secret).map_err(text)?;
    for path in assets {
        release::sign(&key, path, asset::VERSION).map_err(text)?;
    }
    Ok(())
}

fn verify(assets: &[PathBuf], key: Option<&str>) -> Result<(), String> {
    let trusted = match key {
        Some(key) => vec![PublicKey::from_minisign(key).map_err(text)?],
        None => keys::built_in().map_err(text)?,
    };
    for path in assets {
        let signer = release::verify(path, asset::VERSION, &trusted).map_err(text)?;
        println!("{}: signed by {}", path.display(), signer.to_minisign());
    }
    Ok(())
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
