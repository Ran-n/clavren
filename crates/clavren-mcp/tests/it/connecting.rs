/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.445594
+ Revised: 	2026/12/29 12:42:59.126438
*/

//! Connecting to a server, and every way that fails.

use serde_json::json;
use sqlx::PgPool;

use crate::program::{Serving, program, run};
use crate::server::Running;

#[test]
fn without_a_connection_each_tool_says_how_to_make_one() {
    let folder = tempfile::tempdir().unwrap();
    let mut serving = Serving::start(program(folder.path()));
    assert_eq!(serving.tools().len(), 30);
    let told = serving.failure("overview", json!({}));
    assert!(told.contains("clavren-mcp login"), "{told}");
    serving.stop();
    let status = run(folder.path(), &["status"], "");
    assert!(!status.status.success() && String::from_utf8_lossy(&status.stderr).contains("not connected"));
}

/// Clients of the 2026-07-28 protocol ask without a greeting.
#[test]
fn a_client_of_the_newest_protocol_is_answered_too() {
    use std::io::Write;
    let folder = tempfile::tempdir().unwrap();
    let mut child = program(folder.path()).spawn().unwrap();
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" },
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let mut input = child.stdin.take().unwrap();
    for (id, method) in [(1, "server/discover"), (2, "tools/list")] {
        writeln!(input, "{}", json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": { "_meta": meta } }))
            .unwrap();
    }
    drop(input);
    let output = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    assert!(output.contains("2026-07-28") && output.contains("list_licences"), "{output}");
}

/// Windows only: elsewhere nothing protects the file, so nothing is saved.
#[cfg(windows)]
#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_login_is_checked_saved_protected_and_forgotten(pool: PgPool) {
    let running = Running::start(pool).await;
    let token = running.token(false).await;
    let folder = running.folder.path().join("mcp");
    let (url, piped) = (running.url.clone(), format!("\u{feff}{token}\r\n"));
    // the server runs on this test's thread, so the program is waited for on another
    let blocking = tokio::task::spawn_blocking(move || {
        let refused = run(&folder, &["login", &url], "clavren_read_wrong\n");
        assert!(!refused.status.success() && !folder.join("mcp-connection").exists(), "a wrong token is not kept");

        let connected = run(&folder, &["login", &format!("{url}/admin/account")], &piped);
        let told = String::from_utf8_lossy(&connected.stderr).into_owned();
        assert!(connected.status.success() && told.contains("\"Claude\" only reads, and may not see"), "{told}");
        let saved = std::fs::read(folder.join("mcp-connection")).unwrap();
        assert!(!saved.windows(13).any(|window| window == b"clavren_read_"), "the token is saved readable");
        assert!(run(&folder, &["status"], "").status.success());

        let mut serving = Serving::start(program(&folder));
        assert_eq!(serving.call("overview", json!({}))["active_products"], 0);
        serving.stop();

        assert!(run(&folder, &["logout"], "").status.success());
        assert!(!folder.join("mcp-connection").exists());
        assert!(run(&folder, &["logout"], "").status.success(), "nothing to forget is fine");
    });
    blocking.await.unwrap();
}

#[sqlx::test(migrator = "clavren::database::MIGRATOR")]
async fn a_refused_token_an_unreachable_server_and_a_plain_address_are_told_apart(pool: PgPool) {
    let running = Running::start(pool).await;
    let folder = running.folder.path().join("mcp");
    let url = running.url.clone();
    let blocking = tokio::task::spawn_blocking(move || {
        for (server, part) in [
            (url.as_str(), "refused the API token"),
            ("http://127.0.0.1:9", "can't be reached"),
            ("http://licences.example.com", "must start with https://"),
        ] {
            let mut command = program(&folder);
            command.env("CLAVREN_MCP_SERVER", server).env("CLAVREN_MCP_TOKEN", "clavren_read_wrong");
            let mut serving = Serving::start(command);
            let told = serving.failure("list_products", json!({}));
            assert!(told.contains(part), "{server}: {told}");
            assert!(!serving.stop().contains("clavren_read_wrong"));
        }
    });
    blocking.await.unwrap();
}

#[test]
fn half_a_connection_in_the_environment_is_not_completed_with_the_saved_one() {
    let folder = tempfile::tempdir().unwrap();
    for (set, missing) in [("CLAVREN_MCP_SERVER", "CLAVREN_MCP_TOKEN"), ("CLAVREN_MCP_TOKEN", "CLAVREN_MCP_SERVER")] {
        let told =
            program(folder.path()).env(set, "http://localhost").env(missing, " ").arg("status").output().unwrap();
        let told = String::from_utf8_lossy(&told.stderr).into_owned();
        assert!(told.contains(&format!("{missing} is not set")), "{told}");
    }
    let blank =
        program(folder.path()).env("CLAVREN_MCP_SERVER", "").env("CLAVREN_MCP_TOKEN", "").arg("status").output();
    let told = String::from_utf8_lossy(&blank.unwrap().stderr).into_owned();
    assert!(told.contains("not connected to a Clavren server yet"), "{told}");
}
