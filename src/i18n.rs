//! Interface texts in Turkish and English.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Tr,
    En,
}

impl Default for Language {
    /// Turkish on a Turkish Windows, English everywhere else.
    fn default() -> Self {
        // SAFETY: GetUserDefaultUILanguage takes no arguments and only reads a setting.
        let language = unsafe { GetUserDefaultUILanguage() };
        // The low 10 bits are the primary language; 0x1F is Turkish.
        if language & 0x3FF == 0x1F {
            Self::Tr
        } else {
            Self::En
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

/// The texts of the current language.
pub fn text() -> &'static Texts {
    match CURRENT.load(Ordering::Relaxed) {
        1 => &EN,
        _ => &TR,
    }
}

/// The Turkish or the English text, for messages that are not in [`Texts`].
pub fn pick(tr: &'static str, en: &'static str) -> &'static str {
    match CURRENT.load(Ordering::Relaxed) {
        1 => en,
        _ => tr,
    }
}

/// `{0}`, `{1}`… in `template` are replaced by `args` in order.
pub fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    args.iter()
        .enumerate()
        .fold(template.to_owned(), |text, (index, arg)| {
            text.replace(&format!("{{{index}}}"), &arg.to_string())
        })
}

pub struct Texts {
    pub capture_region: &'static str,
    pub capture_fullscreen: &'static str,
    pub capture_window: &'static str,
    pub repeat_region: &'static str,
    pub capture_region_later: &'static str,
    pub capture_soon: &'static str,
    pub no_window: &'static str,
    pub no_last_region: &'static str,
    pub area_outside: &'static str,
    pub copied: &'static str,
    pub saved: &'static str,
    pub default_settings_used: &'static str,
    pub quit: &'static str,
    pub hotkeys: &'static str,
    pub press_keys: &'static str,
    pub cancel: &'static str,
    pub unassigned: &'static str,
    pub change: &'static str,
    pub remove: &'static str,
    pub reset_hotkeys: &'static str,
    pub recording_hint: &'static str,
    pub key_unsupported: &'static str,
    pub key_needs_modifier: &'static str,
    pub key_reserved: &'static str,
    pub hotkey_conflict: &'static str,
    pub hotkey_taken: &'static str,
    pub settings_saved: &'static str,
    pub saving: &'static str,
    pub folder: &'static str,
    pub open_folder: &'static str,
    pub change_folder: &'static str,
    pub choose_folder: &'static str,
    pub format: &'static str,
    pub jpeg_quality: &'static str,
    pub file_name: &'static str,
    pub file_name_help: &'static str,
    pub example: &'static str,
    pub language: &'static str,
    pub select_hint: &'static str,
    pub tool_select: &'static str,
    pub tool_arrow: &'static str,
    pub tool_rect: &'static str,
    pub tool_ellipse: &'static str,
    pub tool_pen: &'static str,
    pub tool_highlight: &'static str,
    pub tool_text: &'static str,
    pub tool_step: &'static str,
    pub tool_blur: &'static str,
    pub tool_pixelate: &'static str,
    pub undo: &'static str,
    pub redo: &'static str,
    pub copy: &'static str,
    pub save: &'static str,
    pub text_hint: &'static str,
    pub settings: &'static str,
    pub started: &'static str,
    pub general: &'static str,
    pub autostart: &'static str,
    pub color: &'static str,
    pub thickness: &'static str,
    pub close: &'static str,
    pub online_note: &'static str,
    pub print_screen_question: &'static str,
    pub print_screen_setting: &'static str,
    pub print_screen_busy: &'static str,
    pub print_screen_free: &'static str,
    pub print_screen_done: &'static str,
    pub copy_text: &'static str,
    pub upload: &'static str,
    pub text_copied: &'static str,
    pub copy_diagnostics: &'static str,
    pub diagnostics_hint: &'static str,
    pub diagnostics_copied: &'static str,
    pub text_copied_offline: &'static str,
    pub uploaded: &'static str,
    pub upload_title: &'static str,
    pub upload_warning: &'static str,
    pub online: &'static str,
    pub lens_key: &'static str,
    pub lens_key_hint: &'static str,
}

pub static TR: Texts = Texts {
    capture_region: "Bölge yakala",
    capture_fullscreen: "Tam ekran yakala",
    capture_window: "Etkin pencereyi yakala",
    repeat_region: "Son bölgeyi tekrar yakala",
    capture_region_later: "Bölge yakala (3 sn sonra)",
    capture_soon: "3 saniye sonra ekran dondurulacak.",
    no_window: "Önde yakalanacak bir pencere yok.",
    no_last_region: "Henüz bir bölge seçilmedi; önce bölge yakalamayı kullanın.",
    area_outside: "bu alan artık ekranda değil",
    copied: "{0} × {1} piksel panoya kopyalandı ({2} ms).",
    saved: "Kaydedildi: {0}",
    default_settings_used: "Varsayılan ayarlar kullanılıyor; {0}",
    quit: "Çıkış",
    hotkeys: "Kısayollar",
    press_keys: "Tuşlara basın…",
    cancel: "Vazgeç",
    unassigned: "Atanmamış",
    change: "Değiştir",
    remove: "Kaldır",
    reset_hotkeys: "Varsayılan kısayollara dön",
    recording_hint: "Yeni kombinasyona basın. Vazgeçmek için Esc.",
    key_unsupported: "Bu tuş kısayol olarak kullanılamıyor.",
    key_needs_modifier: "Bu tuş tek başına atanamaz; Ctrl, Alt veya Win ile birlikte basın.",
    key_reserved: "Bu kombinasyon Windows tarafından kullanılıyor.",
    hotkey_conflict: "Bu kısayol zaten \"{0}\" için kullanılıyor.",
    hotkey_taken: "Bu kısayol alınamadı; Windows veya başka bir program kullanıyor olabilir.",
    settings_saved: "Ayarlar kaydedildi.",
    saving: "Kaydetme",
    folder: "Klasör",
    open_folder: "Klasörü aç",
    change_folder: "Değiştir…",
    choose_folder: "Görüntülerin kaydedileceği klasörü seçin",
    format: "Biçim",
    jpeg_quality: "JPEG kalitesi",
    file_name: "Dosya adı",
    file_name_help: "Kullanılabilir alanlar: {date} {time} {year} {month} {day} \
                     {hour} {minute} {second} {width} {height}",
    example: "Örnek: {0}",
    language: "Dil",
    select_hint: "Sürükleyin ya da bir pencereye tıklayın · Ok tuşları: 1 px (Shift: 10) · İptal: Esc",
    tool_select: "Seç ve taşı",
    tool_arrow: "Ok",
    tool_rect: "Kutu",
    tool_ellipse: "Elips",
    tool_pen: "Kalem",
    tool_highlight: "Fosforlu",
    tool_text: "Metin",
    tool_step: "Adım",
    tool_blur: "Bulanık",
    tool_pixelate: "Piksel",
    undo: "Geri al",
    redo: "Yinele",
    copy: "Kopyala",
    save: "Kaydet",
    text_hint: "Yazın · Enter: bitir · Esc: sil",
    settings: "Ayarlar",
    started: "Vexelcap arka planda çalışıyor · Bölge: {0}",
    general: "Genel",
    autostart: "Windows ile başlat",
    color: "Renk",
    thickness: "Kalınlık",
    close: "Kapat",
    online_note: "Metni kopyala görüntüyü Google'a, Yükle qu.ax'e (ulaşılamazsa tmpfiles.org'a) gönderir.",
    print_screen_question: "Vexelcap kısayollarından biri PrintScreen tuşunu kullanıyor, ancak Windows bu tuşa basıldığında Ekran Alıntısı Aracı'nı açıyor.\n\nPrintScreen tuşu Vexelcap'e bırakılsın mı? Bunu daha sonra Ayarlar > Genel bölümünden geri alabilirsiniz.",
    print_screen_setting: "PrintScreen tuşu Windows Ekran Alıntısı Aracı'nı açsın",
    print_screen_busy: "PrintScreen şu anda Windows Ekran Alıntısı Aracı'nı açıyor; Vexelcap kısayolu çalışmaz.",
    print_screen_free: "PrintScreen'i Vexelcap'e bırak",
    print_screen_done: "PrintScreen tuşu artık Vexelcap'te.",
    copy_text: "Metni kopyala",
    upload: "Yükle",
    text_copied: "Metin panoya kopyalandı ({0} karakter).",
    copy_diagnostics: "Hata bilgisini kopyala",
    diagnostics_hint: "Sürüm, Windows sürümü ve günlüğün son satırları; resim veya pano içeriği içermez.",
    diagnostics_copied: "Hata bilgisi panoya kopyalandı; hata bildirirken yapıştırın.",
    text_copied_offline: "Google Lens'e ulaşılamadı; metin Windows OCR ile okunup panoya kopyalandı ({0} karakter).",
    uploaded: "Link panoya kopyalandı ({1} açık kalır): {0}",
    upload_title: "Görüntü yüklensin mi?",
    upload_warning: "Görüntü qu.ax sitesine, ulaşılamazsa tmpfiles.org'a yüklenecek. Linki bilen herkes onu \
                     qu.ax'te 30 gün, tmpfiles.org'da 1 saat boyunca görebilir ve yüklenen görüntü silinemez. \
                     Kişisel veya gizli bilgi içermediğinden emin olun. Bu uyarı bir daha gösterilmez.",
    online: "Çevrim içi özellikler",
    lens_key: "Google Lens anahtarı",
    lens_key_hint: "Boş bırakılırsa yerleşik anahtar kullanılır",
};

pub static EN: Texts = Texts {
    capture_region: "Capture region",
    capture_fullscreen: "Capture full screen",
    capture_window: "Capture active window",
    repeat_region: "Capture last region again",
    capture_region_later: "Capture region (in 3 s)",
    capture_soon: "The screen freezes in 3 seconds.",
    no_window: "There is no window in front to capture.",
    no_last_region: "No region selected yet; use region capture first.",
    area_outside: "this area is no longer on the screen",
    copied: "{0} × {1} pixels copied to the clipboard ({2} ms).",
    saved: "Saved: {0}",
    default_settings_used: "Using default settings; {0}",
    quit: "Quit",
    hotkeys: "Shortcuts",
    press_keys: "Press keys…",
    cancel: "Cancel",
    unassigned: "Not assigned",
    change: "Change",
    remove: "Remove",
    reset_hotkeys: "Restore default shortcuts",
    recording_hint: "Press the new combination. Esc cancels.",
    key_unsupported: "This key cannot be used as a shortcut.",
    key_needs_modifier: "This key needs Ctrl, Alt or Win.",
    key_reserved: "Windows uses this combination.",
    hotkey_conflict: "This shortcut is already used for \"{0}\".",
    hotkey_taken: "This shortcut is unavailable; Windows or another program may be using it.",
    settings_saved: "Settings saved.",
    saving: "Saving",
    folder: "Folder",
    open_folder: "Open folder",
    change_folder: "Change…",
    choose_folder: "Choose the folder for saved images",
    format: "Format",
    jpeg_quality: "JPEG quality",
    file_name: "File name",
    file_name_help: "Available fields: {date} {time} {year} {month} {day} \
                     {hour} {minute} {second} {width} {height}",
    example: "Example: {0}",
    language: "Language",
    select_hint: "Drag, or click a window · Arrow keys: 1 px (Shift: 10) · Cancel: Esc",
    tool_select: "Select and move",
    tool_arrow: "Arrow",
    tool_rect: "Box",
    tool_ellipse: "Ellipse",
    tool_pen: "Pen",
    tool_highlight: "Highlight",
    tool_text: "Text",
    tool_step: "Step",
    tool_blur: "Blur",
    tool_pixelate: "Pixelate",
    undo: "Undo",
    redo: "Redo",
    copy: "Copy",
    save: "Save",
    text_hint: "Type · Enter: done · Esc: discard",
    settings: "Settings",
    started: "Vexelcap is running in the background · Region: {0}",
    general: "General",
    autostart: "Start with Windows",
    color: "Colour",
    thickness: "Thickness",
    close: "Close",
    online_note: "Copy text sends the image to Google, Upload sends it to qu.ax (or tmpfiles.org if unreachable).",
    print_screen_question: "One of the Vexelcap shortcuts uses the PrintScreen key, but Windows opens the Snipping Tool when it is pressed.\n\nLet Vexelcap have the PrintScreen key? You can undo this later in Settings > General.",
    print_screen_setting: "PrintScreen key opens the Windows Snipping Tool",
    print_screen_busy: "PrintScreen currently opens the Windows Snipping Tool, so the Vexelcap shortcut does not work.",
    print_screen_free: "Give PrintScreen to Vexelcap",
    print_screen_done: "The PrintScreen key now belongs to Vexelcap.",
    copy_text: "Copy text",
    upload: "Upload",
    text_copied: "Text copied to the clipboard ({0} characters).",
    copy_diagnostics: "Copy diagnostic info",
    diagnostics_hint: "Version, Windows version and the last lines of the log; no images or clipboard contents.",
    diagnostics_copied: "Diagnostic info copied; paste it into your bug report.",
    text_copied_offline: "Google Lens was unreachable; the text was read with Windows OCR and copied ({0} characters).",
    uploaded: "Link copied to the clipboard (works for {1}): {0}",
    upload_title: "Upload the image?",
    upload_warning: "The image will be uploaded to qu.ax, or to tmpfiles.org if qu.ax is unreachable. Anyone with \
                     the link can see it for 30 days on qu.ax or 1 hour on tmpfiles.org, and it cannot be deleted. \
                     Make sure it contains no personal or confidential information. This warning is not shown again.",
    online: "Online features",
    lens_key: "Google Lens key",
    lens_key_hint: "Leave empty to use the built-in key",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_numbered_placeholders() {
        assert_eq!(fill("{0} × {1}", &[&3, &"a"]), "3 × a");
        assert_eq!(fill("{date}", &[&1]), "{date}");
    }
}
