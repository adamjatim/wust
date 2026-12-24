# Architecture

Wust uses a small Cargo workspace with three responsibilities:

1. **wust-app** owns the desktop UI and user interaction.
2. **wust-core** contains platform-independent domain logic, beginning with image validation.
3. **wust-platform-windows** contains Windows-specific wallpaper application behavior.

The UI depends on the core and platform crates. The core crate must not depend on the UI or operating-system integration. Platform-specific behavior stays behind the platform crate API.

## Static wallpaper flow

1. The user selects an image through the native file picker.
2. The core crate validates the file and decodes its image dimensions.
3. The application displays a preview.
4. On explicit user action, the Windows platform crate converts the source image to BMP in `%LOCALAPPDATA%\Wust`.
5. The platform crate calls the Windows desktop wallpaper API.

The cached BMP is retained because Windows needs a stable file path after the operation returns.

## Future work

Animated wallpaper support is intentionally separate. It will require research into desktop window hosting (including WorkerW behavior), media playback lifecycle, and resource cleanup before being considered production-ready.
