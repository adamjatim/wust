use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use thiserror::Error;
use uuid::Uuid;

/// Current on-disk manifest schema understood by this version of Wust.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
const MANIFEST_FILE_NAME: &str = "manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryEntry {
    pub id: Uuid,
    pub original_name: String,
    /// A relative path below the managed library directory.
    pub image_path: PathBuf,
    /// A relative path below the managed thumbnails directory.
    pub thumbnail_path: PathBuf,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub file_size_bytes: u64,
    pub content_hash: String,
    /// UTC timestamp in RFC 3339 format.
    pub imported_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LibraryManifest {
    pub schema_version: u32,
    pub entries: Vec<LibraryEntry>,
}

impl Default for LibraryManifest {
    fn default() -> Self {
        Self {
            schema_version: MANIFEST_SCHEMA_VERSION,
            entries: Vec::new(),
        }
    }
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not read or write the library manifest: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Unsupported library manifest schema version {found}; this version supports {supported}.")]
    UnsupportedSchema { found: u32, supported: u32 },
    #[error("The managed path must be a non-empty relative path without parent or root components.")]
    InvalidManagedPath,
}

/// Owns the manifest and directory layout for one Wust library.
#[derive(Debug, Clone)]
pub struct LibraryStore {
    root: PathBuf,
}

impl LibraryStore {
    /// Opens a library at an explicit root directory, creating it if necessary.
    ///
    /// The caller is responsible for choosing the per-user application data path.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let root = root.into();
        fs::create_dir_all(root.join("library"))?;
        fs::create_dir_all(root.join("thumbnails"))?;

        let store = Self { root };
        if !store.manifest_path().is_file() {
            store.save_manifest(&LibraryManifest::default())?;
        } else {
            // Validate the existing manifest immediately instead of deferring errors.
            let _ = store.load_manifest()?;
        }

        Ok(store)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn library_dir(&self) -> PathBuf {
        self.root.join("library")
    }

    pub fn thumbnails_dir(&self) -> PathBuf {
        self.root.join("thumbnails")
    }

    pub fn manifest_path(&self) -> PathBuf {
        self.root.join(MANIFEST_FILE_NAME)
    }

    pub fn load_manifest(&self) -> Result<LibraryManifest, StorageError> {
        let mut file = File::open(self.manifest_path())?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;
        let manifest: LibraryManifest = serde_json::from_str(&contents)?;

        if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(StorageError::UnsupportedSchema {
                found: manifest.schema_version,
                supported: MANIFEST_SCHEMA_VERSION,
            });
        }

        Ok(manifest)
    }

    /// Persists a complete manifest by writing and syncing a sibling temporary
    /// file before atomically replacing the current manifest.
    pub fn save_manifest(&self, manifest: &LibraryManifest) -> Result<(), StorageError> {
        if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(StorageError::UnsupportedSchema {
                found: manifest.schema_version,
                supported: MANIFEST_SCHEMA_VERSION,
            });
        }

        fs::create_dir_all(&self.root)?;
        let serialized = serde_json::to_vec_pretty(manifest)?;
        let mut temporary = NamedTempFile::new_in(&self.root)?;
        temporary.write_all(&serialized)?;
        temporary.as_file().sync_all()?;
        temporary.persist(self.manifest_path()).map_err(|error| error.error)?;
        Ok(())
    }

    /// Resolves a manifest path beneath one of Wust's managed subdirectories.
    /// Absolute paths, parent traversal, and platform prefixes are rejected.
    pub fn resolve_managed_path(
        &self,
        managed_directory: &str,
        relative_path: &Path,
    ) -> Result<PathBuf, StorageError> {
        if relative_path.as_os_str().is_empty()
            || relative_path.components().any(|component| {
                !matches!(component, Component::Normal(_))
            })
        {
            return Err(StorageError::InvalidManagedPath);
        }

        let base = match managed_directory {
            "library" => self.library_dir(),
            "thumbnails" => self.thumbnails_dir(),
            _ => return Err(StorageError::InvalidManagedPath),
        };

        Ok(base.join(relative_path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_root() -> PathBuf {
        std::env::temp_dir().join(format!("wust-storage-test-{}", Uuid::new_v4()))
    }

    #[test]
    fn open_creates_library_layout_and_empty_manifest() {
        let root = temporary_root();
        let store = LibraryStore::open(&root).expect("store should open");

        assert!(store.library_dir().is_dir());
        assert!(store.thumbnails_dir().is_dir());
        assert_eq!(store.load_manifest().unwrap(), LibraryManifest::default());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manifest_survives_reopening_store() {
        let root = temporary_root();
        let store = LibraryStore::open(&root).unwrap();
        let entry = LibraryEntry {
            id: Uuid::new_v4(),
            original_name: "wallpaper.png".to_owned(),
            image_path: PathBuf::from(format!("{}.png", Uuid::new_v4())),
            thumbnail_path: PathBuf::from(format!("{}.jpg", Uuid::new_v4())),
            format: "Png".to_owned(),
            width: 1920,
            height: 1080,
            file_size_bytes: 42,
            content_hash: "a".repeat(64),
            imported_at: "2026-12-24T00:00:00Z".to_owned(),
        };
        let manifest = LibraryManifest {
            schema_version: MANIFEST_SCHEMA_VERSION,
            entries: vec![entry.clone()],
        };

        store.save_manifest(&manifest).unwrap();
        let reopened = LibraryStore::open(&root).unwrap();

        assert_eq!(reopened.load_manifest().unwrap().entries, vec![entry]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_unknown_manifest_schema() {
        let root = temporary_root();
        let store = LibraryStore::open(&root).unwrap();
        fs::write(
            store.manifest_path(),
            r#"{"schema_version":99,"entries":[]}"#,
        )
        .unwrap();

        assert!(matches!(
            LibraryStore::open(&root),
            Err(StorageError::UnsupportedSchema { found: 99, .. })
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_paths_that_can_escape_managed_directories() {
        let root = temporary_root();
        let store = LibraryStore::open(&root).unwrap();

        assert!(matches!(
            store.resolve_managed_path("library", Path::new("../outside.png")),
            Err(StorageError::InvalidManagedPath)
        ));
        assert!(matches!(
            store.resolve_managed_path("library", Path::new("/outside.png")),
            Err(StorageError::InvalidManagedPath)
        ));
        assert!(matches!(
            store.resolve_managed_path("other", Path::new("image.png")),
            Err(StorageError::InvalidManagedPath)
        ));

        fs::remove_dir_all(root).unwrap();
    }
}
