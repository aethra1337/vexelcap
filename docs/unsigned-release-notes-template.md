## Vexelcap {{VERSION}} (unsigned pre-release)

A single file, nothing to install: download `vexelcap.exe` and run it.

> **This build is not code-signed yet.** Signing through SignPath is being set up. Until then
> Windows SmartScreen will show an "unrecognized app" warning: choose **More info → Run anyway**,
> or wait for the first signed release.

### Verification

The exe was built from this tag by GitHub Actions.

- SHA-256: `{{SHA256}}`

```powershell
Get-FileHash .exelcap.exe -Algorithm SHA256
```
