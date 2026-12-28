/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.621126
+ Revised: 	2026/12/29 00:30:09.633116
*/

//! API tokens: what a program of the admin's, such as the MCP server, reads the admin API with.
//! Everything is under `/api/admin/tokens`.
//!
//! - [`manage`]: making one, with the password and an authenticator code; listing and revoking them.
//! - [`reader`]: who may read: a signed-in admin or a token. Only the endpoints that take a
//!   [`reader::Reader`] answer a token; every other one, and every change, needs a session.
//!
//! A token sees no personal data unless the admin allowed it when making it.

pub mod manage;
pub mod reader;
pub mod repository;
mod routes;

pub use routes::routes;
