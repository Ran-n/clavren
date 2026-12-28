/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 15:17:10.664821
+ Revised: 	2026/12/28 15:17:10.664821
*/

//! Paired devices: the admin app pairs once, with a code from the dashboard, and then signs in with
//! a key its device keeps in secure hardware. Everything is under `/api/admin/devices`.
//!
//! - [`invites`]: the code that pairs one device, made with the password and an authenticator code.
//! - [`pairing`]: a new device, from an invite and the public half of its key ([`keys`]).
//! - [`sign_in`]: a challenge, signed by the device, opens a session ([`crate::admin_auth::sessions`]).
//! - [`manage`]: an admin's own devices: list, rename, remove.
//! - [`alerts`]: the counts a device reads in the background with its alert token, which opens
//!   nothing else.
//! - [`cleanup`]: removing the devices of a reset or disabled admin, and what expired.

pub mod alerts;
mod attempts;
pub mod cleanup;
pub mod invites;
pub mod keys;
pub mod manage;
pub mod pairing;
pub mod repository;
mod routes;
pub mod sign_in;

pub use routes::routes;
