# Security policy

## Supported versions

Only the latest release receives fixes.

## Reporting a vulnerability

Please report security problems privately through
[GitHub's private vulnerability reporting](https://github.com/aethra1337/vexelcap/security/advisories/new),
not in public issues. Include the version, the steps to reproduce and the impact you expect.

You can expect a first answer within a week. Once a fix is released, the advisory is published
with credit to the reporter unless you prefer otherwise.

## Verifying downloads

Download Vexelcap only from the
[Releases](https://github.com/aethra1337/vexelcap/releases) page and compare the file with
`SHA256SUMS.txt`:

```powershell
Get-FileHash .\vexelcap.exe -Algorithm SHA256
Get-AuthenticodeSignature .\vexelcap.exe
```

Signed releases are signed through SignPath with a certificate issued to SignPath Foundation;
see the [code signing policy](README.md#code-signing-policy).
