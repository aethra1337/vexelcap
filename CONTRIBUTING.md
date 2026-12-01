# Contributing to Vexelcap

Thanks for helping! Bug reports, ideas and pull requests are all welcome.

## Reporting bugs and ideas

Use the [issue forms](https://github.com/aethra1337/vexelcap/issues/new/choose). For bugs,
include your Windows version, display scaling and the steps that lead to the problem. Please
don't attach screenshots that show private information.

Security problems should not be reported in public issues; see [SECURITY.md](SECURITY.md).

## Building

You need [Rust](https://rustup.rs/) 1.99+ (`x86_64-pc-windows-msvc`) and Visual Studio 2022+ or
the Build Tools with the MSVC x64 tools and the Windows 11 SDK.

```powershell
cargo build --release
.\target\release\vexelcap.exe
```

## Before you open a pull request

CI runs these checks and a pull request must pass them:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Some tests are ignored by default because they use the real desktop, the network or the
registry. Run them with `cargo test --release -- --ignored` when you change those areas; each
one restores what it changes.

## Guidelines

- **Keep it small and fast.** Vexelcap is a single portable exe under 8 MB that idles at about
  13 MB of memory. Discuss new dependencies in an issue first.
- **No `unwrap()` outside `main`.** Return errors through `AppError`.
- **`unsafe` only for Windows API calls**, each with a `// SAFETY:` comment explaining why it
  is sound.
- **Interface text goes through `src/i18n.rs`** in both English and Turkish. Code, comments and
  commit messages are in English.
- **Add tests** for new logic; drawing code is tested on small images.
- **Network access** happens only on an explicit user action and must be documented in the
  README's privacy section.

All changes from people outside the maintainer team are reviewed before they are merged, as
required by the [code signing policy](README.md#code-signing-policy). By contributing you agree
that your work is released under the [MIT license](LICENSE).
