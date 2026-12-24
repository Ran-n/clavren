// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:51.328653
//+ Revised: 	2026/11/22 00:10:51.328653
// -----------------------------------------------------------------------------

//! `clavren-update-check.sh`: which release it reports, whether it may be installed, and how it
//! copes with a forge that fails, redirects, answers too much or never answers.

use std::time::{Duration, Instant};

use serde_json::json;

use crate::fixture::Reply;
use crate::{NEWER, World, all_files, needs_tools, text};

#[test]
fn a_signed_release_is_installable() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    let output = world.run("clavren-update-check.sh", &[]);
    assert!(output.status.success(), "{}", text(&output));
    let latest = world.latest();
    assert_eq!(
        (&latest["version"], &latest["installable"], &latest["reason"]),
        (&json!(NEWER), &json!(true), &json!(null))
    );
    assert_eq!(latest["release_url"], format!("https://example.com/github/v{NEWER}"));
    assert_eq!(
        latest["sources"],
        json!([{"name": "github", "ok": true, "reason": null}, {"name": "gitlab", "ok": true, "reason": null}])
    );
}

#[test]
fn a_release_without_its_signature_is_not_uploaded_yet() {
    needs_tools!();
    let world = World::new();
    let bundle = world.publish_bundle(NEWER);
    let files = &all_files(&bundle)[..2];
    world.forge.set("/github", Reply::Ok(world.release_json("github", NEWER, files)));
    world.forge.set("/gitlab", Reply::Ok(world.release_json("gitlab", NEWER, files)));
    let output = world.run("clavren-update-check.sh", &[]);
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!((&world.latest()["installable"], &world.latest()["reason"]), (&json!(false), &json!("not_uploaded")));
}

#[test]
fn a_release_signed_by_a_stranger_is_unsigned() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    let stranger = "RWTO7V7KXlnb0GjCDCX/AMr18jkvdAXdRlSAmtu3qtUafJcNPTrpwrLY";
    let output = world.run("clavren-update-check.sh", &[("CLAVREN_UPDATE_TEST_KEYS", stranger)]);
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!((&world.latest()["installable"], &world.latest()["reason"]), (&json!(false), &json!("unsigned")));
    assert!(text(&output).contains("isn't signed with a Clavren release key"), "{}", text(&output));
}

#[test]
fn the_newer_forge_wins_and_github_down_still_finds_gitlab() {
    needs_tools!();
    let world = World::new();
    let bundle = world.serve_everywhere(NEWER);
    world.forge.set("/github", Reply::Ok(world.release_json("github", "0.1.5", &all_files(&bundle))));
    world.run("clavren-update-check.sh", &[]);
    assert_eq!(world.latest()["release_url"], format!("https://example.com/gitlab/v{NEWER}"));
    world.forge.set("/github", Reply::Status(503));
    let output = world.run("clavren-update-check.sh", &[]);
    assert!(output.status.success(), "{}", text(&output));
    let latest = world.latest();
    assert_eq!((&latest["version"], &latest["installable"]), (&json!(NEWER), &json!(true)));
    assert_eq!(latest["sources"][0], json!({"name": "github", "ok": false, "reason": "the server answered 503"}));
}

#[test]
fn gitlab_s_redirect_to_the_numbered_release_is_followed() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    let answer = world.release_json("gitlab", NEWER, &all_files(&clavren_sign::asset::bundle_name(NEWER)));
    world.forge.set("/gitlab/v2", Reply::Ok(answer));
    world.forge.set("/gitlab", Reply::SeeOther(world.forge.url("/gitlab/v2")));
    world.forge.set("/github", Reply::Status(404));
    world.run("clavren-update-check.sh", &[]);
    assert_eq!((&world.latest()["version"], &world.latest()["installable"]), (&json!(NEWER), &json!(true)));
}

#[test]
fn both_down_fails_naming_both_and_keeps_the_known_release() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    world.run("clavren-update-check.sh", &[]);
    world.forge.set("/github", Reply::Status(500));
    world.forge.set("/gitlab", Reply::Ok(b"not json".to_vec()));
    let output = world.run("clavren-update-check.sh", &[]);
    assert!(!output.status.success());
    let latest = world.latest();
    let error = latest["error"].as_str().unwrap();
    assert_eq!(
        error,
        "neither GitHub nor GitLab answered (GitHub: the server answered 500; GitLab: the answer is not a release)"
    );
    assert_eq!(latest["version"], NEWER);
}

#[test]
fn an_answer_over_one_mebibyte_is_refused() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    world.forge.set("/github", Reply::Ok(vec![b' '; 1024 * 1024 + 1]));
    world.run("clavren-update-check.sh", &[]);
    assert_eq!(world.latest()["sources"][0]["reason"], "the answer was too large");
}

#[test]
fn a_forge_that_never_answers_ends_within_the_time_limit() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    world.forge.set("/github", Reply::Silent(Duration::from_secs(20)));
    let started = Instant::now();
    let output = world.run("clavren-update-check.sh", &[]);
    assert!(started.elapsed() < Duration::from_secs(10), "took {:?}", started.elapsed());
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(world.latest()["sources"][0]["reason"], "the request timed out");
}

#[test]
fn drafts_and_pre_releases_are_never_offered() {
    needs_tools!();
    let world = World::new();
    let bundle = world.serve_everywhere(NEWER);
    let mut answer: serde_json::Value =
        serde_json::from_slice(&world.release_json("github", NEWER, &all_files(&bundle))).unwrap();
    answer["prerelease"] = json!(true);
    world.forge.set("/github", Reply::Ok(serde_json::to_vec(&answer).unwrap()));
    world.forge.set("/gitlab", Reply::Status(404));
    world.run("clavren-update-check.sh", &[]);
    assert_eq!(world.latest()["sources"][0]["reason"], "the answer is not a release");
}

#[test]
fn requests_say_which_version_asks_and_nothing_else() {
    needs_tools!();
    let world = World::new();
    world.serve_everywhere(NEWER);
    let output = world.run("clavren-update-check.sh", &[]);
    assert!(output.status.success(), "{}", text(&output));
    assert_eq!(world.forge.user_agent("/github").as_deref(), Some(format!("Clavren/{}", crate::INSTALLED).as_str()));
}
