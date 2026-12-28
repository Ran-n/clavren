/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/02 14:18:55.610808
+ Revised: 	2026/12/29 00:30:06.406559
*/

//! The Clavren licensing service: licence generation and storage, atomic activation, device
//! verification, token issuing, the admin API and dashboard, and the `clavren-admin` CLI.
//! Modules are organised by domain (licences, products, activations…); see `docs/spec.md`,
//! section 14.

pub mod activations;
pub mod admin_auth;
pub mod admin_cli;
pub mod admin_preferences;
pub mod api_tokens;
pub mod applications;
pub mod audit;
pub mod backups;
pub mod clock;
pub mod config;
pub mod crypto;
pub mod customers;
pub mod dashboard;
pub mod database;
pub mod devices;
pub mod http;
pub mod licences;
mod lock_order;
pub mod logging;
pub mod maintenance;
pub mod money;
pub mod overview;
pub mod payments;
pub mod products;
pub mod purchases;
pub mod startup;
pub mod trials;
pub mod updates;
pub mod version;
pub mod wire_time;
