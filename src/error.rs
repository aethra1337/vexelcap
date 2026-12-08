//! Application-wide error type.

use std::path::PathBuf;

use crate::i18n::pick;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{}", crate::i18n::fill(pick("{0} klasöründe kullanılabilir bir sistem yazı tipi bulunamadı", "no usable system font in {0}"), &[&.0.display()]))]
    FontNotFound(PathBuf),

    #[error("{}: {}", pick("ekran yakalanamadı", "screen capture failed"), .0)]
    Capture(String),

    #[error("{}: {}", pick("panoya kopyalanamadı", "could not copy to the clipboard"), .0)]
    Clipboard(String),

    #[error("{}: {}", pick("Windows ile başlatma ayarlanamadı", "could not change Start with Windows"), .0)]
    Autostart(String),

    #[error("{}: {}", pick("Windows PrintScreen ayarı değiştirilemedi", "could not change the Windows PrintScreen setting"), .0)]
    PrintScreen(String),

    #[error("{}: {}", pick("ağ hatası", "network error"), .0)]
    Network(String),

    #[error("{}: {}", pick("metin tanınamadı", "text recognition failed"), .0)]
    Ocr(String),

    #[error("{}", pick("görüntüde metin bulunamadı", "no text found in the image"))]
    NoText,

    #[error("{}: {}", pick("dosya kaydedilemedi", "could not save the file"), .0)]
    Export(String),

    #[error("{}: {}", pick("ayar dosyası kullanılamadı", "settings file unusable"), .0)]
    Config(String),

    #[error("{}: {}", pick("kısayol kaydedilemedi", "could not register the shortcut"), .0)]
    Hotkey(String),

    #[error("{}: {}", pick("sistem tepsisi simgesi oluşturulamadı", "could not create the tray icon"), .0)]
    Tray(String),

    /// Stored as text because `eframe::Error` is not `Send`, while `AppError` must be.
    #[error("{}: {}", pick("arayüz başlatılamadı", "could not start the interface"), .0)]
    Ui(String),
}
