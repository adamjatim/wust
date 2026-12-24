# Architecture

Wust uses a small Cargo workspace with four responsibilities:

1. **wust-app** owns the desktop UI and user interaction.
2. **wust-core** contains platform-independent image validation and metadata extraction.
3. **wust-storage** owns the local wallpaper library's filesystem layout and versioned metadata manifest.
4. **wust-platform-windows** contains Windows-specific wallpaper application behavior.

The UI depends on the core, storage, and platform crates. The storage crate may use core image-domain functionality, but core must not depend on storage, the UI, or operating-system integration. Platform-specific behavior stays behind the platform crate API.

## Static wallpaper flow

1. The user selects an image through the native file picker.
2. The core crate validates the file, decodes its dimensions, and reports its format and file size.
3. The application displays the image in a dedicated preview area.
4. The user selects Fill, Fit, Stretch, or Center placement. Fill also accepts a normalized focal point so the crop can preserve an off-center subject.
5. The core placement engine renders the selected image to the primary display dimensions. The preview uses the same placement and focal-point rules.
6. On explicit user action, the Windows platform crate saves the rendered result as BMP in `%LOCALAPPDATA%\\Wust`.
7. The platform crate calls the Windows desktop wallpaper API.

The cached BMP is retained because Windows needs a stable file path after the operation returns.

## Local library storage

The v0.3 storage crate `wust-storage` creates the managed `library/` and `thumbnails/` directories and maintains a schema-versioned `manifest.json`. It copies imported images, detects duplicates by SHA-256, generates JPEG thumbnails bounded to 480 px, and supports managed-item removal. Manifest updates are written to a sibling temporary file, synced, and atomically persisted.

Each library entry also stores its placement mode and normalized focal point so the crop choice can be restored when the image is selected again. The manifest stores relative managed paths. Path resolution rejects absolute paths and parent/root components, verifies that managed directories remain beneath the canonical Wust root, and verifies canonical containment of existing managed files before reading or removing them. This prevents directory and file symlinks from redirecting managed operations outside the library root.

The library's image files remain ordinary files. The manifest stores metadata rather than image blobs. Import and thumbnail generation are implemented in the storage API. The UI exposes multi-file import and gallery selection; richer library management and recovery UX remain subsequent work.

## UI responsibilities

The application UI is split into three areas:

- The header identifies Wust and the current milestone.
- The control sidebar contains library import and selection, wallpaper application, placement and focal-point controls, and image details.
- The central area renders the selected image preview.

Preview modes affect only how the image is displayed in the application. They do not modify the source image or the file applied as the desktop wallpaper.

## Future work

Animated wallpaper support is intentionally separate and will require research into desktop window hosting (including WorkerW behavior), media playback lifecycle, and resource cleanup before being considered production-ready.
