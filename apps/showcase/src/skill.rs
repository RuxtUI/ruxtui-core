//! Keeps the skill for AI assistants true: its code compiles and it knows every component.

#[cfg(doctest)]
#[doc = include_str!("../../../skills/ruxtui/SKILL.md")]
mod setup {}

#[cfg(doctest)]
#[doc = include_str!("../../../skills/ruxtui/references/recipes.md")]
mod recipes {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::examples::COMPONENTS;

    const CATALOG: &str = include_str!("../../../skills/ruxtui/references/components.md");

    #[test]
    fn the_catalog_has_every_component_once() {
        let listed: Vec<_> = CATALOG
            .lines()
            .filter_map(|line| line.strip_prefix("| `")?.split_once('`'))
            .map(|(name, _)| name.replace('-', "_"))
            .collect();
        let unique: BTreeSet<_> = listed.iter().map(String::as_str).collect();
        let known: BTreeSet<_> = COMPONENTS
            .iter()
            .filter_map(|component| component.examples.first()?.id.split_once('/'))
            .map(|(name, _)| name)
            .collect();
        assert_eq!(unique, known);
        assert_eq!(listed.len(), unique.len());
    }
}
