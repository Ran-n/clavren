/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.266887
+ Revised: 	2026/12/29 12:42:58.191718
*/

//! What a person runs: `login`, `status` and `logout`.

use std::io::{BufRead, IsTerminal};

use crate::api::{Api, TokenInUse};
use crate::connection::{self, Connection};

/// Asks for the token, without showing it, checks it with the server and only then saves it.
pub fn login(address: &str) -> Result<(), String> {
    connection::can_save().map_err(|error| error.to_string())?;
    let server = connection::server_of(address);
    eprintln!("Make an API token at {server}/admin/account, under API tokens, and paste it here.");
    let token = read_token().map_err(|error| error.to_string())?;
    let connection = Connection { server, token: token.trim().to_string() };
    let current = check(connection.clone())?;
    connection::save(&connection).map_err(|error| error.to_string())?;
    tracing::debug!(server = %connection.server, "connection saved");
    eprintln!("Connected to {}. {}", connection.server, described(&current));
    Ok(())
}

/// Typed or pasted without being shown, or piped in by a password manager. Never an argument: those
/// stay in the terminal's history.
fn read_token() -> std::io::Result<String> {
    let input = std::io::stdin();
    if input.is_terminal() {
        return rpassword::prompt_password("API token (not shown): ");
    }
    let mut token = String::new();
    input.lock().read_line(&mut token)?;
    // a pipe from Windows PowerShell starts with a byte-order mark
    Ok(token.trim_start_matches('\u{feff}').to_string())
}

pub fn status() -> Result<(), String> {
    let connection = connection::load().map_err(|error| error.to_string())?;
    let server = connection.server.clone();
    let current = check(connection)?;
    eprintln!("Connected to {server}. {}", described(&current));
    Ok(())
}

pub fn logout() -> Result<(), String> {
    let forgotten = connection::forget().map_err(|error| error.to_string())?;
    eprintln!(
        "{}",
        if forgotten {
            "Forgotten. To stop the token itself working, revoke it on the dashboard's Account page."
        } else {
            "It wasn't connected to any server."
        }
    );
    Ok(())
}

fn check(connection: Connection) -> Result<TokenInUse, String> {
    Api::new(connection).and_then(|api| api.token()).map_err(|failure| failure.to_string())
}

fn described(token: &TokenInUse) -> String {
    let does = if token.makes_changes { "may make changes" } else { "only reads" };
    let sees = if token.reads_personal_data { "may" } else { "may not" };
    format!("The token \"{}\" {does}, and {sees} see personal data.", token.name)
}
