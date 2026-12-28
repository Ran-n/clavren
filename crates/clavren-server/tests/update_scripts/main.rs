/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/22 00:10:51.684499
+ Revised: 	2026/12/28 14:23:39.374865
*/

//! The real update scripts (`deploy/clavren-update-check.sh`, `deploy/clavren-update.sh`) run by
//! bash against a fake forge on 127.0.0.1, with releases signed by `clavren-sign` under a test
//! key. `CLAVREN_UPDATE_TEST=1` lets them use plain HTTP and the test key; nothing else differs.
//!
//! They need bash, curl, jq, OpenSSL 3, b3sum, flock and tar: on a machine without one of them
//! (Windows), every case says which is missing and passes without running. With `CI` set it fails
//! instead, so that no CI run counts tests that never ran.

#![allow(clippy::unwrap_used, clippy::expect_used)] // a test that fails should panic

mod checking;
mod fixture;
mod installing;
mod parsing;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

use clavren_sign::{asset, release, secret};
use ed25519_dalek::SigningKey;
use fixture::{Forge, Reply};
use serde_json::{Value, json};
use tempfile::TempDir;

pub const INSTALLED: &str = "0.1.0";
pub const NEWER: &str = "0.2.0";

/// Why the scripts can't run here, once per test binary; `None` when they can.
fn missing_tool() -> Option<&'static str> {
    static MISSING: OnceLock<Option<&'static str>> = OnceLock::new();
    *MISSING.get_or_init(|| {
        let works = |program: &str, args: &[&str]| {
            Command::new(program).args(args).output().is_ok_and(|out| out.status.success())
        };
        let tools: [(&str, &[&str]); 7] = [
            ("bash", &["--version"]),
            ("curl", &["--version"]),
            ("jq", &["--version"]),
            ("b3sum", &["--version"]),
            ("flock", &["--version"]),
            ("tar", &["--version"]),
            ("openssl", &["list", "-signature-algorithms"]),
        ];
        let missing = tools.iter().find(|(tool, args)| !works(tool, args)).map(|(tool, _)| *tool);
        let old_openssl =
            || !Command::new("openssl").arg("version").output().is_ok_and(|out| !out.stdout.starts_with(b"OpenSSL 1"));
        missing.or_else(|| old_openssl().then_some("OpenSSL 3"))
    })
}

/// Skips the calling test, saying why, where the scripts can't run; fails it in CI.
macro_rules! needs_tools {
    () => {
        if let Some(tool) = crate::missing_tool() {
            assert!(
                std::env::var_os("CI").is_none(),
                "the update script tests need {tool}, which isn't installed here"
            );
            eprintln!("skipped: the update script tests need {tool}, which isn't installed here");
            return;
        }
    };
}
pub(crate) use needs_tools;

/// The scripts under test; `CLAVREN_TEST_DEPLOY_DIR` points elsewhere when the test binary runs
/// on another machine than the one that built it.
pub fn deploy_dir() -> PathBuf {
    std::env::var_os("CLAVREN_TEST_DEPLOY_DIR")
        .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy"), PathBuf::from)
}

/// A server's folders, a fake forge with GitHub and GitLab routes, and the test release key.
pub struct World {
    pub forge: Forge,
    pub folder: TempDir,
    key: SigningKey,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        for dir in ["data/updates", "status", "bin", "releases"] {
            std::fs::create_dir_all(folder.path().join(dir)).unwrap();
        }
        let world = Self { forge: Forge::start(), folder, key: SigningKey::from_bytes(&[42; 32]) };
        world.installed_admin(&format!("Clavren {INSTALLED}"));
        world
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.folder.path().join(relative)
    }

    /// What the installed `clavren-admin --version` prints.
    pub fn installed_admin(&self, line: &str) {
        let script = self.path("bin/clavren-admin");
        std::fs::write(&script, format!("#!/bin/sh\necho '{line}'\n")).unwrap();
        Command::new("chmod").arg("755").arg(&script).status().unwrap();
    }

    /// Builds the bundle of `version` (its install.sh only leaves a mark), its `.b3`, and a
    /// `.minisig` signed by the test key; the forge serves them under /files/.
    pub fn publish_bundle(&self, version: &str) -> String {
        let name = asset::bundle_name(version);
        let top = self.path(&format!("releases/clavren-{version}-{}", asset::TARGET));
        std::fs::create_dir_all(top.join("deploy")).unwrap();
        let mark = self.path("installed-version");
        let installer =
            format!("#!/usr/bin/env bash\necho 'installing files'\necho '{version}' > '{}'\n", mark.display());
        std::fs::write(top.join("deploy/install.sh"), installer).unwrap();
        let bundle = self.path(&format!("releases/{name}"));
        let packed = Command::new("tar")
            .arg("-czf")
            .arg(&bundle)
            .arg("-C")
            .arg(self.path("releases"))
            .arg(top.file_name().unwrap())
            .status()
            .unwrap();
        assert!(packed.success());
        std::fs::write(bundle.with_file_name(asset::checksum_name(&name)), release::checksum_line(&bundle).unwrap())
            .unwrap();
        release::sign(&self.key, &bundle, version).unwrap();
        for file in [name.clone(), asset::checksum_name(&name), asset::signature_name(&name)] {
            self.forge.set(
                &format!("/files/{file}"),
                Reply::Ok(std::fs::read(self.path(&format!("releases/{file}"))).unwrap()),
            );
        }
        name
    }

    /// A release answer in `forge`'s format (`github` or `gitlab`) listing `files`.
    pub fn release_json(&self, forge: &str, version: &str, files: &[String]) -> Vec<u8> {
        let links: Vec<Value> = files
            .iter()
            .map(|file| (file.clone(), self.forge.url(&format!("/files/{file}"))))
            .map(|(name, url)| {
                if forge == "github" {
                    json!({ "name": name, "browser_download_url": url })
                } else {
                    json!({ "name": name, "direct_asset_url": url })
                }
            })
            .collect();
        let page = format!("https://example.com/{forge}/v{version}");
        let body = if forge == "github" {
            json!({ "tag_name": format!("v{version}"), "html_url": page, "published_at": "2030-01-15T10:00:00Z", "draft": false, "prerelease": false, "assets": links })
        } else {
            json!({ "tag_name": format!("v{version}"), "_links": { "self": page }, "released_at": "2030-01-15T10:00:00Z", "assets": { "links": links } })
        };
        serde_json::to_vec(&body).unwrap()
    }

    /// Both forges list `version` with the bundle, its checksum and its signature.
    pub fn serve_everywhere(&self, version: &str) -> String {
        let name = self.publish_bundle(version);
        let files = all_files(&name);
        self.forge.set("/github", Reply::Ok(self.release_json("github", version, &files)));
        self.forge.set("/gitlab", Reply::Ok(self.release_json("gitlab", version, &files)));
        name
    }

    /// Runs a deploy script with the test environment; `extra` adds or overrides variables.
    pub fn run(&self, script: &str, extra: &[(&str, &str)]) -> Output {
        let public = secret::public_of(&self.key).to_minisign();
        let mut command = Command::new("bash");
        command
            .arg(deploy_dir().join(script))
            .env("CLAVREN_UPDATE_TEST", "1")
            .env("CLAVREN_UPDATE_TEST_KEYS", public)
            .env("CLAVREN_UPDATE_TEST_TIMEOUT", "2")
            .env("CLAVREN_UPDATE_TEST_BIN_DIR", self.path("bin"))
            .env("CLAVREN_UPDATE_SOURCE", self.forge.url("/github"))
            .env("CLAVREN_UPDATE_SOURCE_GITLAB", self.forge.url("/gitlab"))
            .env("CLAVREN_DATA_DIR", self.path("data"))
            .env("CLAVREN_BACKUP_DIR", self.path("no-backup-drive"))
            .env("CLAVREN_UPDATE_STATUS", self.path("status/status.json"));
        for (name, value) in extra {
            command.env(name, value);
        }
        command.output().unwrap()
    }

    pub fn latest(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.path("data/updates/latest.json")).unwrap()).unwrap()
    }
}

pub fn all_files(bundle: &str) -> Vec<String> {
    vec![bundle.to_string(), asset::checksum_name(bundle), asset::signature_name(bundle)]
}

pub fn text(output: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}
