# Changelog

All notable changes to Vexelcap are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- Updated `tray-icon` to 0.28, `global-hotkey` to 0.11 and the GitHub Actions used by the build.

## [0.2.0] - 2026-12-09

### Added

- Magnifier while selecting: enlarged pixels, screen position and colour under the pointer.
- Arrow keys move the pointer while selecting (1 px, `Shift` 10 px), and move the selection or
  a selected shape while editing; `Ctrl`+arrows resize the selection.
- Select tool (`V`): pick a drawn shape, drag it to move it, `Delete` to remove it; moves and
  deletions are undoable.
- New shortcuts: capture the active window (`Alt+Shift+W`) and capture the last region again
  (`Alt+Shift+A`), both straight to the clipboard.
- Delayed region capture (3 s) in the tray menu.
- Offline text recognition with the Windows OCR engine when Google Lens cannot be reached.
- Local log file and a **Copy diagnostic info** button in Settings → General.
- Build provenance attestations for release executables.
- Dependabot and cargo-deny checks for dependencies.

### Changed

- Uploads go to qu.ax (kept 30 days), falling back to tmpfiles.org (kept 1 hour) when qu.ax
  cannot be reached; x0.at went offline. The confirmation is asked again once, and the message
  after uploading says how long the link works.
- Shortcuts keep working while the settings window is open.
- GitHub Actions are pinned to commit hashes.

### Fixed

- The background process gives back the memory of a direct capture (active window, last
  region, full screen) instead of staying about 11 MB larger afterwards.

### Security

- Updated `serde_json` to 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659).

## [0.1.1] - 2026-12-01

### Added

- A **Change…** button in Settings → Saving opens the Windows folder picker to choose the
  save folder.

### Changed

- Releases are published as normal, unsigned releases with SHA-256 checksums.

## [0.1.0] - 2026-12-01

First public release (unsigned pre-release).

### Added

- Region capture: drag an area or click a window, then resize the selection with handles.
- Full-screen capture of all monitors to the clipboard.
- Annotation tools: arrow, box, ellipse, pen, highlighter, text, numbered steps, blur and
  pixelate, with colours, three stroke widths and undo / redo.
- Copy to the clipboard or save as PNG, JPEG or lossless WebP with a file name template.
- Copy text from the selection with Google Lens (optional own API key).
- Upload to x0.at with the link copied to the clipboard, after a one-time warning.
- Configurable global shortcuts; optional takeover of the PrintScreen key from the Windows
  Snipping Tool after a confirmation.
- Tray-first background process (about 13 MB) with short-lived capture and settings windows,
  single instance, notifications and Start with Windows.
- English and Turkish interface, following the Windows language on first start.
- GitHub Actions build with formatting, linting, tests, size check and release publishing.

[Unreleased]: https://github.com/aethra1337/vexelcap/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/aethra1337/vexelcap/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/aethra1337/vexelcap/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/aethra1337/vexelcap/releases/tag/v0.1.0
