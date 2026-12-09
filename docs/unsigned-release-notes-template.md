## Vexelcap {{VERSION}}

A single file, nothing to install: download `vexelcap.exe` and run it.

> **This build is not code-signed.** If Windows SmartScreen shows an "unrecognized app"
> warning, choose **More info → Run anyway**.

### Verification

The exe was built from this tag by GitHub Actions.

- SHA-256: `{{SHA256}}`

```powershell
Get-FileHash .\vexelcap.exe -Algorithm SHA256
gh attestation verify .\vexelcap.exe --repo aethra1337/vexelcap
```

The second command checks GitHub's build provenance record for this exe.

See [CHANGELOG.md](https://github.com/aethra1337/vexelcap/blob/main/CHANGELOG.md) for what changed.
