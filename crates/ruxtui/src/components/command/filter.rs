//! Text search over the items of a list.

/// What the user typed, ready to compare.
pub(in crate::components) struct Query {
    words: Vec<String>,
}

impl Query {
    pub fn new(text: &str) -> Self {
        Self {
            words: text
                .to_lowercase()
                .split_whitespace()
                .map(Into::into)
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Whether every word is somewhere in one of `texts`, in any order. An empty query
    /// matches everything.
    pub fn matches<'a>(&self, texts: impl IntoIterator<Item = &'a str>) -> bool {
        if self.is_empty() {
            return true;
        }
        let texts: Vec<_> = texts.into_iter().map(str::to_lowercase).collect();
        self.words
            .iter()
            .all(|word| texts.iter().any(|text| text.contains(word)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(query: &str, texts: &[&str]) -> bool {
        Query::new(query).matches(texts.iter().copied())
    }

    #[test]
    fn finds_every_word_in_any_order_and_case() {
        assert!(matches("SET", &["Open settings"]));
        assert!(matches("settings open", &["Open settings"]));
        assert!(matches("É", &["Relatório é"]));
        assert!(!matches("open file", &["Open settings"]));
    }

    #[test]
    fn a_word_can_come_from_any_text() {
        assert!(matches("billing invoice", &["Billing", "invoice", "card"]));
        assert!(
            !matches("gin", &["Billing", "invoice"]),
            "texts are not joined"
        );
    }

    #[test]
    fn blank_text_matches_everything() {
        assert!(Query::new("  ").is_empty());
        assert!(matches("  ", &["Billing"]));
        assert!(matches("", &[]));
    }
}
