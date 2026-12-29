/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.474381
+ Revised: 	2026/12/29 12:42:59.323305
*/

//! `clavren-mcp` as Claude runs it: the real program over its standard input and output, asking the
//! real server over HTTP.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod changes;
mod connecting;
mod program;
mod server;
mod tools;
