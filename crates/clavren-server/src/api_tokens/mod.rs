/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.621126
+ Revised: 	2026/12/29 12:43:00.368499
*/

//! API tokens: what a program of the admin's, such as the MCP server, uses the admin API with.
//! Everything is under `/api/admin/tokens`.
//!
//! - [`manage`]: making one, with the password and an authenticator code; listing and revoking them.
//! - [`reader`]: who may read: a signed-in admin or a token. Only the endpoints that take a
//!   [`reader::Reader`] answer a token.
//! - [`changer`]: who may change something: a signed-in admin, or a token made to. Only the
//!   endpoints that take a [`changer::Changer`]; every other one needs a session.
//!
//! A token sees no personal data unless the admin allowed it when making it.

pub mod changer;
pub mod manage;
pub mod reader;
pub mod repository;
mod routes;

pub use routes::routes;
