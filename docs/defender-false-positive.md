# Reporting a Microsoft Defender false positive

After every release, submit the signed `vexelcap.exe` to Microsoft as a false positive. Even if
Defender does not block it, a submission helps the file build SmartScreen reputation sooner.

## Steps

1. Open <https://www.microsoft.com/wdsi/filesubmission>.
2. Choose **Software developer** and sign in with a Microsoft account.
3. Select **Microsoft Defender Antivirus (Windows 10/11)** as the product.
4. Upload the signed `vexelcap.exe` from the GitHub release (not a local build).
5. Tick **Incorrectly detected as malware/malicious**.
6. If there is a detection name (for example `Trojan:Win32/Wacatac`), copy it from the Defender
   protection history.
7. Paste the text below into the description and fill in the `{…}` fields.
8. Note the submission number in the release notes or an issue.

## Description text

```text
Vexelcap {VERSION} is an open-source screenshot and annotation tool for Windows.

Source code: https://github.com/aethra1337/vexelcap
Release:     https://github.com/aethra1337/vexelcap/releases/tag/{VERSION}
SHA-256:     {SHA256}
Signed by:   {SIGNER} (Authenticode, timestamped, via SignPath.io)

The executable is built from the public source by GitHub Actions
(.github/workflows/release.yml) and signed without manual steps.
It captures the screen with GDI BitBlt, registers global hotkeys
(RegisterHotKey), shows a tray icon and writes images to the clipboard
and to a user-chosen folder. It does not download or execute code and
does not install services. Two registry values are written only after the
user turns them on: the HKCU Run entry ("Start with Windows") and
HKCU\Control Panel\Keyboard\PrintScreenKeyForSnippingEnabled = 0 (frees
the PrintScreen key after a confirmation dialog). The executable starts a
second copy of itself for the capture and settings windows.
It connects to the network only when the user clicks "Copy text"
(HTTPS POST of the selected image to lensfrontend-pa.googleapis.com for
text recognition) or "Upload" (HTTPS POST to qu.ax, or tmpfiles.org as a fallback),
using the Windows WinHTTP API.

Detection name: {DETECTION or "none - submitted for reputation"}
```

## Good to know

- Microsoft usually answers within 1–3 business days by email.
- If the verdict is "Not malware", the warning disappears once new definitions are installed
  (`Update-MpSignature`).
- The SmartScreen warning (blue window) is a separate reputation system; it fades as the signed
  file is downloaded more often.
