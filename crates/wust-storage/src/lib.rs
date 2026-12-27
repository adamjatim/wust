use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use thiserror::Error;
use uuid::Uuid;
use wust_core::{
    load_image, FocalPoint, VirtualDesktopSettings, WallpaperPlacement,
    VIRTUAL_DESKTOP_SETTINGS_SCHEMA_VERSION,
};

/// Current on-disk manifest schema understood by this version of Wust.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
const MANIFEST_FILE_NAME: &str = "manifest.json";
const MAX_THUMBNAIL_DIMENSION: u32 = 480;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    #[default]
    Image,
    Gif,
    Video,
}

impl MediaKind {
    pub fn is_animated(self) -> bool {
        !matches!(self, Self::Image)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LibraryEntry {
    pub id: Uuid,
    #[serde(default)]
    pub media_kind: MediaKind,
    pub original_name: String,
    pub image_path: PathBuf,
    pub thumbnail_path: PathBuf,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub file_size_bytes: u64,
    pub content_hash: String,
    pub imported_at: String,
    #[serde(default)]
    pub placement: WallpaperPlacement,
    #[serde(default)]
    pub focal_point: FocalPoint,
    #[serde(default)]
    pub favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LibraryManifest {
    pub schema_version: u32,
    #[serde(default)]
    pub active_static_entry_id: Option<Uuid>,
    pub entries: Vec<LibraryEntry>,
}

impl Default for LibraryManifest {
    fn default() -> Self {
        Self {
            schema_version: MANIFEST_SCHEMA_VERSION,
            active_static_entry_id: None,
            entries: Vec::new(),
        }
    }
}

/// Resolves the platform default Wust data directory (library, thumbnails, manifests).
///
/// Windows uses `%LOCALAPPDATA%\Wust`. Unix platforms follow the XDG Base Directory
/// specification using lowercase `wust` under `$XDG_DATA_HOME` (default `~/.local/share`).
pub fn default_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .filter(|value| !value.is_empty())
            .map(|root| PathBuf::from(root).join("Wust"))
            .unwrap_or_else(|| PathBuf::from(".").join("Wust"))
    }
    #[cfg(not(windows))]
    {
        resolve_unix_xdg_dir(
            std::env::var_os("XDG_DATA_HOME").as_deref(),
            std::env::var_os("HOME").as_deref(),
            ".local/share",
            "wust",
        )
    }
}

/// Resolves a Unix XDG base directory according to the XDG Base Directory specification.
///
/// Per spec, an XDG variable is honored only when non-empty and absolute; otherwise it
/// falls back to `$HOME/<fallback_rel>`, or `./<app_dir>` if `$HOME` is unset.
pub fn resolve_unix_xdg_dir(
    xdg_var: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
    fallback_rel: &str,
    app_dir: &str,
) -> PathBuf {
    if let Some(dir) = xdg_var.filter(|value| !value.is_empty()).map(Path::new) {
        if dir.is_absolute() {
            return dir.join(app_dir);
        }
    }
    if let Some(home_dir) = home.filter(|value| !value.is_empty()).map(Path::new) {
        return home_dir.join(fallback_rel).join(app_dir);
    }
    PathBuf::from(".").join(app_dir)
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not read or write the library manifest: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error(
        "Unsupported library manifest schema version {found}; this version supports {supported}."
    )]
    UnsupportedSchema { found: u32, supported: u32 },
    #[error(
        "The managed path must be a non-empty relative path without parent or root components."
    )]
    InvalidManagedPath,
    #[error("Image import failed: {0}")]
    Image(#[from] wust_core::ImageValidationError),
    #[error("Image encoding failed: {0}")]
    ImageEncoding(#[from] image::ImageError),
    #[error("The selected image format cannot be stored by Wust.")]
    UnsupportedImageFormat,
    #[error("The selected animated media container is invalid or unsupported.")]
    UnsupportedMediaFormat,
    #[error("The managed file could not be safely resolved beneath the library directory.")]
    UnsafeManagedPath,
    #[error(
        "Unsupported virtual desktop settings schema version {found}; this version supports {supported}."
    )]
    UnsupportedVirtualDesktopSettingsSchema { found: u32, supported: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImportOutcome {
    Imported(LibraryEntry),
    Duplicate { existing_id: Uuid },
}

fn format_utc_rfc3339(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let time_of_day = unix_secs % 86_400;
    let hour = time_of_day / 3_600;
    let minute = (time_of_day % 3_600) / 60;
    let second = time_of_day % 60;

    // Howard Hinnant's civil_from_days algorithm (Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn now_utc_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format_utc_rfc3339(secs)
}

fn configured_media_tool(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from(fallback))
}

fn extract_video_frame(source: &Path) -> Option<Vec<u8>> {
    let ffprobe = configured_media_tool("WUST_FFPROBE_PATH", "ffprobe");
    let probe = Command::new(ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(source)
        .output()
        .ok()?;
    if !probe.status.success() {
        return None;
    }
    let duration = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .parse::<f64>()
        .ok()?;
    if !duration.is_finite() || duration <= 0.0 {
        return None;
    }
    let midpoint = format!("{:.3}", duration / 2.0);
    let ffmpeg = configured_media_tool("WUST_FFMPEG_PATH", "ffmpeg");
    let output = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            midpoint.as_str(),
            "-i",
        ])
        .arg(source)
        .args([
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ])
        .output()
        .ok()?;
    if !output.status.success() || image::load_from_memory(&output.stdout).is_err() {
        return None;
    }
    Some(output.stdout)
}

fn make_video_thumbnail(frame: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory(frame).ok()?;
    let thumbnail = image.thumbnail(480, 270).to_rgb8();
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(thumbnail)
        .write_to(&mut bytes, image::ImageFormat::Jpeg)
        .ok()?;
    Some(bytes.into_inner())
}

fn valid_animated_container(media_kind: MediaKind, extension: &str, bytes: &[u8]) -> bool {
    match media_kind {
        MediaKind::Image => false,
        MediaKind::Gif => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        MediaKind::Video => match extension {
            "mp4" | "m4v" | "mov" => bytes.get(4..8) == Some(b"ftyp"),
            "mkv" | "webm" => bytes.starts_with(b"\x1A\x45\xDF\xA3"),
            "avi" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"AVI "),
            _ => false,
        },
    }
}

/// Owns the manifest and directory layout for one Wust library.
#[derive(Debug, Clone)]
pub struct LibraryStore {
    root: PathBuf,
}

impl LibraryStore {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let root = root.into();
        fs::create_dir_all(root.join("library"))?;
        fs::create_dir_all(root.join("thumbnails"))?;

        let store = Self { root };
        if !store.manifest_path().is_file() {
            store.save_manifest(&LibraryManifest::default())?;
        } else {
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
    pub fn virtual_desktop_settings_path(&self) -> PathBuf {
        self.root.join("virtual-desktops.json")
    }

    /// Loads live-wallpaper assignment settings, returning defaults on first launch.
    pub fn load_virtual_desktop_settings(&self) -> Result<VirtualDesktopSettings, StorageError> {
        let path = self.virtual_desktop_settings_path();
        if !path.is_file() {
            return Ok(VirtualDesktopSettings::default());
        }

        let contents = fs::read_to_string(path)?;
        let settings: VirtualDesktopSettings = serde_json::from_str(&contents)?;
        if settings.schema_version != VIRTUAL_DESKTOP_SETTINGS_SCHEMA_VERSION {
            return Err(StorageError::UnsupportedVirtualDesktopSettingsSchema {
                found: settings.schema_version,
                supported: VIRTUAL_DESKTOP_SETTINGS_SCHEMA_VERSION,
            });
        }

        Ok(settings)
    }

    /// Atomically persists live-wallpaper mode and virtual-desktop assignments.
    pub fn save_virtual_desktop_settings(
        &self,
        settings: &VirtualDesktopSettings,
    ) -> Result<(), StorageError> {
        if settings.schema_version != VIRTUAL_DESKTOP_SETTINGS_SCHEMA_VERSION {
            return Err(StorageError::UnsupportedVirtualDesktopSettingsSchema {
                found: settings.schema_version,
                supported: VIRTUAL_DESKTOP_SETTINGS_SCHEMA_VERSION,
            });
        }

        fs::create_dir_all(&self.root)?;
        let serialized = serde_json::to_vec_pretty(settings)?;
        let mut temporary = NamedTempFile::new_in(&self.root)?;
        temporary.write_all(&serialized)?;
        temporary.as_file().sync_all()?;
        temporary
            .persist(self.virtual_desktop_settings_path())
            .map_err(|error| error.error)?;
        Ok(())
    }

    pub fn load_manifest(&self) -> Result<LibraryManifest, StorageError> {
        let mut file = File::open(self.manifest_path())?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;
        let manifest: LibraryManifest = serde_json::from_str(&contents)?;
        self.validate_schema(manifest.schema_version)?;
        Ok(manifest)
    }

    pub fn save_manifest(&self, manifest: &LibraryManifest) -> Result<(), StorageError> {
        self.validate_schema(manifest.schema_version)?;
        fs::create_dir_all(&self.root)?;
        let serialized = serde_json::to_vec_pretty(manifest)?;
        let mut temporary = NamedTempFile::new_in(&self.root)?;
        temporary.write_all(&serialized)?;
        temporary.as_file().sync_all()?;
        temporary
            .persist(self.manifest_path())
            .map_err(|error| error.error)?;
        Ok(())
    }

    fn validate_schema(&self, version: u32) -> Result<(), StorageError> {
        if version != MANIFEST_SCHEMA_VERSION {
            return Err(StorageError::UnsupportedSchema {
                found: version,
                supported: MANIFEST_SCHEMA_VERSION,
            });
        }
        Ok(())
    }

    pub fn resolve_managed_path(
        &self,
        managed_directory: &str,
        relative_path: &Path,
    ) -> Result<PathBuf, StorageError> {
        if relative_path.as_os_str().is_empty()
            || relative_path
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(StorageError::InvalidManagedPath);
        }

        let base = match managed_directory {
            "library" => self.library_dir(),
            "thumbnails" => self.thumbnails_dir(),
            _ => return Err(StorageError::InvalidManagedPath),
        };
        let canonical_root = self.root.canonicalize()?;
        let canonical_base = base.canonicalize()?;
        if !canonical_base.starts_with(&canonical_root) || canonical_base == canonical_root {
            return Err(StorageError::UnsafeManagedPath);
        }
        Ok(base.join(relative_path))
    }

    /// Imports a wallpaper according to its media type. Animated media is copied
    /// into the same managed collection; video thumbnails are extracted best-effort
    /// from the midpoint and fall back to a neutral placeholder when tools are unavailable.
    pub fn import_media_file(&self, source: &Path) -> Result<ImportOutcome, StorageError> {
        let extension = source
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match extension.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "bmp" => self.import_file(source),
            "gif" => self.import_animated_file(source, MediaKind::Gif, "gif"),
            "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => {
                self.import_animated_file(source, MediaKind::Video, &extension)
            }
            _ => Err(StorageError::UnsupportedMediaFormat),
        }
    }

    /// Processes wallpaper files independently; one invalid file does not abort the batch.
    pub fn import_media_files<I, P>(&self, sources: I) -> Vec<Result<ImportOutcome, StorageError>>
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        sources
            .into_iter()
            .map(|source| self.import_media_file(source.as_ref()))
            .collect()
    }

    fn import_animated_file(
        &self,
        source: &Path,
        media_kind: MediaKind,
        extension: &str,
    ) -> Result<ImportOutcome, StorageError> {
        if !source.is_file() {
            return Err(StorageError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Media file does not exist: {}", source.display()),
            )));
        }
        let mut source_file = File::open(source)?;
        let mut source_bytes = Vec::new();
        source_file.read_to_end(&mut source_bytes)?;
        if !valid_animated_container(media_kind, extension, &source_bytes) {
            return Err(StorageError::UnsupportedMediaFormat);
        }
        let digest = Sha256::digest(&source_bytes);
        let content_hash = format!("{digest:x}");
        let mut manifest = self.load_manifest()?;
        if let Some(existing) = manifest
            .entries
            .iter()
            .find(|entry| entry.content_hash == content_hash)
        {
            // Re-importing an older video can repair its placeholder or missing
            // thumbnail without creating a duplicate library entry.
            if media_kind == MediaKind::Video {
                if let Some(frame_bytes) = extract_video_frame(source) {
                    let poster_relative = PathBuf::from(format!("{}.poster.png", existing.id));
                    let poster_path = self.resolve_managed_path("library", &poster_relative)?;
                    let thumbnail_path =
                        self.resolve_managed_path("thumbnails", &existing.thumbnail_path)?;
                    let mut poster_temp = NamedTempFile::new_in(self.library_dir())?;
                    poster_temp.write_all(&frame_bytes)?;
                    poster_temp.as_file().sync_all()?;
                    poster_temp
                        .persist(poster_path)
                        .map_err(|error| error.error)?;
                    if let Some(thumbnail_bytes) = make_video_thumbnail(&frame_bytes) {
                        let mut thumbnail_temp = NamedTempFile::new_in(self.thumbnails_dir())?;
                        thumbnail_temp.write_all(&thumbnail_bytes)?;
                        thumbnail_temp.as_file().sync_all()?;
                        thumbnail_temp
                            .persist(thumbnail_path)
                            .map_err(|error| error.error)?;
                    }
                }
            }
            return Ok(ImportOutcome::Duplicate {
                existing_id: existing.id,
            });
        }

        let id = Uuid::new_v4();
        let media_relative = PathBuf::from(format!("{id}.{extension}"));
        let thumbnail_relative = PathBuf::from(format!("{id}.jpg"));
        let media_path = self.resolve_managed_path("library", &media_relative)?;
        let thumbnail_path = self.resolve_managed_path("thumbnails", &thumbnail_relative)?;
        let mut media_temp = NamedTempFile::new_in(self.library_dir())?;
        media_temp.write_all(&source_bytes)?;
        media_temp.as_file().sync_all()?;

        let extracted_frame = if media_kind == MediaKind::Video {
            extract_video_frame(source)
        } else {
            None
        };
        let extracted_thumbnail = extracted_frame.as_deref().and_then(make_video_thumbnail);
        let poster_relative = PathBuf::from(format!("{id}.poster.png"));
        let poster_path = self.resolve_managed_path("library", &poster_relative)?;
        let mut thumbnail_temp = NamedTempFile::new_in(self.thumbnails_dir())?;
        let mut writer = std::io::BufWriter::new(thumbnail_temp.as_file_mut());
        if let Some(thumbnail_bytes) = extracted_thumbnail {
            writer.write_all(&thumbnail_bytes)?;
        } else {
            let thumbnail = image::RgbaImage::from_fn(480, 270, |x, y| {
                let band = ((x / 24 + y / 24) % 2) as u8 * 5;
                image::Rgba([24 + band, 28 + band, 38 + band, 255])
            });
            image::DynamicImage::ImageRgba8(thumbnail)
                .write_to(&mut writer, image::ImageFormat::Jpeg)?;
        }
        writer.flush()?;
        drop(writer);
        thumbnail_temp.as_file().sync_all()?;
        let mut poster_temp = if let Some(frame_bytes) = extracted_frame.as_ref() {
            let mut temporary = NamedTempFile::new_in(self.library_dir())?;
            temporary.write_all(frame_bytes)?;
            temporary.as_file().sync_all()?;
            Some(temporary)
        } else {
            None
        };

        media_temp
            .persist(&media_path)
            .map_err(|error| error.error)?;
        if let Err(error) = thumbnail_temp.persist(&thumbnail_path) {
            let _ = fs::remove_file(&media_path);
            return Err(StorageError::Io(error.error));
        }
        if let Some(temporary) = poster_temp.take() {
            if let Err(error) = temporary.persist(&poster_path) {
                let _ = fs::remove_file(&media_path);
                let _ = fs::remove_file(&thumbnail_path);
                return Err(StorageError::Io(error.error));
            }
        }
        let original_name = source
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("unnamed-media")
            .to_owned();
        let entry = LibraryEntry {
            id,
            media_kind,
            original_name,
            image_path: media_relative,
            thumbnail_path: thumbnail_relative,
            format: extension.to_ascii_uppercase(),
            width: 0,
            height: 0,
            file_size_bytes: source_bytes.len() as u64,
            content_hash,
            imported_at: now_utc_rfc3339(),
            placement: WallpaperPlacement::default(),
            focal_point: FocalPoint::default(),
            favorite: false,
        };
        manifest.entries.push(entry.clone());
        if let Err(error) = self.save_manifest(&manifest) {
            let _ = fs::remove_file(&media_path);
            let _ = fs::remove_file(&thumbnail_path);
            return Err(error);
        }
        Ok(ImportOutcome::Imported(entry))
    }

    /// Imports a validated image by copying it into Wust-managed storage.
    /// The source file is never renamed, modified, or deleted.
    pub fn import_file(&self, source: &Path) -> Result<ImportOutcome, StorageError> {
        let loaded = load_image(source)?;
        let mut source_file = File::open(source)?;
        let mut source_bytes = Vec::new();
        source_file.read_to_end(&mut source_bytes)?;
        let digest = Sha256::digest(&source_bytes);
        let content_hash = format!("{digest:x}");

        let mut manifest = self.load_manifest()?;
        if let Some(existing) = manifest
            .entries
            .iter()
            .find(|entry| entry.content_hash == content_hash)
        {
            return Ok(ImportOutcome::Duplicate {
                existing_id: existing.id,
            });
        }

        let extension = match loaded.info.format.as_str() {
            "Png" => "png",
            "Jpeg" => "jpg",
            "WebP" => "webp",
            "Bmp" => "bmp",
            _ => return Err(StorageError::UnsupportedImageFormat),
        };
        let id = Uuid::new_v4();
        let image_name = format!("{id}.{extension}");
        let thumbnail_name = format!("{id}.jpg");
        let image_relative = PathBuf::from(&image_name);
        let thumbnail_relative = PathBuf::from(&thumbnail_name);
        let image_path = self.resolve_managed_path("library", &image_relative)?;
        let thumbnail_path = self.resolve_managed_path("thumbnails", &thumbnail_relative)?;

        let mut image_temp = NamedTempFile::new_in(self.library_dir())?;
        image_temp.write_all(&source_bytes)?;
        image_temp.as_file().sync_all()?;

        let thumbnail = if loaded.info.width > MAX_THUMBNAIL_DIMENSION
            || loaded.info.height > MAX_THUMBNAIL_DIMENSION
        {
            loaded
                .image
                .thumbnail(MAX_THUMBNAIL_DIMENSION, MAX_THUMBNAIL_DIMENSION)
        } else {
            loaded.image.clone()
        };
        let mut thumbnail_temp = NamedTempFile::new_in(self.thumbnails_dir())?;
        let mut thumbnail_writer = std::io::BufWriter::new(thumbnail_temp.as_file_mut());
        thumbnail.write_to(&mut thumbnail_writer, image::ImageFormat::Jpeg)?;
        thumbnail_writer.flush()?;
        drop(thumbnail_writer);
        thumbnail_temp.as_file().sync_all()?;

        image_temp
            .persist(&image_path)
            .map_err(|error| error.error)?;
        if let Err(error) = thumbnail_temp.persist(&thumbnail_path) {
            let _ = fs::remove_file(&image_path);
            return Err(StorageError::Io(error.error));
        }

        let original_name = source
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("unnamed-image")
            .to_owned();
        let entry = LibraryEntry {
            id,
            media_kind: MediaKind::Image,
            original_name,
            image_path: image_relative,
            thumbnail_path: thumbnail_relative,
            format: loaded.info.format,
            width: loaded.info.width,
            height: loaded.info.height,
            file_size_bytes: loaded.info.file_size_bytes,
            content_hash,
            imported_at: now_utc_rfc3339(),
            placement: WallpaperPlacement::default(),
            focal_point: FocalPoint::default(),
            favorite: false,
        };
        manifest.entries.push(entry.clone());

        if let Err(error) = self.save_manifest(&manifest) {
            let _ = fs::remove_file(&image_path);
            let _ = fs::remove_file(&thumbnail_path);
            return Err(error);
        }

        Ok(ImportOutcome::Imported(entry))
    }

    /// Processes files independently; one bad file does not abort the batch.
    pub fn import_files<I, P>(&self, sources: I) -> Vec<Result<ImportOutcome, StorageError>>
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        sources
            .into_iter()
            .map(|source| self.import_file(source.as_ref()))
            .collect()
    }

    /// Updates placement settings for a library entry and persists them in the manifest.
    pub fn update_placement(
        &self,
        id: Uuid,
        placement: WallpaperPlacement,
        focal_point: FocalPoint,
    ) -> Result<bool, StorageError> {
        let mut manifest = self.load_manifest()?;
        let Some(entry) = manifest.entries.iter_mut().find(|entry| entry.id == id) else {
            return Ok(false);
        };
        entry.placement = placement;
        entry.focal_point =
            FocalPoint::new(focal_point.x, focal_point.y).with_zoom(focal_point.zoom);
        self.save_manifest(&manifest)?;
        Ok(true)
    }

    /// Updates the favorite state for a library entry.
    pub fn update_favorite(&self, id: Uuid, favorite: bool) -> Result<bool, StorageError> {
        let mut manifest = self.load_manifest()?;
        let Some(entry) = manifest.entries.iter_mut().find(|entry| entry.id == id) else {
            return Ok(false);
        };
        entry.favorite = favorite;
        self.save_manifest(&manifest)?;
        Ok(true)
    }

    /// Persists the library entry currently applied as the static wallpaper.
    ///
    /// Passing `Some(id)` fails with `Ok(false)` if no matching entry exists.
    pub fn set_active_static_entry(&self, id: Option<Uuid>) -> Result<bool, StorageError> {
        let mut manifest = self.load_manifest()?;
        if let Some(target_id) = id {
            if !manifest.entries.iter().any(|entry| entry.id == target_id) {
                return Ok(false);
            }
        }
        manifest.active_static_entry_id = id;
        self.save_manifest(&manifest)?;
        Ok(true)
    }

    /// Returns the active static wallpaper entry when recorded and still present in the manifest.
    pub fn active_static_entry(&self) -> Result<Option<LibraryEntry>, StorageError> {
        let manifest = self.load_manifest()?;
        let Some(active_id) = manifest.active_static_entry_id else {
            return Ok(None);
        };
        Ok(manifest
            .entries
            .into_iter()
            .find(|entry| entry.id == active_id))
    }

    /// Removes only Wust-managed copies after checking canonical containment.
    pub fn remove(&self, id: Uuid) -> Result<bool, StorageError> {
        let mut manifest = self.load_manifest()?;
        let Some(index) = manifest.entries.iter().position(|entry| entry.id == id) else {
            return Ok(false);
        };
        let entry = manifest.entries[index].clone();
        let image = self.resolve_existing_managed_file("library", &entry.image_path)?;
        let thumbnail = self.resolve_existing_managed_file("thumbnails", &entry.thumbnail_path)?;
        let poster = self.resolve_existing_managed_file(
            "library",
            &PathBuf::from(format!("{}.poster.png", entry.id)),
        )?;

        manifest.entries.remove(index);
        if manifest.active_static_entry_id == Some(id) {
            manifest.active_static_entry_id = None;
        }
        self.save_manifest(&manifest)?;

        if image.exists() {
            fs::remove_file(image)?;
        }
        if thumbnail.exists() {
            fs::remove_file(thumbnail)?;
        }
        if poster.exists() {
            fs::remove_file(poster)?;
        }
        Ok(true)
    }

    pub fn resolve_existing_managed_file(
        &self,
        directory: &str,
        relative: &Path,
    ) -> Result<PathBuf, StorageError> {
        let candidate = self.resolve_managed_path(directory, relative)?;
        match fs::symlink_metadata(&candidate) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(candidate);
            }
            Err(error) => return Err(StorageError::Io(error)),
        }
        let base = match directory {
            "library" => self.library_dir(),
            "thumbnails" => self.thumbnails_dir(),
            _ => return Err(StorageError::InvalidManagedPath),
        };
        let canonical_base = base.canonicalize()?;
        let canonical_candidate = candidate.canonicalize()?;
        if !canonical_candidate.starts_with(canonical_base) || !canonical_candidate.is_file() {
            return Err(StorageError::UnsafeManagedPath);
        }
        Ok(canonical_candidate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat};
    use tempfile::tempdir;

    fn make_png(path: &Path, width: u32, height: u32) {
        DynamicImage::new_rgb8(width, height)
            .save_with_format(path, ImageFormat::Png)
            .unwrap();
    }

    #[test]
    fn open_creates_library_layout_and_empty_manifest() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path()).unwrap();
        assert!(store.library_dir().is_dir());
        assert!(store.thumbnails_dir().is_dir());
        assert_eq!(store.load_manifest().unwrap(), LibraryManifest::default());
    }

    #[test]
    fn manifest_survives_reopening_store() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path()).unwrap();
        let entry = LibraryEntry {
            id: Uuid::new_v4(),
            media_kind: MediaKind::Image,
            original_name: "wallpaper.png".to_owned(),
            image_path: PathBuf::from("image.png"),
            thumbnail_path: PathBuf::from("thumb.jpg"),
            format: "Png".to_owned(),
            width: 1920,
            height: 1080,
            file_size_bytes: 42,
            content_hash: "a".repeat(64),
            imported_at: "2026-12-24T00:00:00Z".to_owned(),
            placement: WallpaperPlacement::default(),
            focal_point: FocalPoint::default(),
            favorite: false,
        };
        store
            .save_manifest(&LibraryManifest {
                schema_version: MANIFEST_SCHEMA_VERSION,
                active_static_entry_id: None,
                entries: vec![entry.clone()],
            })
            .unwrap();
        assert_eq!(
            LibraryStore::open(temp.path())
                .unwrap()
                .load_manifest()
                .unwrap()
                .entries,
            vec![entry]
        );
    }

    #[test]
    fn old_manifest_without_placement_fields_loads_with_defaults() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path()).unwrap();
        let id = Uuid::new_v4();
        let manifest = format!(
            r#"{{"schema_version":1,"entries":[{{"id":"{id}","original_name":"old.png","image_path":"old.png","thumbnail_path":"old.jpg","format":"Png","width":1,"height":1,"file_size_bytes":1,"content_hash":"{}","imported_at":"2026-12-24T00:00:00Z"}}]}}"#,
            "a".repeat(64)
        );
        fs::write(store.manifest_path(), manifest).unwrap();

        let loaded = store.load_manifest().unwrap();
        assert_eq!(loaded.entries[0].media_kind, MediaKind::Image);
        assert_eq!(loaded.entries[0].placement, WallpaperPlacement::default());
        assert_eq!(loaded.entries[0].focal_point, FocalPoint::default());
        assert!(!loaded.entries[0].favorite);
    }

    #[test]
    fn rejects_unknown_manifest_schema() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path()).unwrap();
        fs::write(
            store.manifest_path(),
            r#"{"schema_version":99,"entries":[]}"#,
        )
        .unwrap();
        assert!(matches!(
            LibraryStore::open(temp.path()),
            Err(StorageError::UnsupportedSchema { found: 99, .. })
        ));
    }

    #[test]
    fn rejects_paths_that_can_escape_managed_directories() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path()).unwrap();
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
    }

    #[cfg(unix)]
    #[test]
    fn rejects_managed_directory_symlink_escape() {
        use std::os::unix::fs::symlink;

        let temp = tempdir().unwrap();
        let root = temp.path().join("store");
        let outside = temp.path().join("outside");
        let store = LibraryStore::open(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::remove_dir(root.join("library")).unwrap();
        symlink(&outside, root.join("library")).unwrap();

        assert!(matches!(
            store.resolve_managed_path("library", Path::new("escaped.png")),
            Err(StorageError::UnsafeManagedPath)
        ));
    }

    #[test]
    fn animated_media_uses_the_same_manifest_and_deduplicates_by_content() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("loop.mp4");
        let mut bytes = vec![0_u8; 16];
        bytes[4..8].copy_from_slice(b"ftyp");
        bytes[8..12].copy_from_slice(b"isom");
        fs::write(&source, &bytes).unwrap();

        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let ImportOutcome::Imported(entry) = store.import_media_file(&source).unwrap() else {
            panic!("expected first animated media import");
        };
        assert_eq!(entry.media_kind, MediaKind::Video);
        assert_eq!(entry.format, "MP4");
        assert_eq!(entry.width, 0);
        assert_eq!(entry.height, 0);
        assert!(store
            .resolve_existing_managed_file("library", &entry.image_path)
            .unwrap()
            .is_file());
        assert!(store
            .resolve_existing_managed_file("thumbnails", &entry.thumbnail_path)
            .unwrap()
            .is_file());

        assert_eq!(
            store.import_media_file(&source).unwrap(),
            ImportOutcome::Duplicate {
                existing_id: entry.id
            }
        );
        assert_eq!(store.load_manifest().unwrap().entries.len(), 1);
    }

    #[test]
    fn rejects_animated_media_with_invalid_container_signature() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("not-a-video.mp4");
        fs::write(&source, b"this is not an mp4 container").unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();

        assert!(matches!(
            store.import_media_file(&source),
            Err(StorageError::UnsupportedMediaFormat)
        ));
        assert!(store.load_manifest().unwrap().entries.is_empty());
    }

    #[test]
    fn import_copies_source_and_generates_bounded_thumbnail() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("portrait.png");
        make_png(&source, 1200, 2400);
        let original = fs::read(&source).unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let outcome = store.import_file(&source).unwrap();
        let ImportOutcome::Imported(entry) = outcome else {
            panic!("expected import")
        };
        let managed = store
            .resolve_managed_path("library", &entry.image_path)
            .unwrap();
        let thumbnail = store
            .resolve_managed_path("thumbnails", &entry.thumbnail_path)
            .unwrap();
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&managed).unwrap(), original);
        let decoded = image::open(thumbnail).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (240, 480));
    }

    #[test]
    fn duplicate_content_is_detected_across_different_names() {
        let temp = tempdir().unwrap();
        let first = temp.path().join("first.png");
        let second = temp.path().join("renamed.png");
        make_png(&first, 16, 9);
        fs::copy(&first, &second).unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        assert!(matches!(
            store.import_file(&first).unwrap(),
            ImportOutcome::Imported(_)
        ));
        assert!(matches!(
            store.import_file(&second).unwrap(),
            ImportOutcome::Duplicate { .. }
        ));
        assert_eq!(store.load_manifest().unwrap().entries.len(), 1);
    }

    #[test]
    fn small_thumbnail_is_not_upscaled() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("small.png");
        make_png(&source, 120, 60);
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let ImportOutcome::Imported(entry) = store.import_file(&source).unwrap() else {
            panic!("expected import")
        };
        let thumbnail = store
            .resolve_managed_path("thumbnails", &entry.thumbnail_path)
            .unwrap();
        let decoded = image::open(thumbnail).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (120, 60));
    }

    #[test]
    fn corrupt_image_does_not_create_manifest_entry_or_managed_files() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("corrupt.png");
        fs::write(&source, b"not an image").unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();

        assert!(store.import_file(&source).is_err());
        assert!(store.load_manifest().unwrap().entries.is_empty());
        assert_eq!(fs::read_dir(store.library_dir()).unwrap().count(), 0);
        assert_eq!(fs::read_dir(store.thumbnails_dir()).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn remove_rejects_file_symlink_escape() {
        use std::os::unix::fs::symlink;

        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let outside = temp.path().join("outside.png");
        make_png(&outside, 10, 10);
        symlink(&outside, store.library_dir().join("linked.png")).unwrap();
        let entry = LibraryEntry {
            id: Uuid::new_v4(),
            media_kind: MediaKind::Image,
            original_name: "linked.png".to_owned(),
            image_path: PathBuf::from("linked.png"),
            thumbnail_path: PathBuf::from("missing.jpg"),
            format: "Png".to_owned(),
            width: 10,
            height: 10,
            file_size_bytes: fs::metadata(&outside).unwrap().len(),
            content_hash: "b".repeat(64),
            imported_at: "2026-12-24T00:00:00Z".to_owned(),
            placement: WallpaperPlacement::default(),
            focal_point: FocalPoint::default(),
            favorite: false,
        };
        store
            .save_manifest(&LibraryManifest {
                schema_version: MANIFEST_SCHEMA_VERSION,
                active_static_entry_id: None,
                entries: vec![entry.clone()],
            })
            .unwrap();

        assert!(matches!(
            store.remove(entry.id),
            Err(StorageError::UnsafeManagedPath)
        ));
        assert!(outside.is_file());
        assert_eq!(store.load_manifest().unwrap().entries, vec![entry]);
    }

    #[test]
    fn placement_settings_survive_manifest_reopening() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("wallpaper.png");
        make_png(&source, 1200, 800);
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let ImportOutcome::Imported(entry) = store.import_file(&source).unwrap() else {
            panic!("expected import")
        };

        let focal = FocalPoint::new(0.25, 0.8).with_zoom(2.25);
        assert!(store
            .update_placement(entry.id, WallpaperPlacement::Fit, focal)
            .unwrap());

        let reopened = LibraryStore::open(store.root()).unwrap();
        let saved = reopened.load_manifest().unwrap().entries.remove(0);
        assert_eq!(saved.placement, WallpaperPlacement::Fit);
        assert_eq!(saved.focal_point, focal);
    }

    #[test]
    fn favorite_state_survives_manifest_reopening() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("favorite.png");
        make_png(&source, 32, 18);
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let ImportOutcome::Imported(entry) = store.import_file(&source).unwrap() else {
            panic!("expected import")
        };

        assert!(store.update_favorite(entry.id, true).unwrap());
        let reopened = LibraryStore::open(store.root()).unwrap();
        let saved = reopened.load_manifest().unwrap().entries.remove(0);
        assert!(saved.favorite);
    }

    #[test]
    fn remove_deletes_only_managed_copy() {
        let temp = tempdir().unwrap();
        let source = temp.path().join("source.png");
        make_png(&source, 20, 10);
        let original = fs::read(&source).unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let ImportOutcome::Imported(entry) = store.import_file(&source).unwrap() else {
            panic!("expected import")
        };
        assert!(store.remove(entry.id).unwrap());
        assert_eq!(fs::read(source).unwrap(), original);
        assert!(store.load_manifest().unwrap().entries.is_empty());
    }

    #[test]
    fn virtual_desktop_settings_default_and_round_trip() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let mut settings = store.load_virtual_desktop_settings().unwrap();
        assert_eq!(settings, VirtualDesktopSettings::default());

        settings.set_global_media(Some("global-media".to_owned()));
        settings.assign_desktop("desktop-guid-a", Some("media-a".to_owned()));
        settings.assign_desktop("desktop-guid-b", Some("media-b".to_owned()));
        store.save_virtual_desktop_settings(&settings).unwrap();

        let reopened = LibraryStore::open(store.root()).unwrap();
        assert_eq!(reopened.load_virtual_desktop_settings().unwrap(), settings);
    }

    #[test]
    fn virtual_desktop_settings_reject_unknown_schema() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        fs::write(
            store.virtual_desktop_settings_path(),
            r#"{"schema_version":99,"mode":"global"}"#,
        )
        .unwrap();
        assert!(matches!(
            store.load_virtual_desktop_settings(),
            Err(StorageError::UnsupportedVirtualDesktopSettingsSchema { found: 99, .. })
        ));
    }

    #[test]
    fn virtual_desktop_settings_are_independent_from_library_manifest() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let mut settings = VirtualDesktopSettings::default();
        settings.set_global_media(Some("media-a".to_owned()));
        store.save_virtual_desktop_settings(&settings).unwrap();

        assert!(store.manifest_path().is_file());
        assert!(store.virtual_desktop_settings_path().is_file());
        assert!(store.load_manifest().unwrap().entries.is_empty());
    }

    #[test]
    fn xdg_resolution_honors_spec_for_absolute_relative_and_missing_values() {
        use std::ffi::OsStr;

        assert_eq!(
            resolve_unix_xdg_dir(
                Some(OsStr::new("/custom/data")),
                Some(OsStr::new("/home/alice")),
                ".local/share",
                "wust",
            ),
            PathBuf::from("/custom/data/wust")
        );
        assert_eq!(
            resolve_unix_xdg_dir(
                Some(OsStr::new("relative/path")),
                Some(OsStr::new("/home/alice")),
                ".local/share",
                "wust",
            ),
            PathBuf::from("/home/alice/.local/share/wust")
        );
        assert_eq!(
            resolve_unix_xdg_dir(
                Some(OsStr::new("")),
                Some(OsStr::new("/home/alice")),
                ".cache",
                "wust",
            ),
            PathBuf::from("/home/alice/.cache/wust")
        );
        assert_eq!(
            resolve_unix_xdg_dir(None, None, ".local/share", "wust"),
            PathBuf::from("./wust")
        );
    }

    #[test]
    fn active_static_entry_defaults_none_round_trips_and_clears_on_remove() {
        let temp = tempdir().unwrap();
        let store = LibraryStore::open(temp.path().join("store")).unwrap();
        let first = temp.path().join("first.png");
        let second = temp.path().join("second.png");
        make_png(&first, 16, 16);
        make_png(&second, 32, 16);

        let ImportOutcome::Imported(entry_a) = store.import_file(&first).unwrap() else {
            panic!("expected import")
        };
        let ImportOutcome::Imported(entry_b) = store.import_file(&second).unwrap() else {
            panic!("expected import")
        };

        assert!(store.active_static_entry().unwrap().is_none());
        assert!(!store.set_active_static_entry(Some(Uuid::new_v4())).unwrap());

        assert!(store.set_active_static_entry(Some(entry_a.id)).unwrap());
        let reopened = LibraryStore::open(store.root()).unwrap();
        assert_eq!(
            reopened.active_static_entry().unwrap().map(|e| e.id),
            Some(entry_a.id)
        );

        assert!(reopened.remove(entry_b.id).unwrap());
        assert_eq!(
            reopened.active_static_entry().unwrap().map(|e| e.id),
            Some(entry_a.id)
        );

        assert!(reopened.remove(entry_a.id).unwrap());
        assert!(reopened.active_static_entry().unwrap().is_none());
    }

    #[test]
    fn formats_utc_rfc3339_timestamps_accurately() {
        assert_eq!(format_utc_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc_rfc3339(951_868_799), "2000-02-29T23:59:59Z");
        assert_eq!(format_utc_rfc3339(1_709_210_096), "2024-02-29T12:34:56Z");
        assert_eq!(format_utc_rfc3339(1_798_363_281), "2026-12-27T09:21:21Z");
        assert_eq!(format_utc_rfc3339(4_107_542_400), "2100-03-01T00:00:00Z");
    }
}
