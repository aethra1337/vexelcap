# winget manifests

Copies of the manifests submitted to [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs)
for `aethra1337.Vexelcap`. For a new version, copy the latest folder, update `PackageVersion`,
`ReleaseDate`, `InstallerUrl`, `ReleaseNotesUrl` and `InstallerSha256` (from the release's
`SHA256SUMS.txt`), then run:

```powershell
winget validate --manifest packaging\winget\manifests\a\aethra1337\Vexelcap\<version>
```
