//! SENTINEL v2 Runtime Internationalization (TR / EN)
//! Zero-allocation static string switching via `t(tr, en)` backed by an atomic active language flag,
//! synchronized with `AppState.ui_lang`, `config.toml` (`[ui] language`), `--lang en|tr`, and `session.json`.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiLang {
    #[default]
    Tr,
    En,
}

impl UiLang {
    pub fn from_str_lossy(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.starts_with("en") || lower == "english" {
            UiLang::En
        } else {
            UiLang::Tr
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            UiLang::Tr => "TR",
            UiLang::En => "EN",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UiLang::Tr => "Turkce (TR)",
            UiLang::En => "English (EN)",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            UiLang::Tr => UiLang::En,
            UiLang::En => UiLang::Tr,
        }
    }
}

static ACTIVE_LANG: AtomicU8 = AtomicU8::new(0); // 0 = TR, 1 = EN

pub fn set_active_lang(lang: UiLang) {
    ACTIVE_LANG.store(
        match lang {
            UiLang::Tr => 0,
            UiLang::En => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn active_lang() -> UiLang {
    if ACTIVE_LANG.load(Ordering::Relaxed) == 1 {
        UiLang::En
    } else {
        UiLang::Tr
    }
}

#[inline]
pub fn is_en() -> bool {
    ACTIVE_LANG.load(Ordering::Relaxed) == 1
}

/// Returns `en` when English mode is active, otherwise `tr`.
#[inline]
pub fn t<'a>(tr: &'a str, en: &'a str) -> &'a str {
    if is_en() {
        en
    } else {
        tr
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_lang_parse_and_toggle() {
        assert_eq!(UiLang::from_str_lossy("en"), UiLang::En);
        assert_eq!(UiLang::from_str_lossy("en-US"), UiLang::En);
        assert_eq!(UiLang::from_str_lossy("English"), UiLang::En);
        assert_eq!(UiLang::from_str_lossy("tr"), UiLang::Tr);
        assert_eq!(UiLang::Tr.toggle(), UiLang::En);
        assert_eq!(UiLang::En.toggle(), UiLang::Tr);

        let prev = active_lang();
        set_active_lang(UiLang::En);
        assert!(is_en());
        assert_eq!(t("KOMUTA", "COMMAND"), "COMMAND");
        set_active_lang(UiLang::Tr);
        assert!(!is_en());
        assert_eq!(t("KOMUTA", "COMMAND"), "KOMUTA");
        set_active_lang(prev);
    }
}
