/// Whether `text` contains every word of `query`. Case and the accents of Latin letters
/// do not count, so "sao" finds "São Paulo".
pub(super) fn matches(query: &str, text: &str) -> bool {
    let text = fold(text);
    fold(query)
        .split_whitespace()
        .all(|word| text.contains(word))
}

fn fold(text: &str) -> String {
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

    #[test]
    fn finds_every_word_in_any_order() {
        assert!(matches("", "Rust"));
        assert!(matches("  ", "Rust"));
        assert!(matches("us", "Rust"));
        assert!(matches("york new", "New York"));
        assert!(!matches("new jersey", "New York"));
    }

    #[test]
    fn ignores_case_and_accents() {
        assert!(matches("SAO", "São Paulo"));
        assert!(matches("são", "Sao Paulo"));
        assert!(matches("istanbul", "İstanbul"));
        assert!(matches("lodz", "Łódź"));
        assert!(matches("cafe", "Cafe\u{301}"));
        assert!(matches("東", "東京"));
        assert!(
            fold("ÀÇĆĎÉĞÎŁÑÖŘŠȚÜÝŽ") == "accdegilnorstuyz",
            "one letter of each kind"
        );
    }
}
