/// What the user typed to search a list, ready to compare. Case and the accents of Latin
/// letters do not count, so "sao" finds "São Paulo".
pub(super) struct Query {
    words: Vec<String>,
}

impl Query {
    pub fn new(text: &str) -> Self {
        Self {
            words: fold(text).split_whitespace().map(Into::into).collect(),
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
        let texts: Vec<_> = texts.into_iter().map(fold).collect();
        self.words
            .iter()
            .all(|word| texts.iter().any(|text| text.contains(word)))
    }
}

pub(super) fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        // Accents typed as separate characters.
        .filter(|ch| !('\u{300}'..='\u{36f}').contains(ch))
        .map(|ch| match ch {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'ď' => 'd',
            'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ğ' => 'g',
            'ì'..='ï' | 'ī' | 'ı' => 'i',
            'ł' => 'l',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ř' => 'r',
            'ś' | 'ş' | 'ș' | 'š' => 's',
            'ţ' | 'ț' | 'ť' => 't',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            _ => ch,
        })
        .collect()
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

    #[test]
    fn ignores_case_and_accents() {
        assert!(matches("SAO", &["São Paulo"]));
        assert!(matches("são", &["Sao Paulo"]));
        assert!(matches("istanbul", &["İstanbul"]));
        assert!(matches("lodz", &["Łódź"]));
        assert!(matches("cafe", &["Cafe\u{301}"]));
        assert!(matches("東", &["東京"]));
        assert!(
            fold("ÀÇĆĎÉĞÎŁÑÖŘŠȚÜÝŽ") == "accdegilnorstuyz",
            "one letter of each kind"
        );
    }
}
