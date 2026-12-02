//! Publish a fully staged file tree. Keep the exact pre-repair bytes until verification.
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

pub(crate) struct Deployment {
    source: PathBuf,
    target: PathBuf,
    journal: tempfile::TempDir,
    files: Vec<PathBuf>,
    written: usize,
    directories: Vec<PathBuf>,
}

pub(crate) fn collect(root: &Path, rel: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(root.join(rel))? {
        let entry = entry?;
        let path = rel.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            collect(root, &path, files)?;
        } else if entry.file_type()?.is_file() {
            files.push(path);
        } else {
            return Err(io::Error::other("Unexpected link in staged files"));
        }
    }
    Ok(())
}

impl Deployment {
    pub(crate) fn prepare(
        source: &Path,
        target: &Path,
        owned: &HashSet<String>,
    ) -> Result<Self, String> {
        let mut files = Vec::new();
        collect(source, Path::new(""), &mut files).map_err(|e| e.to_string())?;
        files.sort_by_key(|p| p == Path::new(crate::dlss5::MANIFEST_FILE));
        let journal = tempfile::tempdir().map_err(|e| e.to_string())?;
        for rel in &files {
            let dest = target.join(rel);
            for part in rel.ancestors().filter(|p| !p.as_os_str().is_empty()) {
                let p = target.join(part);
                if p.is_symlink() {
                    return Err(format!("Linked destination: {}", p.display()));
                }
            }
            if dest.exists() {
                let name = rel.to_string_lossy().replace('\\', "/").to_lowercase();
                let original = matches!(
                    name.as_str(),
                    "nvngx_dlss.dll" | "nvngx_dlssnr.dll" | "reshadepreset.ini"
                );
                if !original
                    && !owned.contains(&name)
                    && !(name == crate::dlss5::MANIFEST_FILE && !owned.is_empty())
                {
                    return Err(format!("Existing file differs from the required package: {}. Close the game, back up the file outside the game folder, and use the original mod installer to restore or remove its files before retrying.", dest.display()));
                }
                let backup = journal.path().join(rel);
                fs::create_dir_all(backup.parent().unwrap())
                    .and_then(|_| fs::copy(dest, backup))
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(Self {
            source: source.into(),
            target: target.into(),
            journal,
            files,
            written: 0,
            directories: Vec::new(),
        })
    }

    fn copy_next(&mut self) -> io::Result<()> {
        let rel = &self.files[self.written];
        let dest = self.target.join(rel);
        let missing: Vec<_> = dest
            .parent()
            .unwrap()
            .ancestors()
            .take_while(|p| !p.exists())
            .collect();
        for path in missing.into_iter().rev() {
            fs::create_dir(path)?;
            self.directories.push(path.into());
        }
        let temporary = tempfile::NamedTempFile::new_in(dest.parent().unwrap())?;
        fs::copy(self.source.join(rel), temporary.path())?;
        temporary.persist(dest)?;
        self.written += 1;
        Ok(())
    }

    pub(crate) fn apply(&mut self) -> Result<(), String> {
        while self.written < self.files.len() {
            if let Err(e) = self.copy_next() {
                self.rollback()
                    .map_err(|r| format!("Installation failed: {e}. Rollback failed: {r}"))?;
                return Err(e.to_string());
            }
        }
        Ok(())
    }

    pub(crate) fn rollback(&mut self) -> Result<(), String> {
        let mut errors = Vec::new();
        for rel in self.files[..self.written].iter().rev() {
            let backup = self.journal.path().join(rel);
            let dest = self.target.join(rel);
            let result = if backup.exists() {
                fs::copy(backup, dest).map(|_| ())
            } else if dest.exists() {
                fs::remove_file(dest)
            } else {
                Ok(())
            };
            if let Err(e) = result {
                errors.push(format!("{}: {e}", rel.display()));
            }
        }
        for dir in self.directories.iter().rev() {
            if let Err(e) = fs::remove_dir(dir) {
                errors.push(e.to_string());
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            self.journal.disable_cleanup(true);
            Err(format!(
                "{}; recovery files at {}",
                errors.join(", "),
                self.journal.path().display()
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_failure_restores_previous_installation() {
        let source = tempfile::tempdir().unwrap();
        let game = tempfile::tempdir().unwrap();
        fs::write(game.path().join("nvngx_dlss.dll"), b"before").unwrap();
        fs::write(source.path().join("nvngx_dlss.dll"), b"after").unwrap();
        fs::write(source.path().join(crate::dlss5::MANIFEST_FILE), b"new").unwrap();
        let mut txn = Deployment::prepare(source.path(), game.path(), &HashSet::new()).unwrap();
        fs::remove_file(source.path().join(crate::dlss5::MANIFEST_FILE)).unwrap();
        assert!(txn.apply().is_err());
        assert_eq!(
            fs::read(game.path().join("nvngx_dlss.dll")).unwrap(),
            b"before"
        );
        assert!(!game.path().join(crate::dlss5::MANIFEST_FILE).exists());
    }

    #[test]
    fn unmanaged_mod_survives_preflight() {
        let source = tempfile::tempdir().unwrap();
        let game = tempfile::tempdir().unwrap();
        fs::write(source.path().join("dxgi.dll"), b"new").unwrap();
        fs::write(game.path().join("dxgi.dll"), b"mod").unwrap();
        assert!(Deployment::prepare(source.path(), game.path(), &HashSet::new()).is_err());
        assert_eq!(fs::read(game.path().join("dxgi.dll")).unwrap(), b"mod");
    }
}
