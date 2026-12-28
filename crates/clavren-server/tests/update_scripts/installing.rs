/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:51.588756
+ Revised: 	2026/12/28 14:23:39.333233
*/

//! `clavren-update.sh`, the root updater: a signed release installs, and a missing or wrong
//! signature, a wrong hash and a tampered bundle each stop it, the first three before the bundle
//! is ever requested.

use serde_json::{Value, json};

use crate::fixture::Reply;
use crate::{INSTALLED, NEWER, World, all_files, needs_tools, text};

fn request(world: &World, version: &str) {
    let body = json!({ "version": version, "skip_backup": true }).to_string();
    std::fs::write(world.path("data/updates/request.json"), body).unwrap();
}

fn status(world: &World) -> Value {
    serde_json::from_slice(&std::fs::read(world.path("status/status.json")).unwrap()).unwrap()
}

fn installed(world: &World) -> Option<String> {
    std::fs::read_to_string(world.path("installed-version")).ok().map(|text| text.trim().to_string())
}

fn bundle_path(bundle: &str) -> String {
    format!("/files/{bundle}")
}

/// Runs the updater for NEWER and returns its message when it failed.
fn update(world: &World) -> Option<String> {
    request(world, NEWER);
    let output = world.run("clavren-update.sh", &[]);
    let status = status(world);
    if output.status.success() {
        assert_eq!(status["state"], "succeeded", "{}", text(&output));
        return None;
    }
    assert_eq!(status["state"], "failed", "{}", text(&output));
    Some(status["message"].as_str().unwrap().to_string())
}

#[test]
fn a_signed_release_installs() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    assert_eq!(update(&world), None);
    assert_eq!(installed(&world).as_deref(), Some(NEWER));
    assert_eq!(status(&world)["version"], NEWER);
}

#[test]
fn the_old_version_line_of_releases_before_0_8_is_read() {
    needs_tools!();
    let world = World::new();
    world.installed_admin(&format!("clavren-admin {INSTALLED}"));
    world.serve_everywhere(NEWER);
    assert_eq!(update(&world), None);
    world.installed_admin(&format!("Clavren {NEWER}"));
    let message = update(&world).unwrap();
    assert_eq!(message, format!("{NEWER} is not newer than the installed {NEWER}."));
}

#[test]
fn a_missing_signature_stops_before_the_bundle_is_requested() {
    needs_tools!();
    let world = World::new();
    let bundle = world.serve_everywhere(NEWER);
    let files = &all_files(&bundle)[..2];
    world.forge.set("/github", Reply::Ok(world.release_json("github", NEWER, files)));
    world.forge.set("/gitlab", Reply::Ok(world.release_json("gitlab", NEWER, files)));
    let message = update(&world).unwrap();
    assert!(message.contains("no checksum or signature yet"), "{message}");
    assert_eq!(world.forge.requests(&bundle_path(&bundle)), 0);
    assert_eq!(installed(&world), None);
}

#[test]
fn a_stranger_s_signature_stops_before_the_bundle_is_requested() {
    needs_tools!();
    let world = World::new();
    let bundle = world.serve_everywhere(NEWER);
    request(&world, NEWER);
    let stranger = "RWTO7V7KXlnb0GjCDCX/AMr18jkvdAXdRlSAmtu3qtUafJcNPTrpwrLY";
    let output = world.run("clavren-update.sh", &[("CLAVREN_UPDATE_TEST_KEYS", stranger)]);
    assert!(!output.status.success());
    let message = status(&world)["message"].as_str().unwrap().to_string();
    assert!(message.contains("isn't signed with Clavren's release key"), "{message}");
    assert_eq!(world.forge.requests(&bundle_path(&bundle)), 0);
}

#[test]
fn a_checksum_the_signature_doesnt_name_stops_before_the_bundle_is_requested() {
    needs_tools!();
    let world = World::new();
    let bundle = world.serve_everywhere(NEWER);
    world.forge.set(&format!("/files/{bundle}.b3"), Reply::Ok(format!("{}  {bundle}\n", "ab".repeat(32)).into_bytes()));
    let message = update(&world).unwrap();
    assert!(message.contains("isn't signed with Clavren's release key"), "{message}");
    assert_eq!(world.forge.requests(&bundle_path(&bundle)), 0);
}

#[test]
fn a_tampered_bundle_is_downloaded_but_never_installed() {
    needs_tools!();
    let world = World::new();
    let bundle = world.serve_everywhere(NEWER);
    world.forge.set(&bundle_path(&bundle), Reply::Ok(b"not the signed bundle".to_vec()));
    let message = update(&world).unwrap();
    assert_eq!(message, "The download didn't match its checksum, so nothing was installed.");
    assert_eq!(world.forge.requests(&bundle_path(&bundle)), 1);
    assert_eq!(installed(&world), None);
}

/// Regression: on a full disk an empty file replaced the status, and the server couldn't read it.
#[test]
fn a_status_that_cannot_be_written_leaves_the_last_one() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    std::fs::write(world.path("status/status.json"), "the last status").unwrap();
    // jq as on a full disk: it reads, but what it should write fails
    let jq = world.path("full-disk/jq");
    std::fs::create_dir_all(jq.parent().unwrap()).unwrap();
    std::fs::write(&jq, "#!/bin/bash\n[[ $1 == -n ]] && exit 2\nPATH=${PATH#*:} exec jq \"$@\"\n").unwrap();
    std::process::Command::new("chmod").arg("755").arg(&jq).status().unwrap();
    let path = format!("{}:{}", jq.parent().unwrap().display(), std::env::var("PATH").unwrap());
    request(&world, NEWER);
    let output = world.run("clavren-update.sh", &[("PATH", &path)]);
    assert!(!output.status.success());
    assert!(text(&output).contains("the status file could not be written either"), "{}", text(&output));
    assert_eq!(std::fs::read_to_string(world.path("status/status.json")).unwrap(), "the last status");
    let left: Vec<_> =
        std::fs::read_dir(world.path("status")).unwrap().flatten().map(|file| file.file_name()).collect();
    assert!(!left.iter().any(|name| name.to_string_lossy().starts_with(".status.")), "{left:?}");
}

#[test]
fn a_version_that_is_no_longer_the_newest_is_refused() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere("0.3.0");
    let message = update(&world).unwrap();
    assert_eq!(message, format!("{NEWER} is no longer the newest release; reload the page to see the current one."));
}

#[test]
fn with_github_down_the_update_comes_from_gitlab() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    world.forge.set("/github", Reply::Status(502));
    assert_eq!(update(&world), None);
    assert_eq!(installed(&world).as_deref(), Some(NEWER));
}
