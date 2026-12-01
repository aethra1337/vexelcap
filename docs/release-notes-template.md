## Vexelcap {{VERSION}}

A single file, nothing to install: download `vexelcap.exe` and run it.

### Verification

- Signed by: `{{SIGNER}}`
- SHA-256: `{{SHA256}}`

Check it with PowerShell:

```powershell
Get-FileHash .\vexelcap.exe -Algorithm SHA256
Get-AuthenticodeSignature .\vexelcap.exe
```

### Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org). See the
[code signing policy](https://github.com/aethra1337/vexelcap#code-signing-policy).

### Windows Defender or SmartScreen warnings

A new release can show an "unrecognized app" warning for a while. If the hash matches the one
above, the file comes from this release. To report a false positive to Microsoft, follow
[docs/defender-false-positive.md](https://github.com/aethra1337/vexelcap/blob/main/docs/defender-false-positive.md).
