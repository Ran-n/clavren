// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:52.159962
//+ Revised: 	2026/11/22 00:10:52.159962
// -----------------------------------------------------------------------------

//! Release signatures for Clavren, in minisign's format (<https://jedisct1.github.io/minisign/>), so
//! anyone can check a download with `minisign -Vm <file> -P <key>`.
//!
//! The update scripts on a server check the same files with `openssl` before they download a
//! bundle (`deploy/clavren-release-verify.sh`); this crate writes them, checks them the same way,
//! and holds the release public keys both sides trust. See `docs/design-decisions.md`, "Signed
//! releases".

pub mod asset;
pub mod hashes;
pub mod hex;
pub mod keys;
pub mod minisign;
pub mod release;
pub mod secret;
