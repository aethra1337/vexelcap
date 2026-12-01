## Vexelcap {{VERSION}}

Tek dosya, kurulum gerektirmez: `vexelcap.exe` dosyasını indirip çalıştırın.

### Doğrulama

- İmzalayan: `{{SIGNER}}`
- SHA-256: `{{SHA256}}`

PowerShell ile kontrol:

```powershell
Get-FileHash .\vexelcap.exe -Algorithm SHA256
Get-AuthenticodeSignature .\vexelcap.exe
```

### Windows Defender veya SmartScreen uyarısı

Yeni sürümler bir süre "tanınmayan uygulama" uyarısı alabilir. Hash yukarıdakiyle aynıysa dosya
bu sürümden çıkmıştır. Yanlış alarmı Microsoft'a bildirmek için
[docs/defender-false-positive.md](https://github.com/aethra1337/vexelcap/blob/main/docs/defender-false-positive.md)
adımlarını izleyin.
