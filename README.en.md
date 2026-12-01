# Vexelcap

[Türkçe](README.md) · **English**

A fast, small and portable screenshot and annotation tool for Windows 10/11. Written in Rust, it
is a single `vexelcap.exe` (about 2.8 MB) that needs no installation. In the background it uses
about 15 MB of memory; the capture and settings windows run only while they are open and give
their memory back when closed.

## Features

- **Region capture** (`Alt+Shift+S`): the screen freezes; drag to select an area or click a
  window to select it. Handles on the edges and corners resize the selection afterwards.
- **Full-screen capture** (`Alt+Shift+F`): all monitors are copied to the clipboard.
- **Annotation**: arrow, box, ellipse, pen, highlighter, text, numbered steps, blur and
  pixelate; colour and thickness; undo / redo.
- **Export**: copy to the clipboard or save as PNG, JPEG or WebP (lossless), with a file name
  template.
- **Copy text (OCR)**: reads the text in the selection with Google Lens and copies it.
- **Upload**: uploads the image to [x0.at](https://x0.at) and copies the link. Images are kept
  for 3 to 100 days depending on their size (screenshots usually about 100 days), cannot be
  deleted, and anyone with the link can open them.
- **Shortcuts**: every shortcut can be changed or removed in the settings.
- **System tray**: starts without a window and lives in the tray; clicking the tray icon starts
  a region capture. Settings open from the tray menu or by starting the app again.
- **Start with Windows** and **PrintScreen**: if a shortcut uses PrintScreen, Vexelcap asks
  before turning off Windows opening the Snipping Tool with that key.
- **English and Turkish interface** (follows the Windows language on first start), multiple
  monitors, per-monitor DPI.

## Usage

| Action | How |
|---|---|
| Select a region | `Alt+Shift+S`, then drag, or click a window |
| Adjust the selection | Drag the handles on the edges and corners |
| Pick a tool | Toolbar or key: `A` arrow, `R` box, `E` ellipse, `P` pen, `H` highlighter, `T` text, `N` step, `B` blur, `X` pixelate |
| Write text | `T`, click, type; `Enter` finishes, `Shift+Enter` new line, `Esc` discards |
| Undo / redo | `Ctrl+Z` / `Ctrl+Y` |
| Copy to clipboard | `Ctrl+C` or `Enter` |
| Save to a file | `Ctrl+S` |
| Copy text | `Ctrl+T` |
| Upload | `Ctrl+U` |
| Cancel | `Esc` or right click |
| Quit | Right-click the tray icon, **Quit** |

Settings are stored in `%APPDATA%\Vexelcap\config.json`. Files are saved to
`Pictures\Vexelcap` by default. The file name template accepts `{date}`, `{time}`, `{year}`,
`{month}`, `{day}`, `{hour}`, `{minute}`, `{second}`, `{width}` and `{height}`.

## Privacy and network use

Vexelcap connects to the internet only for two buttons:

- **Copy text**: the selected image is sent to Google. This is an unofficial endpoint used by
  Chrome's Lens feature (the same method as ScreenForge) and may stop working if Google changes
  it. You can enter your own Google API key in the settings.
- **Upload**: the image is uploaded publicly to x0.at. A warning is shown before the first
  upload.

No other data is sent.

## Download and verification

Signed releases are on the GitHub **Releases** page. Each release includes `SHA256SUMS.txt`:

```powershell
Get-FileHash .\vexelcap.exe -Algorithm SHA256
Get-AuthenticodeSignature .\vexelcap.exe
```

A new release may show a SmartScreen "unrecognized app" warning for the first days, because the
signed file has not been downloaded often enough yet. If Defender reports a false positive,
follow [docs/defender-false-positive.md](docs/defender-false-positive.md).

## Building from source

Requirements:

- [Rust](https://rustup.rs/) 1.99 or newer (`x86_64-pc-windows-msvc`)
- Visual Studio 2022+ or Build Tools with **MSVC x64 tools** and the **Windows 11 SDK**

```powershell
git clone https://github.com/aethra1337/vexelcap.git
cd vexelcap
cargo build --release
.\target\release\vexelcap.exe
```

Checks:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
# Tests that use the real desktop, the network or the registry (each restores what it changes):
cargo test --release -- --ignored --nocapture
```

If Windows **Smart App Control** is on, it may block the unsigned helper programs Cargo builds
during compilation (`os error 4551`). Build on a machine with it turned off, in a virtual
machine, or on GitHub Actions.

## Releasing

1. Update `version` in `Cargo.toml`.
2. `git tag v0.2.0 && git push --tags`
3. [.github/workflows/release.yml](.github/workflows/release.yml) builds, tests, signs and
   timestamps with SignPath, then publishes the release.
4. Submit the signed file to Microsoft following the
   [Defender steps](docs/defender-false-positive.md).

SignPath setup is described at the top of the workflow file.

## License

[MIT](LICENSE) © 2026 aethra1337
