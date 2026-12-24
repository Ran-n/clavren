// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:50.148324
//+ Revised: 	2026/11/22 00:10:50.148324
// -----------------------------------------------------------------------------

//! Writing a shared file whole: staged under a temporary name, then published in one rename.

use std::io;
use std::path::{Path, PathBuf};

use super::FileError;

/// A file written whole under a temporary name, not yet under its own: nothing reading `name`
/// sees it until [`Staged::publish`].
pub struct Staged {
    temporary: PathBuf,
    path: PathBuf,
}

/// Writes `contents` next to `name`, ready to [`Staged::publish`] in one step.
pub async fn stage(dir: &Path, name: &str, contents: &[u8]) -> Result<Staged, FileError> {
    let path = dir.join(name);
    let failed = |source| FileError::Write { path: path.clone(), source };
    tokio::fs::create_dir_all(dir).await.map_err(failed)?;
    let temporary = dir.join(format!("{name}.new"));
    tokio::fs::write(&temporary, contents).await.map_err(failed)?;
    Ok(Staged { temporary, path })
}

impl Staged {
    /// Puts the file under its own name, replacing the previous one in one step.
    pub async fn publish(self) -> Result<(), FileError> {
        let result = tokio::fs::rename(&self.temporary, &self.path).await;
        result.map_err(|source| FileError::Write { path: self.path.clone(), source })
    }

    /// Removes the temporary file, leaving the one under its own name as it was.
    pub async fn discard(self) -> Result<(), FileError> {
        remove(&self.temporary).await
    }
}

/// Removes what [`stage`] left for `name` and never published.
pub async fn discard(dir: &Path, name: &str) -> Result<(), FileError> {
    remove(&dir.join(format!("{name}.new"))).await
}

async fn remove(path: &Path) -> Result<(), FileError> {
    match tokio::fs::remove_file(path).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(FileError::Write { path: path.to_path_buf(), source: error })
        }
        _ => Ok(()),
    }
}
