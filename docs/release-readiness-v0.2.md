# v0.2.0 release-readiness audit

**Target:** v0.2.0 — UI Refinement  
**Audit basis:** repository state on the dev branch when this document was prepared.  
**Status:** historical pre-release review snapshot. It does not describe the current CI workflow or authorize a release, tag, or merge to main. See the current testing guide and documentation index.

## 1. Scope delivered in the codebase

The current implementation contains:

- A desktop layout with a header, controls sidebar, central preview, and status area.
- Fit, Fill, and Actual size preview modes.
- Image filename, dimensions, format, and file-size metadata.
- PNG, JPEG, WebP, and BMP loading.
- A core image-loading path that returns decoded image data and metadata together, avoiding a second decode in the UI selection flow.
- A Windows static-wallpaper path that writes a BMP cache under %LOCALAPPDATA%/Wust and calls the Windows wallpaper API.
- A disabled Apply action until an image has been selected.
- A scrollable controls sidebar and status feedback when an image cannot be loaded.

Wallpaper library/history and animated wallpaper hosting are not part of v0.2.

## 2. Automated verification

The repository CI workflow currently performs:

| CI area | Automated coverage | Assessment |
|---|---|---|
| Formatting | cargo fmt --all -- --check on Ubuntu | Covered |
| Core/platform tests | cargo test -p wust-core -p wust-platform-windows on Ubuntu | Covered |
| Core/platform lint | Clippy with warnings denied for core/platform crates | Covered |
| Workspace check | cargo check --workspace --all-targets on Windows | Covered |
| Workspace tests | cargo test --workspace on Windows | Covered |

The project owner has confirmed that current dev CI is green. This confirms the configured jobs passed; it does not prove every interactive UI behavior or Windows desktop side effect has been manually accepted.

## 3. Manual verification still required

Use the testing guide and record results against the exact commit being evaluated.

- [ ] Launch and layout behavior on a supported Windows desktop.
- [ ] Valid image selection for PNG, JPG, JPEG, WebP, and BMP.
- [ ] Corrupt and unsupported file handling.
- [ ] Preservation of the previous valid selection after a failed selection.
- [ ] Fit, Fill, and Actual size behavior with landscape and portrait images.
- [ ] Metadata accuracy.
- [ ] Actual Windows wallpaper change and persistence after closing Wust.
- [ ] Reapplying another wallpaper.
- [ ] Window resizing and small-window usability.
- [ ] Repeated selection and general stability.

Until these checks are recorded, manual acceptance is **not yet verified**.

## 4. Release blockers and decisions

Resolve these before publishing v0.2.0.

### P0 — Required before release

1. **Version consistency.** The workspace package version is currently inherited as 0.1.0, while the UI labels the milestone as v0.2. Update the workspace version to 0.2.0 as part of release preparation and avoid maintaining a separate hard-coded application version where Cargo package metadata can provide it.
2. **License decision.** The README says the project license has not yet been selected. Choose the intended license and add the corresponding license file and package metadata before calling the project an open-source release. Do not assume a license choice.
3. **Manual Windows acceptance.** Complete and record the checklist in testing.md.
4. **Release notes and user-facing setup.** Confirm the README explains the current supported platform, build/run instructions, and v0.2 changes accurately.

### P1 — Strongly recommended

1. Verify behavior with high-resolution images and note practical memory/performance limits.
2. Review error messages for filesystem permission failures and Windows API failures.
3. Confirm wallpaper cache behavior when the cache file already exists or is locked.
4. Confirm the final CI run is green on the exact release candidate commit.

## 5. Known limitations to communicate

- Applying a wallpaper is currently supported only on Windows.
- The application applies static images; animated wallpapers are not implemented.
- The application currently writes a single BMP cache file at %LOCALAPPDATA%/Wust/wallpaper.bmp.
- There is no persistent wallpaper library or history in v0.2.
- The project license is still undecided in the audited repository state.

## 6. Release gate

Do not merge dev into main, create a v0.2.0 tag, or publish a release until:

- [ ] P0 items are resolved.
- [ ] Manual acceptance results are recorded and reviewed.
- [ ] CI passes on the final candidate commit.
- [ ] Release notes are prepared.
- [ ] The project owner explicitly approves the release operation.

The normal branch model remains: dev is the integration branch; main is reserved for stable releases.
