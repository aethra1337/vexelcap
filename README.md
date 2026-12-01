# Vexelcap

**Türkçe** · [English](README.en.md)

Windows 10/11 için hızlı, küçük ve taşınabilir ekran görüntüsü ve anotasyon aracı. Rust ile yazıldı;
tek bir `vexelcap.exe` dosyasıdır (yaklaşık 2,8 MB) ve kurulum gerektirmez. Arka planda yaklaşık
15 MB bellek kullanır; seçim ve ayar pencereleri yalnızca açıkken çalışır, kapanınca belleği bırakır.

## Özellikler

- **Bölge yakalama** (`Alt+Shift+S`): ekran dondurulur; alanı sürükleyerek ya da bir pencereye
  tıklayarak seçersiniz. Seçim, kenar ve köşelerdeki tutamaçlarla sonradan büyütülüp küçültülebilir.
- **Tam ekran yakalama** (`Alt+Shift+F`): tüm monitörler panoya kopyalanır.
- **Anotasyon**: ok, kutu, elips, kalem, fosforlu kalem, metin, numaralı adım, bulanıklaştırma ve
  pikselleştirme; renk ve kalınlık seçimi; geri al / yinele.
- **Dışa aktarma**: panoya kopyalama veya PNG, JPEG ya da WebP (kayıpsız) dosyası olarak kaydetme;
  dosya adı şablonu.
- **Metni kopyala (OCR)**: seçilen alandaki yazıyı Google Lens ile okuyup panoya metin olarak koyar.
- **Yükle**: görüntüyü [x0.at](https://x0.at)'e yükler ve linki panoya kopyalar. Görüntü boyutuna
  göre 3-100 gün (ekran görüntülerinde genelde ~100 gün) saklanır, silinemez ve linki bilen herkes
  açabilir.
- **Kısayollar**: tüm kısayollar ayarlardan değiştirilebilir veya kaldırılabilir.
- **Sistem tepsisi**: penceresiz başlar ve tepside çalışır; tepsi simgesine tıklamak bölge yakalamayı
  başlatır. Ayarlar tepsi menüsünden ya da uygulamayı yeniden açarak açılır.
- **Windows ile başlat** ve **PrintScreen**: bir kısayol PrintScreen kullanıyorsa Vexelcap, Windows'un
  bu tuşla Ekran Alıntısı Aracı'nı açmasını kapatmak için izin ister.
- **Türkçe ve İngilizce arayüz**, çoklu monitör, monitör başına DPI desteği.

## Kullanım

| İşlem | Nasıl |
|---|---|
| Bölge seç | `Alt+Shift+S`, sürükleyip bırakın ya da bir pencereye tıklayın |
| Seçimi düzelt | Kenar ve köşelerdeki tutamaçları sürükleyin |
| Araç seç | Araç çubuğu veya tuş: `A` ok, `R` kutu, `E` elips, `P` kalem, `H` fosforlu, `T` metin, `N` adım, `B` bulanık, `X` piksel |
| Metin yaz | `T`, tıklayın, yazın; `Enter` bitirir, `Shift+Enter` yeni satır, `Esc` siler |
| Geri al / yinele | `Ctrl+Z` / `Ctrl+Y` |
| Panoya kopyala | `Ctrl+C` veya `Enter` |
| Dosyaya kaydet | `Ctrl+S` |
| Metni kopyala | `Ctrl+T` |
| Yükle | `Ctrl+U` |
| İptal | `Esc` veya sağ tık |
| Tamamen kapat | Tepsi simgesine sağ tık, **Çıkış** |

Ayarlar `%APPDATA%\Vexelcap\config.json` dosyasında tutulur. Dosyalar varsayılan olarak
`Resimler\Vexelcap` klasörüne kaydedilir. Dosya adı şablonunda `{date}`, `{time}`, `{year}`,
`{month}`, `{day}`, `{hour}`, `{minute}`, `{second}`, `{width}` ve `{height}` kullanılabilir.

## Gizlilik ve ağ kullanımı

Vexelcap yalnızca iki düğmede internete bağlanır:

- **Metni kopyala**: seçilen görüntü Google'a gönderilir. Bu, Chrome'un Lens özelliğinin
  kullandığı resmi olmayan bir adrestir (ScreenForge ile aynı yöntem); Google değiştirirse çalışmayı
  bırakabilir. Ayarlardan kendi Google API anahtarınızı girebilirsiniz.
- **Yükle**: görüntü herkese açık olarak x0.at'e yüklenir. İlk yüklemeden önce uyarı gösterilir.

Bunların dışında hiçbir veri gönderilmez.

## İndirme ve doğrulama

İmzalı sürümler GitHub **Releases** sayfasındadır. Her sürümle birlikte `SHA256SUMS.txt` yayımlanır:

```powershell
Get-FileHash .\vexelcap.exe -Algorithm SHA256
Get-AuthenticodeSignature .\vexelcap.exe
```

Yeni bir sürüm ilk günlerde SmartScreen'de "tanınmayan uygulama" uyarısı alabilir. Bu, imzalı
dosyanın henüz yeterince indirilmemiş olmasından kaynaklanır. Defender yanlış alarm verirse
[docs/defender-false-positive.md](docs/defender-false-positive.md) adımlarını izleyin.

## Kaynaktan derleme

Gerekenler:

- [Rust](https://rustup.rs/) 1.99 veya üstü (`x86_64-pc-windows-msvc`)
- Visual Studio 2022+ veya Build Tools: **MSVC x64 araçları** ve **Windows 11 SDK**

```powershell
git clone https://github.com/aethra1337/vexelcap.git
cd vexelcap
cargo build --release
.\target\release\vexelcap.exe
```

Kontroller:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
# Gerçek ekranı yakalayan test (masaüstü oturumu gerekir):
cargo test --release -- --ignored --nocapture
```

Windows'ta **Akıllı Uygulama Denetimi** açıksa Cargo'nun derleme sırasında oluşturduğu imzasız
yardımcı programları engelleyebilir (`os error 4551`). Bu durumda derlemeyi ayarı kapalı bir
makinede, sanal makinede veya GitHub Actions'ta yapın.

## Sürüm yayımlama

1. `Cargo.toml` içindeki `version` alanını güncelleyin.
2. `git tag v0.2.0 && git push --tags`
3. [.github/workflows/release.yml](.github/workflows/release.yml) derler, test eder, SignPath ile
   imzalar ve zaman damgası ekler, ardından sürümü yayımlar.
4. İmzalı dosyayı [Defender bildirim adımlarıyla](docs/defender-false-positive.md) Microsoft'a
   gönderin.

SignPath kurulumu iş akışı dosyasının başında açıklanmıştır.

## Proje yapısı

```
src/
  main.rs                  giriş noktası: arka plan işlemi ya da pencere işlemi
  daemon.rs, ipc.rs        tepsi, kısayollar, yakalama; pencere işlemleriyle iletişim
  toast.rs                 köşedeki bildirimler
  capture/                 GDI BitBlt ile ekran yakalama
  annotate/                şekiller, geri alma geçmişi, çizim
  app.rs, export.rs        sonuç işlemleri; pano ve dosya (PNG/JPEG/WebP)
  ocr.rs, upload.rs, net.rs  Google Lens, x0.at, WinHTTP
  ui/                      seçim ekranı, araç çubuğu, ayarlar, tema
  hotkey.rs, tray.rs       genel kısayollar, tepsi simgesi
  autostart.rs, printscreen.rs  Windows ile başlat, PrintScreen ayarı
  config.rs, i18n.rs, brand.rs  ayarlar, Türkçe/İngilizce metinler, logo ve renkler
```

## Lisans

[MIT](LICENSE) © 2026 aethra1337
