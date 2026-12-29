/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 11:09:41.825771
+ Revised: 	2026/12/29 14:52:32.025980
*/

//! Handing licence keys to the user without Claude seeing them: on the clipboard, or in a file. What a
//! tool answers goes to Claude's provider and stays in the conversation, so it only says where they are.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The folder the files go in, instead of `Clavren keys` in the home folder.
const FOLDER_VAR: &str = "CLAVREN_MCP_KEYS_DIR";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    /// The clipboard of the computer this program runs on, replacing what is there.
    Clipboard,
    /// A new file in the user's home folder, under `Clavren keys`.
    File,
}

impl Destination {
    /// Where keys go when the user didn't say: one is for pasting, several are for keeping.
    pub fn usual(count: usize) -> Self {
        if count == 1 { Self::Clipboard } else { Self::File }
    }
}

/// Where the keys are, for Claude to tell the user.
#[derive(Debug, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Handed {
    /// They are on the clipboard.
    OnTheClipboard,
    /// They are in the file at this path.
    InTheFile(String),
    /// The licences are fine, but their keys couldn't be handed over, for this reason. Never issue
    /// again because of it: `keys_hand_over` tries once more.
    NotHandedOver(String),
}

/// Puts `text`, which holds keys, where the user wants it. `extension` is the kind of file it makes.
pub fn hand_over(text: &str, to: Destination, extension: &str) -> Handed {
    let result = match to {
        Destination::Clipboard => copy(text).map(|()| Handed::OnTheClipboard),
        Destination::File => write(text, extension).map(|path| Handed::InTheFile(path.display().to_string())),
    };
    result.unwrap_or_else(|reason| {
        tracing::warn!(?to, "the keys couldn't be handed over");
        Handed::NotHandedOver(reason)
    })
}

/// Kept out of the clipboard's history and of its copy in the cloud, where the system has them.
fn copy(text: &str) -> Result<(), String> {
    /// Held until the program ends: on Linux what was copied goes when its owner does.
    static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);
    let mut held = CLIPBOARD.lock().map_err(|error| error.to_string())?;
    let clipboard = match held.take() {
        Some(clipboard) => clipboard,
        None => arboard::Clipboard::new().map_err(|error| error.to_string())?,
    };
    private(held.insert(clipboard).set()).text(text).map_err(|error| error.to_string())
}

#[cfg(windows)]
fn private(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtWindows;
    set.exclude_from_cloud().exclude_from_history().exclude_from_monitoring()
}

#[cfg(target_os = "macos")]
fn private(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtApple;
    set.exclude_from_history()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn private(set: arboard::Set<'_>) -> arboard::Set<'_> {
    use arboard::SetExtLinux;
    set.exclude_from_history()
}

fn write(text: &str, extension: &str) -> Result<PathBuf, String> {
    let folder = match std::env::var_os(FOLDER_VAR) {
        Some(folder) => PathBuf::from(folder),
        None => std::env::home_dir().ok_or("there is no home folder")?.join("Clavren keys"),
    };
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let name = chrono::Local::now().format("keys %Y-%m-%d %H.%M.%S%.3f");
    let path = folder.join(format!("{name}.{extension}"));
    let mut options = OpenOptions::new();
    // never over a file that is there: it may hold the only copy of other keys
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path).map_err(|error| error.to_string())?;
    file.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_key_is_for_pasting_and_several_for_keeping() {
        let usual = [0, 1, 2, 1000].map(Destination::usual);
        assert_eq!(usual, [Destination::File, Destination::Clipboard, Destination::File, Destination::File]);
    }

    /// By hand only, as it replaces what the user has copied:
    /// `cargo test -p clavren-mcp the_clipboard -- --ignored`.
    #[test]
    #[ignore = "it replaces what is on the clipboard"]
    fn the_clipboard_holds_what_was_handed_over() {
        for text in ["a first text", "a second text"] {
            assert_eq!(hand_over(text, Destination::Clipboard, "txt"), Handed::OnTheClipboard);
            assert_eq!(arboard::Clipboard::new().unwrap().get_text().unwrap(), text);
        }
    }
}
