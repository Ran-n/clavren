// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:51.850061
//+ Revised: 	2026/11/22 00:10:51.850061
// -----------------------------------------------------------------------------

//! The names of a release's files: one definition, used by the signer, the release command and
//! (through a test that reads them) the update scripts.

/// The only target Clavren is released for: 64-bit Raspberry Pi OS.
pub const TARGET: &str = "aarch64-linux";

/// The version of this checkout; assets are signed as this version and no other.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The bundle a release carries, `clavren-<version>-aarch64-linux.tar.gz`. Installed servers look
/// for exactly this name.
pub fn bundle_name(version: &str) -> String {
    format!("clavren-{version}-{TARGET}.tar.gz")
}

/// The BLAKE3 checksum file next to an asset.
pub fn checksum_name(asset: &str) -> String {
    format!("{asset}.b3")
}

/// The minisign signature file next to an asset.
pub fn signature_name(asset: &str) -> String {
    format!("{asset}.minisig")
}

/// Whether a file name belongs to a release of `version`: `clavren-<version>-…`.
pub fn belongs_to(asset: &str, version: &str) -> bool {
    asset.strip_prefix("clavren-").and_then(|rest| rest.strip_prefix(version)).is_some_and(|rest| rest.starts_with('-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_name_carries_the_version_and_target() {
        assert_eq!(bundle_name("0.8.0"), "clavren-0.8.0-aarch64-linux.tar.gz");
        assert_eq!(checksum_name("a.tar.gz"), "a.tar.gz.b3");
        assert_eq!(signature_name("a.tar.gz"), "a.tar.gz.minisig");
    }

    #[test]
    fn only_names_of_that_exact_version_belong_to_it() {
        assert!(belongs_to("clavren-0.8.0-aarch64-linux.tar.gz", "0.8.0"));
        assert!(!belongs_to("clavren-0.8.01-aarch64-linux.tar.gz", "0.8.0"));
        assert!(!belongs_to("clavren-0.7.0-aarch64-linux.tar.gz", "0.8.0"));
        assert!(!belongs_to("other-0.8.0-aarch64-linux.tar.gz", "0.8.0"));
        assert!(!belongs_to("clavren-0.8.0", "0.8.0"));
    }
}
