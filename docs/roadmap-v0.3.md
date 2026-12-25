# v0.3.0 design — Local Wallpaper Library

**Milestone:** v0.3.0  
**Status:** implementation baseline delivered on dev; remaining checklist items are validation/acceptance work. Virtual-desktop and animated-media features belong to v0.4, not this milestone.  
**Target branch:** `dev`

## 1. Goal and scope

Introduce a dependable local wallpaper library. Users can import supported images, browse the collection, inspect metadata, apply an item as the Windows desktop wallpaper, and remove an item managed by Wust.

The milestone is deliberately limited to a safe local import/apply/remove lifecycle. It does not attempt to become a full image organizer.

### In scope

- Import one or multiple PNG, JPEG, WebP, and BMP files.
- Copy imported files into Wust-managed storage; never move or alter originals.
- Persist a library index across application restarts.
- Generate and cache gallery thumbnails during import.
- Browse a simple gallery and inspect basic metadata.
- Apply a library item through the existing Windows platform integration.
- Remove a managed library item with explicit confirmation.
- Choose wallpaper placement: Fill, Fit, Stretch, or Center.
- Adjust a normalized focal point and aspect-preserving crop zoom for Fill; drag the dashed crop viewport directly in the preview.
- Detect missing or damaged managed files and report recoverable errors.
- Search the gallery and persist favorite/bookmark state.
- Decode gallery thumbnails asynchronously with bounded concurrency and bounded UI texture dimensions.
- Keep preview decoding and final Apply rendering off the UI thread.

### Explicitly out of scope

- Animated wallpapers, cloud sync, accounts, remote discovery.
- Automatic scanning or watching of arbitrary folders.
- Editing, transcoding, or modifying source images.
- Folders, tags, smart collections, and advanced query syntax.
- User-configurable library locations.
- Importing directories recursively.

## 2. Product decisions

The following choices resolve the initial design questions and form the v0.3 implementation baseline.

| Question | Decision | Reason |
|---|---|---|
| Multiple import | Yes; allow selecting multiple files in one operation | A library is much more useful when users can seed it in one pass. |
| Duplicate detection | SHA-256 content hash | Detects identical content even when filenames or source paths differ. |
| Metadata persistence | Versioned JSON manifest | The first library is small and single-user. JSON avoids introducing a database engine and keeps backup/recovery transparent. |
| Thumbnail generation | At import time | Gallery rendering stays predictable and does not repeatedly decode full-resolution images. |
| Organization features | Basic favorites and filename/format/resolution search are included; defer folders, tags, smart collections, and advanced query syntax | Keep the first library iteration small and testable. |
| Library location | Default per-user local application data directory | Avoid adding relocation and permission edge cases before the basic lifecycle is stable. |

If manifest size, concurrent access, or migration requirements grow materially, SQLite can be reconsidered in a later milestone. Do not add SQLite pre-emptively.

## 3. Storage contract

Use the per-user local application data directory:

```text
%LOCALAPPDATA%/Wust/
├── library/
│   └── <managed-id>.<ext>
├── thumbnails/
│   └── <managed-id>.jpg
├── manifest.json
└── wallpaper.bmp
```

- `library/` contains copies owned and managed by Wust.
- `thumbnails/` contains generated JPEG previews, not replacements for source images.
- `manifest.json` is the authoritative index. Manifest writes use a uniquely named temporary sibling file, which is removed after replacement.
- `wallpaper.bmp` remains the existing Windows platform cache and is not part of the library.
- Managed filenames use generated UUIDs; never use an imported filename as a storage path.
- Preserve the original filename for display and metadata.
- Store relative managed paths in the manifest; resolve them under the Wust data directory.
- Reject manifest paths that escape their expected managed subdirectories.

### Manifest schema

The manifest must have an explicit schema version and a list of entries. Each entry stores:

- Stable UUID.
- Original display filename.
- Relative managed image path.
- Relative thumbnail path.
- Detected image format.
- Width and height in pixels.
- File size in bytes.
- SHA-256 content hash.
- Import timestamp in UTC.

Use serde serialization. Unknown future schema versions must produce a clear unsupported-version error; do not silently overwrite them. Missing optional files should be surfaced as broken/missing entries rather than crashing the application.

### Atomic manifest writes

Write the complete new manifest to a temporary file in the same directory, flush it, then replace the old manifest. Never truncate the only valid manifest before the replacement is ready. Keep the operation single-process for v0.3; cross-process locking is out of scope.

## 4. Import lifecycle and failure handling

For each selected file:

1. Validate and decode using the existing `wust-core` image support.
2. Calculate SHA-256 from the source bytes.
3. Check the manifest for an existing content hash. If found, report it as a duplicate and do not create another entry.
4. Generate a UUID and copy the source into a temporary managed file.
5. Generate a bounded JPEG thumbnail into a temporary thumbnail file.
6. Move the completed temporary files into their final managed paths.
7. Add the metadata entry and atomically persist the manifest.
8. Refresh the gallery.

The source file must never be renamed, modified, or deleted. A failed import must not leave a visible manifest entry. Clean up temporary or newly-created managed files when a later step fails. For multi-file imports, report per-file outcomes; one invalid file must not cancel successful independent imports.

Use a maximum thumbnail dimension of 480 pixels while preserving aspect ratio. Do not upscale small images. Thumbnail generation must not replace or recompress the managed original.

## 5. Wallpaper placement and crop

Wallpaper placement is part of the v0.3 apply pipeline, not a Windows-only setting. The platform-independent wust-core renderer receives the source image, target display dimensions, placement mode, and focal point, then returns a rendered image at the exact target resolution.

| Mode | Behavior |
|---|---|
| Fill | Preserve aspect ratio, cover the target, crop overflow around the focal point. |
| Fit | Preserve the whole image and letterbox unused space with black. |
| Stretch | Resize to the target dimensions, allowing distortion. |
| Center | Keep source pixel dimensions and center it; clip overflow or show black margins. |

Focal coordinates are normalized from 0.0 to 1.0. The default is the image center. The preview uses the primary display aspect ratio and the same crop/focal/zoom rules as the renderer. The dashed crop viewport is non-destructive. Dragging moves the crop selection; the crop zoom slider shrinks the selected region without changing its aspect ratio, allowing the user to reposition it along both axes. Horizontal and vertical focal sliders provide fine adjustment. The initial Windows implementation targets the primary display. Multi-monitor per-display placement is deferred.

## 6. Apply and remove lifecycle

### Apply

- Resolve the selected entry's managed image path.
- Verify that the file still exists and can be read.
- Pass the path to the existing Windows platform wallpaper function.
- Keep the library entry after applying it.
- Report platform errors through the existing UI status mechanism.

### Remove

- Show a confirmation that explicitly says Wust's managed copy will be deleted and the original imported file will remain untouched.
- Delete only paths resolved and verified beneath Wust's managed `library/` and `thumbnails/` directories.
- Never accept an arbitrary path from the manifest as a deletion target.
- Persist the updated manifest and clean up the managed files with recoverable error handling.
- If deletion or manifest persistence fails, retain enough state to report the problem; do not claim successful removal.
- Removing an item must not change the currently applied desktop wallpaper.

## 7. Architecture and crate responsibilities

Keep the existing separation of concerns and add a storage crate because persistence, import transactions, and filesystem safety are now substantial independently testable responsibilities.

- **wust-app:** gallery, file picker, selection, confirmation dialogs, and status presentation.
- **wust-core:** image validation/decoding and reusable image metadata; no egui, storage manifest, or Windows API dependency.
- **wust-storage (new):** managed library paths, manifest schema and persistence, duplicate detection, import/copy lifecycle, thumbnail generation, list and remove operations.
- **wust-platform-windows:** Windows-specific wallpaper application only.

Dependency direction:

```text
wust-app
  ├── wust-core
  ├── wust-storage ──> wust-core
  └── wust-platform-windows
```

Do not make `wust-core` depend on `wust-storage`, egui, or Windows APIs. Storage tests must run without launching the desktop UI. Keep the new crate focused; do not introduce an abstraction-heavy repository/service framework.

## 8. Suggested implementation sequence

1. **Storage foundation:** add `wust-storage`, storage directory resolution, manifest types, schema versioning, and atomic writes.
2. **Import engine:** safe copy, SHA-256 duplicate detection, thumbnail generation, rollback/cleanup, and multi-file outcomes.
3. **Library queries:** list entries, detect missing files, and remove managed entries safely.
4. **UI gallery:** empty state, import action, thumbnail grid, selection, metadata details, and per-file import feedback.
5. **Apply integration:** apply selected managed file using the existing platform crate.
6. **Removal UX:** confirmation and clear success/failure reporting.
7. **Hardening:** regression tests, Windows manual testing, documentation, and release audit.

Keep commits small and independently testable. Preserve `dev` as the integration branch; use short-lived feature branches only when they materially help isolate work.

## 9. Acceptance criteria

- [x] Import one or multiple supported image files.
- [x] Invalid/corrupt/unsupported files produce per-file errors.
- [x] Import never modifies, moves, or deletes source files.
- [x] Identical content is detected by SHA-256, regardless of filename.
- [x] Imported files and manifest entries survive application restarts.
- [x] Manifest writes are atomic and schema-versioned.
- [x] Thumbnails are generated without modifying managed originals.
- [x] Gallery list displays imported items and basic metadata.
- [ ] Missing managed files are detected and reported without crashing.
- [x] A library item can be selected and applied with placement options.
- [x] Placement mode, focal point, and crop zoom are saved per library entry and restored on selection.
- [x] Removing an item deletes only Wust-managed files and its manifest entry.
- [x] Removal does not delete or modify the original source file.
- [x] Storage operations have automated tests independent of the GUI.
- [ ] Existing v0.2 image preview and wallpaper application behavior remains functional.

## 10. Required test coverage

At minimum, cover:

- Manifest creation, load, schema-version rejection, and atomic replacement.
- Empty library and listing multiple entries.
- Successful import and persistence after reopening the store.
- Invalid image and unreadable source handling.
- Duplicate content under different filenames.
- Thumbnail dimensions, aspect ratio, and no-upscale behavior.
- Failure cleanup at each import stage.
- Missing image and missing thumbnail behavior.
- Remove success, remove failure, and path traversal attempts.
- Source file remains byte-for-byte unchanged after import and remove.

Use temporary directories in tests. Never write test data into the real user application-data directory.

## 11. Documentation requirements

Update README and user documentation to explain:

- Supported image formats.
- Where Wust stores the managed library and manifest.
- That importing copies files and leaves originals untouched.
- That removing an entry deletes only Wust's managed copy.
- How to back up and restore the library directory.
- What happens when a managed file is manually moved or deleted.

