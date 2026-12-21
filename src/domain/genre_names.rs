//! What TMDB calls its genres in the languages it translates them into,
//! beside the two this interface speaks.
//!
//! A server whose language is German is given "Komödie" by TMDB where
//! TheTVDB and AniList, which name a genre in English whatever they are
//! asked, say "Comedy": a genre of its own it became, listed beside the
//! other. TMDB's genres are a closed list — nineteen for films, a few more
//! for series — and so are their names, thirty languages of them: they are
//! kept here, as `/genre/{movie,tv}/list` gave them in December 2026, so
//! that every name leads to its genre with nobody asked and nothing learnt,
//! on every instance alike.
//!
//! The file names each genre by the slug it is listed under
//! (`crate::db::repo::genre`), TMDB's three combined ones by their parts'
//! joined by `+`; a name that is the English one is left out. A few names
//! are two genres' — a Serbian fantasy is called what a Russian science
//! fiction is — and the first in the file has them.

use std::{collections::HashMap, sync::LazyLock};

const FILE: &str = include_str!("genre_names.json");

/// A genre, by its slug, and its names by language.
type Names = Vec<(String, Vec<(String, String)>)>;

/// The file, in its own order: the genres on their own, then the combined
/// ones, whose slug holds a `+`.
static READ: LazyLock<Names> = LazyLock::new(|| {
    let read: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(FILE).unwrap_or_default();
    read.into_iter()
        .map(|(slug, names)| {
            let names = names
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(language, name)| Some((language.clone(), name.as_str()?.to_string())))
                .collect();
            (slug, names)
        })
        .collect()
});

/// TMDB's combined genres by every name they go by, as slugs: the slugs of
/// their parts.
static COMBINED: LazyLock<HashMap<String, Vec<&'static str>>> = LazyLock::new(|| {
    let mut combined = HashMap::new();
    for (slug, names) in READ.iter().filter(|(slug, _)| slug.contains('+')) {
        for (_, name) in names {
            combined
                .entry(slug::slugify(name))
                .or_insert_with(|| slug.split('+').collect());
        }
    }
    combined
});

/// Every name of a genre on its own, with its slug and its language.
pub fn each() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    READ.iter()
        .filter(|(slug, _)| !slug.contains('+'))
        .flat_map(|(slug, names)| {
            names
                .iter()
                .map(move |(language, name)| (slug.as_str(), language.as_str(), name.as_str()))
        })
}

/// The slugs of the parts of a combined genre, by one of its names: "Akcja i
/// Przygoda" is `action` and `adventure`. Nothing for any other genre.
pub fn parts_of(name: &str) -> Option<&'static [&'static str]> {
    COMBINED.get(&slug::slugify(name)).map(Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file is read whole, in its order, whatever order a map would
    /// give: which genre has a name two share depends on it.
    #[test]
    fn the_file_is_read_in_its_order() {
        let slugs: Vec<&str> = READ.iter().map(|(slug, _)| slug.as_str()).collect();
        assert_eq!(slugs.len(), 27);
        assert_eq!(slugs[0], "action");
        assert!(
            slugs.iter().position(|s| *s == "science-fiction")
                < slugs.iter().position(|s| *s == "fantasy")
        );
        assert_eq!(
            slugs[24..],
            [
                "action+adventure",
                "science-fiction+fantasy",
                "war+politics"
            ]
        );
        assert!(each().count() > 400);
    }

    #[test]
    fn a_combined_genre_is_its_parts_in_any_language() {
        assert_eq!(
            parts_of("Akcja i Przygoda"),
            Some(["action", "adventure"].as_slice())
        );
        assert_eq!(
            parts_of("Война и Политика"),
            Some(["war", "politics"].as_slice())
        );
        assert_eq!(parts_of("Sword & Sorcery"), None);
        assert_eq!(parts_of("Komödie"), None);
    }
}
