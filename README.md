<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/aethra1337/vexelcap/main/docs/images/logo-light.png">
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/aethra1337/vexelcap/main/docs/images/logo-dark.png">
    <img src="https://raw.githubusercontent.com/aethra1337/vexelcap/main/docs/images/logo-light.png" alt="Vexelcap" width="480">
  </picture>
</p>

<p align="center">
  <b>A tiny, fast screenshot and annotation tool for Windows.</b><br>
  One portable 2.7 MB exe · about 13 MB of memory in the background · no installer
</p>

<p align="center">
  <a href="https://github.com/aethra1337/vexelcap/actions/workflows/release.yml"><img src="https://github.com/aethra1337/vexelcap/actions/workflows/release.yml/badge.svg" alt="Build"></a>
  <a href="https://github.com/aethra1337/vexelcap/releases"><img src="https://img.shields.io/github/v/release/aethra1337/vexelcap?include_prereleases&color=FF6B35&label=release" alt="Release"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-1A1A1A?logo=windows" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/made%20with-Rust-1A1A1A?logo=rust" alt="Made with Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-FF6B35" alt="MIT license"></a>
</p>

<p align="center">
  <img src="docs/images/demo.gif" alt="Press Alt+Shift+S, click a window, annotate it and copy it with Ctrl+C" width="800">
</p>

## Features

- **Region capture** (`Alt+Shift+S`) – the screen freezes; drag to select an area or click a
  window to select it. A magnifier shows the pixels, position and colour under the pointer, and
  the arrow keys move it pixel by pixel. Handles and arrow keys adjust the selection afterwards.
- **One-key captures** – full screen (`Alt+Shift+F`), the active window (`Alt+Shift+W`) or the
  last selected region again (`Alt+Shift+A`), straight to the clipboard; a delayed region
  capture from the tray menu catches menus that close on focus changes.
- **Annotation** – arrow, box, ellipse, pen, highlighter, text, numbered steps, blur and
  pixelate, with colours, three stroke widths and undo / redo. Drawn shapes can be picked,
  moved and deleted with the select tool.
- **Export** – copy to the clipboard or save as PNG, JPEG or lossless WebP with a file name
  template.
- **Copy text (OCR)** – reads the text in the selection with Google Lens; when Lens cannot be
  reached, the OCR engine built into Windows reads it offline instead.
- **Upload** – puts the image on [qu.ax](https://qu.ax), or on [tmpfiles.org](https://tmpfiles.org)
  when qu.ax cannot be reached, and copies the link.
- **Your shortcuts** – change or remove every shortcut; PrintScreen can be taken over from the
  Windows Snipping Tool after a confirmation.
- **Out of the way** – lives in the system tray, starts with Windows if you want, and keeps
  the capture and settings windows in separate processes that free their memory on close.
- **English and Turkish** interface, multiple monitors and per-monitor DPI.

## Download

Get `vexelcap.exe` from the [Releases](https://github.com/aethra1337/vexelcap/releases) page and
run it – there is nothing to install. Vexelcap shows a short notice and moves to the tray.
Start it again to open the settings.

Releases are built from the tagged source by GitHub Actions and come with `SHA256SUMS.txt` and
a [build provenance attestation](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations),
so you can check that your download is the file CI built from this repository:

```powershell
Get-FileHash .\vexelcap.exe -Algorithm SHA256
gh attestation verify .\vexelcap.exe --repo aethra1337/vexelcap
```

The exe is not code-signed. If Windows SmartScreen shows an "unrecognized app" warning, choose
**More info → Run anyway**. If Microsoft Defender flags it, see
[docs/defender-false-positive.md](docs/defender-false-positive.md).

## Usage

| Action | How |
|---|---|
| Select a region | `Alt+Shift+S`, then drag or click a window (or left-click the tray icon); arrow keys move the pointer by 1 px, `Shift` by 10 |
| Adjust the selection | Drag the handles; arrow keys move it, `Ctrl`+arrows resize it |
| Capture without the editor | `Alt+Shift+F` full screen · `Alt+Shift+W` active window · `Alt+Shift+A` last region again |
| Pick a tool | Toolbar, or `V` select · `A` arrow · `R` box · `E` ellipse · `P` pen · `H` highlighter · `T` text · `N` step · `B` blur · `X` pixelate |
| Move or delete a shape | `V`, then drag the shape or use the arrow keys; `Delete` removes it |
| Write text | `T`, click, type; `Enter` finishes, `Shift+Enter` adds a line, `Esc` discards |
| Undo / redo | `Ctrl+Z` / `Ctrl+Y` |
| Copy | `Ctrl+C` or `Enter` |
| Save | `Ctrl+S` |
| Copy text | `Ctrl+T` |
| Upload | `Ctrl+U` |
| Cancel | `Esc` or right-click |
| Quit | Right-click the tray icon → **Quit** |

<p align="center">
  <img src="docs/images/settings.png" alt="Vexelcap settings" width="520">
</p>

Settings live in `%APPDATA%\Vexelcap\config.json`. Images are saved to `Pictures\Vexelcap` by
default; the file name template accepts `{date}` `{time}` `{year}` `{month}` `{day}` `{hour}`
`{minute}` `{second}` `{width}` `{height}`.

## Privacy

Vexelcap goes online for exactly two buttons and nothing else:

- **Copy text** sends the selected image to Google. It uses the unofficial endpoint behind
  Chrome's Lens feature, so it may stop working if Google changes it; you can enter your own
  Google API key in the settings. If Lens cannot be reached, the text is read offline by
  Windows' own OCR, and nothing is sent.
- **Upload** publishes the image on qu.ax, where it stays for 30 days. If qu.ax cannot be
  reached, it goes to tmpfiles.org instead, where it stays for 1 hour. Uploaded images cannot
  be deleted, and anyone with the link can open them. Vexelcap asks before the first upload.

It writes to the registry only when you turn on **Start with Windows** or hand the PrintScreen
key to Vexelcap. Starts, errors and crashes are written to a local log,
`%APPDATA%\Vexelcap\vexelcap.log`, without images, clipboard contents or recognised text;
**Settings → General → Copy diagnostic info** copies its last lines for a bug report.

### Privacy policy

This program will not transfer any information to other networked systems unless specifically
requested by the user or the person installing or operating it. The only such requests are the
**Copy text** button (the selected image goes to Google's Lens service) and the **Upload** button
(the image is published on qu.ax or tmpfiles.org); both are described above, and both are covered by the
privacy policies of those services.

## Code signing

Releases are not code-signed for now. Every release exe is built from this repository by
[GitHub Actions](.github/workflows/release.yml), and its SHA-256 is published with the release.
Changes from people outside the maintainer team
([aethra1337](https://github.com/aethra1337)) are reviewed before they are merged.

## Building from source

You need [Rust](https://rustup.rs/) 1.99+ (`x86_64-pc-windows-msvc`) and Visual Studio 2022+ or
the Build Tools with the **MSVC x64 tools** and the **Windows 11 SDK**.

```powershell
git clone https://github.com/aethra1337/vexelcap.git
cd vexelcap
cargo build --release
.\target\release\vexelcap.exe
```

Checks, as run by CI:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
# Tests that use the real desktop, the network or the registry (each restores what it changes):
cargo test --release -- --ignored --nocapture
```

If **Smart App Control** is on, Windows may block the unsigned helper programs Cargo builds
(`os error 4551`); build in a VM, on a machine with it off, or on GitHub Actions.

<details>
<summary><b>Project layout</b></summary>

```
src/
  main.rs                        entry point: background process or window process
  daemon.rs, ipc.rs              tray, shortcuts, capture; talking to the window processes
  toast.rs                       corner notifications
  capture/                       screen capture with GDI BitBlt
  annotate/                      shapes, undo history, rasterising
  app.rs, export.rs              finishing actions; clipboard and PNG/JPEG/WebP files
  ocr.rs, upload.rs, net.rs      Google Lens, qu.ax/tmpfiles.org, WinHTTP
  ui/                            capture overlay, toolbar, settings, theme
  hotkey.rs, tray.rs             global shortcuts, tray icon
  autostart.rs, printscreen.rs   Start with Windows, the PrintScreen setting
  config.rs, i18n.rs, brand.rs   settings, English/Turkish texts, logo and colours
```

</details>

<details>
<summary><b>Releasing</b></summary>

1. Bump `version` in `Cargo.toml`.
2. `git tag v0.2.0 && git push --tags`
3. [.github/workflows/release.yml](.github/workflows/release.yml) builds and tests the exe and
   publishes it with `SHA256SUMS.txt`. The workflow can also sign through SignPath; that path
   turns on once the `SIGNPATH_*` settings described at the top of the file exist.
4. Submit the exe to Microsoft as described in
   [docs/defender-false-positive.md](docs/defender-false-positive.md) to build reputation.

</details>

## Contributing

Bug reports, ideas and pull requests are welcome – see [CONTRIBUTING.md](CONTRIBUTING.md).
Changes are listed in [CHANGELOG.md](CHANGELOG.md); security problems go to
[SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE) © 2026 aethra1337
