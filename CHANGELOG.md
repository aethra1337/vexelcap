# Changelog

All notable changes to Vexelcap are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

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

[Unreleased]: https://github.com/aethra1337/vexelcap/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/aethra1337/vexelcap/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/aethra1337/vexelcap/releases/tag/v0.1.0
