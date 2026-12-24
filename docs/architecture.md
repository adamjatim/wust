# Architecture

Wust uses a small Cargo workspace with three responsibilities:

1. **wust-app** owns the desktop UI and user interaction.
2. **wust-core** contains platform-independent domain logic, beginning with image validation and metadata extraction.
3. **wust-platform-windows** contains Windows-specific wallpaper application behavior.

The UI depends on the core and platform crates. The core crate must not depend on the UI or operating-system integration. Platform-specific behavior stays behind the platform crate API.

## Static wallpaper flow

1. The user selects an image through the native file picker.
2. The core crate validates the file, decodes its dimensions, and reports its format and file size.
3. The application displays the image in a dedicated preview area.
4. The user can preview the image using Fit, Fill, or Actual size mode.
5. On explicit user action, the Windows platform crate converts the source image to BMP in `%LOCALAPPDATA%\\Wust`.
6. The platform crate calls the Windows desktop wallpaper API.

The cached BMP is retained because Windows needs a stable file path after the operation returns.

## UI responsibilities

The application UI is split into three areas:

- The header identifies Wust and the current milestone.
- The control sidebar contains image selection, wallpaper application, preview mode, and image details.
- The central area renders the selected image preview.

Preview modes affect only how the image is displayed in the application. They do not modify the source image or the file applied as the desktop wallpaper.

## Future work

The proposed v0.3 Wallpaper Management milestone introduces a local library, import flow, metadata persistence, and safe removal of Wust-managed copies. See [roadmap-v0.3.md](roadmap-v0.3.md) for the design draft. The proposal favors keeping the original source files untouched and retaining current crate boundaries until storage complexity justifies a dedicated crate.

Animated wallpaper support is intentionally separate and will require research into desktop window hosting (including WorkerW behavior), media playback lifecycle, and resource cleanup before being considered production-ready.
