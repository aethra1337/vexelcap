# Microsoft Defender yanlış alarm bildirimi

Her sürümden sonra imzalı `vexelcap.exe` dosyasını Microsoft'a "yanlış alarm" olarak gönderin.
Defender engellemese bile göndermek, SmartScreen itibarının daha hızlı oluşmasına yardım eder.

## Adımlar

1. <https://www.microsoft.com/wdsi/filesubmission> adresine gidin.
2. **Software developer** seçeneğini seçin ve Microsoft hesabıyla giriş yapın.
3. Ürün olarak **Microsoft Defender Antivirus (Windows 10/11)** seçin.
4. GitHub sürümündeki imzalı `vexelcap.exe` dosyasını yükleyin (yerelde derlediğinizi değil).
5. **Incorrectly detected as malware/malicious** seçeneğini işaretleyin.
6. Tespit adı varsa (ör. `Trojan:Win32/Wacatac`) Defender geçmişinden kopyalayıp yazın.
7. Aşağıdaki metni açıklama alanına yapıştırıp `{…}` alanlarını doldurun.
8. Gönderim numarasını sürüm notlarına veya bir issue'ya not edin.

## Açıklama metni (İngilizce)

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
text recognition) or "Upload" (HTTPS POST to x0.at),
using the Windows WinHTTP API.

Detection name: {DETECTION or "none - submitted for reputation"}
```

## Ek bilgiler

- Microsoft genellikle 1-3 iş günü içinde yanıt verir; sonuç e-postayla gelir.
- Sonuç "Not malware" ise yeni tanımlar indirildikten sonra (`Update-MpSignature`) uyarı kalkar.
- SmartScreen uyarısı (mavi pencere) ayrı bir itibar sistemidir; imzalı dosya indirildikçe azalır.
