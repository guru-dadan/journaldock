use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

/// The same file the website uses, so a text is never translated twice.
static INDONESIAN: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let texts: HashMap<String, Value> = serde_json::from_str(include_str!("../../../lang/id.json")).unwrap_or_default();

    // The website also has texts with a plural, which are objects. The launcher has none...
    texts
        .into_iter()
        .filter_map(|(english, text)| Some((english, text.as_str()?.to_owned())))
        .collect()
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Indonesian,
}

impl Language {
    /// The language for a system locale such as `id-ID`.
    pub fn from_locale(locale: &str) -> Self {
        match locale.split(['-', '_', '.']).next() {
            // Some systems still use the old code `in`...
            Some("id" | "in") => Self::Indonesian,
            _ => Self::English,
        }
    }

    /// Translate an English text, or return it unchanged when there is no translation.
    pub fn translate(self, text: &str) -> String {
        match self {
            Self::English => None,
            Self::Indonesian => INDONESIAN.get(text),
        }
        .map_or_else(|| text.to_string(), Clone::clone)
    }
}

/// Put `values` in place of each `{}` in turn.
pub fn fill(text: &str, values: &[String]) -> String {
    let mut parts = text.split("{}");
    let mut filled = parts.next().unwrap_or_default().to_string();
    let mut values = values.iter();

    for part in parts {
        filled.push_str(values.next().map_or("{}", String::as_str));
        filled.push_str(part);
    }

    filled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales_choose_a_language() {
        assert_eq!(Language::from_locale("id-ID"), Language::Indonesian);
        assert_eq!(Language::from_locale("id_ID.UTF-8"), Language::Indonesian);
        assert_eq!(Language::from_locale("en-US"), Language::English);
    }

    #[test]
    fn translations_keep_every_value() {
        assert!(!INDONESIAN.is_empty());
        for (english, indonesian) in INDONESIAN.iter() {
            assert_eq!(
                english.matches("{}").count(),
                indonesian.matches("{}").count(),
                "{english}"
            );
        }
    }

    #[test]
    fn values_are_filled_in_order() {
        assert_eq!(fill("{} and {}", &["a {}".into(), "b".into()]), "a {} and b");
        assert_eq!(fill("no value: {}", &[]), "no value: {}");
    }
}
