// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:54.024800
//+ Revised: 	2026/11/22 00:10:54.024800
// -----------------------------------------------------------------------------

//! The cross build: which target, and the flags that keep the build machine's folders out of the
//! binaries (panic messages name the source file of every dependency, which would otherwise
//! publish the home folder, and with it the account name).

/// The Raspberry Pi target, linked against glibc 2.31 so the binaries run on Raspberry Pi OS
/// Bookworm and newer.
pub const TARGET: &str = "aarch64-unknown-linux-gnu.2.31";

/// Where cargo puts the binaries for [`TARGET`] (without the glibc suffix).
pub const TARGET_FOLDER: &str = "aarch64-unknown-linux-gnu";

/// The binaries a bundle carries.
pub const BINARIES: [&str; 2] = ["clavren", "clavren-admin"];

/// `--remap-path-prefix` flags for the home `.cargo` and `.rustup` folders and the repository,
/// each in both slash forms (rustc records whichever one a path arrived in), for
/// `CARGO_ENCODED_RUSTFLAGS`: one flag per entry, so a folder with a space can't split a flag.
pub fn remap_flags(home: &str, repo: &str) -> Vec<String> {
    let folders =
        [(format!("{home}/.cargo"), "/cargo"), (format!("{home}/.rustup"), "/rustup"), (repo.to_string(), "/clavren")];
    let mut flags = Vec::new();
    for (folder, to) in folders {
        for form in slash_forms(&folder) {
            let flag = format!("--remap-path-prefix={form}={to}");
            if !flags.contains(&flag) {
                flags.push(flag);
            }
        }
    }
    flags
}

/// A path with backslashes and with forward slashes.
pub fn slash_forms(path: &str) -> [String; 2] {
    [path.replace('/', "\\"), path.replace('\\', "/")]
}

/// The flags as cargo reads `CARGO_ENCODED_RUSTFLAGS`: separated by the unit separator.
pub fn encoded(flags: &[String]) -> String {
    flags.join("\u{1f}")
}
