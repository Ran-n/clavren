// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:54.103978
//+ Revised: 	2026/11/22 00:10:54.103978
// -----------------------------------------------------------------------------

//! `cargo xtask release`: the steps that build, check and pack a release, each a pure function
//! over its inputs so tests can run it without a cross toolchain. The task in `src/release_task.rs`
//! gathers the inputs (git, the file system, the build) and calls these in order.

pub mod archive;
pub mod build;
pub mod notes;
pub mod preflight;
pub mod scan;
