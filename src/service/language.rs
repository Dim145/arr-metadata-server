//! Serving a work in the language a client asked for.
//!
//! The canonical entity holds one language — whatever `AMS_TMDB_LANGUAGE` was
//! set to when it was fetched. Everything else is an overlay: translations are
//! stored beside it and applied at read time, so a French request and an English
//! request are the same row seen through different text.
//!
//! Sonarr puts the language in its URL and Radarr does not, which is why this is
//! applied per request rather than baked into the stored entity.

use std::collections::{HashMap, HashSet};

use anyhow::Result;

use crate::{
    db::repo,
    domain::{MediaItem, MediaKind, fields},
    providers::{
        lang::{base_language, iso_639_1_to_3},
        tmdb::models::Season,
    },
    state::AppState,
};

/// The most languages a work's episode text is fetched in between two of its
/// refreshes.
///
/// A language is fetched the first time it is asked for: a season's worth of
/// calls upstream, on the operator's keys, and rows here. Whoever reads a
/// work's page chooses the language, so without a bound every code there is
/// was one more fetch of every work — the providers' quota, and the disk,
/// spent by anyone. A work is read in one language or two; past this many, a
/// new one is served what is held in it until the work's next refresh starts
/// the count again. Refused rather than made room for: dropping the oldest to
/// fetch the newest would let a caller cycling through nine languages fetch
/// for ever.
pub const MOST_LANGUAGES: usize = 8;

/// A language as a caller may ask for one, written one way: a primary
/// language of two or three letters, and at most one subtag of two to four —
/// `fr`, `fra`, `pt-BR`, `zh-Hant` — the primary in lower case, a region in
/// capitals, a script in title case. `_` is read as `-`, as some clients
/// write it.
///
/// Anything else is no language at all: not a key to file text under, not a
/// parameter for a provider, not a line in the log. A path, a query, a string
/// the size of a request was each of those before.
pub fn tag(raw: &str) -> Option<String> {
    let raw = raw.trim();
    // Three letters, a hyphen and four: nothing longer is one.
    if raw.len() > 8 {
        return None;
    }
    let letters = |part: &str, least: usize, most: usize| {
        (least..=most).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphabetic())
    };

    let (primary, subtag) = match raw.split_once(['-', '_']) {
        Some((primary, subtag)) => (primary, Some(subtag)),
        None => (raw, None),
    };
    if !letters(primary, 2, 3) {
        return None;
    }

    let mut tag = primary.to_ascii_lowercase();
    if let Some(subtag) = subtag {
        if !letters(subtag, 2, 4) {
            return None;
        }
        tag.push('-');
        match subtag.len() {
            // A region: `BR`.
            2 => tag.push_str(&subtag.to_ascii_uppercase()),
            // A script: `Hant`.
            4 => {
                tag.push_str(&subtag[..1].to_ascii_uppercase());
                tag.push_str(&subtag[1..].to_ascii_lowercase());
            }
            _ => tag.push_str(&subtag.to_ascii_lowercase()),
        }
    }
    Some(tag)
}

/// Normalise whatever a client sent into the key translations are stored under.
///
/// Clients send `fr`, `fr-FR` or `fra`; all three mean the same shelf. What is
/// not a language ([`tag`]) is no shelf: empty, which every overlay takes for
/// "as stored".
pub fn normalize(requested: &str) -> String {
    let Some(tag) = tag(requested) else {
        return String::new();
    };
    let base = base_language(&tag);

    if base.len() == 3 {
        base.to_string()
    } else {
        iso_639_1_to_3(base)
    }
}

/// Whether a normalised language is one the code tables know — one a
/// provider has text in. A code of the right shape that names no language is
/// served what is held under it, which is nothing, and never fetched.
pub fn is_known(language: &str) -> bool {
    two_letter(language) != language
}

/// A language as Sonarr v5 writes one — three letters, `eng`, `fra`, `por`
/// — read to the key translations are filed under; `eng` for what names no
/// language the tables know.
///
/// Sonarr's own table (`NzbDrone.Core/Parser/IsoLanguages.cs`) spells them
/// as ISO 639-2/T, the way this server files them, and reads the
/// bibliographic spellings too, `fre`, `ger`, so a call made by hand in one
/// of those lands on the same shelf. It writes `por` for Brazil's Portuguese
/// as for Portugal's, and `spa` for Latin America's Spanish as for Spain's:
/// one shelf each here too, filled from the region TMDB's catalogue leads
/// with. Two letters, or a tag with a region, are read as the native API
/// reads them. What is no language at all, or one no provider has text in,
/// is answered in English rather than refused: Skyhook refuses no code, and
/// a 400 here would fail the series' refresh over a setting a person chose.
pub fn three_letter(raw: &str) -> String {
    let language = iso_639_2b_to_t(&normalize(raw));
    if is_known(&language) {
        language
    } else {
        "eng".to_string()
    }
}

/// ISO 639-2/B → ISO 639-2/T, for the twenty languages the two spell
/// differently; every other code is the same in both.
fn iso_639_2b_to_t(code: &str) -> String {
    match code {
        "alb" => "sqi",
        "arm" => "hye",
        "baq" => "eus",
        "bur" => "mya",
        "chi" => "zho",
        "cze" => "ces",
        "dut" => "nld",
        "fre" => "fra",
        "geo" => "kat",
        "ger" => "deu",
        "gre" => "ell",
        "ice" => "isl",
        "mac" => "mkd",
        "mao" => "mri",
        "may" => "msa",
        "per" => "fas",
        "rum" => "ron",
        "slo" => "slk",
        "tib" => "bod",
        "wel" => "cym",
        other => other,
    }
    .to_string()
}

/// Whether the work is named in a language: a translation held in it with a
/// title, or a title somebody wrote for it. The language the work's own text
/// is in is no translation and is not counted here; the caller knows that
/// one.
pub fn holds_title(item: &MediaItem, language: &str) -> bool {
    written(item, "title", language).is_some()
        || item.translations.iter().any(|t| {
            t.language == language
                && t.title
                    .as_deref()
                    .is_some_and(|title| !title.trim().is_empty())
        })
}

/// What somebody wrote for the work's `title`, `overview` or `tagline` in
/// one language — a lock made in that language alone — when it says
/// something. One made in every language is the work's own text already,
/// and its path is among the locked fields as that.
fn written<'a>(item: &'a MediaItem, field: &str, language: &str) -> Option<&'a str> {
    if language.is_empty() {
        return None;
    }
    item.locked_texts
        .iter()
        .find(|t| t.scope == "item" && t.field == field && t.language == language)
        .and_then(|t| t.value.as_deref())
        .filter(|text| !text.trim().is_empty())
}

/// [`apply`], and the title and overview of another language when the work
/// is not named in the one asked for: the caller's own (`own`, what the
/// settings say for them — `tmdb.language` on their key or on their
/// address's rule), then English, then the one the work is stored in, which
/// needs nothing laid over it.
///
/// For Sonarr v5, which asks in the language a person set for the series
/// and is answered by Skyhook in that language, then in English, then in
/// the series' own. A work named in none of them keeps the text it was
/// fetched in, where the provider fell back to the original title already.
/// Episode text is fetched and laid over in the language asked for alone,
/// as [`apply`] does: a season's episodes in one language under a series
/// named in another is what Skyhook answers too, for a language TheTVDB
/// holds the episodes in and not the series. A title or an overview somebody
/// wrote for the language laid is what the work is given in it, over its
/// translation, and is said locked as it is for the language asked.
pub async fn apply_with_fallback(
    state: &AppState,
    item: &mut MediaItem,
    asked: &str,
    own: &str,
) -> Result<()> {
    apply(state, item, asked).await?;
    fall_back(state, item, asked, own);
    Ok(())
}

/// [`apply_with_fallback`] for a list: the work's own title and overview
/// and no episode text, as [`apply_shallow`].
pub fn apply_shallow_with_fallback(state: &AppState, item: &mut MediaItem, asked: &str, own: &str) {
    apply_shallow(state, item, asked);
    fall_back(state, item, asked, own);
}

fn fall_back(state: &AppState, item: &mut MediaItem, asked: &str, own: &str) {
    let stored = normalize(&state.language(None, None));
    if let Some(next) = fallback_language(&normalize(asked), &normalize(own), &stored, |l| {
        holds_title(item, l)
    }) {
        overlay_item(item, &next);
        claim(item, &next);
    }
}

/// Say locked, as the work is now served, the title, the overview and the
/// tagline somebody wrote for the language it was laid from. [`fields::mark`]
/// said which texts are locked for the language asked, and counted the
/// others as another language's (`item/title@eng`); a text laid from the
/// language fallen back to is that language's, and the one this answer
/// carries. What the language asked had locked stays as it was.
fn claim(item: &mut MediaItem, language: &str) {
    for field in fields::TRANSLATED {
        let path = format!("item/{field}");
        if written(item, field, language).is_some() && !locked(item, &path) {
            item.locked_fields
                .retain(|held| *held != format!("{path}@{language}"));
            item.locked_fields.push(path);
        }
    }
    item.locked_fields.sort_unstable();
}

/// The language laid over a work not named in the one asked for: the first
/// of the caller's own and English that names it — unless the one the work
/// is stored in comes first, whose text is in place already. Nothing when
/// the one asked for names the work, or is the stored one, or when no
/// language of the chain names it.
fn fallback_language(
    asked: &str,
    own: &str,
    stored: &str,
    names: impl Fn(&str) -> bool,
) -> Option<String> {
    if asked.is_empty() || asked == stored || names(asked) {
        return None;
    }
    for next in [own, "eng"] {
        if next.is_empty() {
            continue;
        }
        if next == stored {
            return None;
        }
        if names(next) {
            return Some(next.to_string());
        }
    }
    None
}

/// The language TMDB is asked in, which is also what its answer is kept
/// under: the one asked for, by its two-letter code — with its region where
/// it is the language this reader is answered in anyway — or, for a
/// language the tables do not know and when none is asked, the reader's own
/// (`own`, from the settings).
///
/// So the keys an answer can be kept under are as many as there are
/// languages, not as many as there are strings: a reader who sends
/// `en-AA`, `en-AB`… is answered from the one copy, rather than asking TMDB
/// again each time.
pub fn tmdb_locale(asked: Option<&str>, own: &str) -> String {
    let own = tag(own).unwrap_or_else(|| "en-US".to_string());
    let Some(asked) = asked.and_then(tag) else {
        return own;
    };

    let language = normalize(&asked);
    if !is_known(&language) || normalize(&own) == language {
        return own;
    }
    two_letter(&language)
}

/// Whether this is the language the entity is already stored in.
fn is_default(state: &AppState, language: &str) -> bool {
    stored(state) == language
}

/// The key of the language the catalogue keeps its works in — `fra` for
/// `fr-FR` — which a work is served in when no other is asked for: what a
/// text locked in that language is laid over when the work is read (see
/// [`crate::domain::fields::apply_in`]).
pub fn stored(state: &AppState) -> String {
    normalize(&state.language(None, None))
}

/// Lay over a work the texts a person locked for the language an answer is
/// in — in that language, else in every language — and say them locked:
/// after it, `locked_fields` names `item/title` when the title is locked for
/// that language, and the work's fields hold what was locked. For an answer
/// that is in the language already, a relay's: what it writes over the
/// service's own text. Nothing to do for the stored language, which the
/// work is read in. Fetches nothing and lays no translation.
pub fn lay_locks(state: &AppState, item: &mut MediaItem, requested: &str) {
    let language = normalize(requested);
    fields::fold_translations(item);
    if language.is_empty() || is_default(state, &language) {
        return;
    }
    fields::mark(item, &language);
    fields::lay(item, &language);
}

/// Overlay `item` with the requested language, fetching it if we have not yet.
///
/// Absent or partial translations leave the original text in place: a client
/// showing an English title is better than one showing a blank.
///
/// Nothing is fetched for a work switched off in the catalogue: like the work
/// itself (see [`crate::service::served_as_held`]), it is given what is held
/// in the language, as [`apply_stored`] gives it, and no provider is asked.
/// Nor in a language the code tables do not know, nor in one past the first
/// [`MOST_LANGUAGES`] tried for the work since its last refresh.
pub async fn apply(state: &AppState, item: &mut MediaItem, requested: &str) -> Result<()> {
    let language = normalize(requested);
    fields::fold_translations(item);

    if language.is_empty() || is_default(state, &language) {
        return Ok(());
    }

    // Item-level translations arrive with the work itself, so they are already
    // here. Episode text is fetched per language, on first request — and only
    // once, however many requests arrive for it together: a season's worth of
    // calls per work per language is the price, and two French Sonarrs opening
    // the same series should not pay it twice. One fetch per work at a time,
    // whatever its language, so that requests arriving together in nine new
    // languages cannot all pass the count before the first is recorded; checked
    // again once through, for the same reason as `FETCHING`. A fetch that came
    // to less than a whole answer is tried again later, not on the next
    // request: see `store`. Never for a series switched off: it is served as it
    // is held, in every language.
    if item.kind == MediaKind::Series
        && item.is_enabled
        && !item.episodes.is_empty()
        && is_known(&language)
        && wanted(state, &item.id, &language).await?
    {
        let _fetching = crate::service::FETCHING
            .lock(&format!("episodes:{}", item.id))
            .await;

        if wanted(state, &item.id, &language).await? {
            fetch_episodes(state, item, &language).await;
        }
    }

    // What is locked for the language decides what a translation may take,
    // then is laid over whatever it took.
    fields::mark(item, &language);
    overlay_item(item, &language);

    if item.kind == MediaKind::Series {
        overlay_seasons(item, &language);
        overlay_episodes(state, item, &language).await?;
    }
    fields::lay(item, &language);

    Ok(())
}

/// Whether a work's episode text is to be fetched in a language now: due —
/// never tried since the work's last refresh, or tried to no avail and its
/// wait over — and either tried already, or one of the first
/// [`MOST_LANGUAGES`].
async fn wanted(state: &AppState, id: &str, language: &str) -> Result<bool> {
    let tried = repo::translation::tried(&state.db, id).await?;

    Ok(match tried.iter().find(|t| t.language == language) {
        Some(this) => this
            .retry_after
            .as_deref()
            .is_some_and(|at| at <= crate::db::now().as_str()),
        None => tried.len() < MOST_LANGUAGES,
    })
}

/// Overlay what is already held in the requested language, and ask no
/// provider for more.
///
/// For a document read rather than a page — a calendar, a feed — where
/// [`apply`] would fetch each work's missing text in turn.
pub async fn apply_stored(state: &AppState, item: &mut MediaItem, requested: &str) -> Result<()> {
    apply_stored_many(state, std::slice::from_mut(item), requested).await
}

/// [`apply_stored`] for many works at once: their episode text read in one
/// statement for a few hundred works rather than one each — a calendar's
/// window held a query per series in it.
pub async fn apply_stored_many(
    state: &AppState,
    items: &mut [MediaItem],
    requested: &str,
) -> Result<()> {
    let language = normalize(requested);
    for item in items.iter_mut() {
        fields::fold_translations(item);
    }

    if language.is_empty() || is_default(state, &language) {
        return Ok(());
    }

    for item in items.iter_mut() {
        fields::mark(item, &language);
        overlay_item(item, &language);
    }

    let series: Vec<String> = items
        .iter()
        .filter(|i| i.kind == MediaKind::Series && !i.episodes.is_empty())
        .map(|i| i.id.clone())
        .collect();
    let mut held = repo::translation::for_episodes_of(&state.db, &series, &language).await?;

    for item in items.iter_mut() {
        overlay_seasons(item, &language);
        if let Some(texts) = held.remove(&item.id) {
            overlay_texts(item, &texts);
        }
        fields::lay(item, &language);
    }

    Ok(())
}

/// Overlay only the work's own title and overview.
///
/// For lists: [`apply`] may fetch a season's worth of episode text per work,
/// which is right for one detail view and wrong for ten search results.
pub fn apply_shallow(state: &AppState, item: &mut MediaItem, requested: &str) {
    let language = normalize(requested);
    fields::fold_translations(item);

    if language.is_empty() || is_default(state, &language) {
        return;
    }

    fields::mark(item, &language);
    overlay_item(item, &language);
    fields::lay(item, &language);
}

/// Replace the work's own title, overview and tagline from a stored
/// translation — or by what somebody wrote for the language, which a
/// provider's text does not outrank, whether or not
/// [`fields::fold_translations`] has carried it into the translation yet.
fn overlay_item(item: &mut MediaItem, language: &str) {
    let translation = item.translations.iter().find(|t| t.language == language);

    let title = written(item, "title", language)
        .map(str::to_string)
        .or_else(|| {
            translation
                .and_then(|t| t.title.clone())
                .filter(|t| !t.trim().is_empty())
        });
    let overview = written(item, "overview", language)
        .map(str::to_string)
        .or_else(|| {
            translation
                .and_then(|t| t.overview.clone())
                .filter(|o| !o.trim().is_empty())
        });
    let tagline = written(item, "tagline", language)
        .map(str::to_string)
        .or_else(|| {
            translation
                .and_then(|t| t.tagline.clone())
                .filter(|t| !t.trim().is_empty())
        });

    if let Some(title) = title
        && !locked(item, "item/title")
    {
        item.title = title;
    }

    if let Some(overview) = overview
        && !locked(item, "item/overview")
    {
        item.overview = Some(overview);
    }

    if let Some(tagline) = tagline
        && !locked(item, "item/tagline")
    {
        item.tagline = Some(tagline);
    }
}

/// Whether the work's tagline is held in a language: TMDB's translation
/// carries one, or somebody wrote one for it. The language the work's own
/// text is in is no translation and is not counted here. What Plex is told
/// the tagline by: in a language the work has none in, it is given no
/// tagline rather than the stored language's under a title laid over in
/// its own.
pub fn holds_tagline(item: &MediaItem, language: &str) -> bool {
    written(item, "tagline", language).is_some()
        || item.translations.iter().any(|t| {
            t.language == language
                && t.tagline
                    .as_deref()
                    .is_some_and(|tagline| !tagline.trim().is_empty())
        })
}

/// Whether a person has claimed this field for the language being laid.
///
/// A lock is final. Translating over it would mean a work someone renamed goes
/// back to the provider's name the moment a client asks in another language —
/// exactly what locking exists to prevent. Somebody who wants a different name
/// per language locks the field in that language: [`fields::mark`] says
/// beforehand which fields are locked for it, and [`fields::lay`] lays the
/// locks once the translation is in.
fn locked(item: &MediaItem, path: &str) -> bool {
    item.locked_fields.iter().any(|f| f == path)
}

/// Lay over each season its title and synopsis in `language`, where they
/// are held in it ([`fields::season_text`]): locked in it, else in every
/// language, else TMDB's translation of the season. What the site, Plex and
/// Sonarr v5 show of a season, in the language each asks. A season with no
/// text in it keeps its own, as the work's title does — a season's name is
/// often one in every language.
fn overlay_seasons(item: &mut MediaItem, language: &str) {
    let texts: Vec<(Option<String>, Option<String>)> = item
        .seasons
        .iter()
        .map(|season| {
            let text = |field: &str| {
                fields::season_text(item, season.season_number, field, language)
                    .filter(|text| !text.trim().is_empty())
            };
            (text("title"), text("overview"))
        })
        .collect();
    for (season, (title, overview)) in item.seasons.iter_mut().zip(texts) {
        if let Some(title) = title {
            season.title = Some(title);
        }
        if let Some(overview) = overview {
            season.overview = Some(overview);
        }
    }
}

async fn overlay_episodes(state: &AppState, item: &mut MediaItem, language: &str) -> Result<()> {
    let texts = repo::translation::for_episodes(&state.db, &item.id, language).await?;
    overlay_texts(item, &texts);
    Ok(())
}

/// Lay the episode text held in a language over the work's episodes, but
/// over none somebody locked.
fn overlay_texts(
    item: &mut MediaItem,
    texts: &HashMap<(i32, i32), repo::translation::EpisodeText>,
) {
    if texts.is_empty() {
        return;
    }

    // Collected first: checking a lock needs the item, and the loop below holds
    // a mutable borrow of its episodes.
    let locks: Vec<String> = item.locked_fields.clone();
    let is_locked = |season: i32, number: i32, field: &str| {
        locks
            .iter()
            .any(|f| f == &format!("episode:{season}x{number}/{field}"))
    };

    for episode in &mut item.episodes {
        let Some(text) = texts.get(&(episode.season_number, episode.episode_number)) else {
            continue;
        };

        if !is_locked(episode.season_number, episode.episode_number, "title")
            && let Some(title) = text.title.as_deref().filter(|t| !t.trim().is_empty())
        {
            episode.title = title.to_string();
        }

        if !is_locked(episode.season_number, episode.episode_number, "overview")
            && let Some(overview) = text.overview.as_deref().filter(|o| !o.trim().is_empty())
        {
            episode.overview = Some(overview.to_string());
        }
    }
}

/// Episode text fetched in one language, and whether it is the whole answer.
#[derive(Default)]
struct Fetched {
    texts: Vec<repo::translation::EpisodeText>,
    /// A provider asked did not answer, for a season or at all, or answered
    /// with what could not be read: `texts` is what the others said, not all
    /// there is.
    degraded: bool,
}

/// TMDB's episode text, one call per season.
async fn from_tmdb(state: &AppState, item: &MediaItem, language: &str) -> Fetched {
    let Some(tmdb_id) = item.external_ids.tmdb else {
        return Fetched::default();
    };
    if !state.tmdb.is_configured() {
        return Fetched::default();
    }

    // TMDB wants the two-letter form it was given.
    let requested = two_letter(language);

    let numbers: Vec<i32> = {
        let mut n: Vec<i32> = item.episodes.iter().map(|e| e.season_number).collect();
        n.sort_unstable();
        n.dedup();
        n
    };

    let (seasons, unanswered) = state
        .tmdb
        .tv_seasons_in(tmdb_id, &numbers, &requested)
        .await;

    Fetched {
        texts: tmdb_texts(item, &seasons),
        degraded: unanswered,
    }
}

/// TMDB's text for the work's episodes, under the work's own numbers: each
/// by the TMDB id the merge gave the episode it is, because TMDB numbers some
/// series its own way. By number alone, *Rurouni Kenshin*'s first special on
/// TheTVDB — a 1997 film — was named after TMDB's first, the series' last
/// episode; and for a series TMDB cuts into more seasons, its 2×01 being
/// TheTVDB's 1×13, every episode after the cut was named after another. An
/// episode the merge paired with none of TMDB's gets no text from it;
/// TheTVDB is asked for that one instead.
fn tmdb_texts(item: &MediaItem, seasons: &[Season]) -> Vec<repo::translation::EpisodeText> {
    let placed: HashMap<i64, (i32, i32)> = item
        .episodes
        .iter()
        .filter_map(|e| Some((e.tmdb_id?, (e.season_number, e.episode_number))))
        .collect();

    seasons
        .iter()
        .flat_map(|s| s.episodes.iter())
        .filter_map(|e| {
            let (season_number, episode_number) = *placed.get(&e.id?)?;
            Some(repo::translation::EpisodeText {
                season_number,
                episode_number,
                // TMDB's "Episode 3" or "Épisode 3", which names an episode by
                // TMDB's own number, is no text: taken, it replaced a real
                // title, and dropped in one language only, it let the stand-in
                // the work is stored with through to Sonarr.
                title: e.title(),
                overview: e.overview.clone().filter(|o| !o.trim().is_empty()),
            })
        })
        .collect()
}

/// Whether one of the work's episodes still has no title or no overview in
/// `texts`: what TheTVDB is asked to fill.
///
/// Counted over the work's episodes, not over what TMDB sent: a special TMDB
/// has no text for under the work's numbering — one TheTVDB alone lists, or
/// one TMDB numbers its own way — is missing too, though everything TMDB did
/// send may be complete.
fn incomplete(item: &MediaItem, texts: &[repo::translation::EpisodeText]) -> bool {
    let complete: HashSet<(i32, i32)> = texts
        .iter()
        .filter(|t| t.title.is_some() && t.overview.is_some())
        .map(|t| (t.season_number, t.episode_number))
        .collect();

    item.episodes
        .iter()
        .any(|e| !complete.contains(&(e.season_number, e.episode_number)))
}

/// Fill what TMDB left empty from TheTVDB.
///
/// TMDB serves a handful of languages well and, for the rest, has only an
/// episode's number to give, put in words of the language; TheTVDB holds
/// dozens. Asking it second means a French request is answered even when TMDB
/// has no French, without displacing TMDB's text where it exists — the same
/// fill-do-not-replace rule the merge engine uses.
async fn fill_from_tvdb(state: &AppState, item: &MediaItem, language: &str, fetched: &mut Fetched) {
    let Some(tvdb_id) = item.external_ids.tvdb else {
        return;
    };

    // Nothing missing: skip the call.
    if !incomplete(item, &fetched.texts) {
        return;
    }

    let from_tvdb = match state.tvdb.episode_texts(tvdb_id, language).await {
        Ok(found) => found,
        Err(e) => {
            tracing::debug!(id = %item.id, %language, error = format_args!("{e:#}"), "TheTVDB had no episode text");
            fetched.degraded = true;
            return;
        }
    };

    let texts = &mut fetched.texts;
    for episode in from_tvdb {
        match texts.iter_mut().find(|t| {
            t.season_number == episode.season_number && t.episode_number == episode.episode_number
        }) {
            Some(existing) => {
                if existing.title.is_none() {
                    existing.title = episode.title;
                }
                if existing.overview.is_none() {
                    existing.overview = episode.overview;
                }
            }
            None => texts.push(repo::translation::EpisodeText {
                season_number: episode.season_number,
                episode_number: episode.episode_number,
                title: episode.title,
                overview: episode.overview,
            }),
        }
    }
}

/// Fetch and store every episode's text in one language.
///
/// One provider call per season, so this happens once per work per language and
/// is then answered from the database. A failure is logged and swallowed: the
/// caller still gets the work, with what is held in the language asked.
async fn fetch_episodes(state: &AppState, item: &MediaItem, language: &str) {
    tracing::info!(id = %item.id, %language, "fetching episode translations");

    let mut fetched = from_tmdb(state, item, language).await;

    fill_from_tvdb(state, item, language, &mut fetched).await;

    store(state, item, language, fetched).await;
}

/// Store what fetching a language brought, and record how far it got.
///
/// The text held in the language is replaced outright only by a whole
/// answer: every provider asked gave one, with something in it. Any other
/// replaces only what it says, and a provider that did not answer removes
/// nothing (see [`repo::translation::put_episodes`]). The language's text was
/// deleted and the answer written in its place whatever came back: with every
/// provider out of reach, the first request in a language since the work's
/// last refresh erased the text held in it — and marked the language
/// fetched, which kept the work served in its own language until the next
/// refresh.
///
/// Only a whole answer is marked fetched, too. One with nothing in it, or
/// not all there is, is tried again once the wait a failed refresh sets is
/// over ([`crate::service::retry_after_failure`]); until then the requests in
/// the language are served what is held, rather than each waiting on the
/// providers again.
async fn store(state: &AppState, item: &MediaItem, language: &str, fetched: Fetched) {
    let Fetched { texts, degraded } = fetched;
    let said = texts
        .iter()
        .any(|t| t.title.is_some() || t.overview.is_some());
    let whole = said && !degraded;

    if let Err(e) =
        repo::translation::put_episodes(&state.db, &item.id, language, &texts, whole).await
    {
        tracing::warn!(id = %item.id, %language, error = %e, "could not store episode translations");
        return;
    }

    let recorded = if whole {
        repo::translation::mark_fetched(&state.db, &item.id, language).await
    } else {
        let retry = crate::service::retry_after_failure(Some(item));
        tracing::info!(
            id = %item.id,
            %language,
            degraded,
            %retry,
            "episode text came back incomplete or empty; what is held is served until it is \
             tried again"
        );
        repo::translation::mark_unanswered(&state.db, &item.id, language, &retry).await
    };

    if let Err(e) = recorded {
        tracing::warn!(id = %item.id, %language, error = %e, "could not record the fetch");
    }
}

/// The two-letter code for a three-letter one, for talking to TMDB.
///
/// Only the languages TMDB actually serves need to round-trip; anything else
/// passes through and TMDB falls back on its own.
pub(crate) fn two_letter(language: &str) -> String {
    for code in TWO_LETTER_CODES {
        if iso_639_1_to_3(code) == language {
            return (*code).to_string();
        }
    }

    language.to_string()
}

/// Every two-letter code the conversion table knows, so the reverse lookup does
/// not need a second table to drift out of step with the first.
const TWO_LETTER_CODES: &[&str] = &[
    "aa", "ab", "af", "ak", "am", "ar", "as", "az", "ba", "be", "bg", "bm", "bn", "bo", "br", "bs",
    "ca", "ce", "co", "cs", "cy", "da", "de", "dv", "dz", "el", "en", "eo", "es", "et", "eu", "fa",
    "ff", "fi", "fj", "fo", "fr", "fy", "ga", "gd", "gl", "gn", "gu", "ha", "he", "hi", "hr", "ht",
    "hu", "hy", "id", "ig", "is", "it", "iu", "ja", "jv", "ka", "kk", "km", "kn", "ko", "ku", "ky",
    "la", "lb", "lo", "lt", "lv", "mg", "mi", "mk", "ml", "mn", "mr", "ms", "mt", "my", "nb", "ne",
    "nl", "nn", "no", "ny", "or", "pa", "pl", "ps", "pt", "qu", "rm", "ro", "ru", "rw", "sa", "sd",
    "se", "si", "sk", "sl", "sm", "sn", "so", "sq", "sr", "ss", "st", "su", "sv", "sw", "ta", "te",
    "tg", "th", "ti", "tk", "tl", "tn", "to", "tr", "ts", "tt", "ug", "uk", "ur", "uz", "ve", "vi",
    "wo", "xh", "yi", "yo", "zh", "zu",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Episode, Translation};

    #[test]
    fn sonarr_v5s_three_letters_land_on_the_shelf_or_on_english() {
        // As Sonarr writes them: ISO 639-2/T, which is how text is filed.
        for (asked, shelf) in [
            ("eng", "eng"),
            ("fra", "fra"),
            ("deu", "deu"),
            ("jpn", "jpn"),
            ("zho", "zho"),
            ("por", "por"),
            ("spa", "spa"),
            ("nob", "nob"),
            ("ces", "ces"),
        ] {
            assert_eq!(three_letter(asked), shelf, "{asked}");
        }

        // The bibliographic spellings Sonarr reads, and the other ways a
        // caller may write a language: one shelf each.
        for (asked, shelf) in [
            ("fre", "fra"),
            ("ger", "deu"),
            ("dut", "nld"),
            ("chi", "zho"),
            ("cze", "ces"),
            ("FRA", "fra"),
            ("fr", "fra"),
            ("pt-BR", "por"),
            (" ja ", "jpn"),
        ] {
            assert_eq!(three_letter(asked), shelf, "{asked}");
        }

        // What names no language a provider has text in is answered in
        // English, not refused: Skyhook refuses nothing here either.
        for odd in [
            "",
            "xx",
            "qqq",
            "pob",
            "../v4",
            "a-string-the-size-of-a-request",
        ] {
            assert_eq!(three_letter(odd), "eng", "{odd:?}");
        }
    }

    /// Every language Sonarr 5 can ask in, as its own table spells them
    /// (`NzbDrone.Core/Parser/IsoLanguages.cs`, 5.0.0.2635, which added
    /// Azerbaijani, Uzbek, Malay, Urdu, Romansh, Georgian and Irish to
    /// version 4's list): a series set to any of them is answered in it, not
    /// in English because the code is one this server does not know.
    #[test]
    fn every_language_sonarr_5_asks_in_has_a_shelf() {
        let version_4s = [
            "eng", "fra", "spa", "deu", "ita", "dan", "nld", "jpn", "isl", "zho", "rus", "pol",
            "vie", "swe", "nor", "nob", "fin", "tur", "por", "ell", "kor", "hun", "heb", "lit",
            "ces", "ara", "hin", "bul", "mal", "ukr", "slk", "tha", "ron", "lav", "fas", "cat",
            "hrv", "srp", "bos", "est", "tam", "ind", "mkd", "slv",
        ];
        let added_in_5 = ["aze", "uzb", "msa", "urd", "roh", "kat", "gle"];
        for code in version_4s.iter().chain(&added_in_5) {
            assert_eq!(three_letter(code), *code, "{code} is answered in English");
        }
        // Their two-letter spellings, as the native API reads them, land on
        // the same shelf.
        for (two, three) in [
            ("az", "aze"),
            ("uz", "uzb"),
            ("ms", "msa"),
            ("ur", "urd"),
            ("rm", "roh"),
            ("ka", "kat"),
            ("ga", "gle"),
        ] {
            assert_eq!(three_letter(two), three, "{two}");
        }
        // And the bibliographic spellings of the new ones that have two:
        // Georgian's and Malay's.
        assert_eq!(three_letter("geo"), "kat");
        assert_eq!(three_letter("may"), "msa");
    }

    #[test]
    fn a_work_not_named_as_asked_is_named_in_the_callers_language_then_in_english() {
        // What the catalogue holds the work's title in, besides the language
        // it is stored in.
        let held = |language: &str| ["fra", "jpn"].contains(&language);

        // Asked in a language the work is named in: that one, nothing else.
        assert_eq!(fallback_language("fra", "eng", "eng", held), None);
        // Asked in the language the work is stored in: in place already.
        assert_eq!(fallback_language("eng", "fra", "eng", held), None);

        // Asked in German, which the work is not named in: the caller's own
        // language when the work is named in it...
        assert_eq!(
            fallback_language("deu", "jpn", "eng", held).as_deref(),
            Some("jpn")
        );
        // ...else English, when the work is named in it and not stored in it...
        let french_deployment = |language: &str| ["eng", "jpn"].contains(&language);
        assert_eq!(
            fallback_language("deu", "ita", "fra", french_deployment).as_deref(),
            Some("eng")
        );
        // ...and the stored text as soon as the chain reaches its language:
        // nothing laid over, whether or not English would come after.
        assert_eq!(fallback_language("deu", "eng", "eng", held), None);
        assert_eq!(fallback_language("deu", "fra", "fra", held), None);
        // Named in none of them: the stored text too.
        assert_eq!(fallback_language("deu", "ita", "fra", |_| false), None);
        // No caller's language to try: straight to English.
        assert_eq!(
            fallback_language("deu", "", "fra", french_deployment).as_deref(),
            Some("eng")
        );
    }

    #[test]
    fn every_spelling_of_a_language_lands_on_the_same_shelf() {
        assert_eq!(normalize("fr"), "fra");
        assert_eq!(normalize("fr-FR"), "fra");
        assert_eq!(normalize("fra"), "fra");
        assert_eq!(normalize("FR"), "fra");
        assert_eq!(normalize("  pt_BR  "), "por");
        assert_eq!(normalize("en-US"), "eng");
    }

    #[test]
    fn an_unknown_code_passes_through_rather_than_being_dropped() {
        assert_eq!(normalize("xx"), "xx");
        assert_eq!(normalize("qqq"), "qqq");
    }

    #[test]
    fn a_language_is_a_tag_written_one_way_or_none() {
        for (asked, written) in [
            ("fr", "fr"),
            ("FRA", "fra"),
            (" fr-fr ", "fr-FR"),
            ("pt_BR", "pt-BR"),
            ("zh-hant", "zh-Hant"),
            ("zh-YUE", "zh-yue"),
        ] {
            assert_eq!(tag(asked).as_deref(), Some(written), "{asked:?}");
        }

        // A path, a query, a fragment, a string the size of a request: none
        // of them is a language, nor a key, a parameter or a log line.
        for odd in [
            "",
            "f",
            "fren",
            "fr-",
            "fr-F",
            "fr-FRANCE",
            "en-US-x",
            "../../../../search?query=x#",
            "fr/../x",
            "fr%2F",
            "fr-FR&x=1",
            "zz1",
            "français",
            "fr\nINFO forged",
        ] {
            assert_eq!(tag(odd), None, "{odd:?}");
            assert_eq!(normalize(odd), "", "{odd:?}");
        }
        assert_eq!(tag(&"a".repeat(65_000)), None);
    }

    #[test]
    fn only_a_language_the_tables_know_is_one_a_provider_is_asked_in() {
        assert!(is_known("fra"));
        assert!(is_known("jpn"));
        assert!(!is_known("qqq"));
        assert!(!is_known("xx"));
        assert!(!is_known(""));
    }

    #[test]
    fn tmdb_is_asked_in_a_language_it_has_and_kept_under_few_keys() {
        // The reader's own, region and all, when nothing is asked, when it is
        // what is asked, or the same language is.
        assert_eq!(tmdb_locale(None, "fr-FR"), "fr-FR");
        assert_eq!(tmdb_locale(Some("fr"), "fr-FR"), "fr-FR");
        assert_eq!(tmdb_locale(Some("fr-CA"), "fr-FR"), "fr-FR");
        assert_eq!(tmdb_locale(Some("fra"), "fr-FR"), "fr-FR");

        // Another language, by its two letters alone: `en-AA`, `en-AB`… are
        // one key, not one each.
        assert_eq!(tmdb_locale(Some("de"), "fr-FR"), "de");
        assert_eq!(tmdb_locale(Some("de-AT"), "fr-FR"), "de");
        assert_eq!(tmdb_locale(Some("en-AB"), "fr-FR"), "en");
        assert_eq!(tmdb_locale(Some("deu"), "fr-FR"), "de");

        // A code no table knows is the reader's own.
        assert_eq!(tmdb_locale(Some("qq"), "fr-FR"), "fr-FR");
        assert_eq!(tmdb_locale(Some("qqq-AA"), "fr-FR"), "fr-FR");

        // Settings that say nothing usable: English, as the server's default.
        assert_eq!(tmdb_locale(None, "?"), "en-US");
    }

    #[test]
    fn three_letter_codes_map_back_for_talking_to_tmdb() {
        assert_eq!(two_letter("fra"), "fr");
        assert_eq!(two_letter("jpn"), "ja");
        assert_eq!(two_letter("por"), "pt");
        // Not in the table: hand it over and let TMDB decide.
        assert_eq!(two_letter("zzz"), "zzz");
    }

    fn item_with_translation() -> MediaItem {
        let mut item = MediaItem::empty(MediaKind::Series);
        item.title = "Breaking Bad".into();
        item.overview = Some("A teacher and a student.".into());
        item.translations = vec![
            Translation {
                language: "fra".into(),
                title: Some("Breaking Bad".into()),
                overview: Some("Un professeur et un élève.".into()),
                tagline: None,
                is_manual: false,
            },
            Translation {
                language: "deu".into(),
                title: Some(String::new()),
                overview: None,
                tagline: None,
                is_manual: false,
            },
        ];
        item
    }

    #[test]
    fn a_translation_replaces_the_stored_text() {
        let mut item = item_with_translation();
        overlay_item(&mut item, "fra");

        assert_eq!(item.overview.as_deref(), Some("Un professeur et un élève."));
    }

    #[test]
    fn a_blank_translation_leaves_the_original_alone() {
        // Showing an English title beats showing nothing.
        let mut item = item_with_translation();
        overlay_item(&mut item, "deu");

        assert_eq!(item.title, "Breaking Bad");
        assert_eq!(item.overview.as_deref(), Some("A teacher and a student."));
    }

    #[test]
    fn a_lock_survives_being_asked_for_in_another_language() {
        // The whole point of a lock is that nothing overwrites it. A client
        // asking in French must not undo a rename.
        let mut item = item_with_translation();
        item.title = "Mon Titre".into();
        item.locked_fields = vec!["item/title".into()];

        overlay_item(&mut item, "fra");

        assert_eq!(item.title, "Mon Titre", "the lock held");
        assert_eq!(
            item.overview.as_deref(),
            Some("Un professeur et un élève."),
            "an unlocked field is still translated"
        );
    }

    #[test]
    fn locking_one_field_does_not_freeze_the_others() {
        let mut item = item_with_translation();
        item.overview = Some("Mine.".into());
        item.locked_fields = vec!["item/overview".into()];

        overlay_item(&mut item, "fra");

        assert_eq!(item.title, "Breaking Bad", "translated");
        assert_eq!(item.overview.as_deref(), Some("Mine."), "locked");
    }

    /// A text a person locked, as the store hands it over.
    fn lock(field: &str, language: Option<&str>, text: &str) -> fields::Override {
        fields::Override {
            scope: "item".into(),
            field: field.into(),
            language: language.map(str::to_string),
            value: Some(serde_json::Value::String(text.into())),
            updated_at: "2026-10-16T00:00:00.000Z".into(),
            updated_by: None,
        }
    }

    /// A work as a request for it in `asked` is given it, by a caller whose
    /// own language is `own`, on a catalogue kept in English: read with its
    /// locks, as the store reads it, and fallen back from the language asked.
    async fn served_in(locks: &[fields::Override], asked: &str, own: &str) -> MediaItem {
        let (state, _) = crate::service::testing::server().await;
        let mut item = item_with_translation();
        // What TMDB calls it in French, which a lock outranks.
        item.translations[0].title = Some("Breaking Bad (TMDB)".into());
        fields::apply_in(&mut item, locks, "eng").expect("read");
        apply_shallow_with_fallback(&state, &mut item, asked, own);
        item
    }

    #[tokio::test]
    async fn a_title_locked_for_the_language_a_work_falls_back_to_is_the_one_it_is_given() {
        // Asked in German, which names the work nowhere, by a caller who is
        // answered in French: the work's title is TMDB's French one...
        let item = served_in(&[], "deu", "fr-FR").await;
        assert_eq!(item.title, "Breaking Bad (TMDB)");
        assert_eq!(item.overview.as_deref(), Some("Un professeur et un élève."));

        // ...unless somebody wrote one for French, which is then the one — and
        // is said locked, as it is when French is what is asked for.
        let item = served_in(
            &[lock(
                "title",
                Some("fra"),
                "Breaking Bad (la version verrouillée)",
            )],
            "deu",
            "fr-FR",
        )
        .await;
        assert_eq!(item.title, "Breaking Bad (la version verrouillée)");
        assert_eq!(item.overview.as_deref(), Some("Un professeur et un élève."));
        assert_eq!(item.locked_fields, ["item/title"]);

        // A text written for another language than the one fallen back to is
        // not French's to read.
        let item = served_in(
            &[lock("title", Some("jpn"), "ブレイキング・バッド")],
            "deu",
            "fr-FR",
        )
        .await;
        assert_eq!(item.title, "Breaking Bad (TMDB)");
        assert_eq!(item.locked_fields, ["item/title@jpn"]);

        // What was written for the language asked stands over the one fallen
        // back to, field by field: its overview, with the title French's own.
        let item = served_in(
            &[
                lock("overview", Some("deu"), "Ein Lehrer und ein Schüler."),
                lock(
                    "title",
                    Some("fra"),
                    "Breaking Bad (la version verrouillée)",
                ),
            ],
            "deu",
            "fr-FR",
        )
        .await;
        assert_eq!(item.title, "Breaking Bad (la version verrouillée)");
        assert_eq!(
            item.overview.as_deref(),
            Some("Ein Lehrer und ein Schüler.")
        );
        assert_eq!(item.locked_fields, ["item/overview", "item/title"]);
    }

    /// A title somebody wrote for French, on a work whose locks have not been
    /// carried into its translations yet: what `fold_translations` does at
    /// every read, and what the fallback is not to depend on.
    fn written_in_french() -> MediaItem {
        let mut item = item_with_translation();
        item.translations[0].title = Some("Breaking Bad (TMDB)".into());
        item.locked_texts = vec![fields::LockedText {
            scope: "item".into(),
            field: "title".into(),
            language: "fra".into(),
            value: Some("Breaking Bad (la version verrouillée)".into()),
        }];
        // As asked in German leaves it: French's, counted and not claimed.
        item.locked_fields = vec!["item/title@fra".into()];
        item
    }

    #[test]
    fn a_title_written_for_a_language_names_the_work_in_it_and_outranks_a_translation() {
        let mut item = written_in_french();
        assert!(holds_title(&item, "fra"));
        assert!(!holds_title(&item, "deu"), "German's title is blank");
        assert!(!holds_title(&item, ""), "no language is none's");

        // The written title over TMDB's, and TMDB's overview, nobody having
        // written one.
        overlay_item(&mut item, "fra");
        assert_eq!(item.title, "Breaking Bad (la version verrouillée)");
        assert_eq!(item.overview.as_deref(), Some("Un professeur et un élève."));

        // In a language it holds no translation of at all, it is named all
        // the same, by what was written.
        let mut bare = written_in_french();
        bare.translations.clear();
        assert!(holds_title(&bare, "fra"));
        overlay_item(&mut bare, "fra");
        assert_eq!(bare.title, "Breaking Bad (la version verrouillée)");
        assert_eq!(
            bare.overview.as_deref(),
            Some("A teacher and a student."),
            "the text it is stored in stands"
        );

        // What was claimed for the language asked is not given up for it.
        let mut asked = written_in_french();
        asked.title = "Mon Titre".into();
        asked.locked_fields = vec!["item/title".into()];
        overlay_item(&mut asked, "fra");
        assert_eq!(asked.title, "Mon Titre");
    }

    #[test]
    fn the_texts_laid_from_the_language_fallen_back_to_are_said_locked() {
        let mut item = written_in_french();
        item.locked_texts.push(fields::LockedText {
            scope: "item".into(),
            field: "overview".into(),
            language: "deu".into(),
            value: Some("Ein Lehrer und ein Schüler.".into()),
        });
        // Asked in German: its overview is claimed, French's title is not.
        item.locked_fields = vec!["item/overview".into(), "item/title@fra".into()];

        claim(&mut item, "fra");
        assert_eq!(item.locked_fields, ["item/overview", "item/title"]);

        // What the language asked had locked stays as it was, a text of the
        // language fallen back to written or not.
        item.locked_fields = vec!["item/title".into()];
        claim(&mut item, "fra");
        assert_eq!(item.locked_fields, ["item/title"]);
        let mut none = item_with_translation();
        none.locked_fields = vec!["item/overview@fra".into()];
        claim(&mut none, "fra");
        assert_eq!(none.locked_fields, ["item/overview@fra"]);
    }

    #[test]
    fn a_language_we_hold_nothing_for_changes_nothing() {
        let mut item = item_with_translation();
        overlay_item(&mut item, "jpn");

        assert_eq!(item.title, "Breaking Bad");
        assert_eq!(item.overview.as_deref(), Some("A teacher and a student."));
    }

    #[test]
    fn episodes_keep_their_numbering_when_text_is_overlaid() {
        // Only the text is translated; the numbering is the same work.
        let mut episode = Episode {
            id: "e".into(),
            season_number: 1,
            episode_number: 1,
            absolute_episode_number: Some(1),
            aired_after_season_number: None,
            aired_before_season_number: None,
            aired_before_episode_number: None,
            title: "Pilot".into(),
            overview: Some("It begins.".into()),
            air_date: Some("2008-01-20".into()),
            air_date_utc: None,
            runtime: Some(58),
            finale_type: None,
            production_code: None,
            image: None,
            tvdb_id: Some(1),
            tmdb_id: Some(2),
            rating: None,
            is_manual: false,
        };

        let text = repo::translation::EpisodeText {
            season_number: 1,
            episode_number: 1,
            title: Some("Pilote".into()),
            overview: Some("Ça commence.".into()),
        };

        if let Some(title) = text.title.as_deref() {
            episode.title = title.to_string();
        }
        if let Some(overview) = text.overview.as_deref() {
            episode.overview = Some(overview.to_string());
        }

        assert_eq!(episode.title, "Pilote");
        assert_eq!(episode.season_number, 1);
        assert_eq!(episode.runtime, Some(58));
        assert_eq!(episode.air_date.as_deref(), Some("2008-01-20"));
    }

    #[test]
    fn a_seasons_name_and_synopsis_are_laid_in_the_language_asked_but_a_lock() {
        let season =
            |number: i32, title: &str, french: Option<(&str, &str)>| crate::domain::Season {
                id: format!("s{number}"),
                season_number: number,
                title: Some(title.into()),
                overview: Some(format!("{title}, as stored.")),
                air_date: None,
                tmdb_id: None,
                tvdb_id: None,
                is_manual: false,
                images: Vec::new(),
                primary_images: Default::default(),
                translations: french
                    .map(|(title, overview)| Translation {
                        language: "fra".into(),
                        title: Some(title.into()),
                        overview: Some(overview.into()),
                        tagline: None,
                        is_manual: false,
                    })
                    .into_iter()
                    .collect(),
            };
        let mut item = MediaItem::empty(MediaKind::Series);
        item.seasons = vec![
            season(1, "Season 1", Some(("Saison 1", "Le début."))),
            season(
                2,
                "Stranger Things 2",
                Some(("Stranger Things 2", "La suite.")),
            ),
            season(3, "Stranger Things 3", None),
            season(4, "Stranger Things 4", Some(("  ", ""))),
        ];
        // Somebody wrote season 2's synopsis for French: theirs.
        item.locked_texts = vec![fields::LockedText {
            scope: "season:2".into(),
            field: "overview".into(),
            language: "fra".into(),
            value: Some("Écrite ici.".into()),
        }];

        overlay_seasons(&mut item, "fra");
        let texts: Vec<(Option<&str>, Option<&str>)> = item
            .seasons
            .iter()
            .map(|s| (s.title.as_deref(), s.overview.as_deref()))
            .collect();
        assert_eq!(
            texts,
            [
                (Some("Saison 1"), Some("Le début.")),
                (Some("Stranger Things 2"), Some("Écrite ici.")),
                // None in French: the text it is stored with.
                (
                    Some("Stranger Things 3"),
                    Some("Stranger Things 3, as stored.")
                ),
                // A blank one is none.
                (
                    Some("Stranger Things 4"),
                    Some("Stranger Things 4, as stored.")
                ),
            ]
        );
    }

    /// A season as TMDB answers it: each episode its number, its id, a name.
    fn tmdb_season(number: i32, episodes: &[(i32, i64, &str)]) -> Season {
        let episodes: Vec<serde_json::Value> = episodes
            .iter()
            .map(|(episode, id, name)| {
                serde_json::json!({
                    "id": id,
                    "season_number": number,
                    "episode_number": episode,
                    "name": name,
                    "overview": format!("About {name}."),
                })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "season_number": number,
            "episodes": episodes,
        }))
        .unwrap()
    }

    fn stored(season: i32, number: i32, tmdb_id: Option<i64>) -> Episode {
        let mut e = crate::db::repo::child::blank_episode(season, number);
        e.tmdb_id = tmdb_id;
        e
    }

    #[test]
    fn tmdbs_text_for_a_special_goes_where_the_merge_put_its_id() {
        // Rurouni Kenshin: TMDB's first special is the series' last episode,
        // which TheTVDB counts in season 3, and the 1997 film TheTVDB lists
        // first is not on TMDB at all. By number, the film was named after
        // that episode. The merge gave each special the TMDB id of the one it
        // provably is — none for the film — and the text follows the id.
        let mut item = MediaItem::empty(MediaKind::Series);
        item.episodes = vec![
            stored(0, 1, None),
            stored(0, 2, Some(703204)),
            stored(3, 32, Some(703190)),
            stored(3, 33, None),
        ];
        let seasons = [
            tmdb_season(
                0,
                &[
                    (1, 1506818, "End of Wanderings"),
                    (2, 703204, "Trust & Betrayal: Act 1"),
                ],
            ),
            tmdb_season(3, &[(32, 703190, "The Elegy of Wind and Water")]),
        ];

        let texts = tmdb_texts(&item, &seasons);
        let placed: Vec<(i32, i32, Option<&str>)> = texts
            .iter()
            .map(|t| (t.season_number, t.episode_number, t.title.as_deref()))
            .collect();

        // A regular season's episode by its id too: here, its own number.
        assert_eq!(
            placed,
            [
                (0, 2, Some("Trust & Betrayal: Act 1")),
                (3, 32, Some("The Elegy of Wind and Water")),
            ]
        );
    }

    #[test]
    fn tmdbs_text_goes_where_the_merge_put_its_id_when_tmdb_cuts_the_seasons_otherwise() {
        // TMDB makes a season of TheTVDB's last two episodes of the first: its
        // 2×01 and 2×02 are TheTVDB's 1×03 and 1×04, which the merge paired by
        // the day they aired. By number, TheTVDB's 2×01 was named after
        // TMDB's; it gets no text from TMDB now, and TheTVDB is asked for it.
        let mut item = MediaItem::empty(MediaKind::Series);
        item.episodes = vec![
            stored(1, 3, Some(3001)),
            stored(1, 4, Some(3002)),
            stored(2, 1, None),
        ];
        let seasons = [tmdb_season(
            2,
            &[(1, 3001, "The cut"), (2, 3002, "After it")],
        )];

        let texts = tmdb_texts(&item, &seasons);
        let placed: Vec<(i32, i32, Option<&str>)> = texts
            .iter()
            .map(|t| (t.season_number, t.episode_number, t.title.as_deref()))
            .collect();
        assert_eq!(placed, [(1, 3, Some("The cut")), (1, 4, Some("After it"))]);
        assert!(incomplete(&item, &texts), "TheTVDB is asked for its 2×01");
    }

    #[test]
    fn an_episode_tmdb_has_no_text_for_is_asked_of_thetvdb() {
        // Everything TMDB sent is complete, and the film and the last episode
        // are still without text in the language asked: TMDB lists neither
        // under TheTVDB's numbers, TheTVDB lists both. Checking only what TMDB
        // sent left them in the language the work is stored in — the last
        // episode reached an English Sonarr in French.
        let mut item = MediaItem::empty(MediaKind::Series);
        item.episodes = vec![
            stored(0, 1, None),
            stored(0, 2, Some(703204)),
            stored(3, 33, None),
        ];
        let text = |season: i32, number: i32| repo::translation::EpisodeText {
            season_number: season,
            episode_number: number,
            title: Some(format!("{season}x{number}")),
            overview: Some("Complete.".into()),
        };

        assert!(incomplete(&item, &[text(0, 2)]));
        assert!(incomplete(&item, &[text(0, 1), text(0, 2)]));
        assert!(!incomplete(&item, &[text(0, 1), text(0, 2), text(3, 33)]));
    }

    #[test]
    fn tmdbs_stand_in_is_no_text_in_the_language_asked() {
        // Reincarnated as a Sword's second season, asked of TMDB in French:
        // only the first episode has a French name, the others are called by
        // their number. Taken as text, "Épisode 2" would replace a title the
        // work holds, or TheTVDB's; and with only the English stand-in
        // dropped, the French one a server set to French holds went to an
        // English Sonarr. TheTVDB is asked for the two instead.
        let mut item = MediaItem::empty(MediaKind::Series);
        item.episodes = vec![
            stored(2, 1, Some(4815162)),
            stored(2, 2, Some(4815163)),
            stored(2, 3, Some(4815164)),
        ];
        let seasons = [tmdb_season(
            2,
            &[
                (1, 4815162, "Cette île qui flotte dans le ciel"),
                (2, 4815163, "Épisode 2"),
                (3, 4815164, "Épisode 3"),
            ],
        )];

        let texts = tmdb_texts(&item, &seasons);
        let titles: Vec<Option<&str>> = texts.iter().map(|t| t.title.as_deref()).collect();

        assert_eq!(
            titles,
            [Some("Cette île qui flotte dans le ciel"), None, None]
        );
        assert!(incomplete(&item, &texts), "TheTVDB is asked for the rest");
    }

    #[test]
    fn a_specials_stand_in_is_known_by_tmdbs_own_number() {
        // A special is placed by the TMDB id the merge gave it, under the
        // work's number, and TMDB's stand-in names it by TMDB's: TMDB's fifth
        // special, TheTVDB's first, is "Episode 5". "Episode 1" for TMDB's
        // sixth is a name somebody gave it, wherever the work counts it.
        let mut item = MediaItem::empty(MediaKind::Series);
        item.episodes = vec![stored(0, 1, Some(105)), stored(0, 2, Some(106))];
        let seasons = [tmdb_season(
            0,
            &[(5, 105, "Episode 5"), (6, 106, "Episode 1")],
        )];

        let placed: Vec<(i32, Option<String>)> = tmdb_texts(&item, &seasons)
            .into_iter()
            .map(|t| (t.episode_number, t.title))
            .collect();

        assert_eq!(placed, [(1, None), (2, Some("Episode 1".into()))]);
    }

    /// A series with one episode, whose French title is held here, as a
    /// request for it reads it.
    async fn held_in_french(state: &AppState, title: &str, ids: (i64, i64), on: bool) -> MediaItem {
        use crate::{domain::ExternalIds, service::testing::overdue};

        let (tvdb, tmdb) = ids;
        let ids = ExternalIds {
            tvdb: Some(tvdb),
            tmdb: Some(tmdb),
            ..Default::default()
        };
        let series = overdue(&state.db, MediaKind::Series, title, ids, on).await;
        repo::child::add_episode(&state.db, &series.id, &stored(1, 1, None))
            .await
            .expect("its episode");
        let french = repo::translation::EpisodeText {
            season_number: 1,
            episode_number: 1,
            title: Some("Chute libre".into()),
            overview: None,
        };
        repo::translation::put_episodes(&state.db, &series.id, "fra", &[french], true)
            .await
            .expect("its French title");

        crate::service::load(state, &series.id)
            .await
            .expect("read")
            .expect("held")
    }

    /// The series, as a request for it in French is given it.
    async fn in_french(state: &AppState, id: &str) -> MediaItem {
        let mut item = crate::service::load(state, id)
            .await
            .expect("read")
            .expect("held");
        apply(state, &mut item, "fr").await.expect("served");
        item
    }

    /// The French text held for the series' episodes: each one's numbers,
    /// title and overview, in order.
    async fn french(
        state: &AppState,
        id: &str,
    ) -> Vec<((i32, i32), Option<String>, Option<String>)> {
        let held = repo::translation::for_episodes(&state.db, id, "fra")
            .await
            .expect("read");
        let mut held: Vec<_> = held
            .into_values()
            .map(|t| ((t.season_number, t.episode_number), t.title, t.overview))
            .collect();
        held.sort();
        held
    }

    /// What is recorded of French for the series: nothing, a fetch in full
    /// (`Some(None)`), or the time it is to be tried again.
    async fn recorded(state: &AppState, id: &str) -> Option<Option<String>> {
        use crate::db::RowExt;

        let row = sqlx::query(state.db.sql(
            "SELECT retry_after FROM media_language_fetch WHERE media_id = ? AND language = 'fra'",
        ))
        .bind(id)
        .fetch_optional(state.db.pool())
        .await
        .expect("read")?;

        Some(row.opt_text("retry_after").expect("its wait"))
    }

    #[tokio::test]
    async fn a_series_switched_off_is_given_what_is_held_in_a_language_and_nothing_is_fetched() {
        let (state, nowhere) = crate::service::testing::server().await;

        // Asked for in French, whose episode text was never fetched for it.
        let mut off = held_in_french(&state, "Breaking Bad", (81189, 1396), false).await;
        apply(&state, &mut off, "fr").await.expect("served");
        assert_eq!(off.episodes[0].title, "Chute libre", "what is held");
        assert_eq!(nowhere.asked(), 0, "no provider was asked");
        assert_eq!(recorded(&state, &off.id).await, None, "no attempt");

        // Switched on, the same request has its episode text fetched.
        let mut on = held_in_french(&state, "Better Call Saul", (273181, 60059), true).await;
        apply(&state, &mut on, "fr").await.expect("served");
        assert!(nowhere.asked() > 0, "the providers were asked");
        assert!(recorded(&state, &on.id).await.is_some(), "the attempt");
    }

    #[tokio::test]
    async fn a_work_is_fetched_in_so_many_languages_and_never_in_one_no_table_knows() {
        let (state, nowhere) = crate::service::testing::server().await;
        let series = held_in_french(&state, "Breaking Bad", (81189, 1396), true).await;

        // A code of the right shape that names no language: what is held
        // under it — nothing — and nobody asked, nothing recorded.
        let mut odd = series.clone();
        apply(&state, &mut odd, "qq").await.expect("served");
        assert_eq!(nowhere.asked(), 0, "nobody was asked");
        assert!(
            repo::translation::tried(&state.db, &series.id)
                .await
                .unwrap()
                .is_empty()
        );

        // Asked in as many languages as a work is fetched in since its last
        // refresh, a new one is served what is held in it and fetched for
        // nothing — not in place of the oldest, or one caller cycling through
        // a few more would fetch for ever.
        for language in ["deu", "spa", "ita", "jpn", "kor", "por", "rus", "zho"]
            .into_iter()
            .take(MOST_LANGUAGES)
        {
            repo::translation::mark_fetched(&state.db, &series.id, language)
                .await
                .unwrap();
        }
        let french = in_french(&state, &series.id).await;
        assert_eq!(nowhere.asked(), 0, "nobody was asked");
        assert_eq!(french.episodes[0].title, "Chute libre", "what is held");
        assert_eq!(recorded(&state, &series.id).await, None, "no attempt");

        // One tried already is tried again once its wait is over: the count
        // is of languages, not of attempts.
        let over = crate::db::to_rfc3339(chrono::Utc::now() - chrono::TimeDelta::minutes(1));
        repo::translation::mark_unanswered(&state.db, &series.id, "deu", &over)
            .await
            .unwrap();
        let mut german = crate::service::load(&state, &series.id)
            .await
            .unwrap()
            .unwrap();
        apply(&state, &mut german, "de").await.expect("served");
        assert!(nowhere.asked() > 0, "asked again");

        // A refresh starts the count again.
        repo::translation::clear_fetched(&state.db, &series.id)
            .await
            .unwrap();
        in_french(&state, &series.id).await;
        assert!(nowhere.asked() > 0, "French is asked for at last");
        assert!(recorded(&state, &series.id).await.is_some());
    }

    #[tokio::test]
    async fn text_held_in_a_language_outlasts_a_fetch_no_provider_answers() {
        let (state, nowhere) = crate::service::testing::server().await;
        let series = held_in_french(&state, "Breaking Bad", (81189, 1396), true).await;
        let held = [((1, 1), Some("Chute libre".to_string()), None::<String>)];

        // The first request in French since its last refresh, with every
        // provider out of reach: they are asked, and what is held is served —
        // and still held.
        let first = in_french(&state, &series.id).await;
        assert!(nowhere.asked() > 0, "the providers were asked");
        assert_eq!(first.episodes[0].title, "Chute libre", "what is held");
        assert_eq!(french(&state, &series.id).await, held, "still held");

        // Nor is the language taken for fetched: it is to be tried again
        // later, and the next request is served what is held and waits on
        // nobody.
        let retry = recorded(&state, &series.id).await.flatten();
        assert!(
            retry.is_some_and(|at| at > crate::db::now()),
            "a wait, not a fetch"
        );
        let next = in_french(&state, &series.id).await;
        assert_eq!(nowhere.asked(), 0, "nobody was asked again");
        assert_eq!(next.episodes[0].title, "Chute libre");

        // Once the wait is over, the providers are asked for it again.
        let over = crate::db::to_rfc3339(chrono::Utc::now() - chrono::TimeDelta::minutes(1));
        repo::translation::mark_unanswered(&state.db, &series.id, "fra", &over)
            .await
            .expect("the wait over");
        let again = in_french(&state, &series.id).await;
        assert!(nowhere.asked() > 0, "asked again");
        assert_eq!(again.episodes[0].title, "Chute libre");
        assert_eq!(french(&state, &series.id).await, held, "and still held");
    }

    #[tokio::test]
    async fn only_a_whole_answer_replaces_what_is_held_in_a_language() {
        let (state, _) = crate::service::testing::server().await;
        let series = held_in_french(&state, "Breaking Bad", (81189, 1396), true).await;
        let text = |number: i32, title: Option<&str>, overview: Option<&str>| {
            repo::translation::EpisodeText {
                season_number: 1,
                episode_number: number,
                title: title.map(str::to_string),
                overview: overview.map(str::to_string),
            }
        };
        let some = |s: &str| Some(s.to_string());

        // A provider failed: what the others said is taken, and what they
        // left out stands — the title held, which this answer lacks. Tried
        // again later.
        let partial = Fetched {
            texts: vec![
                text(1, None, Some("Walt apprend.")),
                text(2, Some("Le Chat dans le sac"), None),
            ],
            degraded: true,
        };
        store(&state, &series, "fra", partial).await;
        assert_eq!(
            french(&state, &series.id).await,
            [
                ((1, 1), some("Chute libre"), some("Walt apprend.")),
                ((1, 2), some("Le Chat dans le sac"), None),
            ]
        );
        let retry = recorded(&state, &series.id).await.flatten();
        assert!(retry.is_some(), "tried again later");

        // Every provider answered, with nothing to say: nothing changes, and
        // it is tried again later all the same.
        let empty = Fetched {
            texts: vec![text(1, None, None)],
            degraded: false,
        };
        store(&state, &series, "fra", empty).await;
        assert_eq!(french(&state, &series.id).await.len(), 2, "nothing dropped");
        let retry = recorded(&state, &series.id).await.flatten();
        assert!(retry.is_some(), "tried again later");

        // A whole answer replaces the language's text outright, and is a
        // fetch.
        let whole = Fetched {
            texts: vec![text(2, Some("Le Chat est dans le sac"), None)],
            degraded: false,
        };
        store(&state, &series, "fra", whole).await;
        assert_eq!(
            french(&state, &series.id).await,
            [((1, 2), some("Le Chat est dans le sac"), None)]
        );
        assert_eq!(recorded(&state, &series.id).await, Some(None), "fetched");
    }

    /// The work with its tagline, and TMDB's French for it.
    fn with_french_tagline() -> MediaItem {
        let mut item = item_with_translation();
        item.tagline = Some("A teacher and a student, in business.".into());
        item.translations[0].tagline = Some("Un professeur et un élève, en affaires.".into());
        item
    }

    #[test]
    fn a_translations_tagline_is_laid_over_the_work_as_its_title_is() {
        let mut item = with_french_tagline();
        overlay_item(&mut item, "fra");
        assert_eq!(
            item.tagline.as_deref(),
            Some("Un professeur et un élève, en affaires.")
        );

        // No tagline held in German: the stored one stands, as the title
        // does when a translation lacks one.
        let mut german = with_french_tagline();
        overlay_item(&mut german, "deu");
        assert_eq!(
            german.tagline.as_deref(),
            Some("A teacher and a student, in business.")
        );

        // Locked in every language: nothing is laid over it.
        let mut locked = with_french_tagline();
        locked.tagline = Some("Mine.".into());
        locked.locked_fields = vec!["item/tagline".into()];
        overlay_item(&mut locked, "fra");
        assert_eq!(locked.tagline.as_deref(), Some("Mine."));
    }

    #[test]
    fn a_tagline_written_for_one_language_outranks_its_translation_and_is_claimed() {
        let mut item = with_french_tagline();
        item.locked_texts = vec![fields::LockedText {
            scope: "item".into(),
            field: "tagline".into(),
            language: "fra".into(),
            value: Some("La version verrouillée".into()),
        }];
        // As asked in German leaves it: French's, counted and not claimed.
        item.locked_fields = vec!["item/tagline@fra".into()];

        overlay_item(&mut item, "fra");
        assert_eq!(item.tagline.as_deref(), Some("La version verrouillée"));

        // Laid from French for a reader in German: said locked, as a title
        // written for the language fallen back to is.
        claim(&mut item, "fra");
        assert_eq!(item.locked_fields, ["item/tagline"]);
    }

    #[test]
    fn a_language_holds_a_tagline_by_its_translation_or_by_what_was_written() {
        assert!(holds_tagline(&with_french_tagline(), "fra"));
        assert!(
            !holds_tagline(&with_french_tagline(), "deu"),
            "the German translation has none"
        );
        assert!(
            !holds_tagline(&item_with_translation(), "fra"),
            "French has a title and no tagline"
        );
        assert!(
            !holds_tagline(&with_french_tagline(), ""),
            "no language is none's"
        );

        let mut blank = with_french_tagline();
        blank.translations[0].tagline = Some("  ".into());
        assert!(!holds_tagline(&blank, "fra"), "a blank one is none");

        let mut written = item_with_translation();
        written.locked_texts = vec![fields::LockedText {
            scope: "item".into(),
            field: "tagline".into(),
            language: "jpn".into(),
            value: Some("先生と生徒".into()),
        }];
        assert!(
            holds_tagline(&written, "jpn"),
            "written, with no translation at all"
        );
    }
}
