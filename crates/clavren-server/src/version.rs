// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:50.306512
//+ Revised: 	2026/11/22 00:10:50.306512
// -----------------------------------------------------------------------------

//! What both binaries answer to `--version`: one name and one version, `Clavren 0.8.0`. The
//! updater reads the version as the last word of this line.

/// The version of this build, from the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn version_line() -> String {
    format!("Clavren {VERSION}")
}

/// What `clavren` was asked on its command line.
#[derive(Debug, PartialEq, Eq)]
pub enum ServerArgs {
    Run,
    Version,
    /// Anything else: the usage line goes to stderr and the exit code is 2.
    Unknown(String),
}

/// `clavren` takes no arguments but `--version` (or `-V`); its configuration is the environment.
pub fn parse_server_args(mut args: impl Iterator<Item = String>) -> ServerArgs {
    match (args.next(), args.next()) {
        (None, _) => ServerArgs::Run,
        (Some(first), None) if first == "--version" || first == "-V" => ServerArgs::Version,
        (Some(first), _) => ServerArgs::Unknown(first),
    }
}

pub const SERVER_USAGE: &str =
    "usage: clavren [--version]  (configured with CLAVREN_* variables; see docs/deployment.md)";

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> ServerArgs {
        parse_server_args(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn only_the_version_flag_is_understood() {
        assert_eq!(parse(&[]), ServerArgs::Run);
        assert_eq!(parse(&["--version"]), ServerArgs::Version);
        assert_eq!(parse(&["-V"]), ServerArgs::Version);
        assert_eq!(parse(&["--help"]), ServerArgs::Unknown("--help".into()));
        assert_eq!(parse(&["--version", "extra"]), ServerArgs::Unknown("--version".into()));
    }

    #[test]
    fn the_line_names_the_app_and_its_version() {
        assert_eq!(version_line(), format!("Clavren {}", env!("CARGO_PKG_VERSION")));
    }
}
