//! TMDB → canonical model.
//!
//! This grew out of an earlier Skyhook stand-in's mapper, retargeted: it now
//! produces a canonical [`MediaItem`] rather than a Skyhook response, and it
//! handles movies as well as series. Rendering to Sonarr's or Radarr's wire
//! format happens later, in `api::compat`, from the canonical form.

use std::collections::BTreeMap;

use crate::{
    db::{new_id, now},
    domain::{
        AlternativeTitle, Company, CompanyCredit, CompanyRole, CountryRelease, CoverType, Credit,
        CreditType, Episode, EpisodeOrder, ExternalIds, Image, ImageDetails, Keyword, MediaItem,
        MediaKind, OrderKind, OrderRecord, PlacedEpisode, Rating, RatingValue, ReleaseKind, Season,
        Translation, Video, make_slug,
        person::{EpisodeCredit, PersonRef, PersonTranslation},
    },
    providers::{
        lang::{iso_639_1_to_3, iso_3166_2_to_3},
        tmdb::{image_url, models},
    },
};

/// Cast members kept per work when nothing says otherwise: where the
/// `tmdb.castLimit` setting starts. Sonarr shows a handful; the full list for
/// a long-running series runs to hundreds of rows with no consumer.
pub const DEFAULT_CAST: usize = 25;

/// The most `tmdb.castLimit` keeps: every one is a row, and a portrait to fetch.
pub const MAX_CAST: usize = 200;

/// Writers, and producers, kept of each: a film's crew names a dozen of
/// either, and a page shows a few.
const MAX_EACH: usize = 6;

/// Directors kept: a film has one or two, an anthology a few.
const MAX_DIRECTORS: usize = 3;

/// How much of TMDB's answer a work keeps: of its cast, of its crew, and of
/// its pictures of each kind — `tmdb.castLimit`, `tmdb.crewLimit` and
/// `tmdb.imageLimit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub cast: usize,
    /// Every department's together: none at 0.
    pub crew: usize,
    /// Posters, and backdrops; key art and logos three fifths of it,
    /// rounded up.
    pub images: usize,
}

impl Limits {
    /// As the settings say.
    pub fn of(state: &crate::state::AppState) -> Self {
        Self {
            cast: state.cast_limit(),
            crew: state.crew_limit(),
            images: state.image_limit(),
        }
    }

    /// How many key art and logos a work keeps: three fifths of its posters,
    /// rounded up — three at the five a work keeps by default.
    fn lesser_images(self) -> usize {
        (self.images * 3).div_ceil(5)
    }
}

impl From<usize> for Limits {
    /// A cast's limit alone: the crew and the pictures as the settings keep
    /// them by default.
    fn from(cast: usize) -> Self {
        Self {
            cast,
            crew: crate::state::DEFAULT_CREW,
            images: crate::state::DEFAULT_IMAGES,
        }
    }
}

/// Region preferred when a provider offers per-country data.
const PREFERRED_REGION: &str = "US";

// ─── series ──────────────────────────────────────────────────────────────────

/// A series, keeping as much of TMDB's answer as `limits` say.
pub fn tv_to_item(
    tv: &models::Tv,
    seasons: &[models::Season],
    limits: impl Into<Limits>,
) -> MediaItem {
    let limits = limits.into();
    let mut item = MediaItem::empty(MediaKind::Series);

    item.title = tv.name.clone();
    item.is_adult = tv.adult.unwrap_or(false);
    item.original_title = non_empty(tv.original_name.as_deref());
    item.overview = non_empty(tv.overview.as_deref());
    item.tagline = non_empty(tv.tagline.as_deref());
    item.homepage = non_empty(tv.homepage.as_deref());
    item.status =
        Some(series_status(tv.status.as_deref(), tv.first_air_date.as_deref()).to_string());
    item.original_language = tv.original_language.as_deref().map(iso_639_1_to_3);
    item.original_country = tv.origin_country.first().map(|c| iso_3166_2_to_3(c));
    item.first_aired = non_empty(tv.first_air_date.as_deref());
    item.last_aired = non_empty(tv.last_air_date.as_deref());
    item.year = year_of(tv.first_air_date.as_deref());
    item.runtime = tv
        .episode_run_time
        .first()
        .copied()
        .or_else(|| typical_runtime(seasons));
    item.network = tv.networks.first().map(|n| n.name.clone());
    item.studio = tv
        .production_companies
        .first()
        .map(|c| c.name.clone())
        .or_else(|| item.network.clone());
    item.production_companies = names_once(tv.production_companies.iter().map(|c| c.name.as_str()));
    // Where it was made, or else where it comes from: TMDB leaves the first
    // empty for many a series it knows the second of.
    item.production_countries = country_codes(
        tv.production_countries
            .iter()
            .map(|c| c.iso_3166_1.as_str()),
    );
    if item.production_countries.is_empty() {
        item.production_countries = country_codes(tv.origin_country.iter().map(String::as_str));
    }
    let (rating, rating_country) = content_rating(tv.content_ratings.as_ref());
    item.content_rating = rating;
    item.content_rating_country = rating_country;
    item.releases = tv
        .content_ratings
        .as_ref()
        .map(|r| ratings_by_country(&r.results))
        .unwrap_or_default();
    item.popularity = tv.popularity;
    item.genres = tv.genres.iter().map(|g| g.name.clone()).collect();
    item.keywords = tv
        .keywords
        .as_ref()
        .map(|k| k.results.iter().map(|n| n.name.clone()).collect())
        .unwrap_or_default();
    item.keyword_entities = keyword_entities(tv.keywords.as_ref().map(|k| &k.results[..]));
    item.trailer_youtube_id = tv.videos.as_ref().and_then(|v| youtube_trailer(&v.results));
    item.videos = videos(tv.videos.as_ref().map(|v| &v.results[..]));
    item.companies = companies(&tv.networks, &tv.production_companies);
    item.slug = make_slug(&item.title, item.year);

    item.external_ids = ExternalIds {
        tmdb: Some(tv.id),
        tvdb: tv.external_ids.as_ref().and_then(|e| e.tvdb_id),
        imdb: tv
            .external_ids
            .as_ref()
            .and_then(|e| e.imdb_id.as_deref())
            .and_then(crate::domain::ids::normalize_imdb_id),
        tvrage: tv.external_ids.as_ref().and_then(|e| e.tvrage_id),
        wikidata: wikidata(tv.external_ids.as_ref()),
        ..Default::default()
    };

    item.ratings = vote_rating(tv.vote_average, tv.vote_count);
    (item.images, item.image_details) = artwork(
        tv.poster_path.as_deref(),
        tv.backdrop_path.as_deref(),
        tv.images.as_ref(),
        limits,
        &useful_languages(tv.asked_in.as_deref(), tv.original_language.as_deref()),
    );
    let (cast_and_crew, mut known) = credits(tv.credits.as_ref(), &tv.created_by, limits);
    item.credits = cast_and_crew;
    item.people.episodes = episode_credits(seasons, limits, &mut known);
    item.people.by_credit = known;
    item.alternative_titles = tv
        .alternative_titles
        .as_ref()
        .map(|a| alt_titles(&a.results))
        .unwrap_or_default();

    item.seasons = tv
        .seasons
        .iter()
        .map(|s| Season {
            id: new_id(),
            season_number: s.season_number,
            title: non_empty(s.name.as_deref()),
            overview: non_empty(s.overview.as_deref()),
            air_date: non_empty(s.air_date.as_deref()),
            tmdb_id: s.id,
            tvdb_id: None,
            is_manual: false,
            images: s
                .poster_path
                .as_deref()
                .map(|p| {
                    vec![image(
                        CoverType::Poster,
                        &image_url(p),
                        Some(s.season_number),
                        0,
                    )]
                })
                .unwrap_or_default(),
            primary_images: Default::default(),
            translations: seasons
                .iter()
                .find(|season| season.season_number == s.season_number)
                .and_then(|season| season.translations.as_ref())
                .map(|t| season_translations(&t.translations))
                .unwrap_or_default(),
        })
        .collect();

    item.translations = tv
        .translations
        .as_ref()
        .map(|t| translations(&t.translations))
        .unwrap_or_default();

    item.episodes = episodes(seasons);
    item.updated_at = now();

    item
}

/// Map a search hit: enough to display and to resolve, without a second call.
pub fn tv_summary_to_item(summary: &models::TvSummary) -> MediaItem {
    let mut item = MediaItem::empty(MediaKind::Series);

    item.title = summary.name.clone();
    item.is_adult = summary.adult.unwrap_or(false);
    item.original_title = non_empty(summary.original_name.as_deref());
    item.overview = non_empty(summary.overview.as_deref());
    item.first_aired = non_empty(summary.first_air_date.as_deref());
    item.year = year_of(summary.first_air_date.as_deref());
    item.original_language = summary.original_language.as_deref().map(iso_639_1_to_3);
    item.original_country = summary.origin_country.first().map(|c| iso_3166_2_to_3(c));
    item.popularity = summary.popularity;
    // A search hit carries no status field; "continuing" is what Sonarr assumes
    // for anything it has not fetched in full.
    item.status = Some("continuing".to_string());
    item.slug = make_slug(&item.title, item.year);
    item.external_ids = ExternalIds {
        tmdb: Some(summary.id),
        ..Default::default()
    };
    item.ratings = vote_rating(summary.vote_average, summary.vote_count);
    (item.images, _) = artwork(
        summary.poster_path.as_deref(),
        summary.backdrop_path.as_deref(),
        None,
        Limits::from(DEFAULT_CAST),
        &[],
    );

    item
}

fn episodes(seasons: &[models::Season]) -> Vec<Episode> {
    let mut out = Vec::new();

    for season in seasons {
        for ep in &season.episodes {
            let air_date = non_empty(ep.air_date.as_deref());
            // TMDB gives a date with no time, so it says nothing about the
            // moment an episode aired — and says so, rather than inventing
            // midnight UTC. An invented time used to win the merge over the
            // real one Skyhook and TVmaze know, and Sonarr, which reads this
            // as a timestamp, saw every episode of a US evening show as aired
            // a day before it was. The midnight fallback happens on the way
            // out, only when no provider knew better: `wire::sonarr`.
            let air_date_utc = None;

            out.push(Episode {
                id: new_id(),
                season_number: ep.season_number,
                episode_number: ep.episode_number,
                absolute_episode_number: None,
                aired_after_season_number: None,
                aired_before_season_number: None,
                aired_before_episode_number: None,
                // Not TMDB's "Épisode 3" for one it has no name for: that
                // would be the title Sonarr names files after.
                title: ep.title().unwrap_or_default(),
                overview: non_empty(ep.overview.as_deref()),
                air_date,
                air_date_utc,
                runtime: ep.runtime,
                finale_type: finale_type(ep.episode_type.as_deref()),
                production_code: non_empty(ep.production_code.as_deref()),
                image: ep.still_path.as_deref().map(image_url),
                tvdb_id: None,
                tmdb_id: ep.id,
                rating: ep.vote_count.filter(|&c| c > 0).map(|votes| RatingValue {
                    value: ep.vote_average.unwrap_or(0.0),
                    votes,
                }),
                is_manual: false,
            });
        }
    }

    out
}

// ─── episode groups ──────────────────────────────────────────────────────────

/// The episode groups TMDB lists with a series, as orders still to be read:
/// each under `tmdb-` and its id, of the kind its type says, named as it is
/// on TMDB, with the count of episodes it says it holds. A group of a type
/// this server does not know is left out. `None` when the answer lists no
/// groups at all — one asked before they were — which is not the same as a
/// series with none.
pub fn episode_groups(raw: &serde_json::Value) -> Option<Vec<EpisodeOrder>> {
    let listed = raw.get("episode_groups")?;
    let groups: models::EpisodeGroups = serde_json::from_value(listed.clone()).ok()?;
    let at = now();
    Some(
        groups
            .results
            .into_iter()
            .filter_map(|group| {
                let kind = OrderKind::of_tmdb(group.group_type?)?;
                let id = group.id.trim().to_ascii_lowercase();
                let key = format!("{}{id}", crate::domain::orders::TMDB_GROUP);
                crate::domain::orders::is_key(&key).then(|| EpisodeOrder {
                    key,
                    kind,
                    source: crate::providers::names::TMDB.to_string(),
                    source_ref: Some(group.id.clone()),
                    label: non_empty(Some(&group.name))
                        .unwrap_or_else(|| format!("TMDB group {}", group.id)),
                    is_default: false,
                    is_frozen: false,
                    announced: group.episode_count,
                    updated_at: at.clone(),
                    episodes: Vec::new(),
                })
            })
            .collect(),
    )
}

/// An episode group's places: each of its groups a season, numbered by the
/// group's `order`, and each episode numbered in it from one by its own —
/// TMDB's record of it kept with it, and its TMDB id, which names the
/// episode the work holds where it holds one. A group of the absolute type
/// numbers its episodes straight through besides, the specials aside.
pub fn episode_group_places(group: &models::EpisodeGroup) -> Vec<PlacedEpisode> {
    let absolute = group.group_type == Some(2);
    let mut seasons: Vec<&models::GroupSeason> = group.groups.iter().collect();
    seasons.sort_by_key(|season| season.order.unwrap_or(i32::MAX));

    let mut places = Vec::new();
    let mut running = 0;
    for season in seasons {
        let Some(number) = season.order else { continue };
        let mut episodes: Vec<&models::GroupEpisode> = season.episodes.iter().collect();
        episodes.sort_by_key(|episode| episode.order.unwrap_or(i32::MAX));
        for (at, entry) in episodes.into_iter().enumerate() {
            let ep = &entry.episode;
            let place_number = entry
                .order
                .unwrap_or_else(|| i32::try_from(at).unwrap_or(i32::MAX))
                .saturating_add(1);
            if absolute && number > 0 {
                running += 1;
            }
            places.push(PlacedEpisode {
                id: new_id(),
                season_number: number,
                episode_number: place_number,
                absolute_number: (absolute && number > 0).then_some(running),
                episode_id: None,
                tvdb_id: None,
                tmdb_id: ep.id,
                record: Some(OrderRecord {
                    title: ep.title().unwrap_or_default(),
                    overview: non_empty(ep.overview.as_deref()),
                    aired: non_empty(ep.air_date.as_deref()),
                    runtime: ep.runtime.filter(|r| *r > 0),
                    image: ep.still_path.as_deref().map(image_url),
                    finale_type: finale_type(ep.episode_type.as_deref()),
                }),
            });
        }
    }
    places
}

// ─── movie ───────────────────────────────────────────────────────────────────

/// A film, keeping as much of TMDB's answer as `limits` say.
pub fn movie_to_item(movie: &models::Movie, limits: impl Into<Limits>) -> MediaItem {
    let limits = limits.into();
    let mut item = MediaItem::empty(MediaKind::Movie);

    item.title = movie.title.clone();
    item.is_adult = movie.adult.unwrap_or(false);
    item.original_title = non_empty(movie.original_title.as_deref());
    item.overview = non_empty(movie.overview.as_deref());
    item.tagline = non_empty(movie.tagline.as_deref());
    item.homepage = non_empty(movie.homepage.as_deref());
    item.original_language = movie.original_language.as_deref().map(iso_639_1_to_3);
    item.original_country = movie
        .production_countries
        .first()
        .map(|c| iso_3166_2_to_3(&c.iso_3166_1));
    item.runtime = movie.runtime;
    item.year = year_of(movie.release_date.as_deref());
    item.popularity = movie.popularity;
    item.studio = movie.production_companies.first().map(|c| c.name.clone());
    item.production_companies =
        names_once(movie.production_companies.iter().map(|c| c.name.as_str()));
    item.production_countries = country_codes(
        movie
            .production_countries
            .iter()
            .map(|c| c.iso_3166_1.as_str()),
    );
    item.genres = movie.genres.iter().map(|g| g.name.clone()).collect();
    item.keywords = movie
        .keywords
        .as_ref()
        .map(|k| k.keywords.iter().map(|n| n.name.clone()).collect())
        .unwrap_or_default();
    item.keyword_entities = keyword_entities(movie.keywords.as_ref().map(|k| &k.keywords[..]));
    item.trailer_youtube_id = movie
        .videos
        .as_ref()
        .and_then(|v| youtube_trailer(&v.results));
    item.videos = videos(movie.videos.as_ref().map(|v| &v.results[..]));
    item.companies = companies(&[], &movie.production_companies);
    item.collection_tmdb_id = movie.belongs_to_collection.as_ref().map(|c| c.id);
    item.slug = make_slug(&item.title, item.year);

    let releases = release_dates(movie);
    let in_cinemas = releases
        .in_cinemas
        .clone()
        .or_else(|| non_empty(movie.release_date.as_deref()));

    // Status depends on the whole release picture, so derive it before the
    // individual dates are moved onto the item.
    item.status =
        Some(movie_status(movie.status.as_deref(), in_cinemas.as_deref(), &releases).to_string());
    item.in_cinemas = in_cinemas;
    item.physical_release = releases.physical;
    item.digital_release = releases.digital;
    item.content_rating = releases.certification;
    item.content_rating_country = releases.certification_country;
    item.releases = movie
        .release_dates
        .as_ref()
        .map(|all| releases_by_country(&all.results))
        .unwrap_or_default();

    item.external_ids = ExternalIds {
        tmdb: Some(movie.id),
        imdb: movie
            .imdb_id
            .as_deref()
            .or_else(|| {
                movie
                    .external_ids
                    .as_ref()
                    .and_then(|e| e.imdb_id.as_deref())
            })
            .and_then(crate::domain::ids::normalize_imdb_id),
        tvdb: movie.external_ids.as_ref().and_then(|e| e.tvdb_id),
        wikidata: wikidata(movie.external_ids.as_ref()),
        ..Default::default()
    };

    item.ratings = vote_rating(movie.vote_average, movie.vote_count);
    (item.images, item.image_details) = artwork(
        movie.poster_path.as_deref(),
        movie.backdrop_path.as_deref(),
        movie.images.as_ref(),
        limits,
        &useful_languages(
            movie.asked_in.as_deref(),
            movie.original_language.as_deref(),
        ),
    );
    let (cast_and_crew, known) = credits(movie.credits.as_ref(), &[], limits);
    item.credits = cast_and_crew;
    item.people.by_credit = known;
    item.alternative_titles = movie
        .alternative_titles
        .as_ref()
        .map(|a| alt_titles(&a.titles))
        .unwrap_or_default();
    item.translations = movie
        .translations
        .as_ref()
        .map(|t| translations(&t.translations))
        .unwrap_or_default();

    item.updated_at = now();
    item
}

pub fn movie_summary_to_item(summary: &models::MovieSummary) -> MediaItem {
    let mut item = MediaItem::empty(MediaKind::Movie);

    item.title = summary.title.clone();
    item.is_adult = summary.adult.unwrap_or(false);
    item.original_title = non_empty(summary.original_title.as_deref());
    item.overview = non_empty(summary.overview.as_deref());
    item.in_cinemas = non_empty(summary.release_date.as_deref());
    item.year = year_of(summary.release_date.as_deref());
    item.original_language = summary.original_language.as_deref().map(iso_639_1_to_3);
    item.popularity = summary.popularity;
    item.status = Some(
        match item.in_cinemas.as_deref() {
            Some(date) if is_past(date) => "released",
            Some(_) => "announced",
            None => "tba",
        }
        .to_string(),
    );
    item.slug = make_slug(&item.title, item.year);
    item.external_ids = ExternalIds {
        tmdb: Some(summary.id),
        ..Default::default()
    };
    item.ratings = vote_rating(summary.vote_average, summary.vote_count);
    (item.images, _) = artwork(
        summary.poster_path.as_deref(),
        summary.backdrop_path.as_deref(),
        None,
        Limits::from(DEFAULT_CAST),
        &[],
    );

    item
}

/// A collection as the catalogue keeps it, from TMDB's record of it asked in
/// `asked_in` (ISO 639-1): its name and synopsis in that language, and in
/// every other its translations have them in — one region's a language, as
/// a work's — its pictures' addresses, and its films in TMDB's order, one
/// without a title left out.
pub fn collection(
    tmdb_id: i64,
    collection: &models::Collection,
    asked_in: &str,
) -> crate::domain::Collection {
    let parts = collection
        .parts
        .iter()
        .filter_map(|part| {
            let title =
                non_empty(part.title.as_deref()).or_else(|| non_empty(part.name.as_deref()))?;
            Some((part, title))
        })
        .enumerate()
        .map(|(at, (part, title))| crate::domain::CollectionPart {
            tmdb_id: part.id,
            title,
            original_title: non_empty(part.original_title.as_deref())
                .or_else(|| non_empty(part.original_name.as_deref())),
            overview: non_empty(part.overview.as_deref()),
            release_date: non_empty(part.release_date.as_deref()),
            original_language: non_empty(part.original_language.as_deref()),
            poster: non_empty(part.poster_path.as_deref()).map(|p| image_url(&p)),
            backdrop: non_empty(part.backdrop_path.as_deref()).map(|p| image_url(&p)),
            popularity: part.popularity,
            vote_average: part.vote_average,
            vote_count: part.vote_count,
            is_adult: part.adult.unwrap_or(false),
            sort_order: i32::try_from(at).unwrap_or(i32::MAX),
        })
        .collect();

    crate::domain::Collection {
        id: String::new(),
        tmdb_id,
        name: collection.name.trim().to_string(),
        overview: non_empty(collection.overview.as_deref()),
        poster: non_empty(collection.poster_path.as_deref()).map(|p| image_url(&p)),
        backdrop: non_empty(collection.backdrop_path.as_deref()).map(|p| image_url(&p)),
        language: non_empty(Some(asked_in)).map(|code| iso_639_1_to_3(&code)),
        translations: collection
            .translations
            .as_ref()
            .map(|t| translations(&t.translations))
            .unwrap_or_default(),
        parts,
        refreshed_at: now(),
    }
}

/// One of a collection's films as a list shows it, as TMDB's search would
/// have it: its title, its year, its pictures.
pub fn collection_part_to_item(part: &crate::domain::CollectionPart) -> MediaItem {
    let summary = models::MovieSummary {
        id: part.tmdb_id,
        title: part.title.clone(),
        original_title: part.original_title.clone(),
        overview: part.overview.clone(),
        release_date: part.release_date.clone(),
        original_language: part.original_language.clone(),
        vote_average: part.vote_average,
        vote_count: part.vote_count,
        popularity: part.popularity,
        poster_path: None,
        backdrop_path: None,
        adult: Some(part.is_adult),
    };
    let mut item = movie_summary_to_item(&summary);
    for (kind, url) in [
        (CoverType::Poster, &part.poster),
        (CoverType::Fanart, &part.backdrop),
    ] {
        if let Some(url) = url {
            item.images.push(image(kind, url, None, 0));
        }
    }
    item
}

#[derive(Default)]
struct Releases {
    in_cinemas: Option<String>,
    physical: Option<String>,
    digital: Option<String>,
    certification: Option<String>,
    /// ISO 3166-1 alpha-2, uppercase.
    certification_country: Option<String>,
}

/// Split TMDB's per-country release list into the dates Radarr tracks.
///
/// TMDB's type codes: 1 premiere, 2 limited theatrical, 3 theatrical,
/// 4 digital, 5 physical, 6 TV.
fn release_dates(movie: &models::Movie) -> Releases {
    let Some(all) = movie.release_dates.as_ref() else {
        return Releases::default();
    };

    // Prefer the US block, which is the most consistently populated, but accept
    // any country rather than returning nothing for a non-US release.
    let block = all
        .results
        .iter()
        .find(|r| r.iso_3166_1 == PREFERRED_REGION)
        .or_else(|| all.results.first());

    let Some(block) = block else {
        return Releases::default();
    };

    let mut out = Releases::default();

    for entry in &block.release_dates {
        let date = entry.release_date.as_deref().map(trim_to_date);

        // The earliest of each kind. TMDB lists a country's dates in no order
        // it promises, and files a re-release under the same type as the
        // original: taken as they came, the fiftieth-anniversary run made The
        // Godfather a 2022 film and a 2026 one had Fight Club not yet reach
        // cinemas — which Radarr reads as not yet available.
        let slot = match entry.release_type {
            Some(2 | 3) => Some(&mut out.in_cinemas),
            Some(4) => Some(&mut out.digital),
            Some(5) => Some(&mut out.physical),
            _ => None,
        };
        if let (Some(slot), Some(date)) = (slot, date)
            && slot
                .as_deref()
                .is_none_or(|current| date.as_str() < current)
        {
            *slot = Some(date);
        }

        if out.certification.is_none() {
            out.certification = non_empty(entry.certification.as_deref());
            if out.certification.is_some() {
                out.certification_country = Some(block.iso_3166_1.to_ascii_uppercase());
            }
        }
    }

    out
}

/// Every release TMDB lists, country by country, as it lists them: a
/// country's premieres, runs and copies, each with its day, its rating and
/// its note. A row with neither a day nor a rating says nothing, and one
/// given twice is kept once.
fn releases_by_country(blocks: &[models::ReleaseDates]) -> Vec<CountryRelease> {
    let mut out: Vec<CountryRelease> = Vec::new();

    for block in blocks {
        let Some(country) = country_code(&block.iso_3166_1) else {
            continue;
        };
        for entry in &block.release_dates {
            let release = CountryRelease {
                country: country.clone(),
                release_type: entry.release_type.and_then(ReleaseKind::from_tmdb),
                date: non_empty(entry.release_date.as_deref()).map(|d| trim_to_date(&d)),
                certification: non_empty(entry.certification.as_deref()),
                note: non_empty(entry.note.as_deref()),
                source: Some(crate::providers::names::TMDB.to_string()),
            };
            if (release.date.is_some() || release.certification.is_some())
                && !out.contains(&release)
            {
                out.push(release);
            }
        }
    }

    out
}

/// A series' ratings, one a country, as TMDB lists them.
fn ratings_by_country(ratings: &[models::ContentRating]) -> Vec<CountryRelease> {
    let mut out: Vec<CountryRelease> = Vec::new();

    for rating in ratings {
        let (Some(country), Some(certification)) = (
            country_code(&rating.iso_3166_1),
            non_empty(Some(&rating.rating)),
        ) else {
            continue;
        };
        if out.iter().any(|r| r.country == country) {
            continue;
        }
        out.push(CountryRelease {
            country,
            release_type: None,
            date: None,
            certification: Some(certification),
            note: None,
            source: Some(crate::providers::names::TMDB.to_string()),
        });
    }

    out
}

// ─── shared helpers ──────────────────────────────────────────────────────────

/// A country as TMDB codes it, ISO 3166-1 alpha-2, in upper case; nothing
/// for what is not one.
fn country_code(raw: &str) -> Option<String> {
    let code = raw.trim().to_ascii_uppercase();
    (code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase())).then_some(code)
}

/// Countries, each once, in the order given.
fn country_codes<'a>(codes: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for code in codes.into_iter().filter_map(country_code) {
        if !out.contains(&code) {
            out.push(code);
        }
    }
    out
}

/// Names, each once whatever its case, the blank ones left out.
fn names_once<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in names.into_iter().map(str::trim).filter(|n| !n.is_empty()) {
        if !out.iter().any(|kept| kept.eq_ignore_ascii_case(name)) {
            out.push(name.to_string());
        }
    }
    out
}

/// Wikidata's item for the work, as TMDB files it beside its own ids.
fn wikidata(ids: Option<&models::ExternalIds>) -> Option<String> {
    ids.and_then(|e| e.wikidata_id.as_deref())
        .and_then(crate::domain::ids::wikidata_item)
}

fn non_empty(s: Option<&str>) -> Option<String> {
    s.map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// The runtime to report for a series whose `episode_run_time` is empty.
///
/// TMDB has stopped populating that field for many shows — Breaking Bad returns
/// `[]` today — and Sonarr uses runtime when matching releases, so leaving it
/// unset degrades matching. The most common episode length is a better answer
/// than the mean: one feature-length finale should not drag the figure up.
///
/// Specials are excluded. They run to whatever length they like (a three-minute
/// webisode is still season 0) and would skew the count.
fn typical_runtime(seasons: &[models::Season]) -> Option<i32> {
    let mut counts: Vec<(i32, usize)> = Vec::new();

    let runtimes = seasons
        .iter()
        .flat_map(|s| s.episodes.iter())
        .filter(|e| e.season_number > 0)
        .filter_map(|e| e.runtime)
        .filter(|&r| r > 0);

    for runtime in runtimes {
        match counts.iter_mut().find(|(value, _)| *value == runtime) {
            Some((_, count)) => *count += 1,
            None => counts.push((runtime, 1)),
        }
    }

    // Ties go to the shorter runtime, which is the safer guess for a series that
    // mixes standard episodes with longer finales.
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(runtime, _)| runtime)
}

/// Leading `YYYY` of a date string.
fn year_of(date: Option<&str>) -> Option<i32> {
    date?.get(0..4)?.parse().ok()
}

/// TMDB dates in `release_dates` carry a time; Radarr wants the date only.
fn trim_to_date(s: &str) -> String {
    s.split('T').next().unwrap_or(s).to_string()
}

fn is_past(date: &str) -> bool {
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    trim_to_date(date) <= today
}

/// TMDB's series statuses mapped to Sonarr's vocabulary.
///
/// A series whose first episode is still to come is upcoming, whatever else
/// TMDB says of it: it calls one being shot "In Production", where TheTVDB —
/// and so Skyhook, and Sonarr — call it upcoming.
fn series_status(status: Option<&str>, first_aired: Option<&str>) -> &'static str {
    let first_aired = first_aired.map(str::trim).filter(|d| !d.is_empty());
    let yet_to_air = first_aired.is_some_and(|d| !is_past(d));
    match status {
        Some("Ended") | Some("Canceled") | Some("Cancelled") => "ended",
        Some("Planned") | Some("Pilot") => "upcoming",
        Some("In Production") if first_aired.is_none() || yet_to_air => "upcoming",
        _ if yet_to_air => "upcoming",
        // "Returning Series", "In Production" and anything unrecognised. Sonarr
        // treats an unknown status as still airing, which is the safe default:
        // it keeps searching for new episodes.
        _ => "continuing",
    }
}

/// Radarr's vocabulary: `tba`, `announced`, `inCinemas`, `released`.
fn movie_status(
    status: Option<&str>,
    in_cinemas: Option<&str>,
    releases: &Releases,
) -> &'static str {
    let home_release = releases.physical.is_some() || releases.digital.is_some();

    match status {
        Some("Released") if home_release => "released",
        Some("Released") => match in_cinemas {
            Some(date) if is_past(date) => "inCinemas",
            _ => "released",
        },
        Some("Post Production") | Some("In Production") | Some("Planned") => "announced",
        Some("Canceled") | Some("Cancelled") => "tba",
        _ => match in_cinemas {
            Some(date) if is_past(date) => "released",
            Some(_) => "announced",
            None => "tba",
        },
    }
}

fn finale_type(episode_type: Option<&str>) -> Option<String> {
    match episode_type {
        Some("finale") => Some("series".to_string()),
        Some("mid_season") => Some("midseason".to_string()),
        _ => None,
    }
}

/// The content rating, and the country it applies to.
///
/// The country matters: Radarr matches certifications against its configured
/// `CertificationCountry`, an ISO 3166-1 alpha-2 uppercase code. Labelling a
/// French rating as American would be worse than reporting none.
fn content_rating(
    ratings: Option<&models::Results<models::ContentRating>>,
) -> (Option<String>, Option<String>) {
    let Some(ratings) = ratings else {
        return (None, None);
    };

    ratings
        .results
        .iter()
        .find(|r| r.iso_3166_1 == PREFERRED_REGION && !r.rating.is_empty())
        .or_else(|| ratings.results.iter().find(|r| !r.rating.is_empty()))
        .map(|r| {
            (
                Some(r.rating.clone()),
                Some(r.iso_3166_1.to_ascii_uppercase()),
            )
        })
        .unwrap_or((None, None))
}

fn vote_rating(average: Option<f64>, votes: Option<i64>) -> Vec<Rating> {
    let votes = votes.unwrap_or(0);

    // A zero-vote average is 0.0, which would read as "rated 0/10" downstream.
    if votes == 0 {
        return Vec::new();
    }

    vec![Rating {
        source: "tmdb".to_string(),
        value: average,
        votes: Some(votes),
        rating_type: Some("user".to_string()),
    }]
}

fn image(cover_type: CoverType, url: &str, season_number: Option<i32>, sort_order: i32) -> Image {
    Image {
        id: new_id(),
        season_number,
        cover_type,
        url: url.to_string(),
        language: None,
        sort_order,
        source: Some(crate::providers::names::TMDB.to_string()),
        is_manual: false,
    }
}

/// The languages a work's pictures are kept in first, each kind's best of
/// each: the one the answer was asked in, English, none — a picture with no
/// text on it — and the work's own. ISO 639-1, as TMDB files its pictures;
/// none of the two a caller does not know.
fn useful_languages(asked: Option<&str>, original: Option<&str>) -> Vec<Option<String>> {
    let mut useful: Vec<Option<String>> = Vec::new();
    let code = |language: &str| {
        let code = language.trim().to_ascii_lowercase();
        (!code.is_empty()).then_some(code)
    };
    let languages = [
        asked.and_then(code).map(Some),
        Some(Some("en".to_string())),
        Some(None),
        original.and_then(code).map(Some),
    ];
    for language in languages.into_iter().flatten() {
        if !useful.contains(&language) {
            useful.push(language);
        }
    }
    useful
}

/// The language a picture of TMDB's carries text in, ISO 639-1; none for
/// one with none — and for TMDB's `xx`, which says the same.
fn picture_language(picture: &models::ImageRef) -> Option<String> {
    picture
        .iso_639_1
        .as_deref()
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| !l.is_empty() && l != "xx")
}

/// The pictures of one kind a work keeps, `limit` of them: the best of each
/// language in `useful`, in its order, then the rest as TMDB ranks them.
fn ranked<'a>(
    pictures: impl IntoIterator<Item = &'a models::ImageRef>,
    limit: usize,
    useful: &[Option<String>],
) -> Vec<&'a models::ImageRef> {
    let all: Vec<&models::ImageRef> = pictures.into_iter().collect();
    let mut kept: Vec<usize> = Vec::new();
    for language in useful {
        if kept.len() >= limit {
            break;
        }
        if let Some(at) = all
            .iter()
            .position(|picture| picture_language(picture) == *language)
            .filter(|at| !kept.contains(at))
        {
            kept.push(at);
        }
    }
    for at in 0..all.len() {
        if kept.len() >= limit {
            break;
        }
        if !kept.contains(&at) {
            kept.push(at);
        }
    }
    kept.into_iter().map(|at| all[at]).collect()
}

/// Primary poster and backdrop, then the pictures `images` lists: as many
/// posters and backdrops as `limits` say, three fifths as many key art and
/// logos, each kind's best of every language in `useful` first. A picture
/// keeps the language written on it, as the rest of the model writes one —
/// none for a picture with no text — and what TMDB says of it beyond its
/// address is kept beside, by its address.
///
/// The primary paths come first so `MediaItem::image` picks TMDB's own choice
/// rather than whichever alternate happens to sort first. A background is
/// best without text: textless ones lead those.
fn artwork(
    poster: Option<&str>,
    backdrop: Option<&str>,
    extra: Option<&models::Images>,
    limits: Limits,
    useful: &[Option<String>],
) -> (Vec<Image>, BTreeMap<String, ImageDetails>) {
    let mut out = Vec::new();
    let mut details: BTreeMap<String, ImageDetails> = BTreeMap::new();
    // One picture may be two kinds: a textless poster is key art as well.
    let mut seen: Vec<(CoverType, String)> = Vec::new();
    let listed = |path: &str| {
        extra.and_then(|images| {
            images
                .posters
                .iter()
                .chain(&images.backdrops)
                .chain(&images.logos)
                .find(|picture| picture.file_path == path)
        })
    };

    let mut push = |kind: CoverType, path: &str, order: i32| {
        let url = image_url(path);
        if seen.iter().any(|(k, u)| *k == kind && *u == url) {
            return;
        }
        seen.push((kind, url.clone()));
        let mut kept = image(kind, &url, None, order);
        if let Some(picture) = listed(path) {
            kept.language = picture_language(picture).as_deref().map(iso_639_1_to_3);
            let said = ImageDetails {
                width: picture.width,
                height: picture.height,
                vote_average: picture.vote_average,
                vote_count: picture.vote_count,
            };
            if !said.is_empty() {
                details.insert(url, said);
            }
        }
        out.push(kept);
    };

    if let Some(path) = poster {
        push(CoverType::Poster, path, 0);
    }
    if let Some(path) = backdrop {
        push(CoverType::Fanart, path, 0);
    }

    if let Some(images) = extra {
        let lesser = limits.lesser_images();
        for (order, p) in ranked(&images.posters, limits.images, useful)
            .into_iter()
            .enumerate()
        {
            push(CoverType::Poster, &p.file_path, order as i32 + 1);
        }
        // A poster TMDB files under no language has no title written on it:
        // key art, the picture alone, which a client shows where the title
        // is said beside it.
        for (order, p) in images
            .posters
            .iter()
            .filter(|p| picture_language(p).is_none())
            .take(lesser)
            .enumerate()
        {
            push(CoverType::Keyart, &p.file_path, order as i32);
        }
        let textless_first: Vec<Option<String>> = std::iter::once(None)
            .chain(useful.iter().filter(|l| l.is_some()).cloned())
            .collect();
        for (order, b) in ranked(&images.backdrops, limits.images, &textless_first)
            .into_iter()
            .enumerate()
        {
            push(CoverType::Fanart, &b.file_path, order as i32 + 1);
        }
        for (order, l) in ranked(&images.logos, lesser, useful)
            .into_iter()
            .enumerate()
        {
            push(CoverType::Clearlogo, &l.file_path, order as i32);
        }
    }

    (out, details)
}

/// What TMDB says of a credited person beyond the name, by the credit's id:
/// the name in their own script, their gender, how well known they are.
type Known = BTreeMap<String, PersonRef>;

/// What TMDB says of somebody it credits, where it says anything the credit
/// has no room for.
fn person_ref(
    name: &str,
    original_name: Option<&str>,
    gender: Option<i64>,
    popularity: Option<f64>,
) -> Option<PersonRef> {
    let known = PersonRef {
        original_name: original_name
            .and_then(crate::domain::person::in_own_script)
            .filter(|o| o != name.trim()),
        gender: gender
            .and_then(|g| u8::try_from(g).ok())
            .filter(|g| (1..=3).contains(g)),
        popularity: popularity.filter(|p| *p > 0.0),
        ..PersonRef::default()
    };
    (known != PersonRef::default()).then_some(known)
}

/// The cast and the crew, as many of each as `limits` say, with what TMDB
/// says of each person beyond the name.
fn credits(
    credits: Option<&models::Credits>,
    creators: &[models::Creator],
    limits: Limits,
) -> (Vec<Credit>, Known) {
    let mut known = Known::new();
    let mut out: Vec<Credit> = credits
        .map(|credits| {
            credits
                .cast
                .iter()
                .take(limits.cast.clamp(1, MAX_CAST))
                .enumerate()
                .map(|(i, member)| {
                    let credit = cast_credit(CreditType::Actor, member, i);
                    if let Some(person) = person_ref(
                        &member.name,
                        member.original_name.as_deref(),
                        member.gender,
                        member.popularity,
                    ) {
                        known.insert(credit.id.clone(), person);
                    }
                    credit
                })
                .collect()
        })
        .unwrap_or_default();

    out.extend(crew(
        credits.map_or(&[][..], |c| &c.crew),
        creators,
        &mut known,
        limits.crew,
        true,
    ));
    (out, known)
}

/// One of a cast, in its place: TMDB's order, else where it is listed.
fn cast_credit(kind: CreditType, member: &models::CastMember, at: usize) -> Credit {
    Credit {
        id: new_id(),
        credit_type: kind,
        person_name: member.name.clone(),
        character_name: non_empty(member.character.as_deref()),
        image: member.profile_path.as_deref().map(image_url),
        tmdb_person_id: member.id,
        credit_tmdb_id: member.credit_id.clone(),
        sort_order: member.order.unwrap_or(at as i32),
        is_manual: false,
        department: None,
        job: None,
    }
}

/// Who made the work behind the camera, `limit` of them at most: its
/// directors, whoever created a series, its writers, then its producers —
/// the kinds a credit has always had — then the rest of its crew, the most
/// telling jobs first: the music, the photography, the editing, then every
/// other job in the order TMDB lists them. Numbered on from one another, so
/// a page that lists the crew in its order lists them so.
///
/// Each person once a kind, and once a job besides in the rest of the crew,
/// with TMDB's department and job — and the job in `character_name` too,
/// `Screenplay` or `Novel`, where Radarr and the NFO have always read it.
/// Radarr shows a director and a writer; Sonarr ignores the crew entirely.
///
/// The rest of the crew comes without the portrait TMDB gives: the media
/// store keeps every credit's (`media.people`), and the crew's defaults keep
/// no more of them than before it was kept whole.
fn crew(
    members: &[models::CrewMember],
    creators: &[models::Creator],
    known: &mut Known,
    limit: usize,
    with_rest: bool,
) -> Vec<Credit> {
    struct Member<'a> {
        id: Option<i64>,
        credit_id: Option<&'a String>,
        name: &'a str,
        profile: Option<&'a str>,
        original_name: Option<&'a str>,
        gender: Option<i64>,
        popularity: Option<f64>,
    }

    let mut out: Vec<Credit> = Vec::new();
    let mut add = |kind: CreditType, department: &str, job: &str, member: Member<'_>| -> bool {
        let name = member.name.trim();
        let same = |c: &Credit| {
            c.credit_type == kind
                && (kind != CreditType::Crew || c.job.as_deref() == Some(job))
                && match (c.tmdb_person_id, member.id) {
                    (Some(a), Some(b)) => a == b,
                    _ => c.person_name == name,
                }
        };
        if out.len() >= limit || name.is_empty() || out.iter().any(same) {
            return false;
        }
        let credit = Credit {
            id: new_id(),
            credit_type: kind,
            person_name: name.to_string(),
            character_name: Some(job.to_string()),
            image: (kind != CreditType::Crew)
                .then_some(member.profile)
                .flatten()
                .map(image_url),
            tmdb_person_id: member.id,
            credit_tmdb_id: member.credit_id.cloned(),
            sort_order: i32::try_from(out.len()).unwrap_or(i32::MAX),
            is_manual: false,
            department: Some(department.to_string()),
            job: Some(job.to_string()),
        };
        if let Some(person) =
            person_ref(name, member.original_name, member.gender, member.popularity)
        {
            known.insert(credit.id.clone(), person);
        }
        out.push(credit);
        true
    };
    fn of(m: &models::CrewMember) -> Member<'_> {
        Member {
            id: m.id,
            credit_id: m.credit_id.as_ref(),
            name: &m.name,
            profile: m.profile_path.as_deref(),
            original_name: m.original_name.as_deref(),
            gender: m.gender,
            popularity: m.popularity,
        }
    }
    let job_of = |m: &models::CrewMember| non_empty(m.job.as_deref());
    let department_of = |m: &models::CrewMember, otherwise: &str| {
        non_empty(m.department.as_deref()).unwrap_or_else(|| otherwise.to_string())
    };

    for member in members
        .iter()
        .filter(|c| c.job.as_deref() == Some("Director"))
        .take(MAX_DIRECTORS)
    {
        add(
            CreditType::Director,
            &department_of(member, "Directing"),
            "Director",
            of(member),
        );
    }
    for creator in creators.iter().take(MAX_EACH) {
        add(
            CreditType::Writer,
            "Writing",
            "Creator",
            Member {
                id: creator.id,
                credit_id: creator.credit_id.as_ref(),
                name: &creator.name,
                profile: creator.profile_path.as_deref(),
                original_name: creator.original_name.as_deref(),
                gender: creator.gender,
                popularity: None,
            },
        );
    }
    // TMDB's writing department — a screenplay, a story, the novel — and
    // its producers proper, not the executive ones a series lists by the
    // dozen.
    let mut writers = 0;
    for member in members.iter().filter(|c| is_writing(c)) {
        if writers == MAX_EACH {
            break;
        }
        let job = job_of(member).unwrap_or_else(|| "Writer".to_string());
        if add(CreditType::Writer, "Writing", &job, of(member)) {
            writers += 1;
        }
    }
    let mut producers = 0;
    for member in members
        .iter()
        .filter(|c| c.job.as_deref() == Some("Producer"))
    {
        if producers == MAX_EACH {
            break;
        }
        if add(
            CreditType::Producer,
            &department_of(member, "Production"),
            "Producer",
            of(member),
        ) {
            producers += 1;
        }
    }

    // The rest, by how telling the job is; TMDB's order among equals. A
    // job of the kinds above is theirs, kept or not, and none of the rest.
    let mut rest: Vec<(u8, &models::CrewMember)> = members
        .iter()
        .filter(|_| with_rest)
        .filter(|m| !matches!(m.job.as_deref(), Some("Director" | "Producer")) && !is_writing(m))
        .filter_map(|m| Some((crew_rank(m.department.as_deref(), job_of(m)?.as_str()), m)))
        .collect();
    rest.sort_by_key(|(rank, _)| *rank);
    for (_, member) in rest {
        let Some(job) = job_of(member) else { continue };
        let department = department_of(member, "Crew");
        add(CreditType::Crew, &department, &job, of(member));
    }

    out
}

/// Whether a member of TMDB's crew is of its writing department: a writer,
/// whatever their job.
fn is_writing(member: &models::CrewMember) -> bool {
    member.department.as_deref() == Some("Writing")
}

/// How telling a job of the rest of the crew is, the most first: whoever
/// scored the work, shot it, cut it; then the rest of their departments;
/// then every other.
fn crew_rank(department: Option<&str>, job: &str) -> u8 {
    match (department, job) {
        (_, "Original Music Composer" | "Music" | "Composer" | "Main Title Theme Composer") => 0,
        (_, "Director of Photography") => 1,
        (_, "Editor") => 2,
        (Some("Sound"), _) => 3,
        (Some("Camera"), _) => 4,
        (Some("Editing"), _) => 5,
        _ => 6,
    }
}

/// Each episode's own credits, as the season documents carry them: its
/// guests, as many as the cast's limit in TMDB's order, then its director
/// and its writers, as many as the crew's. Each on the episode as TMDB
/// numbers it, with TMDB's id of the episode — which is how it finds its
/// place in the work's numbering when TheTVDB's is the work's — and what
/// TMDB says of each person.
///
/// Never a producer: a series' producers are credited on every episode, and
/// on the series already; nor the rest of an episode's crew.
fn episode_credits(
    seasons: &[models::Season],
    limits: Limits,
    known: &mut Known,
) -> Vec<EpisodeCredit> {
    let mut out = Vec::new();
    for season in seasons {
        for episode in &season.episodes {
            let place = |credit: Credit| EpisodeCredit {
                season_number: episode.season_number,
                episode_number: episode.episode_number,
                tmdb_episode_id: episode.id,
                credit,
            };
            let mut guests: Vec<&models::CastMember> = episode
                .guest_stars
                .iter()
                .filter(|g| !g.name.trim().is_empty())
                .collect();
            guests.sort_by_key(|g| g.order.unwrap_or(i32::MAX));
            for (at, member) in guests
                .into_iter()
                .take(limits.cast.clamp(1, MAX_CAST))
                .enumerate()
            {
                let credit = cast_credit(CreditType::Guest, member, at);
                if let Some(person) = person_ref(
                    &member.name,
                    member.original_name.as_deref(),
                    member.gender,
                    member.popularity,
                ) {
                    known.insert(credit.id.clone(), person);
                }
                out.push(place(credit));
            }
            for credit in crew(&episode.crew, &[], known, limits.crew, false) {
                if matches!(
                    credit.credit_type,
                    CreditType::Director | CreditType::Writer
                ) {
                    out.push(place(credit));
                } else {
                    known.remove(&credit.id);
                }
            }
        }
    }
    out
}

/// A series' networks and a work's production companies, as entities: each
/// by TMDB's id — which numbers networks and companies apart — with its
/// logo and its country, in the order TMDB lists them. One listed twice is
/// kept once.
fn companies(
    networks: &[models::CompanyRef],
    producers: &[models::CompanyRef],
) -> Vec<CompanyCredit> {
    let mut out: Vec<CompanyCredit> = Vec::new();
    for (role, listed) in [
        (CompanyRole::Network, networks),
        (CompanyRole::Production, producers),
    ] {
        let mut order = 0;
        for given in listed {
            let name = given.name.trim();
            if name.is_empty() {
                continue;
            }
            let company = Company {
                id: String::new(),
                kind: role.kind(),
                name: name.to_string(),
                tmdb_id: given.id,
                tvdb_id: None,
                logo: non_empty(given.logo_path.as_deref()).map(|path| image_url(&path)),
                country: given.origin_country.as_deref().and_then(country_code),
            };
            if out
                .iter()
                .any(|kept| kept.role == role && kept.company.is_same(&company))
            {
                continue;
            }
            out.push(CompanyCredit {
                company,
                role,
                sort_order: order,
                source: Some(crate::providers::names::TMDB.to_string()),
            });
            order += 1;
        }
    }
    out
}

/// TMDB's keywords, each by its id, in its order; one given twice once.
fn keyword_entities(keywords: Option<&[models::KeywordRef]>) -> Vec<Keyword> {
    let mut out: Vec<Keyword> = Vec::new();
    for given in keywords.unwrap_or_default() {
        let name = given.name.trim();
        if name.is_empty()
            || out.iter().any(|kept| match (kept.tmdb_id, given.id) {
                (Some(a), Some(b)) => a == b,
                _ => kept.name.eq_ignore_ascii_case(name),
            })
        {
            continue;
        }
        out.push(Keyword {
            id: String::new(),
            tmdb_id: given.id,
            name: name.to_string(),
        });
    }
    out
}

/// Every video TMDB lists, in its order: a site and a key each, one given
/// twice once. Its language as the rest of the model writes one.
fn videos(videos: Option<&[models::Video]>) -> Vec<Video> {
    let mut out: Vec<Video> = Vec::new();
    for given in videos.unwrap_or_default() {
        let (Some(site), Some(key)) = (
            non_empty(given.site.as_deref()),
            non_empty(given.key.as_deref()),
        ) else {
            continue;
        };
        if out.iter().any(|kept| kept.site == site && kept.key == key) {
            continue;
        }
        out.push(Video {
            id: String::new(),
            site,
            key,
            name: non_empty(given.name.as_deref()),
            video_type: non_empty(given.video_type.as_deref()),
            language: non_empty(given.iso_639_1.as_deref())
                .filter(|l| l != "xx")
                .map(|l| iso_639_1_to_3(&l)),
            country: given.iso_3166_1.as_deref().and_then(country_code),
            official: given.official.unwrap_or(false),
            published_at: non_empty(given.published_at.as_deref()),
            size: given.size.filter(|s| *s > 0),
            tmdb_id: non_empty(given.id.as_deref()),
            source: Some(crate::providers::names::TMDB.to_string()),
            sort_order: i32::try_from(out.len()).unwrap_or(i32::MAX),
        });
    }
    out
}

/// A season's title and synopsis in each language TMDB has them in, one
/// region's a language as a work's are ([`translations`]); never a tagline,
/// which a season has none of.
fn season_translations(entries: &[models::Translation]) -> Vec<Translation> {
    translations(entries)
        .into_iter()
        .filter_map(|mut translation| {
            translation.tagline = None;
            (translation.title.is_some() || translation.overview.is_some()).then_some(translation)
        })
        .collect()
}

fn alt_titles(titles: &[models::AltTitle]) -> Vec<AlternativeTitle> {
    let mut seen: Vec<String> = Vec::new();

    titles
        .iter()
        .filter_map(|t| {
            let title = non_empty(Some(&t.title))?;
            if seen.contains(&title) {
                return None;
            }
            seen.push(title.clone());

            Some(AlternativeTitle {
                id: new_id(),
                title,
                title_type: non_empty(t.title_type.as_deref()),
                language: t.iso_3166_1.as_deref().map(iso_3166_2_to_3),
                is_manual: false,
            })
        })
        .collect()
}

/// One translation per language, from the region that language is at home in.
///
/// TMDB publishes a translation per language *and region* — French for France
/// and French for Québec are two entries — while a translation is stored, and
/// asked for, by language alone. Every variant used to be kept, so which one a
/// French reader saw depended on the order TMDB listed them in, and Québec
/// sorts first: *Pulp Fiction* became *Fiction pulpeuse*, *Inception* became
/// *Origine*, for readers in France. The home region wins now; a language with
/// no entry from its home region keeps the first it has.
fn translations(entries: &[models::Translation]) -> Vec<Translation> {
    let mut chosen: Vec<(Translation, bool)> = Vec::new();

    for t in entries {
        let Some(code) = t.iso_639_1.as_deref() else {
            continue;
        };
        let Some(data) = t.data.as_ref() else {
            continue;
        };

        let title = non_empty(data.title.as_deref().or(data.name.as_deref()));
        let overview = non_empty(data.overview.as_deref());
        let tagline = non_empty(data.tagline.as_deref());

        // A translation with none of the three is noise.
        if title.is_none() && overview.is_none() && tagline.is_none() {
            continue;
        }

        let language = iso_639_1_to_3(code);
        let at_home = t
            .iso_3166_1
            .as_deref()
            .is_some_and(|region| region.eq_ignore_ascii_case(home_region(code)));
        let candidate = Translation {
            language,
            title,
            overview,
            tagline,
            is_manual: false,
        };

        match chosen
            .iter_mut()
            .find(|(kept, _)| kept.language == candidate.language)
        {
            Some(slot) if at_home && !slot.1 => *slot = (candidate, true),
            Some(_) => {}
            None => chosen.push((candidate, at_home)),
        }
    }

    chosen
        .into_iter()
        .map(|(translation, _)| translation)
        .collect()
}

/// Somebody's name and biography in each language TMDB's record of them
/// has them in — its `translations`, appended to the record — one region's
/// a language, from its home region where TMDB has one, as a work's are
/// ([`translations`]). A language with neither is left out.
pub fn person_translations(raw: &serde_json::Value) -> Vec<PersonTranslation> {
    let Some(entries) = raw
        .pointer("/translations/translations")
        .and_then(|t| serde_json::from_value::<Vec<models::Translation>>(t.clone()).ok())
    else {
        return Vec::new();
    };

    let mut chosen: Vec<(PersonTranslation, bool)> = Vec::new();
    for t in &entries {
        let (Some(code), Some(data)) = (t.iso_639_1.as_deref(), t.data.as_ref()) else {
            continue;
        };
        let name = non_empty(data.name.as_deref());
        let biography = non_empty(data.biography.as_deref());
        if name.is_none() && biography.is_none() {
            continue;
        }
        let at_home = t
            .iso_3166_1
            .as_deref()
            .is_some_and(|region| region.eq_ignore_ascii_case(home_region(code)));
        let candidate = PersonTranslation {
            language: iso_639_1_to_3(code),
            name,
            biography,
        };
        match chosen
            .iter_mut()
            .find(|(kept, _)| kept.language == candidate.language)
        {
            Some(slot) if at_home && !slot.1 => *slot = (candidate, true),
            Some(_) => {}
            None => chosen.push((candidate, at_home)),
        }
    }
    chosen
        .into_iter()
        .map(|(translation, _)| translation)
        .collect()
}

/// Where a language is spoken by default, for choosing among TMDB's regional
/// variants of it. Mostly the language's own code in capitals; the table holds
/// the ones where that is wrong or ambiguous.
fn home_region(language: &str) -> &'static str {
    match language.to_ascii_lowercase().as_str() {
        "en" => "US",
        "pt" => "BR",
        "ja" => "JP",
        "ko" => "KR",
        "zh" => "CN",
        "sv" => "SE",
        "da" => "DK",
        "cs" => "CZ",
        "el" => "GR",
        "he" => "IL",
        "uk" => "UA",
        "ar" => "SA",
        "hi" => "IN",
        "vi" => "VN",
        "sr" => "RS",
        "et" => "EE",
        "sl" => "SI",
        "nb" | "no" => "NO",
        "fa" => "IR",
        "ms" => "MY",
        "ca" => "ES",
        "fr" => "FR",
        "de" => "DE",
        "es" => "ES",
        "it" => "IT",
        "nl" => "NL",
        "pl" => "PL",
        "ru" => "RU",
        "tr" => "TR",
        "fi" => "FI",
        "hu" => "HU",
        "ro" => "RO",
        "bg" => "BG",
        _ => "",
    }
}

/// The best YouTube trailer key, preferring an official one.
fn youtube_trailer(videos: &[models::Video]) -> Option<String> {
    let is_youtube_trailer = |v: &&models::Video| {
        v.site.as_deref() == Some("YouTube")
            && v.video_type.as_deref() == Some("Trailer")
            && v.key.is_some()
    };

    videos
        .iter()
        .filter(is_youtube_trailer)
        .find(|v| v.official == Some(true))
        .or_else(|| videos.iter().find(is_youtube_trailer))
        .and_then(|v| v.key.clone())
}

#[cfg(test)]
mod tests {
    fn translation(language: &str, region: &str, title: &str) -> models::Translation {
        serde_json::from_value(serde_json::json!({
            "iso_639_1": language,
            "iso_3166_1": region,
            "data": { "title": title }
        }))
        .expect("a translation")
    }

    #[test]
    fn a_language_is_read_in_its_home_region() {
        // TMDB lists Québec before France. Stored by language alone, whichever
        // came first won — and a reader in France got "Fiction pulpeuse".
        let kept = translations(&[
            translation("fr", "CA", "Fiction pulpeuse"),
            translation("fr", "FR", "Pulp Fiction"),
            translation("pt", "PT", "Pulp Fiction: Tempo de Violência"),
            translation("pt", "BR", "Pulp Fiction: Tempo de Violência (BR)"),
        ]);

        let title = |language: &str| {
            kept.iter()
                .find(|t| t.language == language)
                .and_then(|t| t.title.as_deref())
                .map(str::to_string)
        };

        assert_eq!(kept.len(), 2, "one per language");
        assert_eq!(title("fra").as_deref(), Some("Pulp Fiction"));
        assert_eq!(
            title("por").as_deref(),
            Some("Pulp Fiction: Tempo de Violência (BR)")
        );
    }

    #[test]
    fn a_language_with_no_home_entry_keeps_the_first_it_has() {
        let kept = translations(&[
            translation("fr", "CA", "Fiction pulpeuse"),
            translation("fr", "BE", "Pulp Fiction (BE)"),
        ]);

        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].title.as_deref(), Some("Fiction pulpeuse"));
    }

    #[test]
    fn a_translations_tagline_is_kept_beside_its_title() {
        let with_tagline = |language: &str, title: Option<&str>, tagline: &str| {
            serde_json::from_value::<models::Translation>(serde_json::json!({
                "iso_639_1": language,
                "iso_3166_1": language.to_uppercase(),
                "data": { "title": title, "tagline": tagline }
            }))
            .expect("a translation")
        };
        let kept = translations(&[
            with_tagline("fr", Some("Premier Contact"), "Pourquoi sont-ils ici ?"),
            // A tagline alone is still a translation; nothing at all is not.
            with_tagline("de", None, "Warum sind sie hier?"),
            with_tagline("it", None, ""),
        ]);

        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].language, "fra");
        assert_eq!(kept[0].tagline.as_deref(), Some("Pourquoi sont-ils ici ?"));
        assert_eq!(kept[1].language, "deu");
        assert_eq!(kept[1].title, None);
        assert_eq!(kept[1].tagline.as_deref(), Some("Warum sind sie hier?"));
    }

    use super::*;

    #[test]
    fn series_statuses_map_to_sonarrs_vocabulary() {
        let aired = Some("2008-01-20");
        assert_eq!(series_status(Some("Returning Series"), aired), "continuing");
        assert_eq!(series_status(Some("Ended"), aired), "ended");
        assert_eq!(series_status(Some("Canceled"), aired), "ended");
        assert_eq!(series_status(Some("Planned"), None), "upcoming");
        // Unknown means "keep looking for episodes", which is the safe default.
        assert_eq!(series_status(Some("Something New"), aired), "continuing");
        assert_eq!(series_status(None, None), "continuing");
        assert_eq!(series_status(Some("Returning Series"), None), "continuing");
    }

    #[test]
    fn a_series_yet_to_air_is_upcoming_as_on_skyhook() {
        // HBO's Harry Potter, a year before its first episode: TMDB says
        // "In Production", TheTVDB and Skyhook say upcoming.
        let later = Some("2999-12-25");
        assert_eq!(series_status(Some("In Production"), later), "upcoming");
        assert_eq!(series_status(Some("In Production"), None), "upcoming");
        assert_eq!(series_status(Some("Returning Series"), later), "upcoming");
        // Shooting a new season of one that has aired: still on.
        assert_eq!(
            series_status(Some("In Production"), Some("2019-06-16")),
            "continuing"
        );
        assert_eq!(series_status(Some("Ended"), later), "ended");
    }

    #[test]
    fn a_movie_with_a_home_release_is_released() {
        let releases = Releases {
            digital: Some("2020-01-01".into()),
            ..Default::default()
        };
        assert_eq!(
            movie_status(Some("Released"), Some("2019-06-01"), &releases),
            "released"
        );
    }

    #[test]
    fn a_movie_only_in_theatres_says_so() {
        let releases = Releases::default();
        assert_eq!(
            movie_status(Some("Released"), Some("2019-06-01"), &releases),
            "inCinemas"
        );
    }

    #[test]
    fn an_unreleased_movie_is_announced_or_tba() {
        let releases = Releases::default();
        assert_eq!(
            movie_status(Some("Post Production"), None, &releases),
            "announced"
        );
        assert_eq!(
            movie_status(None, Some("2999-01-01"), &releases),
            "announced"
        );
        assert_eq!(movie_status(None, None, &releases), "tba");
    }

    #[test]
    fn years_come_from_the_date_prefix() {
        assert_eq!(year_of(Some("2008-01-20")), Some(2008));
        assert_eq!(year_of(Some("")), None);
        assert_eq!(year_of(Some("not-a-date")), None);
        assert_eq!(year_of(None), None);
    }

    #[test]
    fn an_unvoted_title_gets_no_rating_rather_than_a_zero() {
        assert!(vote_rating(Some(0.0), Some(0)).is_empty());
        assert!(vote_rating(None, None).is_empty());

        let rated = vote_rating(Some(8.3), Some(120));
        assert_eq!(rated.len(), 1);
        assert_eq!(rated[0].value, Some(8.3));
        assert_eq!(rated[0].votes, Some(120));
    }

    #[test]
    fn artwork_keeps_the_primary_images_first_and_deduplicates() {
        let extra = models::Images {
            posters: vec![models::ImageRef {
                // Same path as the primary poster: must not appear twice.
                file_path: "/p.jpg".into(),
                iso_639_1: None,
                vote_average: None,
                vote_count: None,
                width: None,
                height: None,
            }],
            backdrops: vec![],
            logos: vec![],
        };

        let (images, _) = artwork(
            Some("/p.jpg"),
            Some("/b.jpg"),
            Some(&extra),
            Limits::from(DEFAULT_CAST),
            &useful_languages(Some("en"), None),
        );

        // The textless poster is key art too, once.
        let kinds: Vec<CoverType> = images.iter().map(|i| i.cover_type).collect();
        assert_eq!(
            kinds,
            [CoverType::Poster, CoverType::Fanart, CoverType::Keyart]
        );
        assert_eq!(images[0].sort_order, 0);
        assert_eq!(images[2].url, images[0].url);
    }

    #[test]
    fn a_poster_filed_under_no_language_is_key_art_and_one_with_text_is_not() {
        let poster = |path: &str, language: Option<&str>| models::ImageRef {
            file_path: path.into(),
            iso_639_1: language.map(str::to_string),
            vote_average: None,
            vote_count: None,
            width: None,
            height: None,
        };
        let extra = models::Images {
            posters: vec![
                poster("/fr.jpg", Some("fr")),
                poster("/bare-1.jpg", None),
                poster("/bare-2.jpg", None),
                poster("/bare-3.jpg", None),
                poster("/bare-4.jpg", None),
            ],
            backdrops: vec![],
            logos: vec![],
        };

        let (images, _) = artwork(
            Some("/fr.jpg"),
            None,
            Some(&extra),
            Limits::from(DEFAULT_CAST),
            &useful_languages(Some("fr"), None),
        );
        let keyart: Vec<(&str, i32)> = images
            .iter()
            .filter(|i| i.cover_type == CoverType::Keyart)
            .map(|i| (i.url.rsplit('/').next().unwrap_or(""), i.sort_order))
            .collect();
        assert_eq!(
            keyart,
            [("bare-1.jpg", 0), ("bare-2.jpg", 1), ("bare-3.jpg", 2)]
        );
    }

    #[test]
    fn an_official_trailer_wins_over_a_fan_upload() {
        let videos = vec![
            models::Video {
                key: Some("fan".into()),
                site: Some("YouTube".into()),
                video_type: Some("Trailer".into()),
                official: Some(false),
                size: None,
                id: None,
                name: None,
                iso_639_1: None,
                iso_3166_1: None,
                published_at: None,
            },
            models::Video {
                key: Some("official".into()),
                site: Some("YouTube".into()),
                video_type: Some("Trailer".into()),
                official: Some(true),
                size: None,
                id: None,
                name: None,
                iso_639_1: None,
                iso_3166_1: None,
                published_at: None,
            },
        ];

        assert_eq!(youtube_trailer(&videos).as_deref(), Some("official"));
    }

    #[test]
    fn non_youtube_videos_are_ignored() {
        let videos = vec![models::Video {
            key: Some("x".into()),
            site: Some("Vimeo".into()),
            video_type: Some("Trailer".into()),
            official: Some(true),
            size: None,
            id: None,
            name: None,
            iso_639_1: None,
            iso_3166_1: None,
            published_at: None,
        }];

        assert_eq!(youtube_trailer(&videos), None);
    }

    fn ep(season: i32, number: i32, runtime: Option<i32>) -> models::Episode {
        models::Episode {
            id: None,
            season_number: season,
            episode_number: number,
            name: None,
            overview: None,
            air_date: None,
            runtime,
            still_path: None,
            vote_average: None,
            vote_count: None,
            episode_type: None,
            production_code: None,
            guest_stars: Vec::new(),
            crew: Vec::new(),
        }
    }

    fn season_of(episodes: Vec<models::Episode>) -> models::Season {
        models::Season {
            season_number: 1,
            episodes,
            translations: None,
        }
    }

    #[test]
    fn runtime_falls_back_to_the_most_common_episode_length() {
        // TMDB returns an empty episode_run_time for many shows now, so this is
        // the only source of a runtime for them.
        let seasons = vec![season_of(vec![
            ep(1, 1, Some(47)),
            ep(1, 2, Some(47)),
            ep(1, 3, Some(45)),
            ep(1, 4, Some(75)), // a long finale must not win
        ])];

        assert_eq!(typical_runtime(&seasons), Some(47));
    }

    #[test]
    fn specials_do_not_skew_the_runtime() {
        // A three-minute webisode is still season 0.
        let seasons = vec![
            models::Season {
                season_number: 0,
                episodes: vec![ep(0, 1, Some(3)), ep(0, 2, Some(3)), ep(0, 3, Some(3))],
                translations: None,
            },
            season_of(vec![ep(1, 1, Some(52)), ep(1, 2, Some(52))]),
        ];

        assert_eq!(typical_runtime(&seasons), Some(52));
    }

    #[test]
    fn a_tie_picks_the_shorter_runtime() {
        let seasons = vec![season_of(vec![ep(1, 1, Some(60)), ep(1, 2, Some(30))])];
        assert_eq!(typical_runtime(&seasons), Some(30));
    }

    #[test]
    fn no_usable_episode_runtime_yields_nothing() {
        assert_eq!(typical_runtime(&[]), None);
        assert_eq!(
            typical_runtime(&[season_of(vec![ep(1, 1, None), ep(1, 2, Some(0))])]),
            None
        );
    }

    #[test]
    fn an_explicit_episode_run_time_still_wins() {
        // The fixture declares [45, 47]; the episodes say 58 and 48.
        let item = super::tv_to_item(
            &serde_json::from_str(include_str!("fixtures/tv.json")).unwrap(),
            &[serde_json::from_str(include_str!("fixtures/season.json")).unwrap()],
            DEFAULT_CAST,
        );
        assert_eq!(item.runtime, Some(45));
    }

    #[test]
    fn the_groups_tmdb_lists_are_orders_still_to_be_read() {
        let raw = serde_json::json!({ "episode_groups": { "results": [
            { "id": "66bd170e3990ba12fee9990d", "name": "Superfan Order", "type": 4, "episode_count": 186, "group_count": 9 },
            { "id": "6054b076fab3fa003d4f10d7", "name": "Blu-ray Order", "type": 3, "episode_count": 281 },
            // A type this server does not know is left out.
            { "id": "abc", "name": "Mystery", "type": 9, "episode_count": 3 }
        ] } });
        let groups = episode_groups(&raw).expect("listed");
        let read: Vec<(&str, OrderKind, &str, Option<i32>)> = groups
            .iter()
            .map(|g| (g.key.as_str(), g.kind, g.label.as_str(), g.announced))
            .collect();
        assert_eq!(
            read,
            [
                (
                    "tmdb-66bd170e3990ba12fee9990d",
                    OrderKind::Digital,
                    "Superfan Order",
                    Some(186)
                ),
                (
                    "tmdb-6054b076fab3fa003d4f10d7",
                    OrderKind::Dvd,
                    "Blu-ray Order",
                    Some(281)
                ),
            ]
        );
        assert!(
            groups
                .iter()
                .all(|g| g.source == "tmdb" && g.episodes.is_empty())
        );
        assert_eq!(
            groups[0].source_ref.as_deref(),
            Some("66bd170e3990ba12fee9990d")
        );
        // A series asked for before groups were: nothing said, not none.
        assert!(episode_groups(&serde_json::json!({ "id": 2316 })).is_none());
        assert_eq!(
            episode_groups(&serde_json::json!({ "episode_groups": { "results": [] } })),
            Some(Vec::new())
        );
    }

    #[test]
    fn a_groups_seasons_are_its_groups_and_its_episodes_numbered_from_one() {
        let group: models::EpisodeGroup = serde_json::from_value(serde_json::json!({
            "id": "g", "type": 2,
            "groups": [
                { "id": "s2", "name": "Season 2", "order": 2, "locked": false, "episodes": [
                    { "id": 21, "season_number": 2, "episode_number": 1, "order": 0, "name": "Two", "air_date": "2006-09-21", "runtime": 22 }
                ] },
                { "id": "s1", "name": "Season 1", "order": 1, "locked": false, "episodes": [
                    { "id": 12, "season_number": 1, "episode_number": 2, "order": 1, "name": "Diversity Day", "still_path": "/d.jpg", "episode_type": "finale" },
                    { "id": 11, "season_number": 1, "episode_number": 1, "order": 0, "name": "Pilot", "overview": "It begins." }
                ] },
                { "id": "s0", "name": "Specials", "order": 0, "episodes": [
                    { "id": 1, "season_number": 0, "episode_number": 1, "order": 0, "name": "Episode 1" }
                ] }
            ]
        }))
        .expect("a group");
        let places = episode_group_places(&group);
        /// A place: its season, number and absolute number, its episode's
        /// TMDB id and its title.
        type Read<'a> = (i32, i32, Option<i32>, Option<i64>, &'a str);
        let read: Vec<Read<'_>> = places
            .iter()
            .map(|p| {
                (
                    p.season_number,
                    p.episode_number,
                    p.absolute_number,
                    p.tmdb_id,
                    p.record.as_ref().map_or("", |r| r.title.as_str()),
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                // TMDB's stand-in for a name it has none for is no title.
                (0, 1, None, Some(1), ""),
                (1, 1, Some(1), Some(11), "Pilot"),
                (1, 2, Some(2), Some(12), "Diversity Day"),
                (2, 1, Some(3), Some(21), "Two"),
            ]
        );
        let diversity = places[2].record.as_ref().unwrap();
        assert_eq!(
            diversity.image.as_deref(),
            Some("https://image.tmdb.org/t/p/original/d.jpg")
        );
        assert_eq!(diversity.finale_type.as_deref(), Some("series"));
        assert_eq!(
            places[3].record.as_ref().unwrap().aired.as_deref(),
            Some("2006-09-21")
        );
    }

    #[test]
    fn dates_are_trimmed_to_their_day() {
        assert_eq!(trim_to_date("2020-05-01T00:00:00.000Z"), "2020-05-01");
        assert_eq!(trim_to_date("2020-05-01"), "2020-05-01");
    }
}

// ─── against real-shaped TMDB documents ──────────────────────────────────────
//
// These fixtures are trimmed copies of what TMDB actually returns, kept whole
// enough to exercise the awkward parts: an empty episode, a non-US release
// block, a translation with nothing in it. They are what stands in for calling
// the live API in CI.

#[cfg(test)]
mod fixtures {
    use super::*;
    use crate::{
        domain::{CoverType, CreditType, MediaKind},
        wire::{radarr, sonarr},
    };

    fn tv() -> models::Tv {
        serde_json::from_str(include_str!("fixtures/tv.json")).expect("tv fixture")
    }

    fn season() -> models::Season {
        serde_json::from_str(include_str!("fixtures/season.json")).expect("season fixture")
    }

    fn movie() -> models::Movie {
        serde_json::from_str(include_str!("fixtures/movie.json")).expect("movie fixture")
    }

    #[test]
    fn a_series_document_maps_to_the_canonical_model() {
        let item = tv_to_item(&tv(), &[season()], DEFAULT_CAST);

        assert_eq!(item.kind, MediaKind::Series);
        assert_eq!(item.title, "Breaking Bad");
        assert_eq!(item.slug, "breaking-bad-2008");
        assert_eq!(item.year, Some(2008));
        assert_eq!(item.status.as_deref(), Some("ended"));
        // The first entry of episode_run_time, not the last.
        assert_eq!(item.runtime, Some(45));
        assert_eq!(item.network.as_deref(), Some("AMC"));
        assert_eq!(item.original_language.as_deref(), Some("eng"));
        assert_eq!(item.original_country.as_deref(), Some("usa"));
        assert_eq!(item.genres, vec!["Drama", "Crime"]);
        assert_eq!(item.keywords, vec!["new mexico", "drug dealer"]);
        assert_eq!(item.trailer_youtube_id.as_deref(), Some("HhesaQXLuRY"));
    }

    #[test]
    fn external_ids_are_lifted_out_of_the_appended_block() {
        let item = tv_to_item(&tv(), &[], DEFAULT_CAST);

        assert_eq!(item.external_ids.tmdb, Some(1396));
        assert_eq!(item.external_ids.tvdb, Some(81189));
        assert_eq!(item.external_ids.imdb.as_deref(), Some("tt0903747"));
        assert_eq!(item.external_ids.tvrage, Some(18164));
    }

    #[test]
    fn the_us_content_rating_is_preferred() {
        // The fixture lists GB first; US is what Sonarr expects to see.
        assert_eq!(
            tv_to_item(&tv(), &[], DEFAULT_CAST)
                .content_rating
                .as_deref(),
            Some("TV-MA")
        );
    }

    #[test]
    fn episodes_carry_dates_titles_and_ratings() {
        let item = tv_to_item(&tv(), &[season()], DEFAULT_CAST);
        assert_eq!(item.episodes.len(), 3);

        let first = &item.episodes[0];
        assert_eq!(first.title, "Pilot");
        assert_eq!(first.season_number, 1);
        assert_eq!(first.air_date.as_deref(), Some("2008-01-20"));
        // A date, and no pretence of knowing the time: see `episode` above.
        assert_eq!(first.air_date.as_deref(), Some("2008-01-20"));
        assert_eq!(first.air_date_utc, None);
        assert_eq!(first.runtime, Some(58));
        assert_eq!(first.rating.map(|r| r.votes), Some(260));
        assert!(
            first
                .image
                .as_deref()
                .unwrap()
                .starts_with("https://image.tmdb.org")
        );
    }

    #[test]
    fn an_unaired_episode_keeps_its_place_without_inventing_data() {
        // TMDB lists announced episodes with empty strings and zero votes.
        let item = tv_to_item(&tv(), &[season()], DEFAULT_CAST);
        let third = &item.episodes[2];

        assert_eq!(third.episode_number, 3);
        assert_eq!(third.title, "");
        assert_eq!(third.air_date, None);
        assert_eq!(third.overview, None);
        assert!(
            third.rating.is_none(),
            "zero votes must not become a rating of 0"
        );
    }

    #[test]
    fn seasons_carry_their_own_poster() {
        let item = tv_to_item(&tv(), &[], DEFAULT_CAST);
        assert_eq!(item.seasons.len(), 2);

        let specials = &item.seasons[0];
        assert_eq!(specials.season_number, 0);
        assert_eq!(specials.images.len(), 1);
        assert_eq!(specials.images[0].season_number, Some(0));
        assert_eq!(specials.images[0].cover_type, CoverType::Poster);
    }

    #[test]
    fn cast_and_directors_are_separated() {
        let item = tv_to_item(&tv(), &[], DEFAULT_CAST);

        let actors: Vec<_> = item
            .credits
            .iter()
            .filter(|c| c.credit_type == CreditType::Actor)
            .collect();
        assert_eq!(actors.len(), 2);
        assert_eq!(actors[0].person_name, "Bryan Cranston");
        assert_eq!(actors[0].character_name.as_deref(), Some("Walter White"));
        assert_eq!(
            actors[0].credit_tmdb_id.as_deref(),
            Some("52542282760ee313280017f9")
        );

        let directors: Vec<_> = item
            .credits
            .iter()
            .filter(|c| c.credit_type == CreditType::Director)
            .collect();
        assert_eq!(directors.len(), 1);
        assert_eq!(directors[0].person_name, "Vince Gilligan");
    }

    #[test]
    fn a_movie_document_maps_to_the_canonical_model() {
        let item = movie_to_item(&movie(), DEFAULT_CAST);

        assert_eq!(item.kind, MediaKind::Movie);
        assert_eq!(item.title, "Arrival");
        assert_eq!(item.slug, "arrival-2016");
        assert_eq!(item.year, Some(2016));
        assert_eq!(item.runtime, Some(116));
        assert_eq!(item.studio.as_deref(), Some("21 Laps Entertainment"));
        assert_eq!(item.external_ids.imdb.as_deref(), Some("tt2543164"));
        assert_eq!(item.trailer_youtube_id.as_deref(), Some("tFMo3UJ4B4g"));
    }

    #[test]
    fn release_dates_are_split_by_type_from_the_us_block() {
        let item = movie_to_item(&movie(), DEFAULT_CAST);

        // Type 3 is theatrical, 4 digital, 5 physical. Type 1 (premiere) is not
        // a release date and must not become inCinemas.
        assert_eq!(item.in_cinemas.as_deref(), Some("2016-11-11"));
        assert_eq!(item.digital_release.as_deref(), Some("2017-01-31"));
        assert_eq!(item.physical_release.as_deref(), Some("2017-02-14"));
        assert_eq!(item.content_rating.as_deref(), Some("PG-13"));
        assert_eq!(item.status.as_deref(), Some("released"));
    }

    #[test]
    fn a_re_release_does_not_move_a_film_forward() {
        // Fight Club, as TMDB lists its US dates: the 2026 re-release first.
        let mut m = movie();
        m.release_dates = serde_json::from_value(serde_json::json!({
            "results": [{
                "iso_3166_1": "US",
                "release_dates": [
                    { "type": 3, "release_date": "2026-04-22T00:00:00.000Z", "certification": "R" },
                    { "type": 4, "release_date": "2026-05-12T00:00:00.000Z", "certification": "R" },
                    { "type": 3, "release_date": "1999-10-15T00:00:00.000Z", "certification": "R" },
                    { "type": 5, "release_date": "2000-04-25T00:00:00.000Z", "certification": "R" },
                    { "type": 4, "release_date": "2009-11-17T00:00:00.000Z", "certification": "R" },
                    { "type": 2, "release_date": "1999-10-14T00:00:00.000Z", "certification": "R" }
                ]
            }]
        }))
        .unwrap();

        let item = movie_to_item(&m, DEFAULT_CAST);

        // A limited run before the wide one is still the first time in cinemas.
        assert_eq!(item.in_cinemas.as_deref(), Some("1999-10-14"));
        assert_eq!(item.digital_release.as_deref(), Some("2009-11-17"));
        assert_eq!(item.physical_release.as_deref(), Some("2000-04-25"));
    }

    #[test]
    fn empty_translations_are_dropped() {
        let item = movie_to_item(&movie(), DEFAULT_CAST);

        // The fixture has three: one full, one title-only, one empty.
        assert_eq!(item.translations.len(), 2);
        let french = item
            .translations
            .iter()
            .find(|t| t.language == "fra")
            .unwrap();
        assert_eq!(french.title.as_deref(), Some("Premier Contact"));
    }

    #[test]
    fn a_mapped_series_survives_the_trip_to_sonarrs_wire_format() {
        let item = tv_to_item(&tv(), &[season()], DEFAULT_CAST);
        let resource = sonarr::from_item(&item, 81189, "en");

        assert_eq!(resource.tvdb_id, 81189);
        assert_eq!(resource.tmdb_id, Some(1396));
        assert_eq!(resource.title, "Breaking Bad");
        assert_eq!(resource.status, "Ended");
        assert_eq!(resource.episodes.len(), 3);
        assert_eq!(resource.seasons.len(), 2);
        assert_eq!(resource.actors.len(), 2);
        assert_eq!(resource.rating.as_ref().unwrap().value, "8.9");
        // Every episode must carry the id the client asked for.
        assert!(resource.episodes.iter().all(|e| e.tvdb_show_id == 81189));
    }

    #[test]
    fn an_episode_tmdb_only_numbers_reaches_sonarr_as_tba() {
        // TMDB in French for Reincarnated as a Sword's second season: the
        // first episode is named, the others are called by their number, in
        // French. "Épisode 3" reached Sonarr as a title where Skyhook sends
        // TBA, and Sonarr named the file after it. Left empty, the title is
        // TheTVDB's if it has one, and TBA otherwise.
        let episode = |number: i32, name: &str| models::Episode {
            id: None,
            season_number: 2,
            episode_number: number,
            name: Some(name.into()),
            overview: None,
            air_date: None,
            runtime: None,
            still_path: None,
            vote_average: None,
            vote_count: None,
            episode_type: None,
            production_code: None,
            guest_stars: Vec::new(),
            crew: Vec::new(),
        };
        let seasons = [models::Season {
            season_number: 2,
            episodes: vec![
                episode(1, "Cette île qui flotte dans le ciel"),
                episode(2, "Épisode 2"),
                episode(3, "Épisode 3"),
            ],
            translations: None,
        }];
        let item = tv_to_item(&tv(), &seasons, DEFAULT_CAST);

        let stored: Vec<&str> = item.episodes.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(stored, ["Cette île qui flotte dans le ciel", "", ""]);

        let sent: Vec<String> = sonarr::from_item(&item, 410378, "en")
            .episodes
            .into_iter()
            .map(|e| e.title)
            .collect();
        assert_eq!(sent, ["Cette île qui flotte dans le ciel", "TBA", "TBA"]);
    }

    #[test]
    fn a_mapped_movie_survives_the_trip_to_radarrs_wire_format() {
        let item = movie_to_item(&movie(), DEFAULT_CAST);
        let resource = radarr::from_item(&item);

        assert_eq!(resource.tmdb_id, 329865);
        assert_eq!(resource.imdb_id.as_deref(), Some("tt2543164"));
        assert_eq!(resource.title_slug, "arrival-2016");
        assert_eq!(resource.year, 2016);
        assert_eq!(resource.status.as_deref(), Some("released"));
        assert_eq!(resource.in_cinema.as_deref(), Some("2016-11-11"));
        // Every country's rating, each its own, for Radarr to pick its own.
        let sent: Vec<(&str, &str)> = resource
            .certifications
            .iter()
            .map(|c| (c.country.as_str(), c.certification.as_str()))
            .collect();
        assert_eq!(
            sent,
            [("DE", "12"), ("FR", "TP"), ("GB", "12A"), ("US", "PG-13")]
        );

        let credits = resource.credits.unwrap();
        assert_eq!(credits.cast.len(), 2);
        // The director and the writer, with the jobs TMDB gives them.
        let crew: Vec<(Option<&str>, Option<&str>)> = credits
            .crew
            .iter()
            .map(|c| (c.job.as_deref(), c.department.as_deref()))
            .collect();
        assert_eq!(
            crew,
            [
                (Some("Director"), Some("Directing")),
                (Some("Screenplay"), Some("Writing"))
            ]
        );
        // Radarr rejects a credit without this.
        assert!(credits.cast.iter().all(|c| !c.credit_id.is_empty()));
        assert!(credits.crew.iter().all(|c| !c.credit_id.is_empty()));
    }

    #[test]
    fn the_wire_forms_serialise_without_losing_required_fields() {
        let series = serde_json::to_value(sonarr::from_item(
            &tv_to_item(&tv(), &[season()], DEFAULT_CAST),
            81189,
            "en",
        ))
        .unwrap();
        assert_eq!(series["tvdbId"], 81189);
        assert_eq!(series["title"], "Breaking Bad");
        assert!(series["episodes"].as_array().unwrap().len() == 3);

        // Radarr's own service answers in PascalCase; Sonarr's Skyhook does not.
        let film = serde_json::to_value(radarr::from_item(&movie_to_item(&movie(), DEFAULT_CAST)))
            .unwrap();
        assert_eq!(film["TmdbId"], 329865);
        assert_eq!(film["TitleSlug"], "arrival-2016");
        assert_eq!(film["PhysicalRelease"], "2017-02-14");
    }

    #[test]
    fn every_country_s_releases_are_kept_with_their_ratings_and_notes() {
        let item = movie_to_item(&movie(), DEFAULT_CAST);
        // The record's own dates and rating are still the American ones.
        assert_eq!(item.in_cinemas.as_deref(), Some("2016-11-11"));
        assert_eq!(item.content_rating.as_deref(), Some("PG-13"));
        assert!(
            item.releases
                .iter()
                .all(|r| r.source.as_deref() == Some("tmdb"))
        );

        let france: Vec<_> = item.releases.iter().filter(|r| r.country == "FR").collect();
        assert_eq!(france.len(), 3);
        assert_eq!(france[0].release_type, Some(ReleaseKind::Theatrical));
        assert_eq!(france[0].date.as_deref(), Some("2016-12-07"));
        assert_eq!(france[0].certification.as_deref(), Some("TP"));
        assert_eq!(france[1].release_type, Some(ReleaseKind::Digital));
        assert_eq!(france[1].note.as_deref(), Some("VOD"));

        // As a reader in each country has it.
        assert_eq!(item.certification_in("FR"), Some("TP"));
        assert_eq!(
            item.certification_in("GB"),
            Some("12A"),
            "the cinemas' rating, not the disc's"
        );
        assert_eq!(item.certification_in("US"), Some("PG-13"));
        assert_eq!(item.certification_in("JP"), None);
        let france = item.days_in("FR");
        assert_eq!(france.cinema.as_deref(), Some("2016-12-07"));
        assert_eq!(france.digital.as_deref(), Some("2017-04-07"));
        assert_eq!(france.physical.as_deref(), Some("2017-04-12"));
        // A festival's showing is not a release in cinemas.
        assert_eq!(item.days_in("GB").cinema.as_deref(), Some("2016-11-10"));
        assert_eq!(item.days_in("JP"), crate::domain::ReleaseDays::default());
    }

    #[test]
    fn what_tmdb_sends_beside_the_rest_is_kept() {
        let film = movie_to_item(&movie(), DEFAULT_CAST);
        assert_eq!(film.tagline.as_deref(), Some("Why are they here?"));
        assert_eq!(film.production_countries, ["US"]);
        assert_eq!(film.production_companies, ["21 Laps Entertainment"]);
        assert_eq!(film.external_ids.wikidata.as_deref(), Some("Q21062142"));

        let series = tv_to_item(&tv(), &[], DEFAULT_CAST);
        assert_eq!(series.external_ids.wikidata.as_deref(), Some("Q1079"));
        // No country of production listed: the one it comes from.
        assert_eq!(series.production_countries, ["US"]);
        let rated: Vec<(&str, Option<&str>)> = series
            .releases
            .iter()
            .map(|r| (r.country.as_str(), r.certification.as_deref()))
            .collect();
        assert_eq!(rated, [("GB", Some("15")), ("US", Some("TV-MA"))]);
        assert!(series.releases.iter().all(|r| r.release_type.is_none()));
    }

    /// TMDB's own example of `/tv/{id}` and `/tv/{id}/content_ratings`.
    #[test]
    fn a_series_keeps_its_creators_countries_companies_and_every_rating() {
        let tv: models::Tv = serde_json::from_value(serde_json::json!({
            "id": 1399,
            "name": "Game of Thrones",
            "first_air_date": "2011-04-17",
            "tagline": "Winter Is Coming",
            "origin_country": ["US"],
            "created_by": [
                { "id": 9813, "credit_id": "5256c8c219c2956ff604858a", "name": "David Benioff",
                  "gender": 2, "profile_path": "/xvNN5huL0X8yJ7h3IZfGG4O2zBD.jpg" },
                { "id": 228068, "credit_id": "552e611e9251413fea000901", "name": "D.B. Weiss",
                  "gender": 2, "profile_path": "/2RMejaT793U9KRk2IEbFfteQntE.jpg" }
            ],
            "networks": [{ "id": 49, "name": "HBO" }],
            "production_companies": [
                { "id": 76043, "logo_path": "/9RO2vbQ67otPrBLXCaC8UMp3Qat.png", "name": "Revolution Sun Studios", "origin_country": "US" },
                { "id": 12525, "logo_path": null, "name": "Television 360", "origin_country": "" },
                { "id": 5820, "logo_path": null, "name": "Generator Entertainment", "origin_country": "GB" },
                { "id": 12526, "logo_path": null, "name": "Bighead Littlehead", "origin_country": "" }
            ],
            "production_countries": [
                { "iso_3166_1": "GB", "name": "United Kingdom" },
                { "iso_3166_1": "US", "name": "United States of America" }
            ],
            "content_ratings": { "id": 1399, "results": [
                { "descriptors": [], "iso_3166_1": "DE", "rating": "16" },
                { "descriptors": [], "iso_3166_1": "AU", "rating": "R18+" },
                { "descriptors": [], "iso_3166_1": "FR", "rating": "16" },
                { "descriptors": [], "iso_3166_1": "US", "rating": "TV-MA" },
                { "descriptors": [], "iso_3166_1": "CA", "rating": "18+" },
                { "descriptors": [], "iso_3166_1": "RU", "rating": "18+" },
                { "descriptors": [], "iso_3166_1": "KR", "rating": "19" },
                { "descriptors": [], "iso_3166_1": "GB", "rating": "18" },
                { "descriptors": [], "iso_3166_1": "BR", "rating": "16" },
                { "descriptors": [], "iso_3166_1": "NL", "rating": "16" },
                { "descriptors": [], "iso_3166_1": "PT", "rating": "18" },
                { "descriptors": [], "iso_3166_1": "HU", "rating": "18" },
                { "descriptors": [], "iso_3166_1": "ES", "rating": "18" },
                { "descriptors": [], "iso_3166_1": "SG", "rating": "R21" },
                { "descriptors": [], "iso_3166_1": "IN", "rating": "A" },
                { "descriptors": [], "iso_3166_1": "MX", "rating": "C" }
            ] }
        }))
        .expect("TMDB's example");

        let item = tv_to_item(&tv, &[], DEFAULT_CAST);
        assert_eq!(item.tagline.as_deref(), Some("Winter Is Coming"));
        assert_eq!(item.production_countries, ["GB", "US"]);
        assert_eq!(
            item.production_companies,
            [
                "Revolution Sun Studios",
                "Television 360",
                "Generator Entertainment",
                "Bighead Littlehead"
            ]
        );
        assert_eq!(item.studio.as_deref(), Some("Revolution Sun Studios"));

        let creators: Vec<(&str, Option<&str>, Option<&str>)> = item
            .credits
            .iter()
            .filter(|c| c.credit_type == CreditType::Writer)
            .map(|c| {
                (
                    c.person_name.as_str(),
                    c.character_name.as_deref(),
                    c.credit_tmdb_id.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            creators,
            [
                (
                    "David Benioff",
                    Some("Creator"),
                    Some("5256c8c219c2956ff604858a")
                ),
                (
                    "D.B. Weiss",
                    Some("Creator"),
                    Some("552e611e9251413fea000901")
                )
            ]
        );

        // Sixteen countries, each its own; the record's is the American one.
        assert_eq!(item.releases.len(), 16);
        assert_eq!(item.content_rating.as_deref(), Some("TV-MA"));
        assert_eq!(item.certification_in("FR"), Some("16"));
        assert_eq!(item.certification_in("KR"), Some("19"));
        let certifications = item.certifications();
        assert_eq!(certifications.len(), 16);
        assert_eq!(certifications[0], ("AU".to_string(), "R18+".to_string()));
    }

    /// Shaped as TMDB answers `credits`: the director, the writing
    /// department, a producer — and the rest of the crew, which is not kept.
    #[test]
    fn the_crew_is_directors_creators_writers_producers_then_the_rest() {
        let document: models::Credits = serde_json::from_value(serde_json::json!({
            "cast": [],
            "crew": [
                { "id": 4, "credit_id": "e", "name": "Shawn Levy", "job": "Producer", "department": "Production" },
                { "id": 1, "credit_id": "a", "name": "Denis Villeneuve", "job": "Director", "department": "Directing" },
                { "id": 2, "credit_id": "b", "name": "Eric Heisserer", "job": "Screenplay", "department": "Writing" },
                { "id": 3, "credit_id": "c", "name": "Ted Chiang", "job": "Novel", "department": "Writing" },
                { "id": 2, "credit_id": "d", "name": "Eric Heisserer", "job": "Executive Producer", "department": "Production" },
                { "id": 5, "credit_id": "f", "name": "Jóhann Jóhannsson", "job": "Original Music Composer", "department": "Sound" },
                { "id": 2, "credit_id": "g", "name": "Eric Heisserer", "job": "Story", "department": "Writing" }
            ]
        }))
        .unwrap();

        let kept_of = |limits: Limits| -> Vec<(CreditType, String, Option<String>, i32)> {
            credits(Some(&document), &[], limits)
                .0
                .into_iter()
                .map(|c| (c.credit_type, c.person_name, c.character_name, c.sort_order))
                .collect()
        };
        let crew = |kind, name: &str, job: &str, order| {
            (kind, name.to_string(), Some(job.to_string()), order)
        };
        assert_eq!(
            kept_of(Limits::from(DEFAULT_CAST)),
            [
                crew(CreditType::Director, "Denis Villeneuve", "Director", 0),
                crew(CreditType::Writer, "Eric Heisserer", "Screenplay", 1),
                crew(CreditType::Writer, "Ted Chiang", "Novel", 2),
                crew(CreditType::Producer, "Shawn Levy", "Producer", 3),
                // The rest: the music before an executive producer, who
                // is no producer proper.
                crew(
                    CreditType::Crew,
                    "Jóhann Jóhannsson",
                    "Original Music Composer",
                    4
                ),
                crew(CreditType::Crew, "Eric Heisserer", "Executive Producer", 5),
            ]
        );

        // The most telling first, whatever their kind, up to the limit.
        let two = Limits {
            crew: 2,
            ..Limits::from(DEFAULT_CAST)
        };
        assert_eq!(
            kept_of(two),
            [
                crew(CreditType::Director, "Denis Villeneuve", "Director", 0),
                crew(CreditType::Writer, "Eric Heisserer", "Screenplay", 1),
            ]
        );
        let none = Limits {
            crew: 0,
            ..Limits::from(DEFAULT_CAST)
        };
        assert!(kept_of(none).is_empty(), "no crew at all at 0");
    }

    /// Each credit behind the camera says its department and its job, the
    /// job in `character_name` too; the rest of the crew without a portrait.
    #[test]
    fn a_crew_credit_carries_tmdbs_department_and_job() {
        let document: models::Credits = serde_json::from_value(serde_json::json!({
            "cast": [],
            "crew": [
                { "id": 1, "credit_id": "a", "name": "A Director", "job": "Director",
                  "department": "Directing", "profile_path": "/d.jpg" },
                { "id": 2, "credit_id": "b", "name": "A Photographer", "job": "Director of Photography",
                  "department": "Camera", "profile_path": "/p.jpg" },
                { "id": 3, "credit_id": "c", "name": "A Costumer", "job": "Costume Design",
                  "department": "Costume & Make-Up" },
                { "id": 4, "credit_id": "d", "name": "An Editor", "job": "Editor", "department": "Editing" }
            ]
        }))
        .unwrap();

        let (kept, _) = credits(Some(&document), &[], Limits::from(DEFAULT_CAST));
        // Its kind, its department, its job, its character, a portrait.
        type Said<'a> = (
            &'a str,
            Option<&'a str>,
            Option<&'a str>,
            Option<&'a str>,
            bool,
        );
        let said: Vec<Said<'_>> = kept
            .iter()
            .map(|c| {
                (
                    c.credit_type.as_str(),
                    c.department.as_deref(),
                    c.job.as_deref(),
                    c.character_name.as_deref(),
                    c.image.is_some(),
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                (
                    "director",
                    Some("Directing"),
                    Some("Director"),
                    Some("Director"),
                    true
                ),
                (
                    "crew",
                    Some("Camera"),
                    Some("Director of Photography"),
                    Some("Director of Photography"),
                    false
                ),
                (
                    "crew",
                    Some("Editing"),
                    Some("Editor"),
                    Some("Editor"),
                    false
                ),
                (
                    "crew",
                    Some("Costume & Make-Up"),
                    Some("Costume Design"),
                    Some("Costume Design"),
                    false
                ),
            ]
        );
    }

    /// Shaped as a season document carries them: each episode's guests and
    /// crew, with the name in its own script TMDB gives.
    #[test]
    fn each_episode_s_guests_director_and_writers_are_credited_on_it_and_nobody_else() {
        let season: models::Season = serde_json::from_value(serde_json::json!({
            "season_number": 1,
            "episodes": [{
                "id": 62085,
                "season_number": 1,
                "episode_number": 1,
                "name": "Pilot",
                "production_code": "1ACX01",
                "guest_stars": [
                    { "id": 2, "credit_id": "g2", "name": "Second Guest", "character": "B", "order": 1 },
                    { "id": 1, "credit_id": "g1", "name": "Mayumi Tanaka", "original_name": "田中真弓",
                      "gender": 1, "popularity": 4.5, "character": "Luffy", "order": 0 },
                    { "id": 3, "credit_id": "g3", "name": " ", "order": 2 }
                ],
                "crew": [
                    { "id": 66633, "credit_id": "d", "name": "Vince Gilligan", "job": "Director", "department": "Directing" },
                    { "id": 66633, "credit_id": "w", "name": "Vince Gilligan", "job": "Writer", "department": "Writing" },
                    { "id": 9, "credit_id": "p", "name": "A Producer", "job": "Producer", "department": "Production" },
                    { "id": 8, "credit_id": "e", "name": "An Editor", "job": "Editor", "department": "Editing" }
                ]
            }]
        }))
        .unwrap();

        let item = tv_to_item(&tv(), &[season], 1);
        // Where each credit is, what it is, of whom, and as what.
        type Placed<'a> = (i32, i32, Option<i64>, CreditType, &'a str, Option<&'a str>);
        let credited: Vec<Placed<'_>> = item
            .people
            .episodes
            .iter()
            .map(|e| {
                (
                    e.season_number,
                    e.episode_number,
                    e.tmdb_episode_id,
                    e.credit.credit_type,
                    e.credit.person_name.as_str(),
                    e.credit.character_name.as_deref(),
                )
            })
            .collect();
        // The guests cut where the cast is — the first in TMDB's order, not
        // in the document's — then the director and the writer; no producer,
        // no editor, nobody nameless.
        assert_eq!(
            credited,
            [
                (
                    1,
                    1,
                    Some(62085),
                    CreditType::Guest,
                    "Mayumi Tanaka",
                    Some("Luffy")
                ),
                (
                    1,
                    1,
                    Some(62085),
                    CreditType::Director,
                    "Vince Gilligan",
                    Some("Director")
                ),
                (
                    1,
                    1,
                    Some(62085),
                    CreditType::Writer,
                    "Vince Gilligan",
                    Some("Writer")
                ),
            ]
        );
        let guest = &item.people.episodes[0].credit;
        let known = item.people.of(guest).expect("what TMDB says of her");
        assert_eq!(known.original_name.as_deref(), Some("田中真弓"));
        assert_eq!((known.gender, known.popularity), (Some(1), Some(4.5)));
        assert!(
            item.credits
                .iter()
                .all(|c| c.credit_type != CreditType::Guest),
            "a guest is not in the work's cast"
        );
        let crew = &item.people.episodes[1].credit;
        assert_eq!(item.people.of(crew), None, "TMDB says nothing more of him");
        assert_eq!(item.episodes[0].production_code.as_deref(), Some("1ACX01"));
    }

    #[test]
    fn the_cast_is_cut_where_the_setting_says() {
        let mut film = movie();
        let cast: Vec<serde_json::Value> = (0..40)
            .map(|n| {
                serde_json::json!({
                    "id": n,
                    "credit_id": format!("c{n}"),
                    "name": format!("Actor {n}"),
                    "order": n
                })
            })
            .collect();
        film.credits =
            serde_json::from_value(serde_json::json!({ "cast": cast, "crew": [] })).unwrap();
        let actors = |limit: usize| {
            movie_to_item(&film, limit)
                .credits
                .iter()
                .filter(|c| c.credit_type == CreditType::Actor)
                .count()
        };

        assert_eq!(actors(DEFAULT_CAST), 25);
        assert_eq!(actors(3), 3);
        assert_eq!(actors(1_000), 40, "no more than there are");
        assert_eq!(actors(0), 1, "one at the least");
    }

    #[test]
    fn a_mapped_film_s_document_names_its_tagline_countries_and_companies() {
        let mut film = movie_to_item(&movie(), DEFAULT_CAST);
        film.production_companies
            .push("FilmNation Entertainment".into());
        film.production_countries.push("CA".into());

        let nfo = crate::export::nfo::for_item(&film);
        assert!(
            nfo.contains("<tagline>Why are they here?</tagline>"),
            "{nfo}"
        );
        assert!(nfo.contains("<country>United States of America</country>"));
        assert!(nfo.contains("<country>Canada</country>"));
        assert_eq!(
            nfo.matches("<studio>21 Laps Entertainment</studio>")
                .count(),
            1,
            "the studio once"
        );
        assert!(nfo.contains("<studio>FilmNation Entertainment</studio>"));
    }

    #[test]
    fn a_country_tmdb_dates_without_a_rating_takes_radarr_s() {
        use crate::merge::{Contribution, combine};

        let mut tmdb = movie_to_item(&movie(), DEFAULT_CAST);
        // TMDB lists the French release without its rating.
        for release in tmdb.releases.iter_mut().filter(|r| r.country == "FR") {
            release.certification = None;
        }
        let rated = |country: &str, rating: &str| CountryRelease {
            country: country.into(),
            release_type: None,
            date: None,
            certification: Some(rating.into()),
            note: None,
            source: Some("radarr".into()),
        };
        let mut radarr = MediaItem::empty(MediaKind::Movie);
        radarr.releases = vec![rated("FR", "TP"), rated("JP", "G"), rated("US", "R")];

        let merged = combine(
            vec![
                Contribution {
                    provider: "tmdb".into(),
                    item: tmdb,
                },
                Contribution {
                    provider: "radarr".into(),
                    item: radarr,
                },
            ],
            &["tmdb".to_string(), "radarr".to_string()],
        )
        .expect("merged");

        assert_eq!(merged.certification_in("FR"), Some("TP"));
        assert_eq!(
            merged.days_in("FR").cinema.as_deref(),
            Some("2016-12-07"),
            "the days stay TMDB's"
        );
        assert_eq!(
            merged.certification_in("JP"),
            Some("G"),
            "a country TMDB has nothing of"
        );
        assert_eq!(
            merged.certification_in("US"),
            Some("PG-13"),
            "a country TMDB rated keeps its rating"
        );
    }

    /// A series' networks and companies, TMDB's keywords and its videos,
    /// each kept with what identifies it: the ids, the logos, the countries.
    #[test]
    fn a_series_keeps_its_networks_companies_keywords_and_videos_as_entities() {
        let tv: models::Tv = serde_json::from_value(serde_json::json!({
            "id": 1396,
            "name": "Breaking Bad",
            "networks": [
                { "id": 174, "logo_path": "/amc.png", "name": "AMC", "origin_country": "US" }
            ],
            "production_companies": [
                { "id": 11073, "logo_path": "/sony.png", "name": "Sony Pictures Television", "origin_country": "US" },
                { "id": 2605, "logo_path": null, "name": "Gran Via Productions", "origin_country": "" },
                { "id": 2605, "logo_path": null, "name": "Gran Via Productions", "origin_country": "" }
            ],
            "keywords": { "results": [
                { "id": 1508, "name": "new mexico" },
                { "id": 2231, "name": "drug dealer" },
                { "id": 1508, "name": "new mexico" }
            ] },
            "videos": { "results": [
                { "iso_639_1": "en", "iso_3166_1": "US", "name": "Full Series Trailer",
                  "key": "VFkjBy2b50Q", "site": "YouTube", "size": 1080, "type": "Trailer",
                  "official": false, "id": "6abec1d63b14b1600ae7400f",
                  "published_at": "2024-09-17T16:44:25.000Z" },
                { "iso_639_1": "en", "iso_3166_1": "US", "name": "Official Trailer",
                  "key": "HhesaQXLuRY", "site": "YouTube", "size": 1080, "type": "Trailer",
                  "official": true, "id": "5b" },
                { "key": "", "site": "YouTube", "type": "Clip" }
            ] }
        }))
        .unwrap();
        let item = tv_to_item(&tv, &[], DEFAULT_CAST);

        // Its role, its name, TMDB's id, its logo, its country, its place.
        type Read<'a> = (
            CompanyRole,
            &'a str,
            Option<i64>,
            Option<&'a str>,
            Option<&'a str>,
            i32,
        );
        let companies: Vec<Read<'_>> = item
            .companies
            .iter()
            .map(|c| {
                (
                    c.role,
                    c.company.name.as_str(),
                    c.company.tmdb_id,
                    c.company.logo.as_deref(),
                    c.company.country.as_deref(),
                    c.sort_order,
                )
            })
            .collect();
        assert_eq!(
            companies,
            [
                (
                    CompanyRole::Network,
                    "AMC",
                    Some(174),
                    Some("https://image.tmdb.org/t/p/original/amc.png"),
                    Some("US"),
                    0
                ),
                (
                    CompanyRole::Production,
                    "Sony Pictures Television",
                    Some(11073),
                    Some("https://image.tmdb.org/t/p/original/sony.png"),
                    Some("US"),
                    0
                ),
                (
                    CompanyRole::Production,
                    "Gran Via Productions",
                    Some(2605),
                    None,
                    None,
                    1
                ),
            ],
            "one listed twice once"
        );
        assert_eq!(
            item.companies[0].company.kind,
            crate::domain::CompanyKind::Network
        );
        assert_eq!(
            item.companies[1].company.kind,
            crate::domain::CompanyKind::Company
        );
        assert!(
            item.companies
                .iter()
                .all(|c| c.source.as_deref() == Some("tmdb"))
        );
        // The texts stay as they were.
        assert_eq!(item.network.as_deref(), Some("AMC"));
        assert_eq!(
            item.production_companies,
            ["Sony Pictures Television", "Gran Via Productions"]
        );

        let keywords: Vec<(Option<i64>, &str)> = item
            .keyword_entities
            .iter()
            .map(|k| (k.tmdb_id, k.name.as_str()))
            .collect();
        assert_eq!(
            keywords,
            [(Some(1508), "new mexico"), (Some(2231), "drug dealer")]
        );

        assert_eq!(item.videos.len(), 2, "one without a key is no video");
        let first = &item.videos[0];
        assert_eq!(
            (
                first.site.as_str(),
                first.key.as_str(),
                first.video_type.as_deref(),
                first.language.as_deref(),
                first.country.as_deref(),
                first.official,
                first.size,
                first.tmdb_id.as_deref(),
                first.published_at.as_deref(),
                first.sort_order,
            ),
            (
                "YouTube",
                "VFkjBy2b50Q",
                Some("Trailer"),
                Some("eng"),
                Some("US"),
                false,
                Some(1080),
                Some("6abec1d63b14b1600ae7400f"),
                Some("2024-09-17T16:44:25.000Z"),
                0
            )
        );
        assert_eq!(
            item.trailer_youtube_id.as_deref(),
            Some("HhesaQXLuRY"),
            "the trailer chosen is still the official one"
        );
    }

    /// The pictures kept carry the language written on them, and what TMDB
    /// says of each by its address; the best of each useful language leads
    /// the rest, the catalogue's first, and the setting says how many.
    #[test]
    fn pictures_keep_their_language_votes_and_size_the_useful_languages_first() {
        let picture = |path: &str, language: Option<&str>, votes: f64| {
            serde_json::json!({
                "file_path": path, "iso_639_1": language, "vote_average": votes,
                "vote_count": 10, "width": 2000, "height": 3000
            })
        };
        let mut tv: models::Tv = serde_json::from_value(serde_json::json!({
            "id": 1,
            "name": "Frieren",
            "original_language": "ja",
            "poster_path": "/primary.jpg",
            "images": {
                "posters": [
                    picture("/en-1.jpg", Some("en"), 6.0),
                    picture("/de-1.jpg", Some("de"), 5.9),
                    picture("/ja-1.jpg", Some("ja"), 5.8),
                    picture("/bare-1.jpg", None, 5.7),
                    picture("/fr-1.jpg", Some("fr"), 5.6),
                    picture("/en-2.jpg", Some("en"), 5.5),
                    picture("/primary.jpg", Some("fr"), 5.4),
                ],
                "backdrops": [
                    picture("/b-en.jpg", Some("en"), 6.0),
                    picture("/b-bare.jpg", None, 5.0),
                ],
                "logos": [
                    picture("/l-en.png", Some("en"), 6.0),
                    picture("/l-fr.png", Some("fr"), 5.0),
                ]
            }
        }))
        .unwrap();
        tv.asked_in = Some("fr".into());

        let item = tv_to_item(&tv, &[], DEFAULT_CAST);
        let of = |kind: CoverType| -> Vec<(String, Option<String>)> {
            item.images
                .iter()
                .filter(|i| i.cover_type == kind)
                .map(|i| {
                    (
                        i.url.rsplit('/').next().unwrap_or_default().to_string(),
                        i.language.clone(),
                    )
                })
                .collect()
        };
        let lang = |l: &str| Some(l.to_string());
        assert_eq!(
            of(CoverType::Poster),
            [
                // TMDB's own choice first, as ever, its language found.
                ("primary.jpg".into(), lang("fra")),
                // Then the best of the catalogue's, English, none, the
                // work's own: five at the default.
                ("fr-1.jpg".into(), lang("fra")),
                ("en-1.jpg".into(), lang("eng")),
                ("bare-1.jpg".into(), None),
                ("ja-1.jpg".into(), lang("jpn")),
                ("de-1.jpg".into(), lang("deu")),
            ]
        );
        assert_eq!(
            of(CoverType::Fanart),
            [
                ("b-bare.jpg".into(), None),
                ("b-en.jpg".into(), lang("eng"))
            ],
            "a background without text leads"
        );
        assert_eq!(
            of(CoverType::Clearlogo),
            [
                ("l-fr.png".into(), lang("fra")),
                ("l-en.png".into(), lang("eng"))
            ]
        );
        assert_eq!(of(CoverType::Keyart), [("bare-1.jpg".into(), None)]);

        let details = &item.image_details["https://image.tmdb.org/t/p/original/ja-1.jpg"];
        assert_eq!(
            *details,
            ImageDetails {
                width: Some(2000),
                height: Some(3000),
                vote_average: Some(5.8),
                vote_count: Some(10),
            }
        );
        assert!(
            item.image_details
                .contains_key("https://image.tmdb.org/t/p/original/primary.jpg"),
            "the primary poster's too, found among the posters"
        );

        // One poster of each kind besides TMDB's own, at a limit of one;
        // key art and logos at three fifths of it, rounded up.
        let one = Limits {
            images: 1,
            ..Limits::from(DEFAULT_CAST)
        };
        let item = tv_to_item(&tv, &[], one);
        let count = |kind: CoverType| item.images.iter().filter(|i| i.cover_type == kind).count();
        assert_eq!(count(CoverType::Poster), 2, "the primary and the best");
        assert_eq!(count(CoverType::Clearlogo), 1);
        assert_eq!(count(CoverType::Keyart), 1);
        assert_eq!(
            Limits {
                images: 5,
                ..Limits::from(DEFAULT_CAST)
            }
            .lesser_images(),
            3,
            "the default keeps today's three"
        );
    }

    /// A season's document brings its title and synopsis in each language,
    /// one region's a language, without the empty ones.
    #[test]
    fn a_seasons_translations_ride_along_with_its_document() {
        let tv: models::Tv = serde_json::from_value(serde_json::json!({
            "id": 1, "name": "A", "seasons": [{ "id": 10, "season_number": 1, "name": "Season 1" }]
        }))
        .unwrap();
        let season: models::Season = serde_json::from_value(serde_json::json!({
            "season_number": 1,
            "episodes": [],
            "translations": { "translations": [
                { "iso_639_1": "fr", "iso_3166_1": "CA", "data": { "name": "Saison un (QC)", "overview": "" } },
                { "iso_639_1": "fr", "iso_3166_1": "FR", "data": { "name": "Saison un", "overview": "Le début." } },
                { "iso_639_1": "de", "iso_3166_1": "DE", "data": { "name": "", "overview": "" } },
                { "iso_639_1": "ja", "iso_3166_1": "JP", "data": { "name": "", "overview": "始まり。" } }
            ] }
        }))
        .unwrap();

        let item = tv_to_item(&tv, &[season], DEFAULT_CAST);
        let said: Vec<(&str, Option<&str>, Option<&str>)> = item.seasons[0]
            .translations
            .iter()
            .map(|t| {
                (
                    t.language.as_str(),
                    t.title.as_deref(),
                    t.overview.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                ("fra", Some("Saison un"), Some("Le début.")),
                ("jpn", None, Some("始まり。")),
            ]
        );
        assert!(
            item.seasons[0]
                .translations
                .iter()
                .all(|t| t.tagline.is_none())
        );
    }

    /// A person's record brings their name and biography in each language.
    #[test]
    fn a_persons_biography_is_kept_in_every_language_tmdb_has() {
        let raw = serde_json::json!({
            "id": 17419,
            "name": "Bryan Cranston",
            "translations": { "translations": [
                { "iso_639_1": "fr", "iso_3166_1": "CA", "data": { "biography": "Un acteur (QC).", "name": "" } },
                { "iso_639_1": "fr", "iso_3166_1": "FR", "data": { "biography": "Un acteur.", "name": "Bryan Cranston" } },
                { "iso_639_1": "ru", "iso_3166_1": "RU", "data": { "biography": "", "name": "Брайан Крэнстон" } },
                { "iso_639_1": "de", "iso_3166_1": "DE", "data": { "biography": " ", "name": "" } }
            ] }
        });
        let kept = person_translations(&raw);
        assert_eq!(
            kept,
            [
                PersonTranslation {
                    language: "fra".into(),
                    name: Some("Bryan Cranston".into()),
                    biography: Some("Un acteur.".into()),
                },
                PersonTranslation {
                    language: "rus".into(),
                    name: Some("Брайан Крэнстон".into()),
                    biography: None,
                },
            ]
        );
        assert!(person_translations(&serde_json::json!({ "id": 1 })).is_empty());
    }
    /// A collection's films are read by their title, or by their name as
    /// TMDB's own documentation of `/collection/{id}` writes them now; one
    /// with neither is no film of it.
    #[test]
    fn a_collections_films_are_read_whether_titled_or_named() {
        let answer: models::Collection = serde_json::from_value(serde_json::json!({
            "id": 10,
            "name": "Star Wars Collection",
            "poster_path": "/saga.jpg",
            "parts": [
                { "id": 11, "title": "Star Wars", "original_title": "Star Wars",
                  "release_date": "1977-05-25", "popularity": 82.559 },
                { "id": 1891, "name": "The Empire Strikes Back",
                  "original_name": "The Empire Strikes Back" },
                { "id": 1, "overview": "Nothing to call it by." }
            ],
            "translations": { "translations": [
                { "iso_3166_1": "FR", "iso_639_1": "fr",
                  "data": { "title": "Star Wars - La Saga", "overview": "" } }
            ] }
        }))
        .expect("a collection");
        let kept = collection(10, &answer, "en");
        let parts: Vec<(i64, &str, Option<&str>)> = kept
            .parts
            .iter()
            .map(|p| (p.tmdb_id, p.title.as_str(), p.original_title.as_deref()))
            .collect();
        assert_eq!(
            parts,
            [
                (11, "Star Wars", Some("Star Wars")),
                (
                    1891,
                    "The Empire Strikes Back",
                    Some("The Empire Strikes Back")
                ),
            ]
        );
        assert_eq!(kept.parts[0].year(), Some(1977));
        assert_eq!(kept.parts[1].sort_order, 1);
        assert_eq!(kept.language.as_deref(), Some("eng"));
        assert_eq!(
            kept.poster.as_deref(),
            Some("https://image.tmdb.org/t/p/original/saga.jpg")
        );
        assert_eq!(kept.texts_in("fra").0, "Star Wars - La Saga");
    }
}
