//! Where each of a work's values came from.
//!
//! Worked out after the merge rather than inside it: every rule the merge
//! applies — the first answer wins, a list is taken whole, an authority
//! replaces the rest — leaves the kept value equal to the value of the
//! provider it came from. So each provider's own answer is compared with what
//! was kept: the first of them, in priority order, that said the same gave
//! it, and the others agree. Nothing in the merge has to know it is being
//! watched.
//!
//! Kept whole, Skyhook beside the TheTVDB it republishes included: a sync
//! from one source hands every other its values back from this record, and a
//! copy is still a provider that gave the value. How many witnesses that makes
//! is the reader's business.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    domain::{
        AlternativeTitle, Credit, Episode, Image, Keyword, MediaItem, MediaKind, Relation, Season,
        fields::ITEM_FIELDS,
        person::{Character, CharacterCredit, CharacterVoice},
    },
    providers::names,
};

use super::{Contribution, DATE_CHECKED, TVDB_NUMBERED};

/// What the merge takes from the first provider that has one, beyond the
/// fields a person may edit. Never shown beside a field, but needed to hand a
/// provider back what it gave when another is synced alone.
const ALSO_TRACKED: &[&str] = &["popularity", "credits", "relations", "keywordEntities"];

/// The lists [`carry_over`] keeps the giver of when the merge came back
/// without them, as the write keeps the lists.
const LISTS: &[&str] = &["credits", "relations", "keywordEntities"];

/// The work as stored, beneath every provider in a sync from chosen sources:
/// whatever nobody gave anew stays as it was. Never a provider of record.
pub const STORED: &str = "stored";

/// The lists the merge gathers from every source rather than takes whole
/// from one: the keywords (see `merge::union_keywords`), and the credits,
/// one source's cast with TheTVDB's characters matched into it and those it
/// lacks added after (`rules::merge_cast`).
const GATHERED: &[&str] = &["keywords", "credits"];

/// Whether a source's list holds any of what was kept, the two compared as
/// [`normalized`] leaves them.
fn shares(value: &serde_json::Value, kept: &serde_json::Value) -> bool {
    match (value, kept) {
        (serde_json::Value::Array(given), serde_json::Value::Array(kept)) => {
            given.iter().any(|item| kept.contains(item))
        }
        _ => value == kept,
    }
}

/// Who gave a work its values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    /// Field name, as the field registry names it, to who gave its value.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, Source>,
    /// The images kept, counted by the provider they came from.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, usize>,
    /// The provider the episode list, and its numbering, came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episodes: Option<String>,
    /// Each translation kept, by language, to the provider it came from.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub translations: BTreeMap<String, String>,
    /// Each rating kept, by the agency it is filed under, to the provider that
    /// reported it: Radarr and TMDB both report TMDB's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ratings: BTreeMap<String, String>,
    /// Each alternative title kept — by its title and language, as
    /// [`title_key`] writes them — to the provider it came from.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub alternative_titles: BTreeMap<String, String>,
}

/// An alternative title's key in [`Provenance::alternative_titles`].
pub fn title_key(title: &AlternativeTitle) -> String {
    format!(
        "{}|{}",
        title.title.trim().to_lowercase(),
        title.language.as_deref().unwrap_or_default()
    )
}

/// Who gave one value, and who else had a say.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
// Named explicitly: a source the health page lists is a `Source` too, and
// utoipa keys schemas on the leaf name alone.
#[schema(as = ValueSource)]
pub struct Source {
    /// The provider whose value was kept.
    pub from: String,
    /// Others that gave the same value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agreed: Vec<String>,
    /// Others that gave another value, and lost to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub differed: Vec<String>,
    /// Those ahead of it in priority that gave none: why a lower source's
    /// value stands. Sources that describe nothing — artwork alone — are not
    /// counted, or every field would name them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passed: Vec<String>,
}

impl Provenance {
    /// Every provider this record says gave something.
    pub fn providers(&self) -> BTreeSet<&str> {
        let mut named = BTreeSet::new();
        for source in self.fields.values() {
            named.insert(source.from.as_str());
            named.extend(source.agreed.iter().map(String::as_str));
        }
        named.extend(self.images.keys().map(String::as_str));
        named.extend(self.episodes.as_deref());
        named.extend(self.translations.values().map(String::as_str));
        named.extend(self.ratings.values().map(String::as_str));
        named.extend(self.alternative_titles.values().map(String::as_str));

        // Pictures added by hand, or filed without a source, are nobody's to
        // give back: they stay with the stored work.
        for not_a_provider in [STORED, "manual", "unknown"] {
            named.remove(not_a_provider);
        }
        named
    }
}

/// What one provider said, field by field, in the form values are compared
/// in.
pub struct View {
    provider: String,
    values: BTreeMap<&'static str, serde_json::Value>,
    has_episodes: bool,
    /// The languages it translated into, the agencies it reported a rating
    /// for and the alternative titles it gave: the merge keeps the first
    /// provider's of each.
    languages: BTreeSet<String>,
    agencies: BTreeSet<String>,
    titles: Vec<(String, Option<String>)>,
}

/// The members attribution compares, borrowed from a work and named and
/// shaped as `MediaItem` names and shapes them. Serialising the whole work —
/// a thousand episodes, their pictures — once per provider on every refresh
/// cost more than the rest of the attribution together; a test holds the two
/// shapes together.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tracked<'a> {
    title: &'a str,
    is_adult: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    sort_title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    original_title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    overview: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    original_language: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    original_country: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    runtime: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    first_aired: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_aired: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    in_cinemas: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    physical_release: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    digital_release: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    air_time: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    network: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    studio: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_rating: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_rating_country: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    homepage: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trailer_youtube_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    theme_music: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title_qualifier: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tagline: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<&'a str>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    production_countries: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    production_companies: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    popularity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    collection_tmdb_id: Option<i64>,
    genres: &'a [String],
    keywords: &'a [String],
    #[serde(skip_serializing_if = "<[Credit]>::is_empty")]
    credits: &'a [Credit],
    #[serde(skip_serializing_if = "<[Relation]>::is_empty")]
    relations: &'a [Relation],
    #[serde(skip_serializing_if = "<[Keyword]>::is_empty")]
    keyword_entities: &'a [Keyword],
}

fn tracked_json(item: &MediaItem) -> serde_json::Value {
    serde_json::to_value(Tracked {
        title: &item.title,
        is_adult: item.is_adult,
        sort_title: item.sort_title.as_deref(),
        original_title: item.original_title.as_deref(),
        overview: item.overview.as_deref(),
        status: item.status.as_deref(),
        original_language: item.original_language.as_deref(),
        original_country: item.original_country.as_deref(),
        runtime: item.runtime,
        year: item.year,
        first_aired: item.first_aired.as_deref(),
        last_aired: item.last_aired.as_deref(),
        in_cinemas: item.in_cinemas.as_deref(),
        physical_release: item.physical_release.as_deref(),
        digital_release: item.digital_release.as_deref(),
        air_time: item.air_time.as_deref(),
        network: item.network.as_deref(),
        studio: item.studio.as_deref(),
        content_rating: item.content_rating.as_deref(),
        content_rating_country: item.content_rating_country.as_deref(),
        homepage: item.homepage.as_deref(),
        trailer_youtube_id: item.trailer_youtube_id.as_deref(),
        theme_music: item.theme_music.as_deref(),
        title_qualifier: item.title_qualifier.as_deref(),
        tagline: item.tagline.as_deref(),
        format: item.format.as_deref(),
        production_countries: &item.production_countries,
        production_companies: &item.production_companies,
        popularity: item.popularity,
        collection_tmdb_id: item.collection_tmdb_id,
        genres: &item.genres,
        keywords: &item.keywords,
        credits: &item.credits,
        relations: &item.relations,
        keyword_entities: &item.keyword_entities,
    })
    .unwrap_or_default()
}

fn tracked() -> impl Iterator<Item = &'static str> {
    ITEM_FIELDS
        .iter()
        .map(|def| def.name)
        // The work's identity — adult, slug, identifiers — is locked and
        // written through, not traced to a source.
        .filter(|name| {
            // The slug is made here and the identifiers have a panel of
            // their own; the adult flag comes from the sources.
            !matches!(*name, "slug" | "externalIds")
                && !crate::domain::fields::CHOSEN_IMAGES.contains(name)
        })
        .chain(ALSO_TRACKED.iter().copied())
}

/// A provider's answer, taken apart for comparing.
pub fn view(provider: &str, item: &MediaItem) -> View {
    let json = tracked_json(item);
    let values = tracked()
        .filter_map(|name| {
            let value = json.get(name)?;
            (!is_empty(value)).then(|| (name, compared(name, value)))
        })
        .collect();

    View {
        provider: provider.to_string(),
        values,
        has_episodes: !item.episodes.is_empty(),
        languages: item
            .translations
            .iter()
            .map(|t| t.language.clone())
            .collect(),
        agencies: item.ratings.iter().map(|r| r.source.clone()).collect(),
        titles: item
            .alternative_titles
            .iter()
            .map(|t| (t.title.clone(), t.language.clone()))
            .collect(),
    }
}

/// Who gave the merged work its values. `views` are in priority order, the
/// order the merge folded them in.
pub fn attribute(merged: &MediaItem, views: &[View]) -> Provenance {
    let json = tracked_json(merged);
    let mut provenance = Provenance::default();

    for name in tracked() {
        let Some(kept) = json.get(name).filter(|v| !is_empty(v)) else {
            continue;
        };
        let kept = compared(name, kept);
        // A list gathered from every source is no one source's: each that
        // gave any of it gave it, the first of them first.
        let gathered = GATHERED.contains(&name);
        let gave = |value: &serde_json::Value| {
            if gathered {
                shares(value, &kept)
            } else {
                *value == kept
            }
        };

        let Some(at) = views
            .iter()
            .position(|view| view.values.get(name).is_some_and(gave))
        else {
            continue;
        };

        let named = |pick: &dyn Fn(usize, &View) -> bool| -> Vec<String> {
            views
                .iter()
                .enumerate()
                .filter(|(index, view)| pick(*index, view))
                .map(|(_, view)| view.provider.clone())
                .collect()
        };
        let agreed = named(&|index, view| index > at && view.values.get(name).is_some_and(gave));
        let differed = named(&|index, view| {
            index != at && view.values.get(name).is_some_and(|value| !gave(value))
        });
        let passed = named(&|index, view| {
            index < at && !view.values.is_empty() && !view.values.contains_key(name)
        });

        provenance.fields.insert(
            name.to_string(),
            Source {
                from: views[at].provider.clone(),
                agreed,
                differed,
                passed,
            },
        );
    }

    // Counted as they are stored: the seasons' beside the work's, and once
    // per kind and address, the one the table keeps.
    let mut seen = std::collections::HashSet::new();
    let every = merged.images.iter().chain(
        merged
            .seasons
            .iter()
            .flat_map(|season| season.images.iter()),
    );
    for image in every {
        // A picture added by hand is nobody's answer.
        if image.is_manual || !seen.insert((image.cover_type, image.url.as_str())) {
            continue;
        }
        let source = image.source.clone().unwrap_or_else(|| "unknown".into());
        *provenance.images.entry(source).or_default() += 1;
    }

    // As the merge chooses its spine — and TVmaze, whose episodes it sets
    // aside, never is one.
    if !merged.episodes.is_empty() {
        let numbers =
            |view: &&View| view.has_episodes && !DATE_CHECKED.contains(&view.provider.as_str());
        provenance.episodes = views
            .iter()
            .filter(numbers)
            .find(|view| TVDB_NUMBERED.contains(&view.provider.as_str()))
            .or_else(|| views.iter().find(numbers))
            .map(|view| view.provider.clone());
    }

    // The first in priority order that had each: the merge keeps its entry.
    for translation in merged.translations.iter().filter(|t| !t.is_manual) {
        if let Some(view) = views
            .iter()
            .find(|v| v.languages.contains(&translation.language))
        {
            provenance
                .translations
                .insert(translation.language.clone(), view.provider.clone());
        }
    }
    for rating in &merged.ratings {
        if let Some(view) = views.iter().find(|v| v.agencies.contains(&rating.source)) {
            provenance
                .ratings
                .insert(rating.source.clone(), view.provider.clone());
        }
    }
    // One copy of each, the first provider's, by the merge's own rule: the
    // same title, and the same language or none on either side.
    for title in merged.alternative_titles.iter().filter(|t| !t.is_manual) {
        let same = |(other, language): &(String, Option<String>)| {
            other.eq_ignore_ascii_case(&title.title)
                && (*language == title.language || language.is_none() || title.language.is_none())
        };
        if let Some(view) = views.iter().find(|v| v.titles.iter().any(same)) {
            provenance
                .alternative_titles
                .insert(title_key(title), view.provider.clone());
        }
    }

    provenance
}

/// What a merge came back with, as [`carry_over`] needs to know it: before
/// the write puts back what it lacked.
pub struct Returned {
    pictures: bool,
    languages: Vec<String>,
    agencies: Vec<String>,
    titles: Vec<String>,
}

impl Returned {
    pub fn of(merged: &MediaItem) -> Self {
        Self {
            pictures: merged.images.iter().any(|i| !i.is_manual)
                || merged
                    .seasons
                    .iter()
                    .any(|s| s.images.iter().any(|i| !i.is_manual)),
            languages: merged
                .translations
                .iter()
                .map(|t| t.language.clone())
                .collect(),
            agencies: merged.ratings.iter().map(|r| r.source.clone()).collect(),
            titles: merged.alternative_titles.iter().map(title_key).collect(),
        }
    }
}

/// Who gave what the write kept without the merge having it: the lists a
/// refresh keeps when every provider came back without one, and, in a sync,
/// what the stored work carried through. Still whoever gave it before.
pub fn carry_over(now: &mut Provenance, before: &Provenance, returned: &Returned) {
    if now.episodes.is_none() {
        now.episodes.clone_from(&before.episodes);
    }
    if !returned.pictures && now.images.is_empty() {
        now.images.clone_from(&before.images);
    }
    for &list in LISTS {
        if !now.fields.contains_key(list)
            && let Some(source) = before.fields.get(list)
        {
            now.fields.insert(list.to_string(), source.clone());
        }
    }

    // Kept whole when the merge had none; entry by entry otherwise, for those
    // still held that nobody gave anew.
    fn entries(
        now: &mut BTreeMap<String, String>,
        before: &BTreeMap<String, String>,
        returned: &[String],
    ) {
        if returned.is_empty() {
            now.clone_from(before);
            return;
        }
        for key in returned {
            if let (false, Some(provider)) = (now.contains_key(key), before.get(key)) {
                now.insert(key.clone(), provider.clone());
            }
        }
    }
    entries(
        &mut now.translations,
        &before.translations,
        &returned.languages,
    );
    entries(&mut now.ratings, &before.ratings, &returned.agencies);
    entries(
        &mut now.alternative_titles,
        &before.alternative_titles,
        &returned.titles,
    );
}

/// Who numbers a work's episode list, as a sync must take it: whoever is on
/// record, when that is TheTVDB or Skyhook; TheTVDB when nobody is and the
/// work has its id; nobody otherwise — TMDB's own list, or a Fan-Kai's, is
/// theirs to give anew.
pub fn numbering_of(stored: &MediaItem, provenance: Option<&Provenance>) -> Option<&'static str> {
    if stored.kind != MediaKind::Series {
        return None;
    }
    match provenance.and_then(|p| p.episodes.as_deref()) {
        Some(recorded) => TVDB_NUMBERED.iter().copied().find(|n| *n == recorded),
        None => stored
            .external_ids
            .tvdb
            .map(|_| crate::providers::names::TVDB),
    }
}

/// The stored episode list stands, in a sync, unless whoever numbers it gave
/// one anew.
///
/// TheTVDB's episodes can fail while the rest of its answer arrives, and a
/// work recorded before its numbering was names nobody for its list: either
/// way, left alone, the merge hands the numbering to whoever else has a list —
/// TMDB's seasons under a TheTVDB id, which is how Sonarr files episodes under
/// the wrong numbers. The list goes to the provider that numbers it, as it
/// would have been had it not been asked.
pub fn protect_numbering(
    contributions: &mut Vec<Contribution>,
    stored: &MediaItem,
    provenance: &Provenance,
) {
    if stored.episodes.is_empty() {
        return;
    }
    let Some(numbering) = numbering_of(stored, Some(provenance)) else {
        return;
    };
    let numbering = numbering.to_string();

    let renumbered = contributions
        .iter()
        .any(|c| TVDB_NUMBERED.contains(&c.provider.as_str()) && !c.item.episodes.is_empty());
    if renumbered {
        return;
    }

    let episodes: Vec<Episode> = stored
        .episodes
        .iter()
        .filter(|e| !e.is_manual)
        .cloned()
        .collect();
    // Without their pictures: those are their own providers' to give back.
    let seasons = || -> Vec<Season> {
        stored
            .seasons
            .iter()
            .filter(|s| !s.is_manual)
            .map(|season| {
                let mut season = season.clone();
                season.images.clear();
                season
            })
            .collect()
    };

    match contributions.iter_mut().find(|c| c.provider == numbering) {
        Some(numbered) => {
            if numbered.item.seasons.is_empty() {
                numbered.item.seasons = seasons();
            }
            numbered.item.episodes = episodes;
        }
        None => {
            let mut item = MediaItem::empty(MediaKind::Series);
            item.seasons = seasons();
            item.episodes = episodes;
            contributions.push(Contribution {
                provider: numbering,
                item,
            });
        }
    }
}

/// The same provenance for a work one provider made alone: the fallbacks
/// that store Skyhook's or Radarr's answer as it came.
pub fn single(provider: &str, item: &MediaItem) -> Provenance {
    attribute(item, &[view(provider, item)])
}

/// What `provider` gave this work last time, as far as the stored work still
/// says: the values it gave or agreed with, its pictures, and the episodes
/// when it was the one numbering them. `None` when nothing of it is left.
///
/// Folded in beside the sources asked again, it answers as it did then, so
/// the merge weighs a fresh value against it by the usual priority — a sync
/// from TheTVDB alone does not hand TheTVDB a title TMDB outranks it on.
pub fn reconstruct(
    stored: &MediaItem,
    provenance: &Provenance,
    provider: &str,
) -> Option<MediaItem> {
    let whole = tracked_json(stored);
    let mut part = serde_json::to_value(MediaItem::empty(stored.kind)).ok()?;
    let mut gave_a_value = false;

    for (name, source) in &provenance.fields {
        let gave = source.from == provider || source.agreed.iter().any(|p| p == provider);
        if let (true, Some(value)) = (gave, whole.get(name)) {
            part[name.as_str()] = value.clone();
            gave_a_value = true;
        }
    }

    let own = |images: &[Image]| -> Vec<Image> {
        images
            .iter()
            .filter(|image| !image.is_manual && image.source.as_deref() == Some(provider))
            .cloned()
            .collect()
    };

    let mut item: MediaItem = serde_json::from_value(part).ok()?;
    item.images = own(&stored.images);
    item.translations = stored
        .translations
        .iter()
        .filter(|t| {
            !t.is_manual
                && provenance
                    .translations
                    .get(&t.language)
                    .is_some_and(|p| p == provider)
        })
        .cloned()
        .collect();
    item.ratings = stored
        .ratings
        .iter()
        .filter(|r| {
            provenance
                .ratings
                .get(&r.source)
                .is_some_and(|p| p == provider)
        })
        .cloned()
        .collect();
    item.alternative_titles = stored
        .alternative_titles
        .iter()
        .filter(|t| {
            !t.is_manual
                && provenance
                    .alternative_titles
                    .get(&title_key(t))
                    .is_some_and(|p| p == provider)
        })
        .cloned()
        .collect();
    // The list whole for whoever numbered it; its seasons' pictures its own
    // only — the others' stay with the stored work, beneath.
    if provenance.episodes.as_deref() == Some(provider) {
        item.seasons = stored
            .seasons
            .iter()
            .filter(|s| !s.is_manual)
            .map(|season| {
                let mut season = season.clone();
                season.images = own(&season.images);
                season
            })
            .collect();
        item.episodes = stored
            .episodes
            .iter()
            .filter(|e| !e.is_manual)
            .cloned()
            .collect();
    }

    // Each release says whose it is; so does each company and each video.
    item.releases = stored
        .releases
        .iter()
        .filter(|r| r.source.as_deref() == Some(provider))
        .cloned()
        .collect();
    item.companies = stored
        .companies
        .iter()
        .filter(|c| c.source.as_deref() == Some(provider))
        .cloned()
        .collect();
    item.videos = stored
        .videos
        .iter()
        .filter(|v| v.source.as_deref() == Some(provider))
        .cloned()
        .collect();
    // Each character it gave, though another's list holds it.
    item.characters = characters_given(stored, provider);
    // What it said of its own pictures, by their addresses.
    let own_addresses: std::collections::HashSet<&str> = item
        .images
        .iter()
        .chain(item.seasons.iter().flat_map(|s| s.images.iter()))
        .map(|image| image.url.as_str())
        .collect();
    item.image_details = stored
        .image_details
        .iter()
        .filter(|(address, _)| own_addresses.contains(address.as_str()))
        .map(|(address, details)| (address.clone(), *details))
        .collect();

    let gave_a_list = !item.images.is_empty()
        || !item.episodes.is_empty()
        || !item.translations.is_empty()
        || !item.ratings.is_empty()
        || !item.alternative_titles.is_empty()
        || !item.releases.is_empty()
        || !item.companies.is_empty()
        || !item.videos.is_empty()
        || !item.characters.is_empty();
    (gave_a_value || gave_a_list).then_some(item)
}

/// The stored work, less the pictures of the sources that answered again:
/// folded in last, under the name [`STORED`], it fills whatever nobody gave
/// anew — a value the source asked again no longer gives is kept rather than
/// lost, until a full refresh settles it — without putting back a picture the
/// source itself has since dropped.
pub fn leftover(stored: &MediaItem, answered: &[&str]) -> MediaItem {
    let kept = |image: &Image| {
        image.is_manual
            || !image
                .source
                .as_deref()
                .is_some_and(|source| answered.contains(&source))
    };

    let mut item = stored.clone();
    item.images.retain(kept);
    for season in &mut item.seasons {
        season.images.retain(kept);
    }
    // Nor a release, a company or a video the source that answered no
    // longer lists.
    let theirs = |source: Option<&str>| source.is_some_and(|source| answered.contains(&source));
    item.releases
        .retain(|release| !theirs(release.source.as_deref()));
    item.companies
        .retain(|company| !theirs(company.source.as_deref()));
    item.videos.retain(|video| !theirs(video.source.as_deref()));
    // Nor a character every source that gave it answered for: one a source
    // that did not answer gave stands, without the voices of those that did.
    item.characters.retain_mut(|character| {
        let givers = givers(character);
        if !givers.is_empty() && givers.iter().all(|giver| answered.contains(giver)) {
            return false;
        }
        character
            .voices
            .retain(|voice| !answered.iter().any(|source| voiced_by(source, voice)));
        true
    });
    item
}

// ─── characters ──────────────────────────────────────────────────────────────

/// The sources that file a character under an id of their own, which a
/// character two of them give keeps both of (`Character::complete`).
const CHARACTER_SOURCES: [&str; 3] = [names::TVDB, names::ANILIST, names::MAL];

/// The id `provider` files a character under, where the character carries
/// one: TheTVDB's record of the part, AniList's, MyAnimeList's.
fn filed_by(provider: &str, character: &Character) -> Option<i64> {
    match provider {
        names::TVDB => character.tvdb_id,
        names::ANILIST => character.anilist_id,
        names::MAL => character.mal_id,
        _ => None,
    }
}

/// Whether `provider` named this voice: AniList's voices carry AniList's ids
/// for them, MyAnimeList's its own.
fn voiced_by(provider: &str, voice: &CharacterVoice) -> bool {
    match provider {
        names::ANILIST => voice.anilist_id.is_some(),
        names::MAL => voice.mal_id.is_some(),
        _ => false,
    }
}

/// Whether `provider` gave a work this character: its list holds it, or it
/// completed the list's — the character carries the id `provider` files it
/// under, or a voice it named. Kept no other way, who gave a character is
/// read off it: every source that gives one gives its own id for it, and a
/// character two sources give keeps both.
pub fn gave_character(provider: &str, character: &CharacterCredit) -> bool {
    character.source.as_deref() == Some(provider)
        || filed_by(provider, &character.character).is_some()
        || character
            .voices
            .iter()
            .any(|voice| voiced_by(provider, voice))
}

/// Every source that gave a work this character.
fn givers(character: &CharacterCredit) -> Vec<&str> {
    let mut givers: Vec<&str> = character.source.as_deref().into_iter().collect();
    for source in CHARACTER_SOURCES {
        if !givers.contains(&source) && gave_character(source, character) {
            givers.push(source);
        }
    }
    givers
}

/// The characters `provider` gave the stored work, as the merge is handed a
/// source's answer: each as the work holds it, whoever's list it is in, the
/// voices `provider` did not name aside, in their order. What a source that
/// did not answer is given back (see [`reconstruct`]), and what an answer
/// that says nothing of its characters — AniList asked without them — is
/// given in their place: the characters it gave stay, with what it said of
/// them, rather than go with its silence.
pub fn characters_given(stored: &MediaItem, provider: &str) -> Vec<CharacterCredit> {
    let mut given: Vec<CharacterCredit> = stored
        .characters
        .iter()
        .filter(|character| gave_character(provider, character))
        .cloned()
        .collect();
    given.sort_by_key(|character| character.sort_order);
    for (at, character) in given.iter_mut().enumerate() {
        character.voices.retain(|voice| voiced_by(provider, voice));
        character.source = Some(provider.to_string());
        character.sort_order = i32::try_from(at).unwrap_or(i32::MAX);
    }
    given
}

// ─── what changed ────────────────────────────────────────────────────────────

/// The fields of a season the journal follows.
pub const SEASON_WATCHED: &[&str] = &["title", "overview", "airDate"];

/// The fields of an episode the journal follows: what a list of episodes is
/// read by. A series of a thousand episodes would otherwise write a thousand
/// rows of everything else at each refresh that touched them. Its numbers are
/// followed apart, an episode that moved being one change of `number`.
pub const EPISODE_WATCHED: &[&str] = &["title", "overview", "airDate", "runtime", "image"];

/// What a work holds that its journal follows, read off the work: its own
/// fields, as the field registry names them, and of its seasons and episodes
/// those above. Taken of the work as stored before a write and of the work
/// about to be written, and set side by side by [`changes`].
///
/// What a person added by hand — a season, an episode — is left out: a
/// refresh does not write it, and would otherwise be read as taking it away.
pub struct Watched {
    fields: BTreeMap<&'static str, serde_json::Value>,
    seasons: BTreeMap<i32, BTreeMap<&'static str, serde_json::Value>>,
    episodes: Vec<WatchedEpisode>,
}

/// An episode as the journal follows it: what it is known by, where it is,
/// and the values of [`EPISODE_WATCHED`] it has.
struct WatchedEpisode {
    tvdb_id: Option<i64>,
    tmdb_id: Option<i64>,
    season: i32,
    number: i32,
    absolute: Option<i32>,
    values: BTreeMap<&'static str, serde_json::Value>,
}

impl WatchedEpisode {
    fn of(episode: &Episode) -> Self {
        let mut values = BTreeMap::new();
        let texts = [
            ("title", Some(episode.title.as_str())),
            ("overview", episode.overview.as_deref()),
            ("airDate", episode.air_date.as_deref()),
            ("image", episode.image.as_deref()),
        ];
        for (name, text) in texts {
            if let Some(text) = text.filter(|text| !text.trim().is_empty()) {
                values.insert(name, serde_json::Value::String(text.to_string()));
            }
        }
        if let Some(runtime) = episode.runtime {
            values.insert("runtime", serde_json::Value::from(runtime));
        }
        Self {
            tvdb_id: episode.tvdb_id,
            tmdb_id: episode.tmdb_id,
            season: episode.season_number,
            number: episode.episode_number,
            absolute: episode.absolute_episode_number,
            values,
        }
    }

    fn scope(&self) -> String {
        format!("episode:{}x{}", self.season, self.number)
    }

    /// Where it is, as the journal writes a move: `{"season": 2, "episode":
    /// 5}`, and its absolute number when it has one.
    fn place(&self) -> serde_json::Value {
        let mut place = serde_json::json!({ "season": self.season, "episode": self.number });
        if let Some(absolute) = self.absolute {
            place["absolute"] = absolute.into();
        }
        place
    }

    /// What is written of an episode that came or went: its title and its
    /// day, as far as it has them — never nothing, which would read as no
    /// change.
    fn summary(&self) -> serde_json::Value {
        let mut summary = serde_json::Map::new();
        for name in ["title", "airDate"] {
            if let Some(value) = self.values.get(name) {
                summary.insert(name.to_string(), value.clone());
            }
        }
        serde_json::Value::Object(summary)
    }
}

/// The work's own fields its journal follows: every one a person may lock,
/// but the slug — made here, not given — and the pictures chosen to lead
/// with, which are a choice among its images rather than fields of its own.
fn watched_fields() -> impl Iterator<Item = &'static str> {
    ITEM_FIELDS
        .iter()
        .map(|def| def.name)
        .filter(|name| *name != "slug" && !crate::domain::fields::CHOSEN_IMAGES.contains(name))
}

impl Watched {
    pub fn of(item: &MediaItem) -> Self {
        let json = tracked_json(item);
        let mut fields = BTreeMap::new();
        for name in watched_fields() {
            let value = if name == "externalIds" {
                serde_json::to_value(&item.external_ids).unwrap_or_default()
            } else {
                json.get(name).cloned().unwrap_or_default()
            };
            if !blank(&value) {
                fields.insert(name, value);
            }
        }

        let seasons = item
            .seasons
            .iter()
            .filter(|season| !season.is_manual)
            .map(|season| {
                let texts = [
                    ("title", season.title.as_deref()),
                    ("overview", season.overview.as_deref()),
                    ("airDate", season.air_date.as_deref()),
                ];
                let values = texts
                    .into_iter()
                    .filter_map(|(name, text)| {
                        let text = text.filter(|text| !text.trim().is_empty())?;
                        Some((name, serde_json::Value::String(text.to_string())))
                    })
                    .collect();
                (season.season_number, values)
            })
            .collect();

        let episodes = item
            .episodes
            .iter()
            .filter(|episode| !episode.is_manual)
            .map(WatchedEpisode::of)
            .collect();

        Self {
            fields,
            seasons,
            episodes,
        }
    }
}

/// One value of a work that changed — of the work itself, of a season or of
/// an episode — as its journal writes it.
#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FieldChange {
    /// Where the value is, as a lock names it: `item`, `season:2`,
    /// `episode:2x5` — an episode by the numbers it has after the change.
    pub scope: String,
    /// The field, as the field registry names it; for an episode, `number`
    /// when it moved, and `episode` when it came or went — `season` for a
    /// season.
    pub field: String,
    /// What it held; `null` for nothing.
    #[schema(required)]
    pub before: Option<serde_json::Value>,
    /// What it holds now, or would; `null` for nothing.
    #[schema(required)]
    pub after: Option<serde_json::Value>,
    /// The source whose answer the new value is, where one is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

/// What changed between two takes of a work, field by field: the work's own
/// fields first, in the registry's order, then its seasons, then its
/// episodes. `was` and `now` say who gave what before and after: a value
/// that came is the provider's that gave it, one that went the provider's
/// that gave it before.
///
/// An episode is followed by what it is known by — TheTVDB's id, then
/// TMDB's, then its numbers — so that one moved is one change of `number`,
/// not a title and an overview changed at every place it passed through.
/// Lists are compared as sets: a source that orders its genres otherwise has
/// changed nothing anybody reads.
pub fn changes(
    before: &Watched,
    after: &Watched,
    was: Option<&Provenance>,
    now: &Provenance,
) -> Vec<FieldChange> {
    let mut found = Vec::new();

    for name in watched_fields() {
        let (old, new) = (before.fields.get(name), after.fields.get(name));
        if same(old, new) {
            continue;
        }
        let provider = match new {
            Some(_) => given_by(Some(now), name),
            None => given_by(was, name),
        };
        found.push(FieldChange {
            scope: "item".into(),
            field: name.into(),
            before: old.cloned(),
            after: new.cloned(),
            provider,
        });
    }

    let numbering = |provenance: Option<&Provenance>| {
        provenance
            .and_then(|p| p.episodes.clone())
            .filter(|p| is_a_provider(p))
    };

    let numbers: BTreeSet<i32> = before
        .seasons
        .keys()
        .chain(after.seasons.keys())
        .copied()
        .collect();
    for number in numbers {
        let scope = format!("season:{number}");
        match (before.seasons.get(&number), after.seasons.get(&number)) {
            (Some(old), Some(new)) => {
                for name in SEASON_WATCHED {
                    if !same(old.get(name), new.get(name)) {
                        found.push(FieldChange {
                            scope: scope.clone(),
                            field: (*name).into(),
                            before: old.get(name).cloned(),
                            after: new.get(name).cloned(),
                            provider: None,
                        });
                    }
                }
            }
            (old, new) => found.push(FieldChange {
                scope,
                field: "season".into(),
                before: old.map(season_summary),
                after: new.map(season_summary),
                provider: numbering(if new.is_some() { Some(now) } else { was }),
            }),
        }
    }

    // Each episode held before, found by what it is known by; those found
    // are taken, and those never taken went.
    let mut by_tvdb = std::collections::HashMap::new();
    let mut by_tmdb = std::collections::HashMap::new();
    let mut by_place = std::collections::HashMap::new();
    for (at, episode) in before.episodes.iter().enumerate() {
        if let Some(id) = episode.tvdb_id {
            by_tvdb.entry(id).or_insert(at);
        }
        if let Some(id) = episode.tmdb_id {
            by_tmdb.entry(id).or_insert(at);
        }
        by_place
            .entry((episode.season, episode.number))
            .or_insert(at);
    }
    let mut taken = vec![false; before.episodes.len()];
    // Two ids of one source that differ are two episodes, wherever they are.
    let may_be = |old: &WatchedEpisode, new: &WatchedEpisode| {
        let differ =
            |a: Option<i64>, b: Option<i64>| matches!((a, b), (Some(a), Some(b)) if a != b);
        !differ(old.tvdb_id, new.tvdb_id) && !differ(old.tmdb_id, new.tmdb_id)
    };

    for new in &after.episodes {
        let free = |at: &usize| !taken[*at] && may_be(&before.episodes[*at], new);
        let at = new
            .tvdb_id
            .and_then(|id| by_tvdb.get(&id))
            .filter(|at| free(at))
            .or_else(|| {
                new.tmdb_id
                    .and_then(|id| by_tmdb.get(&id))
                    .filter(|at| free(at))
            })
            .or_else(|| {
                by_place
                    .get(&(new.season, new.number))
                    .filter(|at| free(at))
            })
            .copied();
        let scope = new.scope();
        let Some(at) = at else {
            found.push(FieldChange {
                scope,
                field: "episode".into(),
                before: None,
                after: Some(new.summary()),
                provider: numbering(Some(now)),
            });
            continue;
        };
        taken[at] = true;
        let old = &before.episodes[at];

        // An absolute number gained or lost is no move: a source that gives
        // none is not saying the episode has none.
        let absolute_moved = matches!((old.absolute, new.absolute), (Some(a), Some(b)) if a != b);
        if (old.season, old.number) != (new.season, new.number) || absolute_moved {
            found.push(FieldChange {
                scope: scope.clone(),
                field: "number".into(),
                before: Some(old.place()),
                after: Some(new.place()),
                provider: numbering(Some(now)),
            });
        }
        for name in EPISODE_WATCHED {
            if !same(old.values.get(name), new.values.get(name)) {
                found.push(FieldChange {
                    scope: scope.clone(),
                    field: (*name).into(),
                    before: old.values.get(name).cloned(),
                    after: new.values.get(name).cloned(),
                    provider: None,
                });
            }
        }
    }

    for (old, _) in before
        .episodes
        .iter()
        .zip(&taken)
        .filter(|(_, taken)| !**taken)
    {
        found.push(FieldChange {
            scope: old.scope(),
            field: "episode".into(),
            before: Some(old.summary()),
            after: None,
            provider: numbering(was),
        });
    }

    found
}

/// What is written of a season that came or went: its title and its day, as
/// far as it has them.
fn season_summary(values: &BTreeMap<&'static str, serde_json::Value>) -> serde_json::Value {
    let mut summary = serde_json::Map::new();
    for name in ["title", "airDate"] {
        if let Some(value) = values.get(name) {
            summary.insert(name.to_string(), value.clone());
        }
    }
    serde_json::Value::Object(summary)
}

/// The provider a record says gave `field`, if a provider did: the stored
/// work beneath a sync, a picture added by hand, are nobody's answer.
pub fn given_by(provenance: Option<&Provenance>, field: &str) -> Option<String> {
    provenance?
        .fields
        .get(field)
        .map(|source| source.from.clone())
        .filter(|from| is_a_provider(from))
}

fn is_a_provider(name: &str) -> bool {
    !matches!(name, STORED | "manual" | "unknown")
}

/// Whether a value says nothing: none, an empty text, an empty list or an
/// empty set of identifiers. A flag that is false says something.
fn blank(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => true,
        serde_json::Value::String(text) => text.trim().is_empty(),
        serde_json::Value::Array(items) => items.is_empty(),
        serde_json::Value::Object(members) => members.is_empty(),
        _ => false,
    }
}

/// Whether two values are one, a list being compared as the set it lists, at
/// every depth: MyAnimeList's ids in another order are the same ids.
pub fn same(a: Option<&serde_json::Value>, b: Option<&serde_json::Value>) -> bool {
    fn settled(value: &serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::Array(items) => {
                let mut items: Vec<serde_json::Value> = items.iter().map(settled).collect();
                items.sort_by_cached_key(serde_json::Value::to_string);
                serde_json::Value::Array(items)
            }
            serde_json::Value::Object(members) => serde_json::Value::Object(
                members
                    .iter()
                    .map(|(key, value)| (key.clone(), settled(value)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    match (a, b) {
        (Some(a), Some(b)) => a == b || settled(a) == settled(b),
        (a, b) => a == b,
    }
}

/// What a work holds at `scope` for `field` — as it is served, when it is
/// the work as served: what a lock set there replaces, and what lifting one
/// hands back. A text in `language` (`fra`) is the work's translation there,
/// when it has one; nothing for a child a lock names, whose values the
/// journal takes from its locks alone.
pub fn value_at(
    item: &MediaItem,
    scope: &str,
    field: &str,
    language: &str,
) -> Option<serde_json::Value> {
    use crate::domain::{CoverType, fields::Scope};

    /// The address of the picture a work or a season leads with: the one
    /// chosen, else the first of its kind.
    fn leading(
        images: &[Image],
        chosen: Option<&str>,
        kind: CoverType,
    ) -> Option<serde_json::Value> {
        let own = |image: &&Image| image.cover_type == kind;
        chosen
            .and_then(|id| images.iter().filter(own).find(|image| image.id == id))
            .or_else(|| images.iter().find(own))
            .map(|image| serde_json::Value::String(image.url.clone()))
    }

    let value = match scope.parse::<Scope>().ok()? {
        Scope::Item if !language.is_empty() => {
            let translation = item.translations.iter().find(|t| t.language == language)?;
            let text = match field {
                "title" => translation.title.clone(),
                "overview" => translation.overview.clone(),
                "tagline" => translation.tagline.clone(),
                _ => None,
            };
            serde_json::Value::from(text)
        }
        Scope::Item => match field {
            "externalIds" => serde_json::to_value(&item.external_ids).ok()?,
            "slug" => serde_json::Value::String(item.slug.clone()),
            "primaryPoster" => {
                let own: Vec<Image> = item
                    .images
                    .iter()
                    .filter(|image| image.season_number.is_none())
                    .cloned()
                    .collect();
                leading(
                    &own,
                    item.primary_images.poster.as_deref(),
                    CoverType::Poster,
                )?
            }
            "primaryFanart" => {
                let own: Vec<Image> = item
                    .images
                    .iter()
                    .filter(|image| image.season_number.is_none())
                    .cloned()
                    .collect();
                leading(
                    &own,
                    item.primary_images.fanart.as_deref(),
                    CoverType::Fanart,
                )?
            }
            _ => tracked_json(item).get(field)?.clone(),
        },
        Scope::Season(number) => {
            let season = item.seasons.iter().find(|s| s.season_number == number)?;
            if field == "primaryPoster" {
                leading(
                    &season.images,
                    season.primary_images.poster.as_deref(),
                    CoverType::Poster,
                )?
            } else {
                serde_json::to_value(season).ok()?.get(field)?.clone()
            }
        }
        Scope::Episode { season, episode } => {
            let found = item
                .episodes
                .iter()
                .find(|e| e.season_number == season && e.episode_number == episode)?;
            serde_json::to_value(found).ok()?.get(field)?.clone()
        }
    };
    (!blank(&value)).then_some(value)
}

fn is_empty(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => true,
        serde_json::Value::String(s) => s.trim().is_empty(),
        serde_json::Value::Array(items) => items.is_empty(),
        // A flag's default: nobody says a work is not adult, they only fail
        // to say it is.
        serde_json::Value::Bool(false) => true,
        _ => false,
    }
}

/// Compared without regard to case or the spaces around it: "Ended" and
/// "ended" are one answer.
/// A value as it is compared with another source's: [`normalized`], but for
/// the credits, which each source files under ids of its own and which the
/// merge completes — compared by what each is, a part and whose name.
fn compared(name: &str, value: &serde_json::Value) -> serde_json::Value {
    match (name, value) {
        // Each by TMDB's id and its name: a keyword read back carries this
        // server's id for it, which a source's answer has none of.
        ("keywordEntities", serde_json::Value::Array(keywords)) => keywords
            .iter()
            .map(|keyword| {
                let id = keyword.get("tmdbId").map(ToString::to_string);
                let name = keyword.get("name").and_then(|v| v.as_str()).unwrap_or("");
                serde_json::Value::String(format!(
                    "{}|{}",
                    id.unwrap_or_default(),
                    name.trim().to_lowercase()
                ))
            })
            .collect(),
        ("credits", serde_json::Value::Array(credits)) => credits
            .iter()
            .map(|credit| {
                let field = |key: &str| credit.get(key).and_then(|v| v.as_str()).unwrap_or("");
                serde_json::Value::String(format!(
                    "{}|{}",
                    field("creditType"),
                    field("personName").trim().to_lowercase()
                ))
            })
            .collect(),
        _ => normalized(value),
    }
}

fn normalized(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) => serde_json::Value::String(s.trim().to_lowercase()),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(normalized).collect())
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{CoverType, MediaKind},
        merge::{Contribution, combine},
    };

    fn item(title: &str, status: Option<&str>, runtime: Option<i32>) -> MediaItem {
        let mut item = MediaItem::empty(MediaKind::Series);
        item.title = title.into();
        item.status = status.map(str::to_string);
        item.runtime = runtime;
        item
    }

    fn poster(source: &str, url: &str) -> Image {
        Image {
            id: crate::db::new_id(),
            season_number: None,
            cover_type: CoverType::Poster,
            url: url.into(),
            language: None,
            sort_order: 0,
            source: Some(source.into()),
            is_manual: false,
        }
    }

    fn priority() -> Vec<String> {
        ["tmdb", "tvdb", "skyhook", "fanart"]
            .map(String::from)
            .to_vec()
    }

    /// Merged the way the gatherer merges, with the provenance it records.
    fn merge(answers: Vec<(&str, MediaItem)>) -> (MediaItem, Provenance) {
        let views: Vec<View> = answers.iter().map(|(p, item)| view(p, item)).collect();
        let contributions = answers
            .into_iter()
            .map(|(provider, item)| Contribution {
                provider: provider.into(),
                item,
            })
            .collect();
        let merged = combine(contributions, &priority()).unwrap();
        let provenance = attribute(&merged, &views);
        (merged, provenance)
    }

    #[test]
    fn the_first_that_said_it_gave_it_and_the_rest_agree() {
        let tmdb = item("One Piece", Some("Continuing"), None);
        let tvdb = item("One Piece", Some("continuing"), Some(24));
        let skyhook = item("ONE PIECE (1999)", Some("Continuing"), Some(24));
        let merged = item("One Piece", Some("Continuing"), Some(24));

        let views = [
            view("tmdb", &tmdb),
            view("tvdb", &tvdb),
            view("skyhook", &skyhook),
        ];
        let got = attribute(&merged, &views);

        let title = &got.fields["title"];
        assert_eq!(title.from, "tmdb");
        assert_eq!(title.agreed, vec!["tvdb".to_string()]);
        assert_eq!(title.differed, vec!["skyhook".to_string()]);

        // TMDB had no runtime: TVDB filled it, and says why.
        let runtime = &got.fields["runtime"];
        assert_eq!(runtime.from, "tvdb");
        assert_eq!(runtime.passed, vec!["tmdb".to_string()]);
        // Case aside, the statuses agree.
        assert_eq!(
            got.fields["status"].agreed,
            vec!["tvdb".to_string(), "skyhook".to_string()]
        );
    }

    #[test]
    fn a_value_nobody_gave_is_not_attributed() {
        let tmdb = item("A", None, None);
        let merged = item("A", Some("Ended"), None);
        let got = attribute(&merged, &[view("tmdb", &tmdb)]);
        assert!(!got.fields.contains_key("status"));
        assert_eq!(got.fields["title"].from, "tmdb");
    }

    #[test]
    fn artwork_alone_is_never_what_a_field_passed_over() {
        let mut fanart = MediaItem::empty(MediaKind::Series);
        fanart.images.push(poster("fanart", "https://f/1.jpg"));
        let tvdb = item("A", None, Some(30));
        let merged = item("A", None, Some(30));

        let got = attribute(&merged, &[view("fanart", &fanart), view("tvdb", &tvdb)]);
        assert!(got.fields["runtime"].passed.is_empty());
    }

    /// A sync from TheTVDB alone: its new runtime is taken, and the title TMDB
    /// outranks it on is not — TMDB answers as it did last time.
    #[test]
    fn a_source_synced_alone_is_weighed_against_the_others_as_they_last_answered() {
        let mut tmdb = item("One Piece", Some("Continuing"), None);
        tmdb.images.push(poster("tmdb", "https://t/1.jpg"));
        let mut tvdb = item("ONE PIECE", Some("Continuing"), Some(24));
        tvdb.images.push(poster("tvdb", "https://v/1.jpg"));
        let (stored, provenance) = merge(vec![("tmdb", tmdb), ("tvdb", tvdb)]);
        assert_eq!(stored.runtime, Some(24));

        let mut fresh = item("ONE PIECE", Some("Ended"), Some(25));
        fresh.images.push(poster("tvdb", "https://v/2.jpg"));

        let others: Vec<(&str, MediaItem)> = provenance
            .providers()
            .into_iter()
            .filter(|p| *p != "tvdb")
            .filter_map(|p| Some((p, reconstruct(&stored, &provenance, p)?)))
            .collect();
        assert_eq!(others.len(), 1, "TMDB alone is handed back");

        let mut contributions = vec![Contribution {
            provider: "tvdb".into(),
            item: fresh,
        }];
        contributions.extend(others.into_iter().map(|(provider, item)| Contribution {
            provider: provider.into(),
            item,
        }));
        contributions.push(Contribution {
            provider: STORED.into(),
            item: leftover(&stored, &["tvdb"]),
        });
        let synced = combine(contributions, &priority()).unwrap();

        assert_eq!(
            synced.title, "One Piece",
            "TMDB's title still outranks TheTVDB's"
        );
        assert_eq!(
            synced.status.as_deref(),
            Some("Continuing"),
            "and so does its status"
        );
        assert_eq!(synced.runtime, Some(25), "TheTVDB's new runtime is taken");

        let urls: Vec<&str> = synced.images.iter().map(|i| i.url.as_str()).collect();
        assert_eq!(
            urls,
            ["https://t/1.jpg", "https://v/2.jpg"],
            "TheTVDB's old poster is gone"
        );
    }

    /// Season pictures live on the seasons: counted there, handed back to
    /// their own provider only, and dropped when that provider answers again.
    #[test]
    fn season_pictures_follow_their_own_source() {
        fn season(number: i32, images: Vec<Image>) -> crate::domain::Season {
            crate::domain::Season {
                id: crate::db::new_id(),
                season_number: number,
                title: None,
                overview: None,
                air_date: None,
                tmdb_id: None,
                tvdb_id: None,
                is_manual: false,
                images,
                primary_images: Default::default(),
                translations: Vec::new(),
            }
        }
        fn with_episode(mut item: MediaItem) -> MediaItem {
            item.episodes.push(crate::domain::Episode {
                id: crate::db::new_id(),
                season_number: 1,
                episode_number: 1,
                absolute_episode_number: None,
                aired_after_season_number: None,
                aired_before_season_number: None,
                aired_before_episode_number: None,
                title: "Pilot".into(),
                overview: None,
                air_date: None,
                air_date_utc: None,
                runtime: None,
                finale_type: None,
                production_code: None,
                image: None,
                tvdb_id: None,
                tmdb_id: None,
                rating: None,
                is_manual: false,
            });
            item
        }

        let mut tvdb = with_episode(item("A", None, None));
        tvdb.seasons
            .push(season(1, vec![poster("tvdb", "https://v/s1.jpg")]));
        let mut tmdb = item("A", None, None);
        tmdb.seasons
            .push(season(1, vec![poster("tmdb", "https://t/s1-old.jpg")]));
        let (stored, provenance) = merge(vec![("tmdb", tmdb), ("tvdb", tvdb)]);
        assert_eq!(provenance.images.get("tmdb"), Some(&1));
        assert_eq!(provenance.images.get("tvdb"), Some(&1));

        let spine = reconstruct(&stored, &provenance, "tvdb").unwrap();
        let urls: Vec<&str> = spine.seasons[0]
            .images
            .iter()
            .map(|i| i.url.as_str())
            .collect();
        assert_eq!(
            urls,
            ["https://v/s1.jpg"],
            "TheTVDB gets its own season pictures back, no one else's"
        );

        let mut fresh = item("A", None, None);
        fresh
            .seasons
            .push(season(1, vec![poster("tmdb", "https://t/s1-new.jpg")]));
        let synced = combine(
            vec![
                Contribution {
                    provider: "tmdb".into(),
                    item: fresh,
                },
                Contribution {
                    provider: "tvdb".into(),
                    item: spine,
                },
                Contribution {
                    provider: STORED.into(),
                    item: leftover(&stored, &["tmdb"]),
                },
            ],
            &priority(),
        )
        .unwrap();
        let mut urls: Vec<&str> = synced.seasons[0]
            .images
            .iter()
            .map(|i| i.url.as_str())
            .collect();
        urls.sort_unstable();
        assert_eq!(
            urls,
            ["https://t/s1-new.jpg", "https://v/s1.jpg"],
            "TMDB's old season poster is gone"
        );
    }

    fn episode(season: i32, number: i32, overview: &str) -> Episode {
        Episode {
            id: crate::db::new_id(),
            season_number: season,
            episode_number: number,
            absolute_episode_number: None,
            aired_after_season_number: None,
            aired_before_season_number: None,
            aired_before_episode_number: None,
            title: format!("{season}x{number}"),
            overview: (!overview.is_empty()).then(|| overview.to_string()),
            air_date: None,
            air_date_utc: None,
            runtime: None,
            finale_type: None,
            production_code: None,
            image: None,
            tvdb_id: None,
            tmdb_id: None,
            rating: None,
            is_manual: false,
        }
    }

    fn translation(language: &str, title: &str) -> crate::domain::Translation {
        crate::domain::Translation {
            language: language.into(),
            title: Some(title.into()),
            overview: None,
            tagline: None,
            is_manual: false,
        }
    }

    fn rating(source: &str, value: f64) -> crate::domain::Rating {
        crate::domain::Rating {
            source: source.into(),
            value: Some(value),
            votes: Some(100),
            rating_type: None,
        }
    }

    /// The merge a sync makes, as `gather::resync` makes it: the others handed
    /// back, the list kept, the stored work beneath.
    fn synced(
        stored: &MediaItem,
        provenance: &Provenance,
        fresh: Vec<(&str, MediaItem)>,
    ) -> (MediaItem, Provenance) {
        let answered: Vec<&str> = fresh.iter().map(|(p, _)| *p).collect();
        let mut contributions: Vec<Contribution> = fresh
            .into_iter()
            .map(|(provider, item)| Contribution {
                provider: provider.into(),
                item,
            })
            .collect();
        for provider in provenance.providers() {
            if !answered.contains(&provider)
                && let Some(item) = reconstruct(stored, provenance, provider)
            {
                contributions.push(Contribution {
                    provider: provider.into(),
                    item,
                });
            }
        }
        protect_numbering(&mut contributions, stored, provenance);
        // In priority order, as `views_of` takes them.
        let rank = |p: &str| priority().iter().position(|q| q == p).unwrap_or(usize::MAX);
        contributions.sort_by_key(|c| rank(&c.provider));
        let views: Vec<View> = contributions
            .iter()
            .map(|c| view(&c.provider, &c.item))
            .collect();
        contributions.push(Contribution {
            provider: STORED.into(),
            item: leftover(stored, &answered),
        });
        let merged = combine(contributions, &priority()).unwrap();
        let mut now = attribute(&merged, &views);
        carry_over(&mut now, provenance, &Returned::of(&merged));
        (merged, now)
    }

    fn numbers(item: &MediaItem) -> Vec<(i32, i32)> {
        item.episodes
            .iter()
            .map(|e| (e.season_number, e.episode_number))
            .collect()
    }

    /// TheTVDB's episodes failing while the rest of its answer arrives must not
    /// hand the numbering to TMDB.
    #[test]
    fn a_numbering_source_without_its_episodes_keeps_the_stored_list() {
        let mut tvdb = item("A", None, None);
        tvdb.episodes = vec![episode(1, 1, ""), episode(1, 2, ""), episode(1, 3, "")];
        let mut tmdb = item("A", None, None);
        tmdb.episodes = vec![
            episode(1, 1, "one"),
            episode(1, 2, "two"),
            episode(2, 1, "three"),
        ];
        let (stored, provenance) = merge(vec![("tmdb", tmdb.clone()), ("tvdb", tvdb)]);
        assert_eq!(provenance.episodes.as_deref(), Some("tvdb"));

        let failed = item("A", None, None);
        let (after, now) = synced(&stored, &provenance, vec![("tmdb", tmdb), ("tvdb", failed)]);
        assert_eq!(numbers(&after), [(1, 1), (1, 2), (1, 3)]);
        assert_eq!(now.episodes.as_deref(), Some("tvdb"));
    }

    /// A list nobody was named for, on a work with a TheTVDB id, is TheTVDB's
    /// to renumber, not TMDB's.
    #[test]
    fn an_unattributed_list_stands_against_a_fresh_one_from_elsewhere() {
        let mut stored = item("A", None, None);
        stored.external_ids.tvdb = Some(81189);
        stored.episodes = vec![episode(1, 1, ""), episode(1, 2, ""), episode(1, 3, "")];
        let provenance = Provenance::default();

        let mut tmdb = item("A", None, None);
        tmdb.episodes = vec![episode(1, 1, "one"), episode(2, 1, "two")];
        let (after, _) = synced(&stored, &provenance, vec![("tmdb", tmdb)]);
        assert_eq!(numbers(&after), [(1, 1), (1, 2), (1, 3)]);
        assert_eq!(
            after.episodes[0].overview.as_deref(),
            Some("one"),
            "TMDB still fills it in"
        );
    }

    /// A lower source synced alone does not take the translations and ratings
    /// a higher one gave.
    #[test]
    fn translations_and_ratings_go_back_to_whoever_gave_them() {
        let mut tmdb = item("A", None, None);
        tmdb.translations = vec![translation("fra", "Le titre de TMDB")];
        tmdb.ratings = vec![rating("tmdb", 8.1)];
        let mut tvdb = item("A", None, None);
        tvdb.translations = vec![
            translation("fra", "Le titre de TheTVDB"),
            translation("deu", "Der Titel"),
        ];
        let (stored, provenance) = merge(vec![("tmdb", tmdb), ("tvdb", tvdb.clone())]);
        assert_eq!(provenance.translations["fra"], "tmdb");
        assert_eq!(provenance.translations["deu"], "tvdb");
        assert_eq!(provenance.ratings["tmdb"], "tmdb");

        let mut radarr_like = tvdb;
        radarr_like.ratings = vec![rating("tmdb", 5.0)];
        let (after, now) = synced(&stored, &provenance, vec![("tvdb", radarr_like)]);
        let french = after
            .translations
            .iter()
            .find(|t| t.language == "fra")
            .unwrap();
        assert_eq!(french.title.as_deref(), Some("Le titre de TMDB"));
        assert_eq!(
            after
                .ratings
                .iter()
                .find(|r| r.source == "tmdb")
                .unwrap()
                .value,
            Some(8.1)
        );
        assert_eq!(now.translations["fra"], "tmdb");
    }

    /// What a refresh keeps when every provider came back without it is still
    /// whoever gave it.
    #[test]
    fn a_kept_list_keeps_its_source() {
        let before = Provenance {
            episodes: Some("tvdb".into()),
            ..Provenance::default()
        };
        let mut now = Provenance::default();
        carry_over(&mut now, &before, &Returned::of(&item("A", None, None)));
        assert_eq!(now.episodes.as_deref(), Some("tvdb"));
    }

    /// TVmaze's episodes are set aside by the merge: it never numbers a list,
    /// whatever the priority.
    #[test]
    fn tvmaze_is_never_what_numbered_the_list() {
        let mut tvmaze = item("A", None, None);
        tvmaze.episodes = vec![episode(1, 1, "")];
        let mut tmdb = item("A", None, None);
        tmdb.episodes = vec![episode(1, 1, "")];
        let merged = tmdb.clone();
        let got = attribute(&merged, &[view("tvmaze", &tvmaze), view("tmdb", &tmdb)]);
        assert_eq!(got.episodes.as_deref(), Some("tmdb"));
    }

    /// The light form attribution compares is the work's own, member for
    /// member: a field added to the registry and not to `Tracked` fails here.
    #[test]
    fn the_tracked_members_are_serialised_as_the_work_serialises_them() {
        let mut item = MediaItem::empty(MediaKind::Movie);
        item.title = "T".into();
        for (name, value) in [
            ("sortTitle", "s"),
            ("originalTitle", "o"),
            ("overview", "v"),
            ("status", "ended"),
            ("originalLanguage", "eng"),
            ("originalCountry", "usa"),
            ("firstAired", "2001-01-01"),
            ("lastAired", "2002-01-01"),
            ("inCinemas", "2001-02-02"),
            ("physicalRelease", "2001-03-03"),
            ("digitalRelease", "2001-04-04"),
            ("airTime", "21:00"),
            ("network", "N"),
            ("studio", "S"),
            ("contentRating", "TV-MA"),
            ("contentRatingCountry", "US"),
            ("homepage", "https://h"),
            ("trailerYoutubeId", "yt"),
            ("themeMusic", "https://m"),
            ("titleQualifier", "US"),
            ("tagline", "t"),
            ("format", "OVA"),
        ] {
            let mut json = serde_json::to_value(&item).unwrap();
            json[name] = serde_json::Value::String(value.into());
            item = serde_json::from_value(json).unwrap();
        }
        item.runtime = Some(50);
        item.year = Some(2001);
        item.popularity = Some(1.5);
        item.collection_tmdb_id = Some(7);
        item.genres = vec!["Drama".into()];
        item.keywords = vec!["k".into()];
        item.production_countries = vec!["US".into()];
        item.production_companies = vec!["C".into()];
        item.keyword_entities = vec![Keyword {
            id: "k1".into(),
            tmdb_id: Some(1),
            name: "k".into(),
        }];
        item.credits = serde_json::from_value(serde_json::json!([
            { "id": "c", "personName": "P", "creditType": "actor", "sortOrder": 0, "isManual": false }
        ]))
        .unwrap();
        assert_eq!(item.credits.len(), 1);

        let whole = serde_json::to_value(&item).unwrap();
        let light = tracked_json(&item);
        for name in tracked() {
            assert_eq!(light.get(name), whole.get(name), "{name}");
            if name != "credits" && name != "relations" {
                assert!(
                    whole.get(name).is_some(),
                    "{name} is filled for the comparison"
                );
            }
        }
    }

    /// A lower source synced alone does not take the country a higher one
    /// filed an alternative title under.
    #[test]
    fn alternative_titles_go_back_to_whoever_gave_them() {
        fn titled(title: &str, language: Option<&str>) -> AlternativeTitle {
            AlternativeTitle {
                id: crate::db::new_id(),
                title: title.into(),
                title_type: None,
                language: language.map(str::to_string),
                is_manual: false,
            }
        }
        let mut tmdb = item("A", None, None);
        tmdb.alternative_titles = vec![titled("Le Show", Some("fra"))];
        let mut tvdb = item("A", None, None);
        tvdb.alternative_titles = vec![titled("Le Show", None)];
        let (stored, provenance) = merge(vec![("tmdb", tmdb), ("tvdb", tvdb.clone())]);
        assert_eq!(provenance.alternative_titles["le show|fra"], "tmdb");

        let (after, _) = synced(&stored, &provenance, vec![("tvdb", tvdb)]);
        let kept: Vec<_> = after
            .alternative_titles
            .iter()
            .map(|t| (t.title.as_str(), t.language.as_deref()))
            .collect();
        assert_eq!(kept, [("Le Show", Some("fra"))]);
    }

    /// Keywords are gathered from every source: each that gave any of them
    /// gave them, and none is said to have differed.
    #[test]
    fn gathered_keywords_name_every_source_that_gave_some() {
        let mut tmdb = item("Attack on Titan", None, None);
        tmdb.keywords = vec!["based on manga".into(), "kaiju".into()];
        let tvdb = item("Attack on Titan", None, Some(24));
        let mut anilist = item("Attack on Titan", None, None);
        anilist.keywords = vec!["Kaiju".into(), "Military".into()];

        let (merged, provenance) =
            merge(vec![("tmdb", tmdb), ("tvdb", tvdb), ("anilist", anilist)]);
        assert_eq!(merged.keywords, ["based on manga", "kaiju", "Military"]);
        let keywords = &provenance.fields["keywords"];
        assert_eq!(keywords.from, "tmdb");
        assert_eq!(keywords.agreed, ["anilist"]);
        assert!(keywords.differed.is_empty());
    }

    /// The cast is one source's, TheTVDB's characters matched into it and
    /// those it lacks added after: given by the first, TheTVDB beside it,
    /// whatever ids each files its credits under.
    #[test]
    fn the_credits_name_every_source_that_gave_some() {
        let actor = |name: &str, tmdb: Option<i64>| Credit {
            id: crate::db::new_id(),
            credit_type: crate::domain::CreditType::Actor,
            person_name: name.into(),
            character_name: None,
            image: None,
            tmdb_person_id: tmdb,
            credit_tmdb_id: None,
            sort_order: 0,
            is_manual: false,
            department: None,
            job: None,
        };
        let mut tmdb = item("Breaking Bad", None, None);
        tmdb.credits = vec![
            actor("Bryan Cranston", Some(17419)),
            actor("Aaron Paul", Some(84497)),
        ];
        let mut tvdb = item("Breaking Bad", None, None);
        let mut walter = actor("Bryan Cranston", None);
        walter.character_name = Some("Walter White".into());
        let mut gus = actor("Giancarlo Esposito", None);
        gus.character_name = Some("Gus Fring".into());
        for (credit, id) in [(&walter, 10), (&gus, 40)] {
            tvdb.people.by_credit.insert(
                credit.id.clone(),
                crate::domain::person::PersonRef {
                    tvdb_id: Some(id),
                    ..Default::default()
                },
            );
        }
        tvdb.credits = vec![walter, gus];

        let (merged, provenance) = merge(vec![("tmdb", tmdb), ("tvdb", tvdb)]);
        let names: Vec<&str> = merged
            .credits
            .iter()
            .map(|c| c.person_name.as_str())
            .collect();
        assert_eq!(
            names,
            ["Bryan Cranston", "Aaron Paul", "Giancarlo Esposito"]
        );
        let credits = &provenance.fields["credits"];
        assert_eq!(credits.from, "tmdb");
        assert_eq!(credits.agreed, ["tvdb"]);
        assert!(credits.differed.is_empty());
    }

    /// A sync from one source hands the others their countries back, and
    /// the source asked again gives its own anew: one it no longer lists
    /// goes.
    #[test]
    fn releases_go_back_to_whoever_gave_them() {
        let rated = |country: &str, rating: &str, source: &str| crate::domain::CountryRelease {
            country: country.into(),
            release_type: None,
            date: None,
            certification: Some(rating.into()),
            note: None,
            source: Some(source.into()),
        };
        let countries = |work: &MediaItem| -> Vec<(String, String)> {
            work.releases
                .iter()
                .map(|r| {
                    (
                        r.country.clone(),
                        r.certification.clone().unwrap_or_default(),
                    )
                })
                .collect()
        };
        let pairs = |list: &[(&str, &str)]| -> Vec<(String, String)> {
            list.iter()
                .map(|(c, r)| (c.to_string(), r.to_string()))
                .collect()
        };

        let mut tmdb = item("A", Some("Ended"), None);
        tmdb.releases = vec![rated("US", "TV-MA", "tmdb"), rated("GB", "18", "tmdb")];
        let mut tvdb = item("A", Some("Ended"), Some(50));
        tvdb.releases = vec![rated("US", "TV-14", "tvdb"), rated("DE", "16", "tvdb")];
        let (stored, provenance) = merge(vec![("tmdb", tmdb), ("tvdb", tvdb)]);
        assert_eq!(
            countries(&stored),
            pairs(&[("US", "TV-MA"), ("GB", "18"), ("DE", "16")])
        );

        let mut fresh = item("A", Some("Ended"), None);
        fresh.releases = vec![rated("US", "TV-14", "tmdb")];
        let (after, _) = synced(&stored, &provenance, vec![("tmdb", fresh)]);
        assert_eq!(countries(&after), pairs(&[("US", "TV-14"), ("DE", "16")]));
    }

    #[test]
    fn the_numbering_is_whoever_is_on_record_or_thetvdb_by_its_id() {
        let mut series = item("A", None, None);
        assert_eq!(numbering_of(&series, None), None);
        series.external_ids.tvdb = Some(1);
        assert_eq!(numbering_of(&series, None), Some("tvdb"));

        let recorded = |who: &str| Provenance {
            episodes: Some(who.into()),
            ..Provenance::default()
        };
        assert_eq!(
            numbering_of(&series, Some(&recorded("skyhook"))),
            Some("skyhook")
        );
        assert_eq!(numbering_of(&series, Some(&recorded("tmdb"))), None);

        let film = MediaItem::empty(MediaKind::Movie);
        assert_eq!(numbering_of(&film, Some(&recorded("tvdb"))), None);
    }

    #[test]
    fn nothing_left_of_a_provider_is_nothing_to_hand_back() {
        let tmdb = item("A", None, None);
        let (stored, provenance) = merge(vec![("tmdb", tmdb)]);
        assert!(reconstruct(&stored, &provenance, "tvdb").is_none());
        assert!(reconstruct(&stored, &provenance, "tmdb").is_some());
    }

    /// An episode as its source gives it: known by TheTVDB's `id`, at
    /// `season` and `number`, under `title`.
    fn given(id: i64, season: i32, number: i32, title: &str) -> Episode {
        let mut episode = crate::db::repo::child::blank_episode(season, number);
        episode.is_manual = false;
        episode.tvdb_id = Some(id);
        episode.title = title.into();
        episode
    }

    fn change(
        scope: &str,
        field: &str,
        before: Option<serde_json::Value>,
        after: Option<serde_json::Value>,
        provider: Option<&str>,
    ) -> FieldChange {
        FieldChange {
            scope: scope.into(),
            field: field.into(),
            before,
            after,
            provider: provider.map(String::from),
        }
    }

    #[test]
    fn a_change_is_found_field_by_field_and_given_to_whoever_gave_it() {
        use serde_json::json;

        let mut tmdb = item("Breaking Bad", Some("ended"), None);
        tmdb.overview = Some("Old.".into());
        tmdb.genres = vec!["Drama".into(), "Crime".into()];
        let (before, was) = merge(vec![("tmdb", tmdb)]);

        let mut tmdb = item("Breaking Bad", None, None);
        tmdb.overview = Some("New.".into());
        // The same genres, in another order: nothing anybody reads changed.
        tmdb.genres = vec!["Crime".into(), "Drama".into()];
        let tvdb = item("Breaking Bad", None, Some(47));
        let (after, now) = merge(vec![("tmdb", tmdb), ("tvdb", tvdb)]);

        let found = changes(
            &Watched::of(&before),
            &Watched::of(&after),
            Some(&was),
            &now,
        );
        assert_eq!(
            found,
            [
                change(
                    "item",
                    "overview",
                    Some(json!("Old.")),
                    Some(json!("New.")),
                    Some("tmdb")
                ),
                // Gone: the source that gave it before is the one that took it away.
                change("item", "status", Some(json!("ended")), None, Some("tmdb")),
                change("item", "runtime", None, Some(json!(47)), Some("tvdb")),
            ]
        );

        // The same work twice is no change at all.
        assert!(changes(&Watched::of(&after), &Watched::of(&after), Some(&now), &now).is_empty());
    }

    #[test]
    fn an_episode_that_moved_is_one_change_and_one_that_came_or_went_is_another() {
        use serde_json::json;

        let mut before = item("A", None, None);
        before.episodes = vec![
            given(1001, 1, 1, "Pilot"),
            given(1002, 1, 2, "Second"),
            given(1003, 1, 3, "Third"),
        ];
        let mut after = item("A", None, None);
        after.episodes = vec![
            given(1001, 1, 1, "Pilot, part one"),
            // Moved to the next season, its title as it was.
            given(1002, 2, 1, "Second"),
            // Another episode at the third's place: the third went, this came.
            given(1004, 1, 3, "Third, recut"),
        ];
        after.episodes[2].air_date = Some("2008-02-10".into());
        let numbered = Provenance {
            episodes: Some("tvdb".into()),
            ..Provenance::default()
        };

        let found = changes(
            &Watched::of(&before),
            &Watched::of(&after),
            Some(&numbered),
            &numbered,
        );
        assert_eq!(
            found,
            [
                change(
                    "episode:1x1",
                    "title",
                    Some(json!("Pilot")),
                    Some(json!("Pilot, part one")),
                    None
                ),
                change(
                    "episode:2x1",
                    "number",
                    Some(json!({ "season": 1, "episode": 2 })),
                    Some(json!({ "season": 2, "episode": 1 })),
                    Some("tvdb")
                ),
                change(
                    "episode:1x3",
                    "episode",
                    None,
                    Some(json!({ "title": "Third, recut", "airDate": "2008-02-10" })),
                    Some("tvdb")
                ),
                change(
                    "episode:1x3",
                    "episode",
                    Some(json!({ "title": "Third" })),
                    None,
                    Some("tvdb")
                ),
            ]
        );
    }

    #[test]
    fn a_renumbering_by_tmdb_is_followed_by_tmdbs_ids_and_moves_each_episode_once() {
        use serde_json::json;

        // Numbered by TheTVDB, then by TMDB, which gives no TheTVDB ids but
        // its own, that the list held too.
        let mut before = item("A", None, None);
        before.episodes = (1..=3)
            .map(|n| {
                let mut e = given(2000 + i64::from(n), 1, n, &format!("E{n}"));
                e.tmdb_id = Some(3000 + i64::from(n));
                e.absolute_episode_number = Some(n);
                e
            })
            .collect();
        let mut after = item("A", None, None);
        after.episodes = (1..=3)
            .map(|n| {
                let mut e = given(
                    0,
                    if n == 3 { 2 } else { 1 },
                    if n == 3 { 1 } else { n },
                    &format!("E{n}"),
                );
                e.tvdb_id = None;
                e.tmdb_id = Some(3000 + i64::from(n));
                e.absolute_episode_number = Some(n);
                e
            })
            .collect();

        let found = changes(
            &Watched::of(&before),
            &Watched::of(&after),
            None,
            &Provenance::default(),
        );
        assert_eq!(
            found,
            [change(
                "episode:2x1",
                "number",
                Some(json!({ "season": 1, "episode": 3, "absolute": 3 })),
                Some(json!({ "season": 2, "episode": 1, "absolute": 3 })),
                None
            )]
        );
    }

    #[test]
    fn what_a_person_added_by_hand_is_never_read_as_taken_away() {
        let mut before = item("A", None, None);
        let mut by_hand = given(0, 1, 9, "Mine");
        by_hand.tvdb_id = None;
        by_hand.is_manual = true;
        let mut season = crate::db::repo::child::blank_season(7);
        season.title = Some("Mine too".into());
        before.episodes = vec![given(1, 1, 1, "Pilot"), by_hand];
        before.seasons = vec![season];
        let mut after = item("A", None, None);
        after.episodes = vec![given(1, 1, 1, "Pilot")];

        assert!(
            changes(
                &Watched::of(&before),
                &Watched::of(&after),
                None,
                &Provenance::default()
            )
            .is_empty()
        );
    }

    #[test]
    fn a_season_that_came_is_one_change_and_a_seasons_title_another() {
        use serde_json::json;

        let mut before = item("A", None, None);
        let mut one = crate::db::repo::child::blank_season(1);
        one.is_manual = false;
        one.title = Some("Season 1".into());
        before.seasons = vec![one.clone()];
        let mut after = item("A", None, None);
        one.title = Some("The Beginning".into());
        let mut two = crate::db::repo::child::blank_season(2);
        two.is_manual = false;
        two.air_date = Some("2009-03-08".into());
        after.seasons = vec![one, two];

        let found = changes(
            &Watched::of(&before),
            &Watched::of(&after),
            None,
            &Provenance::default(),
        );
        assert_eq!(
            found,
            [
                change(
                    "season:1",
                    "title",
                    Some(json!("Season 1")),
                    Some(json!("The Beginning")),
                    None
                ),
                change(
                    "season:2",
                    "season",
                    None,
                    Some(json!({ "airDate": "2009-03-08" })),
                    None
                ),
            ]
        );
    }

    #[test]
    fn a_value_is_read_where_a_lock_names_it() {
        use serde_json::json;

        let mut work = item("Heat", Some("released"), Some(170));
        work.genres = vec!["Crime".into()];
        work.external_ids.tmdb = Some(949);
        work.translations = vec![crate::domain::Translation {
            language: "fra".into(),
            title: Some("Heat (FR)".into()),
            overview: None,
            tagline: None,
            is_manual: false,
        }];
        let mut first = crate::db::repo::child::blank_season(1);
        first.title = Some("One".into());
        work.seasons = vec![first];
        work.episodes = vec![given(7, 1, 2, "Two")];
        work.images = vec![
            poster("tmdb", "https://img.example/a.jpg"),
            poster("tmdb", "https://img.example/b.jpg"),
        ];
        work.images[1].id = "chosen".into();
        work.primary_images.poster = Some("chosen".into());

        assert_eq!(value_at(&work, "item", "title", ""), Some(json!("Heat")));
        assert_eq!(
            value_at(&work, "item", "title", "fra"),
            Some(json!("Heat (FR)"))
        );
        assert_eq!(value_at(&work, "item", "overview", "fra"), None);
        assert_eq!(value_at(&work, "item", "runtime", ""), Some(json!(170)));
        assert_eq!(
            value_at(&work, "item", "genres", ""),
            Some(json!(["Crime"]))
        );
        assert_eq!(
            value_at(&work, "item", "externalIds", ""),
            Some(json!({ "tmdb": 949 }))
        );
        assert_eq!(value_at(&work, "item", "tagline", ""), None);
        assert_eq!(
            value_at(&work, "item", "primaryPoster", ""),
            Some(json!("https://img.example/b.jpg")),
            "the picture chosen to lead"
        );
        assert_eq!(value_at(&work, "season:1", "title", ""), Some(json!("One")));
        assert_eq!(value_at(&work, "season:2", "title", ""), None);
        assert_eq!(
            value_at(&work, "episode:1x2", "title", ""),
            Some(json!("Two"))
        );
        assert_eq!(value_at(&work, "episode:1x2", "tvdbId", ""), Some(json!(7)));
        assert_eq!(value_at(&work, "credit:actor:tmdb:1", "hidden", ""), None);
    }

    #[test]
    fn the_childrens_fields_followed_are_fields_a_lock_can_hold() {
        use crate::domain::fields::{EPISODE_FIELDS, SEASON_FIELDS};

        for name in SEASON_WATCHED {
            assert!(SEASON_FIELDS.iter().any(|def| def.name == *name), "{name}");
        }
        for name in EPISODE_WATCHED {
            assert!(EPISODE_FIELDS.iter().any(|def| def.name == *name), "{name}");
        }
    }

    /// The companies, the videos, TMDB's keywords and what is said of its
    /// pictures go back to whoever gave them in a sync from another, and a
    /// source that answered again is not given its old ones back.
    #[test]
    fn companies_videos_keywords_and_picture_details_go_back_to_whoever_gave_them() {
        use crate::domain::{Company, CompanyCredit, CompanyRole, ImageDetails, Keyword, Video};

        let company = |name: &str, source: &str| CompanyCredit {
            company: Company {
                id: String::new(),
                kind: CompanyRole::Network.kind(),
                name: name.into(),
                tmdb_id: (source == "tmdb").then_some(174),
                tvdb_id: (source == "tvdb").then_some(389),
                logo: None,
                country: None,
            },
            role: CompanyRole::Network,
            sort_order: 0,
            source: Some(source.into()),
        };
        let video = |key: &str, source: &str| Video {
            id: String::new(),
            site: "YouTube".into(),
            key: key.into(),
            name: None,
            video_type: None,
            language: None,
            country: None,
            official: false,
            published_at: None,
            size: None,
            tmdb_id: None,
            source: Some(source.into()),
            sort_order: 0,
        };

        let mut tmdb = item("A", None, None);
        tmdb.companies = vec![company("AMC", "tmdb")];
        tmdb.videos = vec![video("t", "tmdb")];
        tmdb.keyword_entities = vec![Keyword {
            id: String::new(),
            tmdb_id: Some(1508),
            name: "new mexico".into(),
        }];
        tmdb.images.push(poster("tmdb", "https://t/1.jpg"));
        tmdb.image_details.insert(
            "https://t/1.jpg".into(),
            ImageDetails {
                width: Some(2000),
                ..Default::default()
            },
        );
        let mut tvdb = item("A", None, None);
        tvdb.companies = vec![company("AMC", "tvdb"), {
            let mut studio = company("A Studio", "tvdb");
            studio.role = CompanyRole::Studio;
            studio.company.kind = CompanyRole::Studio.kind();
            studio
        }];
        let (stored, provenance) = merge(vec![("tmdb", tmdb), ("tvdb", tvdb)]);
        assert_eq!(provenance.fields["keywordEntities"].from, "tmdb");
        assert_eq!(
            stored.companies.len(),
            2,
            "TMDB's network, TheTVDB's studio"
        );

        let given = reconstruct(&stored, &provenance, "tmdb").expect("TMDB gave");
        assert_eq!(given.companies.len(), 1);
        assert_eq!(given.companies[0].company.tmdb_id, Some(174));
        assert_eq!(
            given.companies[0].company.tvdb_id,
            Some(389),
            "as it was kept, completed"
        );
        assert_eq!(given.videos.len(), 1);
        assert_eq!(given.keyword_entities.len(), 1);
        assert_eq!(
            given.image_details["https://t/1.jpg"].width,
            Some(2000),
            "what was said of its own pictures"
        );
        let given = reconstruct(&stored, &provenance, "tvdb").expect("TheTVDB gave");
        assert_eq!(given.companies.len(), 1, "its studio");
        assert!(given.videos.is_empty() && given.keyword_entities.is_empty());

        // TheTVDB synced alone, without its studio now: TMDB's stand.
        let mut fresh = item("A", None, None);
        fresh.companies = vec![company("AMC", "tvdb")];
        let (after, now) = synced(&stored, &provenance, vec![("tvdb", fresh)]);
        let roles: Vec<CompanyRole> = after.companies.iter().map(|c| c.role).collect();
        assert_eq!(roles, [CompanyRole::Network], "the studio TheTVDB dropped");
        assert_eq!(after.videos.len(), 1);
        assert_eq!(after.keyword_entities.len(), 1);
        assert_eq!(now.fields["keywordEntities"].from, "tmdb");
    }

    /// An anime's characters as TheTVDB and AniList give them: Eren in both
    /// — TheTVDB's photograph and word on the part, AniList's drawing, its
    /// lead and his voices — Mikasa TheTVDB's alone, Levi AniList's alone.
    fn two_lists() -> (MediaItem, MediaItem) {
        use crate::domain::person::CharacterRole;
        let character = |name: &str, source: &str, order: i32| CharacterCredit {
            character: Character {
                id: String::new(),
                name: name.into(),
                native_name: None,
                image: None,
                tvdb_id: None,
                anilist_id: None,
                mal_id: None,
            },
            role: None,
            sort_order: order,
            credit_id: None,
            voices: Vec::new(),
            source: Some(source.into()),
        };
        let voice = |language: &str, name: &str, id: i64| CharacterVoice {
            language: language.into(),
            name: name.into(),
            native_name: None,
            image: None,
            anilist_id: Some(id),
            mal_id: None,
            sort_order: 0,
        };

        let mut tvdb = item("Attack on Titan", None, None);
        let mut eren = character("EREN YEAGER", "tvdb", 0);
        eren.character.tvdb_id = Some(7001);
        eren.character.image = Some("https://artworks.thetvdb.com/eren.jpg".into());
        eren.role = Some(CharacterRole::Supporting);
        let mut mikasa = character("Mikasa Ackerman", "tvdb", 1);
        mikasa.character.tvdb_id = Some(7002);
        tvdb.characters = vec![eren, mikasa];

        let mut anilist = item("Attack on Titan", None, None);
        let mut eren = character("Eren Yeager", "anilist", 0);
        eren.character.anilist_id = Some(40882);
        eren.character.image = Some("https://s4.anilist.co/eren.png".into());
        eren.role = Some(CharacterRole::Main);
        eren.voices = vec![
            voice("jpn", "Yuuki Kaji", 95_001),
            voice("eng", "Bryce Papenbrook", 95_002),
        ];
        let mut levi = character("Levi", "anilist", 1);
        levi.character.anilist_id = Some(45627);
        levi.voices = vec![voice("jpn", "Hiroshi Kamiya", 95_003)];
        anilist.characters = vec![eren, levi];
        (tvdb, anilist)
    }

    /// Each character's name, its picture, its role and its voices' languages.
    type Read<'a> = (
        &'a str,
        Option<&'a str>,
        Option<crate::domain::person::CharacterRole>,
        Vec<&'a str>,
    );

    fn read(item: &MediaItem) -> Vec<Read<'_>> {
        item.characters
            .iter()
            .map(|c| {
                (
                    c.character.name.as_str(),
                    c.character.image.as_deref(),
                    c.role,
                    c.voices.iter().map(|v| v.language.as_str()).collect(),
                )
            })
            .collect()
    }

    fn contribution(provider: &str, item: MediaItem) -> Contribution {
        Contribution {
            provider: provider.into(),
            item,
        }
    }

    /// AniList silent — failed, or asked without its characters — whatever
    /// it gave stays: its name, picture, word and voices on the character
    /// TheTVDB's list holds, and the character it alone gave.
    #[test]
    fn what_a_source_gave_a_character_stays_while_it_is_silent() {
        use crate::domain::person::CharacterRole::Main;
        let (tvdb, anilist) = two_lists();
        let (stored, provenance) = merge(vec![("tvdb", tvdb.clone()), ("anilist", anilist)]);
        let as_stored: Vec<Read<'_>> = vec![
            (
                "Eren Yeager",
                Some("https://s4.anilist.co/eren.png"),
                Some(Main),
                vec!["jpn", "eng"],
            ),
            ("Mikasa Ackerman", None, None, vec![]),
            ("Levi", None, None, vec!["jpn"]),
        ];
        assert_eq!(read(&stored), as_stored);
        assert_eq!(
            stored.characters[0].source.as_deref(),
            Some("tvdb"),
            "TheTVDB's list holds him"
        );

        // A refresh AniList failed: what it gave is handed back, the
        // character TheTVDB's list holds among it.
        let handed = reconstruct(&stored, &provenance, "anilist").expect("AniList gave");
        assert_eq!(
            handed
                .characters
                .iter()
                .map(|c| (c.character.name.as_str(), c.source.as_deref()))
                .collect::<Vec<_>>(),
            [("Eren Yeager", Some("anilist")), ("Levi", Some("anilist"))]
        );
        let refreshed = combine(
            vec![
                contribution("tvdb", tvdb.clone()),
                contribution("anilist", handed),
            ],
            &priority(),
        )
        .unwrap();
        assert_eq!(read(&refreshed), as_stored, "nothing of AniList's lost");

        // AniList answered without its characters: its answer is given those
        // it gave before in their place, and they stay just the same.
        let mut unasked = item("Attack on Titan", None, None);
        unasked.characters = characters_given(&stored, "anilist");
        let refreshed = combine(
            vec![
                contribution("tvdb", tvdb.clone()),
                contribution("anilist", unasked),
            ],
            &priority(),
        )
        .unwrap();
        assert_eq!(read(&refreshed), as_stored);

        // A sync from TheTVDB alone: the same.
        let (synced_now, _) = synced(&stored, &provenance, vec![("tvdb", tvdb.clone())]);
        assert_eq!(read(&synced_now), as_stored);

        // TheTVDB silent and AniList answering, Eren's English voice gone:
        // TheTVDB is handed back no voice of AniList's to keep it by.
        let handed = reconstruct(&stored, &provenance, "tvdb").expect("TheTVDB gave");
        assert!(handed.characters.iter().all(|c| c.voices.is_empty()));
        assert_eq!(handed.characters.len(), 2, "Eren and Mikasa");
        let (_, mut anilist) = two_lists();
        anilist.characters[0].voices.truncate(1);
        let refreshed = combine(
            vec![
                contribution("tvdb", handed),
                contribution("anilist", anilist.clone()),
            ],
            &priority(),
        )
        .unwrap();
        assert_eq!(refreshed.characters[0].voices.len(), 1);
        let (synced_now, _) = synced(&stored, &provenance, vec![("anilist", anilist)]);
        assert_eq!(
            read(&synced_now)[0],
            (
                "Eren Yeager",
                Some("https://s4.anilist.co/eren.png"),
                Some(Main),
                vec!["jpn"]
            ),
            "the stored work beneath gives back no voice AniList dropped"
        );

        // The stored work beneath a sync: a character stays while one that
        // gave it did not answer, and goes once all of them did.
        let names = |item: &MediaItem| {
            item.characters
                .iter()
                .map(|c| c.character.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&leftover(&stored, &["tvdb"])),
            ["Eren Yeager", "Levi"]
        );
        assert_eq!(
            names(&leftover(&stored, &["anilist"])),
            ["Eren Yeager", "Mikasa Ackerman"]
        );
        assert!(
            leftover(&stored, &["tvdb", "anilist"])
                .characters
                .is_empty()
        );
    }
}
