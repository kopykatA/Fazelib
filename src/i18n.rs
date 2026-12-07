//! Minimal backend localization.
//!
//! The webview owns the interface language (see frontend/i18n.js) and mirrors it
//! to state.json. The Rust side only needs to localize the handful of messages
//! it generates itself: download job notices and CLI-missing errors.

use std::sync::atomic::{AtomicU8, Ordering};

pub const LANG_EN: u8 = 0;
pub const LANG_ZH_CN: u8 = 1;

static CURRENT: AtomicU8 = AtomicU8::new(LANG_EN);

/// Normalize a BCP-47-ish tag to a supported language id.
pub fn lang_id(tag: &str) -> u8 {
    let t = tag.trim().to_ascii_lowercase();
    if t.starts_with("zh") {
        LANG_ZH_CN
    } else {
        LANG_EN
    }
}

pub fn is_supported(tag: &str) -> bool {
    matches!(tag.trim().to_ascii_lowercase().as_str(), "en" | "zh-cn" | "zh")
}

pub fn set_language(tag: &str) -> String {
    CURRENT.store(lang_id(tag), Ordering::Relaxed);
    current_tag().to_string()
}

pub fn current_tag() -> &'static str {
    if CURRENT.load(Ordering::Relaxed) == LANG_ZH_CN {
        "zh-CN"
    } else {
        "en"
    }
}

/// Look up a message for the active language.
/// `en` and `zh` are the two translations of the same message.
pub fn tr(en: &'static str, zh: &'static str) -> &'static str {
    if CURRENT.load(Ordering::Relaxed) == LANG_ZH_CN {
        zh
    } else {
        en
    }
}
