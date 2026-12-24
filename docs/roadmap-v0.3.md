# v0.3.0 design draft — Wallpaper Management

**Milestone:** v0.3.0  
**Status:** proposal for discussion; not an implementation contract.

## 1. Goal

Introduce a local wallpaper library so users can import images into Wust, browse the collection, inspect image details, and apply an item without repeatedly locating the original file.

The v0.3 milestone should build on the existing static-wallpaper workflow. Animated playback remains out of scope and belongs to the later research milestone.

## 2. Proposed user experience

### Library view

- Show imported wallpapers in a simple gallery.
- Display a thumbnail, filename, dimensions, and format where available.
- Provide an empty state with a clear Import action.
- Allow selecting an item to inspect details and apply it.

### Import flow

1. User chooses one or more image files.
2. Wust validates supported formats using wust-core.
3. Wust copies accepted files into an application-managed library directory.
4. Wust records metadata for each imported item.
5. The gallery refreshes and shows the imported wallpaper.

The initial design should prefer **copy into the Wust library**, not moving or deleting the user's original file. This keeps source data safe and makes ownership semantics predictable.

### Apply flow

- Applying an item from the library uses its managed file path.
- The Windows platform crate remains responsible for applying a static wallpaper.
- The UI reports success or failure through the existing status mechanism.
- The library entry remains available after applying it.

### Remove flow

- Removing an item removes it from the Wust library and its index.
- It must never delete the original source file that was imported.
- The UI should clearly communicate that the managed library copy will be removed.
- Confirmation is recommended before permanent deletion.

## 3. Proposed storage layout

A possible Windows layout:

    %LOCALAPPDATA%/Wust/
    ├── library/
    │   ├── <managed-id>.<ext>
    │   └── ...
    ├── thumbnails/
    │   ├── <managed-id>.jpg
    │   └── ...
    └── wallpaper.bmp

The existing wallpaper.bmp cache remains a platform-application artifact. Library originals and thumbnails should be separate from this cache.

Use generated stable IDs for managed filenames rather than trusting imported filenames as unique paths. Preserve the original display filename as metadata.

## 4. Metadata and persistence

The library needs to persist at least:

- Stable item ID.
- Original display filename.
- Managed file path or relative storage key.
- Image format.
- Width and height.
- File size.
- Import timestamp.

A small SQLite database is a reasonable candidate for the metadata index, but this is a design option, not a decision already made. Before implementation, compare SQLite with a simpler manifest format against migration needs, corruption recovery, concurrency, and dependency cost.

The image file itself should remain an ordinary file in the managed library; avoid storing full image blobs in the metadata database.

## 5. Architecture direction

Keep current crate boundaries unless implementation complexity justifies a new crate:

- wust-app: gallery, import interaction, selection, confirmation, and status UI.
- wust-core: image validation and reusable library-domain types/rules.
- wust-platform-windows: Windows-specific wallpaper application only.
- Optional future wust-storage crate: filesystem and metadata persistence if storage logic grows beyond a small, testable module.

Do not make wust-core depend on egui or Windows APIs. Storage behavior should be testable without launching the desktop UI.

## 6. Suggested implementation slices

1. **Storage contract:** define library item metadata, managed directory, stable IDs, and import-copy semantics.
2. **Persistence:** implement metadata create/list/remove and tests for missing files or stale records.
3. **Import:** support one or multiple images, validation, duplicate handling, and safe copy behavior.
4. **Gallery:** render imported entries and empty/loading/error states.
5. **Apply from library:** connect selected entries to the existing platform API.
6. **Remove:** remove only the managed copy and its metadata, with confirmation.
7. **Documentation:** explain library location, backup implications, and recovery from a missing or moved managed file.

## 7. Acceptance criteria proposal

- [ ] User can import supported PNG, JPEG, WebP, and BMP images.
- [ ] Invalid files are rejected with a useful error and do not create broken library entries.
- [ ] Importing never modifies or deletes the source file.
- [ ] Imported entries persist after restarting Wust.
- [ ] Gallery displays imported items and their basic metadata.
- [ ] A library item can be applied as the Windows desktop wallpaper.
- [ ] Removing an item deletes only the Wust-managed copy and its metadata.
- [ ] Missing managed files are detected and reported without crashing.
- [ ] Storage logic has automated tests that do not require the GUI.
- [ ] Existing v0.2 static wallpaper behavior remains functional.

## 8. Open design questions

Resolve these before implementation begins:

1. Should v0.3 support importing multiple files in one operation?
2. Should duplicate detection use file hashes, canonical paths, or only user-visible filename checks?
3. Is SQLite justified for the first library iteration, or should the first version use a simpler manifest?
4. Should thumbnails be generated at import time or lazily when the gallery needs them?
5. Should the library support folders, tags, favorites, or search in v0.3, or should those wait for a later milestone?
6. Should users be able to choose a custom library directory, or should v0.3 use the default application data directory only?

## 9. Explicit non-goals

- Animated wallpaper playback.
- Cloud synchronization or account-based libraries.
- Automatic scanning of arbitrary user folders.
- Editing or transforming source images.
- Deleting or moving original imported files.
- Advanced tagging, smart collections, and remote wallpaper discovery.

Keep v0.3 focused on a dependable local library and a safe import/apply/remove lifecycle.
