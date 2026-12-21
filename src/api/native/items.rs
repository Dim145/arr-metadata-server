//! Browsing, creating and refreshing works.

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    api::{
        audit::{self, Event},
        extract::ClientIp,
    },
    auth::Identity,
    db::repo::{self, audit::Action},
    domain::{ExternalIds, MediaItem, MediaKind, make_slug},
    error::{AppError, AppResult},
    service,
    state::AppState,
};

/// The tag every route here is filed under in the documentation.
pub const TAG: &str = "Catalogue";

/// The longest a filter's text may be — a term, a genre, a network — as a
/// curated list's filter has it.
const FILTER_TEXT: usize = 200;

/// The most genres, or languages, one filter names.
const FILTER_VALUES: usize = 20;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create))
        .routes(routes!(gaps))
        .routes(routes!(detail, update, remove))
        .routes(routes!(refresh))
        .routes(routes!(snapshots))
        .routes(routes!(provenance))
        .routes(routes!(sync))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(rename_all = "camelCase")]
pub struct ListQuery {
    pub term: Option<String>,
    /// Ask for adult titles. Honoured only as far as the server and this
    /// caller's own policy allow, and ignored entirely when the operator has
    /// said the answer is not the client's to give.
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub include_adult: Option<bool>,
    pub kind: Option<String>,
    /// Serve the titles in this language, where a translation is held.
    pub language: Option<String>,
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub year: Option<i32>,
    #[serde(default)]
    pub manual_only: bool,
    #[serde(default)]
    pub include_disabled: bool,
    /// Genres the works must all carry, comma-separated: `Drama,Crime`.
    pub genre: Option<String>,
    /// How several combine: `all`, the default — every one of them — or
    /// `any`, at least one.
    pub genre_mode: Option<String>,
    /// A keyword the works must carry.
    pub keyword: Option<String>,
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub year_from: Option<i32>,
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub year_to: Option<i32>,
    /// `continuing`, `ended`, `upcoming`, `released`… as stored.
    pub status: Option<String>,
    /// The language a work was made in, as stored: `ja`, `en`, `fra`… Several,
    /// comma-separated (`ja,jpn`), list the works made in any of them.
    pub original_language: Option<String>,
    /// A network or a studio, by name, whatever its case.
    pub network: Option<String>,
    /// A network or a company by this server's id for it — a work's
    /// `companies[].company.id` — whatever it did for the works: what its
    /// page, `GET /companies/{id}`, lists.
    pub company: Option<String>,
    /// A keyword by this server's id for it — a work's
    /// `keywordEntities[].id` — as its page, `GET /keywords/{id}`, lists.
    pub keyword_id: Option<String>,
    /// The TMDB collection a film belongs to.
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub collection: Option<i64>,
    /// Somebody the works credit: their record's id, their TMDB id, or their
    /// name — whatever its case and accents, but whole: `Wim Wenders`, not
    /// `Wenders`. A credit a lock hides does not count.
    pub person: Option<String>,
    /// The shortest a work may run, in minutes: a film's length, a series'
    /// episodes'.
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub runtime_min: Option<i32>,
    /// The longest a work may run, in minutes.
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub runtime_max: Option<i32>,
    /// A country the works were made in, ISO 3166-1 alpha-2: `FR`.
    pub country: Option<String>,
    /// The rating the works carry in the reader's country, as that country
    /// writes it: `12`, `PG-13`.
    pub certification: Option<String>,
    /// The reader's country, ISO 3166-1 alpha-2, which `certification` is
    /// read in. Absent, the country this caller is answered for:
    /// `tmdb.watchRegion` as set for it, else its language's.
    pub region: Option<String>,
    /// The lowest score, out of ten, a work may have to be listed.
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub min_rating: Option<f64>,
    /// Only works whose last refresh failed. For those who may edit the
    /// catalogue: it says how the server is doing, not anything about a film,
    /// and anybody else is answered as if it had not been asked.
    #[serde(default)]
    pub refresh_failed: bool,
    /// Only works lacking these, comma-separated: `poster` — no poster of
    /// their own, nor one chosen by hand — `overview` — no overview in the
    /// language they are stored in — `imdb` — no IMDb identifier — and
    /// `refresh` — never refreshed, though they have an identifier to be
    /// refreshed by — `divergingLock` — a lock a source moved under since
    /// it was set, and which says something else now — `duplicates` — in a
    /// pair proposed as one work, and not dismissed — and `mediaFailed` — a
    /// picture, a photograph or a theme of theirs that the media store gave
    /// up fetching, so another can be chosen. Several narrow together:
    /// `poster,overview` lists the works lacking both. For those who may edit
    /// the catalogue, as `refreshFailed`; `GET /admin/gaps` counts each.
    pub missing: Option<String>,
    /// `relevance` — how well each work answers `term`, the default when
    /// there is one — `popularity` (the default otherwise: TMDB's figure, or,
    /// for a work TMDB gives none, the one worked out here from TVmaze's
    /// weight and the daily rise of IMDb's votes), `rating`, `release`,
    /// `title`, `added`, `refreshed`, `runtime`, `lastAired` or `episodes`.
    pub sort: Option<String>,
    /// `asc` or `desc`; each sort has its own default.
    pub order: Option<String>,
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub limit: Option<i64>,
    #[serde(default, deserialize_with = "crate::api::extract::empty_as_none")]
    pub offset: Option<i64>,
    /// Where the page starts: the `nextCursor` the page before was answered
    /// with, under the same filters and order. It goes on from the last work
    /// read, so a work added or removed meanwhile neither repeats one nor
    /// skips one, as an offset would. Given instead of `offset`, never with
    /// one.
    pub cursor: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
// Named explicitly: several modules declare a type with this name, and
// utoipa keys schemas on the leaf name alone — a collision silently
// drops one of them from the spec.
#[schema(as = ItemListResponse)]
pub struct ListResponse {
    pub items: Vec<MediaItem>,
    pub total: i64,
    /// Where the next page begins: give it back as `cursor`. Absent after
    /// the last page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Where the next page of the list begins, as its cursor holds it: for the
/// order it was made in alone.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListCursor {
    /// The order, as the store takes it, and which way it ran.
    sort: String,
    descending: Option<bool>,
    /// Past this work, in a list in a column's order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    after: Option<repo::item::Place>,
    /// Or this many works in, in a search ranked by how well each answers
    /// it: an order worked out anew at each look, where a place is a count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    read: Option<i64>,
}

/// Where a page of the list starts.
enum Start {
    /// From `offset`, or the first work.
    Offset,
    /// Past a work.
    After(repo::item::Place),
    /// So many works into a ranked search.
    Read(i64),
}

/// Whether a list is a search ranked by how well each work answers it.
fn ranked(q: &repo::item::Query) -> bool {
    q.sort == repo::item::Sort::Relevance && q.term.as_deref().is_some_and(|t| !t.trim().is_empty())
}

/// The order a cursor is written for: the sort, as the store names it.
fn order_name(q: &repo::item::Query) -> String {
    format!("{:?}", q.sort)
}

/// Where a cursor says the page starts, or why it says nothing of this list.
fn start_at(cursor: Option<&str>, q: &repo::item::Query) -> AppResult<Start> {
    let Some(cursor) = cursor else {
        return Ok(Start::Offset);
    };
    let place: ListCursor = crate::api::cursor::decode(cursor)?;
    if place.sort != order_name(q) || place.descending != q.descending {
        return Err(crate::api::cursor::not_ours());
    }
    match (place.after, place.read) {
        (Some(after), None) if !ranked(q) && repo::item::fits(q, &after) => Ok(Start::After(after)),
        (None, Some(read)) if ranked(q) && read >= 0 => Ok(Start::Read(read)),
        _ => Err(crate::api::cursor::not_ours()),
    }
}

/// A page of the list, how many works it holds in all, and where the next
/// page begins: past the last work read, or — for a ranked search — that
/// many works in.
async fn page(
    db: &crate::db::Db,
    q: &repo::item::Query,
    start: Start,
) -> anyhow::Result<(Vec<MediaItem>, i64, Option<String>)> {
    let cursor = |after: Option<repo::item::Place>, read: Option<i64>| {
        crate::api::cursor::encode(&ListCursor {
            sort: order_name(q),
            descending: q.descending,
            after,
            read,
        })
    };

    if ranked(q) {
        let mut q = q.clone();
        if let Start::Read(read) = start {
            q.offset = read;
        }
        let (items, total) = repo::item::search_counted(db, &q).await?;
        let read = q.offset.max(0) + items.len() as i64;
        let next = (!items.is_empty() && read < total).then(|| cursor(None, Some(read)));
        return Ok((items, total, next));
    }

    // The term settled once — the works a misspelt one is taken for — so
    // that the page and its count are of the same works.
    let mut q = q.clone();
    repo::item::tolerate(db, &mut q).await?;
    let after = match start {
        Start::After(after) => Some(after),
        Start::Offset | Start::Read(_) => None,
    };
    let (items, next) = repo::item::listed_page(db, &q, after.as_ref()).await?;
    let total = repo::item::count_matching(db, &q).await?;
    Ok((items, total, next.map(|after| cursor(Some(after), None))))
}

/// The list's filters as the store takes them, checked.
///
/// Shared with the facets, so that what a filter means cannot differ between a
/// list and the counts beside it.
pub(super) fn to_query(
    state: &AppState,
    identity: &Identity,
    query: ListQuery,
) -> AppResult<repo::item::Query> {
    let kind = query
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::parse::<MediaKind>)
        .transpose()
        .map_err(|e| AppError::BadRequest(e.to_string()))?;

    // A search is in the order of how well each work answers it, unless
    // another order is asked for.
    let searched = query.term.as_deref().is_some_and(|t| !t.trim().is_empty());
    let sort = query
        .sort
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::parse::<repo::item::Sort>)
        .transpose()
        .map_err(AppError::BadRequest)?
        .unwrap_or(if searched {
            repo::item::Sort::Relevance
        } else {
            repo::item::Sort::Popularity
        });

    let descending = match query.order.as_deref().map(str::trim) {
        None | Some("") => None,
        Some("asc") => Some(false),
        Some("desc") => Some(true),
        Some(other) => {
            return Err(AppError::BadRequest(format!(
                "unknown order {other:?}: expected asc or desc"
            )));
        }
    };

    if query.min_rating.is_some_and(|m| !(0.0..=10.0).contains(&m)) {
        return Err(AppError::BadRequest(
            "minRating is a score out of ten".into(),
        ));
    }
    if [query.runtime_min, query.runtime_max]
        .into_iter()
        .flatten()
        .any(|minutes| !(0..=10_000).contains(&minutes))
    {
        return Err(AppError::BadRequest(
            "runtimeMin and runtimeMax are minutes, from 0 to 10000".into(),
        ));
    }
    let country = country_code(query.country.as_deref(), "country")?;
    let region = match country_code(query.region.as_deref(), "region")? {
        Some(region) => Some(region),
        None => state.watch_region(identity.client_id(), identity.peer_id()),
    };

    // Short, every one of them, and few: a term the size of a book is not a
    // search, and each genre or language is one more value bound into the
    // statement — tens of thousands of them failed it on the engine's limit.
    for (what, text) in [
        ("term", &query.term),
        ("keyword", &query.keyword),
        ("status", &query.status),
        ("network", &query.network),
        ("company", &query.company),
        ("keywordId", &query.keyword_id),
        ("missing", &query.missing),
        ("person", &query.person),
        ("certification", &query.certification),
    ] {
        if text
            .as_deref()
            .is_some_and(|t| t.trim().chars().count() > FILTER_TEXT)
        {
            return Err(AppError::BadRequest(format!(
                "{what} is at most {FILTER_TEXT} characters"
            )));
        }
    }
    let genres: Vec<String> = query
        .genre
        .as_deref()
        .map(|g| g.split(',').map(|s| s.trim().to_string()).collect())
        .unwrap_or_default();
    for (what, values) in [
        (
            "genre",
            genres.iter().map(String::as_str).collect::<Vec<_>>(),
        ),
        (
            "originalLanguage",
            query
                .original_language
                .as_deref()
                .map(|l| l.split(',').map(str::trim).collect())
                .unwrap_or_default(),
        ),
    ] {
        if values.len() > FILTER_VALUES || values.iter().any(|v| v.chars().count() > FILTER_TEXT) {
            return Err(AppError::BadRequest(format!(
                "{what} takes at most {FILTER_VALUES} values of at most {FILTER_TEXT} characters"
            )));
        }
    }

    // A gap the register does not know is refused whoever asks, each named
    // once however often it is.
    let mut missing: Vec<repo::item::Missing> = Vec::new();
    for name in query
        .missing
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        let gap = name.parse().map_err(AppError::BadRequest)?;
        if !missing.contains(&gap) {
            missing.push(gap);
        }
    }

    // Which works are switched off, which failed their last refresh and what
    // their records lack is for whoever maintains the catalogue — the editors'
    // screens ask for all three — and not for a visitor, who is answered as if
    // the flags had not been sent.
    let maintains = identity.can_write();

    Ok(repo::item::Query {
        term: query.term,
        kind,
        year: query.year,
        manual_only: query.manual_only,
        include_disabled: query.include_disabled && maintains,
        include_adult: state.adult_for(
            identity.client_id(),
            identity.peer_id(),
            query.include_adult,
        ),
        genres,
        genre_any: query.genre_mode.as_deref() == Some("any"),
        keyword: query.keyword,
        year_from: query.year_from,
        year_to: query.year_to,
        status: query.status,
        original_language: query.original_language,
        network: query.network,
        company: query.company,
        keyword_id: query.keyword_id,
        collection: query.collection,
        person: query.person,
        runtime_min: query.runtime_min,
        runtime_max: query.runtime_max,
        country,
        certification: query.certification,
        region,
        // Settled by the list, its count and the facets, each in turn.
        tolerance: None,
        min_rating: query.min_rating,
        refresh_failed: query.refresh_failed && maintains,
        missing: if maintains { missing } else { Vec::new() },
        // An overview locked in the language the works are kept in is the
        // one they are read with: no gap.
        stored_language: Some(service::language::stored(state)),
        sort,
        descending,
        limit: query.limit.unwrap_or(50),
        offset: query.offset.unwrap_or(0),
    })
}

/// A country code as it is filed: two letters, upper case. Nothing for
/// nothing; a refusal for anything else.
fn country_code(raw: Option<&str>, what: &str) -> AppResult<Option<String>> {
    let Some(raw) = raw.map(str::trim).filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let code = raw.to_ascii_uppercase();
    if code.len() == 2 && code.bytes().all(|b| b.is_ascii_uppercase()) {
        Ok(Some(code))
    } else {
        Err(AppError::BadRequest(format!(
            "{what} is a country code such as FR or US"
        )))
    }
}

/// List and search stored works.
///
/// Searches this server's own store only — it does not reach out to a provider.
/// Manual overrides are applied, so what you see here is what clients are served.
///
/// With a `term`, the works are ranked by how well each answers it — a title
/// that is the term before one that starts with it, before one with a word
/// that does, before one that holds it — the better known first among those
/// that answer alike; a term misspelt finds what it resembles when its
/// letters find little. `sort` still orders a search when it is given.
///
/// A page is read from `offset`, or from a `cursor`: the `nextCursor` the
/// page before was answered with, which goes on past the last work it held.
#[utoipa::path(
    get, path = "/items", tag = TAG,
    operation_id = "items_list",
    params(ListQuery),
    responses(
        (status = 200, description = "Matching works, newest first", body = ListResponse),
        (status = 400, description = "A filter is not one the list takes, or a cursor is not one it gave, or was given beside an offset"),
        (status = 401, description = "No valid credential was presented"),
        (status = 503, description = "As many such reads as the server answers at once are under way; `Retry-After` says when to ask again"),
    ),
)]
async fn list(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    Query(query): Query<ListQuery>,
) -> AppResult<Response> {
    let language = crate::api::extract::language(query.language.as_deref())?;
    let cursor =
        crate::api::cursor::given(query.cursor.as_deref(), query.offset)?.map(str::to_string);
    let query_for_count = to_query(&state, &identity, query)?;
    let start = start_at(cursor.as_deref(), &query_for_count)?;

    // The same page asked again — reloaded, paged back to — is answered as
    // it was: under the stamp every write and every settings change moves
    // on, and by reader, since what a visitor may see is not what an editor
    // may. The filters are part of the key, checked and complete, and the
    // place the page starts; the language as it is filed, so `fr` and
    // `fr-FR` are one page.
    let cache_key = {
        use sha2::{Digest as _, Sha256};
        let shelf = language.as_deref().map(service::language::normalize);
        let filters: String =
            Sha256::digest(format!("{shelf:?}:{query_for_count:?}:{cursor:?}").as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
        format!(
            "list:{}:{}:{filters}",
            state.caches.stamp(),
            reader_class(&identity)
        )
    };
    // A fetch given up on is no write: it does not move the stamp, and the
    // works it leaves lacking would be answered as they were before it. A
    // list narrowed to them is read afresh each time; it is the editors'
    // alone, and short.
    let cacheable = !query_for_count
        .missing
        .contains(&repo::item::Missing::MediaFailed);
    let kept = |cached: String| {
        (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json")],
            cached,
        )
            .into_response()
    };
    if cacheable && let Some(cached) = state.caches.searches.get(&cache_key).await {
        return Ok(kept(cached));
    }

    // A page nobody has asked for lately is read from the database — through
    // the search index, or in an order no index keeps — and asking for one
    // takes less than answering it: a few at a time, so that asking for many
    // is no way to take the database from everybody else.
    let Some(_place) = state.caches.cold.take().await else {
        return Ok(crate::api::busy());
    };
    // Asked and answered meanwhile, perhaps, by a caller that waited too.
    if cacheable && let Some(cached) = state.caches.searches.get(&cache_key).await {
        return Ok(kept(cached));
    }

    // The page and the count from one look in the search index: a misspelt
    // term is taken for the same works by both.
    let (mut items, total, next_cursor) = page(&state.db, &query_for_count, start).await?;

    // Without this the list would show provider values while the detail view
    // showed edited ones, and a lock would look like it had not taken.
    service::apply_overrides(&state, &mut items).await?;

    // A list is drawn as posters, so it needs artwork and a score. Only those:
    // pulling every child would mean reading a long-running series' whole
    // episode list to draw one thumbnail.
    repo::item::load_artwork(&state.db, &mut items).await?;

    // The same IMDb figure a work's own page leads with, or a card and the
    // page it opens could disagree about the score.
    service::overlay_imdb_many(&state, &mut items).await;

    // Shallow, not the full overlay: a grid shows titles, and fetching every
    // work's episode text to draw fifty posters would be absurd.
    if let Some(language) = language.as_deref() {
        for item in &mut items {
            crate::service::language::apply_shallow(&state, item, language);
        }
    }

    for item in &mut items {
        state.media.localize(item);
        service::as_card(item);
    }
    service::redact_for_reader(&identity, &mut items);

    let response = ListResponse {
        items,
        total,
        next_cursor,
    };
    if cacheable && let Ok(encoded) = serde_json::to_string(&response) {
        state.caches.searches.insert(cache_key, encoded).await;
    }
    Ok(Json(response).into_response())
}

/// How many works the register lists under each of its gaps: what each of
/// its filters would narrow it to, beside the filter.
#[derive(Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Gaps {
    /// `missing=poster`: no poster of their own, nor one chosen by hand.
    pub poster: i64,
    /// `missing=overview`: no overview in the language they are stored in.
    pub overview: i64,
    /// `missing=imdb`: no IMDb identifier.
    pub imdb: i64,
    /// `missing=refresh`: never refreshed, though they could be.
    pub refresh: i64,
    /// `missing=divergingLock`: a lock a source moved under since it was set.
    pub diverging_lock: i64,
    /// `missing=duplicates`: in a pair proposed as one work.
    pub duplicates: i64,
    /// `missing=mediaFailed`: a picture or a theme the media store gave up on.
    pub media_failed: i64,
}

/// How many works each of the register's gaps holds.
///
/// Counted through each filter's own definition, over the works the
/// register shows — those switched off among them, adult titles as this
/// caller's policy has them — so that a figure and the list it leads to
/// agree. The duplicates are looked for again first, as the register does
/// before it lists them.
#[utoipa::path(
    get, path = "/admin/gaps", tag = TAG,
    operation_id = "items_gaps",
    responses(
        (status = 200, body = Gaps),
        (status = 403, description = "The caller may not edit the catalogue"),
    ),
)]
async fn gaps(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
) -> AppResult<Json<Gaps>> {
    identity.require_write()?;
    Ok(Json(counted_gaps(&state, &identity).await?))
}

async fn counted_gaps(state: &AppState, identity: &Identity) -> anyhow::Result<Gaps> {
    use repo::item::Missing;

    service::merge::look_again(state).await?;
    let include_adult = state.adult_for(identity.client_id(), identity.peer_id(), None);
    let stored = service::language::stored(state);
    let count = |gap: Missing| {
        let query = repo::item::Query {
            missing: vec![gap],
            stored_language: Some(stored.clone()),
            include_disabled: true,
            include_adult,
            ..Default::default()
        };
        async move { repo::item::count_matching(&state.db, &query).await }
    };

    Ok(Gaps {
        poster: count(Missing::Poster).await?,
        overview: count(Missing::Overview).await?,
        imdb: count(Missing::Imdb).await?,
        refresh: count(Missing::Refresh).await?,
        diverging_lock: count(Missing::DivergingLock).await?,
        duplicates: count(Missing::Duplicates).await?,
        media_failed: count(Missing::MediaFailed).await?,
    })
}

/// Who is reading, as far as a list differs by it: the classes
/// `redact_for_reader` and the filters tell apart.
fn reader_class(identity: &Identity) -> &'static str {
    match identity {
        Identity::Visitor => "visitor",
        Identity::Network(_) => "network",
        _ if identity.is_admin() => "admin",
        _ if identity.can_write() => "writer",
        _ => "member",
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(rename_all = "camelCase")]
pub struct DetailQuery {
    /// Serve the work in this language, if a translation is held. `fr`, `fr-FR`
    /// and `fra` all mean the same thing.
    pub language: Option<String>,
}

/// One work in full.
///
/// Seasons, episodes, images, credits and ratings are included, with every
/// manual override applied. `lockedFields` lists what a human has claimed.
#[utoipa::path(
    get, path = "/items/{id}", tag = TAG,
    operation_id = "items_detail",
    params(("id" = String, Path, description = "The work's identifier"), DetailQuery),
    responses(
        (status = 200, body = MediaItem),
        (status = 404, description = "No such work"),
    ),
)]
async fn detail(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    Path(id): Path<String>,
    Query(query): Query<DetailQuery>,
) -> AppResult<Json<MediaItem>> {
    let mut item = service::load(&state, &id)
        .await?
        .ok_or(AppError::NotFound)?;

    // Switched off, or kept from this caller by the adult policy even were it
    // to ask: the list would never have shown it to them, and knowing the id
    // is no reason to. Whoever maintains the catalogue still opens it.
    let adult = state.adult_for(identity.client_id(), identity.peer_id(), Some(true));
    let hidden = !item.is_enabled || (item.is_adult && !adult);
    if hidden && !identity.can_write() {
        return Err(AppError::NotFound);
    }
    // The Fan-Kai cut from it, which the catalogue holds whatever AniList says.
    service::add_recuts(&state, &mut item).await;

    // Nor what is filed beside it that the same policy would keep from them.
    if !adult && !identity.can_write() {
        service::hide_adult_relations(std::slice::from_mut(&mut item));
    }

    // The seasons' titles and synopses with the rest: locked in the
    // language, else in every one, else TMDB's translation of the season.
    if let Some(language) = crate::api::extract::language(query.language.as_deref())? {
        crate::service::language::apply(&state, &mut item, &language).await?;
    }

    service::redact_for_reader(&identity, std::slice::from_mut(&mut item));

    Ok(Json(item))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
// Named explicitly: several modules declare a type with this name, and
// utoipa keys schemas on the leaf name alone — a collision silently
// drops one of them from the spec.
#[schema(as = CreateItemRequest)]
pub struct CreateRequest {
    pub kind: String,
    pub title: String,
    pub year: Option<i32>,
    pub overview: Option<String>,
    pub status: Option<String>,
    pub runtime: Option<i32>,
    pub first_aired: Option<String>,
    pub in_cinemas: Option<String>,
    pub network: Option<String>,
    pub studio: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub external_ids: ExternalIds,
}

/// Create an entry by hand.
///
/// The result is marked manual: no refresh, sync or schedule touches it, and
/// its children are never replaced. Its external ids are what the clients find
/// it by — Sonarr by its TheTVDB id, Radarr by its TMDB one — and what its
/// links lead to; one another entry already goes by is refused.
#[utoipa::path(
    post, path = "/items", tag = TAG,
    operation_id = "items_create",
    request_body = CreateRequest,
    responses(
        (status = 201, description = "Created", body = MediaItem),
        (status = 400, description = "A field was not usable: the kind, a blank or overlong title, a day that is not one, a status the kind does not have, a year, a runtime or an identifier out of shape"),
        (status = 403, description = "The caller may not write"),
        (status = 409, description = "Another entry already claims one of the external ids"),
    ),
)]
async fn create(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    ip: ClientIp,
    Json(request): Json<CreateRequest>,
) -> AppResult<(StatusCode, Json<MediaItem>)> {
    identity.require_write()?;

    let kind: MediaKind = request
        .kind
        .parse()
        .map_err(|e: anyhow::Error| AppError::BadRequest(e.to_string()))?;

    let title = request.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::BadRequest("title must not be empty".into()));
    }
    let request = checked_by_hand(request, kind)?;

    let mut item = MediaItem::empty(kind);
    item.title = title.clone();
    item.year = request.year;
    item.overview = request.overview;
    item.status = request.status;
    item.runtime = request.runtime;
    item.first_aired = request.first_aired;
    item.in_cinemas = request.in_cinemas;
    item.network = request.network;
    item.studio = request.studio;
    item.genres = request.genres;
    item.external_ids = request.external_ids;
    item.is_manual = true;
    item.slug = unique_slug(&state, kind, &title, request.year).await?;
    item.id = id_of_its_own(&state, kind).await?;

    // An identifier another work goes by is refused where it is written, in
    // the work's own transaction: checked beforehand, two entries made at once
    // with the same id both passed, and the second took it from the first.
    if let Err((source, value)) = repo::item::insert_manual(&state.db, &item).await? {
        return Err(AppError::Conflict(format!(
            "another entry already claims {source}={value}"
        )));
    }
    service::listing::after_write(&state, &item.id).await;
    // A list drawn before it was made is of the past.
    state.caches.touched(&item.id).await;

    tracing::info!(id = %item.id, actor = %identity.label(), "created a manual entry");

    audit::record(
        &state,
        Event {
            identity: Some(&identity),
            ip: &ip,
            action: Action::ItemCreated,
            target: Some(&item.id),
            detail: Some(&format!("{} \"{}\"", item.kind, item.title)),
        },
    )
    .await;

    let stored = service::load(&state, &item.id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("entry vanished after being created")))?;

    Ok((StatusCode::CREATED, Json(stored)))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
// Named explicitly: several modules declare a type with this name, and
// utoipa keys schemas on the leaf name alone — a collision silently
// drops one of them from the spec.
#[schema(as = UpdateItemRequest)]
pub struct UpdateRequest {
    pub is_enabled: Option<bool>,
}

/// Enable or disable an entry.
///
/// A disabled entry stays in the database and stops being served. Editing a
/// *field* is a different operation — see the override endpoints.
#[utoipa::path(
    patch, path = "/items/{id}", tag = TAG,
    operation_id = "items_update",
    params(("id" = String, Path, description = "The work's identifier")),
    request_body = UpdateRequest,
    responses(
        (status = 200, body = MediaItem),
        (status = 403, description = "The caller may not write"),
        (status = 404, description = "No such work"),
    ),
)]
async fn update(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    ip: ClientIp,
    Path(id): Path<String>,
    Json(request): Json<UpdateRequest>,
) -> AppResult<Json<MediaItem>> {
    identity.require_write()?;

    if let Some(enabled) = request.is_enabled {
        if !repo::item::set_enabled(&state.db, &id, enabled).await? {
            return Err(AppError::NotFound);
        }
        state.caches.touched(&id).await;

        audit::record(
            &state,
            Event {
                identity: Some(&identity),
                ip: &ip,
                action: Action::ItemUpdated,
                target: Some(&id),
                detail: Some(if enabled { "enabled" } else { "disabled" }),
            },
        )
        .await;
    }

    service::load(&state, &id)
        .await?
        .map(Json)
        .ok_or(AppError::NotFound)
}

/// Delete an entry and everything attached to it, overrides included.
#[utoipa::path(
    delete, path = "/items/{id}", tag = TAG,
    operation_id = "items_remove",
    params(("id" = String, Path, description = "The work's identifier")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 403, description = "The caller may not write"),
        (status = 404, description = "No such work"),
    ),
)]
async fn remove(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    ip: ClientIp,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    identity.require_write()?;

    // Read the title before it goes, so the trail says what was deleted rather
    // than only which id.
    let title = service::load(&state, &id).await?.map(|i| i.title);

    if !repo::item::delete(&state.db, &id).await? {
        return Err(AppError::NotFound);
    }

    state.caches.touched(&id).await;
    tracing::info!(%id, actor = %identity.label(), "deleted an entry");

    audit::record(
        &state,
        Event {
            identity: Some(&identity),
            ip: &ip,
            action: Action::ItemDeleted,
            target: Some(&id),
            detail: title.as_deref(),
        },
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(rename_all = "camelCase")]
pub struct RefreshQuery {
    /// `1` to be told what the refresh would write over — the values the
    /// sources give otherwise now, none of them locked — with nothing written,
    /// no run recorded and nobody told.
    #[serde(default, deserialize_with = "super::history::flag")]
    pub dry_run: bool,
}

/// What a refresh is answered with: the work as it now stands, or — for a
/// dry run — what the refresh would write over.
#[derive(Serialize, ToSchema)]
#[serde(untagged)]
// Named explicitly: one of two answers.
#[schema(as = RefreshAnswer)]
pub enum RefreshAnswer {
    Refreshed(Box<MediaItem>),
    Previewed(super::history::Preview),
}

/// Refetch from providers now, ignoring the refresh schedule.
///
/// Provider data and provider-sourced children are replaced. Manual overrides
/// are not touched — that is the point of them. What the refresh changed is
/// written to the work's journal, as the caller asked it. With `dryRun`,
/// nothing is: the sources are asked and merged as a refresh asks and merges
/// them, and the answer is what would be written over.
#[utoipa::path(
    post, path = "/items/{id}/refresh", tag = TAG,
    operation_id = "items_refresh",
    params(("id" = String, Path, description = "The work's identifier"), RefreshQuery),
    responses(
        (status = 200, description = "The work as it now stands; for a dry run, what the refresh would write over", body = RefreshAnswer),
        (status = 403, description = "The caller may not write"),
        (status = 404, description = "No such work"),
        (status = 409, description = "A manual entry, which has no source to refresh from"),
        (status = 502, description = "The provider could not be reached; for a dry run, no provider could resolve the work"),
    ),
)]
async fn refresh(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    ip: ClientIp,
    Path(id): Path<String>,
    Query(asked): Query<RefreshQuery>,
) -> AppResult<Json<RefreshAnswer>> {
    identity.require_write()?;

    let item = service::load(&state, &id)
        .await?
        .ok_or(AppError::NotFound)?;

    const MANUAL: &str = "a manual entry has no source to refresh from";

    // Only told what it would change: no run opened, nothing written.
    if asked.dry_run {
        if item.is_manual {
            return Err(AppError::Conflict(MANUAL.into()));
        }
        // Nobody to ask is said so, not passed off as nothing to change.
        let found = crate::jobs::refresh::preview(&state, &item)
            .await
            .map_err(AppError::UpstreamUnavailable)?
            .ok_or_else(|| {
                AppError::UpstreamUnavailable(anyhow::anyhow!(
                    "no provider could resolve this entry; a refresh would leave it as it is"
                ))
            })?;
        return Ok(Json(RefreshAnswer::Previewed(super::history::Preview::of(
            found,
        ))));
    }

    // Someone is waiting on this one, so it earns a row of its own rather than
    // being folded into a sweep summary.
    let by = identity.label();
    let record = repo::job::start_by(
        &state.db,
        repo::job::kinds::REFRESH_ITEM,
        Some(&id),
        Some(&by),
    )
    .await
    .inspect_err(|e| tracing::warn!(error = %e, "could not open a job run"))
    .ok();

    // A work made by hand has nothing to refresh from. Its run is closed as
    // the refusal it is — not left open, as it was, for the schedule to find
    // among the runs a crash abandoned.
    if item.is_manual {
        if let Some(record) = &record {
            crate::jobs::refresh::Recorder::for_run(Some(record))
                .note(
                    &state.db,
                    &id,
                    Some(&item),
                    repo::job::Outcome::Skipped,
                    MANUAL,
                )
                .await;
            if let Err(e) = repo::job::finish(&state.db, record, None, Some(MANUAL)).await {
                tracing::warn!(error = %e, "could not close the job run");
            }
        }
        return Err(AppError::Conflict(MANUAL.into()));
    }

    // What it changes is the caller's doing, in the work's journal.
    let outcome = service::asked(
        Some(by.clone()),
        None,
        crate::jobs::refresh::refresh_one(&state, &item),
    )
    .await;

    if let Some(record) = record {
        use crate::jobs::refresh::{Recorder, notes};
        let recorder = Recorder::for_run(Some(&record));
        let closed = match &outcome {
            Ok(Some(_)) => {
                recorder
                    .note(
                        &state.db,
                        &id,
                        Some(&item),
                        repo::job::Outcome::Ok,
                        notes::REFRESHED,
                    )
                    .await;
                repo::job::finish(&state.db, &record, Some(notes::REFRESHED), None).await
            }
            Ok(None) => {
                recorder
                    .note(
                        &state.db,
                        &id,
                        Some(&item),
                        repo::job::Outcome::Skipped,
                        "no provider could resolve it",
                    )
                    .await;
                repo::job::finish(
                    &state.db,
                    &record,
                    Some("no provider could resolve it"),
                    None,
                )
                .await
            }
            Err(e) => {
                recorder
                    .note(
                        &state.db,
                        &id,
                        Some(&item),
                        repo::job::Outcome::Failed,
                        &e.to_string(),
                    )
                    .await;
                repo::job::finish(&state.db, &record, None, Some(&e.to_string())).await
            }
        };

        if let Err(e) = closed {
            tracing::warn!(error = %e, "could not close the job run");
        }
    }

    let refreshed = outcome.map_err(AppError::UpstreamUnavailable)?;

    audit::record(
        &state,
        Event {
            identity: Some(&identity),
            ip: &ip,
            action: Action::ItemRefreshed,
            target: Some(&id),
            detail: Some(if refreshed.is_some() {
                "refreshed from a provider"
            } else {
                "no provider could resolve this entry"
            }),
        },
    )
    .await;

    Ok(Json(RefreshAnswer::Refreshed(Box::new(
        refreshed.unwrap_or(item),
    ))))
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummary {
    pub provider: String,
    pub fetched_at: String,
    #[schema(required)]
    pub etag: Option<String>,
    /// Omitted when `payload=false` was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotQuery {
    /// Include each provider's raw document. On by default; a series with a
    /// thousand episodes carries megabytes of it, which a caller that only
    /// wants to know *who* answered does not need.
    #[serde(default = "yes")]
    pub payload: bool,
    /// Only this provider's snapshot: `tmdb`, `tvdb`, `skyhook`…
    pub provider: Option<String>,
}

fn yes() -> bool {
    true
}

/// One provider a work could be synced from.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncSource {
    /// `tmdb`, `tvdb`, `skyhook`…
    pub provider: String,
    /// When it last answered for this work, if it ever has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetched_at: Option<String>,
    /// Why it cannot be asked now, when it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<service::gather::Unavailable>,
    /// Asked along with it, because part of what it gives is theirs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub brings: Vec<String>,
}

/// Where a work's values came from, and what it can be synced from.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceReport {
    /// Who gave what, as the last merge worked out. Absent for a work entered
    /// by hand, and for one not refreshed since the server began keeping it:
    /// such a work can only be refreshed in full.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance: Option<crate::merge::provenance::Provenance>,
    /// Every provider that could describe the work, in the order a refresh
    /// asks them.
    pub sources: Vec<SyncSource>,
    /// The locks whose sources say something else now, beside what they say.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diverging: Vec<super::history::Divergence>,
}

/// Who gave the work its values, and whom it can be synced from.
///
/// Field by field the provider whose value was kept, those that said the
/// same, those that said otherwise and those ahead of it that said nothing;
/// the images by source; the provider of the episode list. For the people who
/// keep the catalogue — a field locked by hand says so in the work itself.
#[utoipa::path(
    get, path = "/items/{id}/provenance", tag = TAG,
    operation_id = "items_provenance",
    params(("id" = String, Path, description = "The work's identifier")),
    responses(
        (status = 200, body = ProvenanceReport),
        (status = 403, description = "The caller may not write"),
        (status = 404, description = "No such work"),
    ),
)]
async fn provenance(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    Path(id): Path<String>,
) -> AppResult<Json<ProvenanceReport>> {
    identity.require_write()?;

    let stored = repo::item::get(&state.db, &id)
        .await?
        .ok_or(AppError::NotFound)?;
    let provenance = repo::item::provenance(&state.db, &id).await?;
    let fetched = repo::snapshot::fetched(&state.db, &id).await?;

    // A work entered by hand is asked like any other when it has an id to be
    // asked by — it can be a stub that fills in from its providers — and has
    // nothing to be asked about when it has none.
    let sources = service::gather::askable(&state, &stored, provenance.as_ref())
        .into_iter()
        .map(|source| SyncSource {
            provider: source.provider.to_string(),
            fetched_at: fetched
                .iter()
                .find(|(provider, _)| provider == source.provider)
                .map(|(_, at)| at.clone()),
            unavailable: source.unavailable,
            brings: source.brings.iter().map(|p| p.to_string()).collect(),
        })
        .collect();

    let diverging = super::history::diverging(&state, &id, provenance.as_ref()).await?;
    Ok(Json(ProvenanceReport {
        provenance,
        sources,
        diverging,
    }))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncRequest {
    /// The providers to ask again: `tmdb`, `tvdb`, `fanart`…
    pub sources: Vec<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncOutcome {
    /// The work as it now stands.
    pub item: MediaItem,
    /// Asked, and answered: what they said now stands.
    pub answered: Vec<String>,
    /// Asked, and failed or had nothing to say: what they gave before stands.
    pub silent: Vec<String>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(rename_all = "camelCase")]
pub struct SyncQuery {
    /// `1` to be told what asking these sources again would write over, with
    /// nothing written and nobody told.
    #[serde(default, deserialize_with = "super::history::flag")]
    pub dry_run: bool,
}

/// What a sync is answered with: what it did, or — for a dry run — what it
/// would write over.
#[derive(Serialize, ToSchema)]
#[serde(untagged)]
// Named explicitly: one of two answers.
#[schema(as = SyncAnswer)]
pub enum SyncAnswer {
    Synced(Box<SyncOutcome>),
    Previewed(super::history::Preview),
}

/// Ask some of a work's sources again, and only them.
///
/// What they say is weighed against what every other source said last time,
/// by the usual priority: the result is what a full refresh would make had
/// nobody else changed their mind. Fields locked by hand are not touched, and
/// the work's refresh schedule stands — this is not a refresh. What it
/// changed is written to the work's journal; with `dryRun`, nothing is, and
/// the answer is what would be written over.
#[utoipa::path(
    post, path = "/items/{id}/sync", tag = TAG,
    operation_id = "items_sync",
    params(("id" = String, Path, description = "The work's identifier"), SyncQuery),
    request_body = SyncRequest,
    responses(
        (status = 200, description = "What the sync did; for a dry run, what it would write over", body = SyncAnswer),
        (status = 400, description = "No sources, or one this work cannot be asked about"),
        (status = 403, description = "The caller may not write"),
        (status = 404, description = "No such work"),
        (status = 409, description = "Not refreshed since the server began recording where values come from, or written by something else meanwhile"),
        (status = 502, description = "None of the sources asked answered; nothing was changed"),
    ),
)]
async fn sync(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    ip: ClientIp,
    Path(id): Path<String>,
    Query(asked): Query<SyncQuery>,
    Json(request): Json<SyncRequest>,
) -> AppResult<Json<SyncAnswer>> {
    identity.require_write()?;
    if service::load(&state, &id)
        .await?
        .ok_or(AppError::NotFound)?
        .is_manual
    {
        return Err(AppError::Conflict(
            "a manual entry has no source to sync from".into(),
        ));
    }
    if request.sources.is_empty() {
        return Err(AppError::BadRequest("name the sources to ask again".into()));
    }

    let mut stored = repo::item::get(&state.db, &id)
        .await?
        .ok_or(AppError::NotFound)?;
    let recorded = repo::item::provenance(&state.db, &id).await?;

    // What is asked comes first: a source the work cannot be asked by is
    // refused as such, whatever else is true of it.
    let askable = service::gather::askable(&state, &stored, recorded.as_ref());
    if request.sources.len() > askable.len() {
        return Err(AppError::BadRequest("name the sources to ask again".into()));
    }

    let mut asking: Vec<&'static str> = Vec::new();
    for name in &request.sources {
        let source = askable
            .iter()
            .find(|s| s.provider == name.trim())
            .ok_or_else(|| AppError::BadRequest(format!("{name} does not describe this work")))?;
        if source.unavailable.is_some() {
            return Err(AppError::BadRequest(format!(
                "{} cannot be asked about this work now",
                source.provider
            )));
        }
        for provider in std::iter::once(source.provider).chain(source.brings.iter().copied()) {
            if !asking.contains(&provider) {
                asking.push(provider);
            }
        }
    }

    let Some(provenance) = recorded else {
        return Err(AppError::Conflict(
            "this work has not been refreshed since the server began recording where its values \
             come from; refresh it in full once"
                .into(),
        ));
    };

    repo::item::load_children(&state.db, &mut stored).await?;

    use service::gather::ResyncOutcome;

    // Only told what it would change: no run opened, nothing written.
    if asked.dry_run {
        let (outcome, found) = service::previewing(service::gather::resync(
            &state,
            &stored,
            &provenance,
            &asking,
        ))
        .await;
        return match outcome.map_err(AppError::UpstreamUnavailable)? {
            ResyncOutcome::Synced(done) => {
                Ok(Json(SyncAnswer::Previewed(super::history::Preview {
                    answered: done.answered.iter().map(|p| p.to_string()).collect(),
                    silent: done.silent.iter().map(|p| p.to_string()).collect(),
                    ..super::history::Preview::of(found)
                })))
            }
            ResyncOutcome::NoneAnswered => Err(AppError::UpstreamUnavailable(anyhow::anyhow!(
                "none of the sources asked answered; nothing would change"
            ))),
            ResyncOutcome::Gone => Err(AppError::NotFound),
            ResyncOutcome::Changed => Err(AppError::Conflict(
                "the work was written by something else while its sources were asked".into(),
            )),
        };
    }

    let by = identity.label();
    let record = repo::job::start_by(
        &state.db,
        repo::job::kinds::REFRESH_ITEM,
        Some(&id),
        Some(&by),
    )
    .await
    .inspect_err(|e| tracing::warn!(error = %e, "could not open a job run"))
    .ok();

    // What it changes is the caller's doing, in the work's journal.
    let outcome = service::asked(
        Some(by.clone()),
        None,
        service::gather::resync(&state, &stored, &provenance, &asking),
    )
    .await;
    let said = match &outcome {
        Ok(ResyncOutcome::Synced(done)) => format!("synced from {}", done.answered.join(", ")),
        Ok(ResyncOutcome::NoneAnswered) => format!("none of {} answered", asking.join(", ")),
        Ok(ResyncOutcome::Changed) => "changed while syncing; nothing written".to_string(),
        Ok(ResyncOutcome::Gone) => "deleted while syncing".to_string(),
        Err(e) => e.to_string(),
    };

    if let Some(record) = record {
        let closed = match &outcome {
            Ok(ResyncOutcome::Synced(_)) | Ok(ResyncOutcome::NoneAnswered) => {
                repo::job::finish(&state.db, &record, Some(&said), None).await
            }
            Ok(ResyncOutcome::Changed) | Ok(ResyncOutcome::Gone) | Err(_) => {
                repo::job::finish(&state.db, &record, None, Some(&said)).await
            }
        };
        if let Err(e) = closed {
            tracing::warn!(error = %e, "could not close the job run");
        }
    }

    let done = match outcome.map_err(AppError::UpstreamUnavailable)? {
        ResyncOutcome::Synced(done) => done,
        ResyncOutcome::NoneAnswered => {
            return Err(AppError::UpstreamUnavailable(anyhow::anyhow!(
                "none of the sources asked answered; nothing was changed"
            )));
        }
        ResyncOutcome::Gone => return Err(AppError::NotFound),
        ResyncOutcome::Changed => {
            return Err(AppError::Conflict(
                "the work was written by something else while its sources were asked; nothing \
                 was changed — sync again"
                    .into(),
            ));
        }
    };

    audit::record(
        &state,
        Event {
            identity: Some(&identity),
            ip: &ip,
            action: Action::ItemSynced,
            target: Some(&id),
            detail: Some(&said),
        },
    )
    .await;

    Ok(Json(SyncAnswer::Synced(Box::new(SyncOutcome {
        item: done.item,
        answered: done.answered.iter().map(|p| p.to_string()).collect(),
        silent: done.silent.iter().map(|p| p.to_string()).collect(),
    }))))
}

/// The raw provider documents behind an entry.
///
/// Useful for diagnosing a mapping that produced the wrong canonical value.
/// Of a work this caller may see, as its own page decides it.
#[utoipa::path(
    get, path = "/items/{id}/snapshots", tag = TAG,
    operation_id = "items_snapshots",
    params(("id" = String, Path, description = "The work's identifier"), SnapshotQuery),
    responses(
        (status = 200, body = Vec<SnapshotSummary>),
        (status = 404, description = "No such work, or none this caller may see"),
    ),
)]
async fn snapshots(
    State(state): State<AppState>,
    Extension(identity): Extension<Identity>,
    Path(id): Path<String>,
    Query(query): Query<SnapshotQuery>,
) -> AppResult<Json<Vec<SnapshotSummary>>> {
    // Switched off, or kept from this caller by the adult policy: its raw
    // documents are kept from them as the work is.
    super::visible_work(&state, &identity, &id).await?;
    let snapshots = repo::snapshot::list(&state.db, &id).await?;

    let wanted = query
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty());

    Ok(Json(
        snapshots
            .into_iter()
            .filter(|s| wanted.is_none_or(|p| s.provider == p))
            .map(|s| SnapshotSummary {
                provider: s.provider,
                fetched_at: s.fetched_at,
                etag: s.etag,
                payload: query.payload.then_some(s.payload),
            })
            .collect(),
    ))
}

// ─── helpers ─────────────────────────────────────────────────────────────────

/// The most genres, and the most AniList or MyAnimeList entries, a work is
/// entered by hand with.
const MOST_BY_HAND: usize = 50;

/// The longest title a work is entered by hand with, and the longest overview.
const TITLE_MOST: usize = 500;
const OVERVIEW_MOST: usize = 20_000;

/// The years a work is entered by hand in: four digits, from before the first
/// film to well past anything announced.
const YEARS: std::ops::RangeInclusive<i32> = 1800..=2200;

/// The longest a work entered by hand runs, in minutes: a few days, which the
/// longest films ever shown fall well short of.
const RUNTIME_MOST: i32 = 10_000;

/// What a work entered by hand says, checked as the same fields are when
/// they are locked by hand, and tidied: a day as a day — one typed in as
/// "TBA" was stored, served, and failed in Sonarr — a status the clients
/// know, a runtime that is not negative, identifiers each in its own shape,
/// and lists of a sane length. Thousands of AniList ids were one bound value
/// each in the statement that looks for a work's Fan-Kai cut, which failed
/// past the engine's limit and left the work without its links.
///
/// Text is trimmed and a blank one dropped, a status is spelt as the clients
/// spell it, and a genre named twice is kept once: what the form sends is
/// what an interface would send, not what a client must be served.
fn checked_by_hand(mut request: CreateRequest, kind: MediaKind) -> AppResult<CreateRequest> {
    use crate::domain::fields::{self, Scope};

    let tidy = |text: Option<String>| text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    request.overview = tidy(request.overview);
    request.status = tidy(request.status);
    request.first_aired = tidy(request.first_aired);
    request.in_cinemas = tidy(request.in_cinemas);
    request.network = tidy(request.network);
    request.studio = tidy(request.studio);

    if request.title.trim().chars().count() > TITLE_MOST {
        return Err(AppError::BadRequest(format!(
            "a title is at most {TITLE_MOST} characters"
        )));
    }
    if request
        .overview
        .as_ref()
        .is_some_and(|o| o.chars().count() > OVERVIEW_MOST)
    {
        return Err(AppError::BadRequest(format!(
            "an overview is at most {OVERVIEW_MOST} characters"
        )));
    }
    for (what, text) in [("network", &request.network), ("studio", &request.studio)] {
        if text
            .as_ref()
            .is_some_and(|t| t.chars().count() > FILTER_TEXT)
        {
            return Err(AppError::BadRequest(format!(
                "{what} is at most {FILTER_TEXT} characters"
            )));
        }
    }
    if request.year.is_some_and(|y| !YEARS.contains(&y)) {
        return Err(AppError::BadRequest(format!(
            "a year is between {} and {}",
            YEARS.start(),
            YEARS.end()
        )));
    }
    if let Some(asked) = request.status.take() {
        let known = statuses(kind);
        let status = known
            .iter()
            .find(|s| s.eq_ignore_ascii_case(&asked))
            .ok_or_else(|| {
                AppError::BadRequest(format!(
                    "a {kind}'s status is one of {}, not {asked:?}",
                    known.join(", ")
                ))
            })?;
        request.status = Some((*status).to_string());
    }

    let check = |field: &str, value: Option<&String>| -> AppResult<()> {
        match value {
            Some(text) => fields::validate(
                Scope::Item,
                field,
                Some(&serde_json::Value::String(text.clone())),
            )
            .map_err(AppError::BadRequest),
            None => Ok(()),
        }
    };
    check("firstAired", request.first_aired.as_ref())?;
    check("inCinemas", request.in_cinemas.as_ref())?;

    if request
        .runtime
        .is_some_and(|r| !(0..=RUNTIME_MOST).contains(&r))
    {
        return Err(AppError::BadRequest(format!(
            "a runtime is a number of minutes, from 0 to {RUNTIME_MOST}"
        )));
    }

    let mut genres: Vec<String> = Vec::new();
    for genre in request.genres.iter().map(|g| g.trim()) {
        if !genres
            .iter()
            .any(|kept| kept.to_lowercase() == genre.to_lowercase())
        {
            genres.push(genre.to_string());
        }
    }
    if genres.len() > MOST_BY_HAND
        || genres
            .iter()
            .any(|g| g.is_empty() || g.chars().count() > FILTER_TEXT)
    {
        return Err(AppError::BadRequest(format!(
            "at most {MOST_BY_HAND} genres, each of one to {FILTER_TEXT} characters"
        )));
    }
    request.genres = genres;

    let ids = &mut request.external_ids;
    if ids.mal.len() > MOST_BY_HAND || ids.anilist.len() > MOST_BY_HAND {
        return Err(AppError::BadRequest(format!(
            "at most {MOST_BY_HAND} MyAnimeList and {MOST_BY_HAND} AniList entries"
        )));
    }
    // A number is a provider's, and none of theirs is nought or below; an
    // IMDb identifier is `tt` and its digits, which every client's link and
    // IMDb's ratings are looked up by.
    let numbers = [
        ids.tmdb, ids.tvdb, ids.tvmaze, ids.tvrage, ids.trakt, ids.fankai,
    ];
    if numbers.into_iter().flatten().any(|n| n <= 0)
        || ids.mal.iter().chain(&ids.anilist).any(|n| *n <= 0)
    {
        return Err(AppError::BadRequest(
            "an identifier is a whole number above zero".into(),
        ));
    }
    if let Some(imdb) = ids.imdb.take() {
        let imdb = imdb.trim().to_ascii_lowercase();
        if !is_imdb(&imdb) {
            return Err(AppError::BadRequest(format!(
                "an IMDb identifier is tt and seven to ten digits, not {imdb:?}"
            )));
        }
        ids.imdb = Some(imdb);
    }
    Ok(request)
}

/// An id for a work entered by hand whose number — the id Sonarr or Radarr
/// is handed for it while nothing elsewhere names it ([`service::ids::own`])
/// — no other work entered by hand of its kind is handed already: two would
/// lead a client to one work under one number. Each such work held makes a
/// clash one chance in a little over a billion; another id is drawn when one
/// comes.
async fn id_of_its_own(state: &AppState, kind: MediaKind) -> AppResult<String> {
    let taken = service::own_holders(state, kind).await?;
    for _ in 0..16 {
        let id = crate::db::new_id();
        if !taken.contains_key(&service::ids::own(&id)) {
            return Ok(id);
        }
    }
    Err(AppError::Internal(anyhow::anyhow!(
        "no id of a number of its own was drawn for a work entered by hand"
    )))
}

/// The statuses a work may be given by hand, as its clients spell them:
/// Sonarr's for a series, Radarr's for a film.
fn statuses(kind: MediaKind) -> &'static [&'static str] {
    match kind {
        MediaKind::Series => &["continuing", "ended", "upcoming", "deleted"],
        MediaKind::Movie => &["tba", "announced", "inCinemas", "released", "deleted"],
    }
}

/// `tt` and seven to ten digits: an IMDb title's identifier.
fn is_imdb(id: &str) -> bool {
    id.strip_prefix("tt").is_some_and(|digits| {
        (7..=10).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
    })
}

/// A slug not already taken by another work of the same kind.
///
/// Two films can share a title and a year; the slug is a primary key here, so
/// the second one gets a suffix rather than failing the create.
async fn unique_slug(
    state: &AppState,
    kind: MediaKind,
    title: &str,
    year: Option<i32>,
) -> AppResult<String> {
    let base = make_slug(title, year);

    if repo::item::find_id_by_slug(&state.db, kind, &base)
        .await?
        .is_none()
    {
        return Ok(base);
    }

    for suffix in 2..=50 {
        let candidate = format!("{base}-{suffix}");
        if repo::item::find_id_by_slug(&state.db, kind, &candidate)
            .await?
            .is_none()
        {
            return Ok(candidate);
        }
    }

    Err(AppError::Conflict(format!(
        "too many entries already share the slug {base:?}"
    )))
}

#[cfg(test)]
mod tests {
    use axum::http::Uri;
    use serde_json::{Value, json};

    use super::*;
    use crate::{
        db::repo::{child::blank_image, item::ItemWrite, override_field},
        domain::{CoverType, fields::Scope},
    };

    /// Authentication switched off: an administrator, as far as a guard asks.
    fn admin() -> Extension<Identity> {
        Extension(Identity::Anonymous)
    }

    /// A film its providers filled in full — a poster of its own, an overview,
    /// an IMDb identifier, refreshed — changed by `adjust`, and stored.
    async fn stored(
        state: &AppState,
        n: i64,
        title: &str,
        adjust: impl FnOnce(&mut MediaItem),
    ) -> String {
        let mut item = MediaItem::empty(MediaKind::Movie);
        item.title = title.into();
        item.overview = Some("Said in full.".into());
        item.refreshed_at = Some(crate::db::now());
        item.external_ids = ExternalIds {
            tmdb: Some(1_000 + n),
            imdb: Some(format!("tt{:07}", 1_000 + n)),
            ..Default::default()
        };
        let mut poster = blank_image(
            CoverType::Poster,
            format!("https://example.invalid/{n}.jpg"),
        );
        poster.is_manual = false;
        item.images = vec![poster];
        adjust(&mut item);
        item.slug = make_slug(&item.title, None);

        repo::item::upsert(
            &state.db,
            ItemWrite {
                item: &item,
                replace_children: true,
            },
        )
        .await
        .expect("stored");
        item.id
    }

    /// The titles a list asks for, sorted: the order is not what is checked.
    async fn titles(
        state: &AppState,
        identity: Extension<Identity>,
        asked: &str,
    ) -> AppResult<Vec<String>> {
        let uri: Uri = format!("/items?includeDisabled=true&limit=100&{asked}")
            .parse()
            .expect("an address");
        let Query(query) = Query::<ListQuery>::try_from_uri(&uri).expect("a query");
        let response = list(State(state.clone()), identity, Query(query)).await?;
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("a body");
        let page: Value = serde_json::from_slice(&body).expect("JSON");
        let mut titles: Vec<String> = page["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|item| item["title"].as_str().expect("a title").to_string())
            .collect();
        titles.sort();
        Ok(titles)
    }

    #[tokio::test]
    async fn the_register_narrows_to_what_a_record_lacks() {
        let state = crate::api::native::testing::server().await;

        stored(&state, 1, "Complete", |_| {}).await;
        stored(&state, 2, "No poster", |w| w.images.clear()).await;
        // A season's poster is the season's: the work still has none.
        stored(&state, 3, "Season poster only", |w| {
            w.kind = MediaKind::Series;
            w.images[0].season_number = Some(1);
        })
        .await;
        let chosen = stored(&state, 4, "Chosen poster", |w| w.images.clear()).await;
        override_field::set(
            &state.db,
            &chosen,
            Scope::Item,
            "primaryPoster",
            Some(&json!("https://example.invalid/chosen.jpg")),
            None,
        )
        .await
        .expect("chosen");
        stored(&state, 5, "No overview", |w| w.overview = None).await;
        let cleared = stored(&state, 6, "Cleared overview", |_| {}).await;
        override_field::set(&state.db, &cleared, Scope::Item, "overview", None, None)
            .await
            .expect("cleared");
        let typed = stored(&state, 7, "Overview by hand", |w| w.overview = None).await;
        override_field::set(
            &state.db,
            &typed,
            Scope::Item,
            "overview",
            Some(&json!("Typed in.")),
            None,
        )
        .await
        .expect("typed");
        // Written for the readers of one language only: everybody else is
        // still given none.
        let french = stored(&state, 13, "Overview in French only", |w| w.overview = None).await;
        override_field::set_in(
            &state.db,
            &french,
            "item",
            "overview",
            "fra",
            Some(&json!("Écrit pour les lecteurs français.")),
            None,
        )
        .await
        .expect("written in French");
        stored(&state, 8, "No IMDb", |w| w.external_ids.imdb = None).await;
        stored(&state, 9, "Never refreshed", |w| w.refreshed_at = None).await;
        // Never refreshed either, and never to be: entered by hand, or with
        // nothing to be refreshed by.
        stored(&state, 10, "Entered by hand", |w| {
            w.is_manual = true;
            w.refreshed_at = None;
        })
        .await;
        stored(&state, 11, "Nothing to refresh by", |w| {
            w.refreshed_at = None;
            w.external_ids = ExternalIds::default();
        })
        .await;
        stored(&state, 12, "Bare", |w| {
            w.images.clear();
            w.overview = None;
        })
        .await;
        // The poster of "No IMDb", which the media store gave up fetching.
        sqlx::query(state.db.sql(
            "INSERT INTO media_asset (id, origin, kind, status, attempts, error, created_at)
             VALUES (?, 'https://example.invalid/8.jpg', 'image', 'failed', 5, '404', ?)",
        ))
        .bind(crate::db::new_id())
        .bind(crate::db::now())
        .execute(state.db.pool())
        .await
        .expect("given up on");

        let narrowed = |asked: &'static str| titles(&state, admin(), asked);
        assert_eq!(
            narrowed("missing=poster").await.expect("listed"),
            ["Bare", "No poster", "Season poster only"]
        );
        assert_eq!(
            narrowed("missing=overview").await.expect("listed"),
            [
                "Bare",
                "Cleared overview",
                "No overview",
                "Overview in French only"
            ]
        );
        assert_eq!(
            narrowed("missing=imdb").await.expect("listed"),
            ["No IMDb", "Nothing to refresh by"]
        );
        assert_eq!(
            narrowed("missing=refresh").await.expect("listed"),
            ["Never refreshed"]
        );
        // Several narrow together, each named once however often it is.
        assert_eq!(
            narrowed("missing=poster,overview").await.expect("listed"),
            ["Bare"]
        );
        assert_eq!(
            narrowed("missing=%20poster%20,poster,")
                .await
                .expect("listed"),
            ["Bare", "No poster", "Season poster only"]
        );
        // With a text search, which ends the statement early on SQLite.
        assert_eq!(
            narrowed("missing=poster&term=poster")
                .await
                .expect("listed"),
            ["No poster", "Season poster only"]
        );

        assert_eq!(
            narrowed("missing=mediaFailed").await.expect("listed"),
            ["No IMDb"]
        );
        // Each gap counted as its filter lists it, for the figure beside it.
        assert_eq!(
            counted_gaps(&state, &Identity::Anonymous)
                .await
                .expect("counted"),
            Gaps {
                poster: 3,
                overview: 4,
                imdb: 2,
                refresh: 1,
                diverging_lock: 0,
                duplicates: 0,
                media_failed: 1,
            }
        );
        assert!(
            gaps(State(state.clone()), Extension(Identity::Visitor))
                .await
                .is_err(),
            "a visitor is not told what the register lacks"
        );

        // A gap the register does not know is refused.
        assert!(matches!(
            narrowed("missing=trailer").await,
            Err(AppError::BadRequest(_))
        ));

        // A visitor is answered as if nothing had been asked.
        let seen = titles(&state, Extension(Identity::Visitor), "missing=poster")
            .await
            .expect("listed");
        assert!(seen.contains(&"Complete".to_string()), "{seen:?}");
        assert_eq!(seen.len(), 13);
    }

    #[test]
    fn an_entry_by_hand_is_checked_and_tidied() {
        let asked = |body: Value| -> AppResult<CreateRequest> {
            let request: CreateRequest = serde_json::from_value(body).expect("a request");
            let kind = request.kind.parse().expect("a kind");
            checked_by_hand(request, kind)
        };

        // The twelve fields, as the form sends them.
        let tidied = asked(json!({
            "kind": "series",
            "title": "L’Atelier",
            "year": 2031,
            "overview": "  Une restauratrice.  ",
            "status": "Ended",
            "runtime": 42,
            "firstAired": "2031-03-02",
            "inCinemas": " ",
            "network": " Arte ",
            "studio": "",
            "genres": ["Drama", " drama", "Mystery"],
            "externalIds": {"tvdb": 81189, "tmdb": 1396, "imdb": "TT0903747"},
        }))
        .expect("checked");
        assert_eq!(tidied.overview.as_deref(), Some("Une restauratrice."));
        assert_eq!(tidied.status.as_deref(), Some("ended"));
        assert_eq!(tidied.in_cinemas, None);
        assert_eq!(tidied.network.as_deref(), Some("Arte"));
        assert_eq!(tidied.studio, None);
        assert_eq!(tidied.genres, ["Drama", "Mystery"]);
        assert_eq!(tidied.external_ids.imdb.as_deref(), Some("tt0903747"));

        // A film's status is Radarr's.
        let film =
            asked(json!({"kind": "movie", "title": "x", "status": "incinemas"})).expect("checked");
        assert_eq!(film.status.as_deref(), Some("inCinemas"));

        for refused in [
            json!({"kind": "series", "title": "x", "status": "released"}),
            json!({"kind": "movie", "title": "x", "status": "airing"}),
            json!({"kind": "movie", "title": "x", "year": 99}),
            json!({"kind": "movie", "title": "x", "runtime": -1}),
            json!({"kind": "movie", "title": "x", "inCinemas": "TBA"}),
            json!({"kind": "movie", "title": "x", "externalIds": {"tmdb": 0}}),
            json!({"kind": "movie", "title": "x", "externalIds": {"imdb": "nm0000001"}}),
            json!({"kind": "movie", "title": "x", "genres": [" "]}),
            json!({"kind": "movie", "title": "x".repeat(501)}),
        ] {
            assert!(
                matches!(asked(refused.clone()), Err(AppError::BadRequest(_))),
                "{refused} was let through"
            );
        }
    }

    /// The titles a list answers with, in its own order.
    async fn in_order(state: &AppState, asked: &str) -> AppResult<(Vec<String>, i64)> {
        let uri: Uri = format!("/items?limit=100&{asked}")
            .parse()
            .expect("an address");
        let Query(query) = Query::<ListQuery>::try_from_uri(&uri).expect("a query");
        let response = list(State(state.clone()), admin(), Query(query)).await?;
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("a body");
        let page: Value = serde_json::from_slice(&body).expect("JSON");
        let titles = page["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|item| item["title"].as_str().expect("a title").to_string())
            .collect();
        Ok((titles, page["total"].as_i64().expect("a total")))
    }

    #[tokio::test]
    async fn a_search_is_ranked_unless_another_order_is_asked_for() {
        let state = crate::api::native::testing::server().await;
        stored(&state, 1, "Breaking Bad", |w| w.popularity = Some(50.0)).await;
        stored(&state, 2, "The Breaking Point", |w| {
            w.popularity = Some(900.0)
        })
        .await;
        stored(&state, 3, "Breaking", |w| w.popularity = Some(1.0)).await;

        // The term itself, then a title that starts with it, then one with a
        // word that does: better known or not.
        let (ranked, total) = in_order(&state, "term=breaking").await.expect("listed");
        assert_eq!(ranked, ["Breaking", "Breaking Bad", "The Breaking Point"]);
        assert_eq!(total, 3);
        // Asked for another order, the same works in it.
        let (by_title, _) = in_order(&state, "term=breaking&sort=title")
            .await
            .expect("listed");
        assert_eq!(by_title, ["Breaking", "Breaking Bad", "The Breaking Point"]);
        let (popular, _) = in_order(&state, "term=breaking&sort=popularity")
            .await
            .expect("listed");
        assert_eq!(popular, ["The Breaking Point", "Breaking Bad", "Breaking"]);
        // Misspelt, counted as it is listed.
        let (found, total) = in_order(&state, "term=breking%20bad")
            .await
            .expect("listed");
        assert_eq!(found.first().map(String::as_str), Some("Breaking Bad"));
        assert_eq!(total, found.len() as i64);
    }

    /// The list as a caller is answered for `asked`, whatever the status.
    async fn answered(state: &AppState, asked: &str) -> Response {
        let uri: Uri = format!("/items?{asked}").parse().expect("an address");
        let Query(query) = Query::<ListQuery>::try_from_uri(&uri).expect("a query");
        list(State(state.clone()), admin(), Query(query))
            .await
            .expect("answered")
    }

    /// Every place for the reads no cache answered, taken.
    async fn all_places_taken(state: &AppState) -> Vec<tokio::sync::OwnedSemaphorePermit> {
        let mut held = Vec::new();
        while state.caches.cold.free() > 0 {
            held.push(state.caches.cold.take().await.expect("a place"));
        }
        held
    }

    /// A page nobody asked for is read from the database a few at a time: a
    /// caller waits for its turn, and is turned away — told when to come
    /// back — when none comes. A page the cache holds is answered whatever.
    #[tokio::test]
    async fn a_page_nobody_asked_for_waits_for_a_place_and_is_turned_away_without_one() {
        use std::time::Duration;

        let state = crate::api::native::testing::server().await;
        stored(&state, 1, "Heat", |_| {}).await;
        state.caches.cold.wait_at_most(Duration::from_millis(30));

        // A place free: read, and kept.
        assert_eq!(
            answered(&state, "limit=10&sort=title").await.status(),
            StatusCode::OK
        );

        let mut held = all_places_taken(&state).await;
        // The page kept is answered with no place at all…
        assert_eq!(
            answered(&state, "limit=10&sort=title").await.status(),
            StatusCode::OK
        );
        // …and one that nothing kept is not read: a 503, and when to ask again.
        let turned_away = answered(&state, "limit=10&sort=release").await;
        assert_eq!(turned_away.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(turned_away.headers()[header::RETRY_AFTER], "5");
        let body = axum::body::to_bytes(turned_away.into_body(), usize::MAX)
            .await
            .expect("a body");
        let said: Value = serde_json::from_slice(&body).expect("JSON");
        assert_eq!(said["error"], "busy");

        // A place given back is the next caller's.
        held.pop();
        assert_eq!(
            answered(&state, "limit=10&sort=release").await.status(),
            StatusCode::OK
        );
    }

    /// Two callers asking for the same page when no place is free: the one
    /// that waits is answered from what the other made, and reads nothing.
    #[tokio::test]
    async fn a_caller_that_waited_for_a_place_is_answered_from_what_the_other_made() {
        use std::time::Duration;

        let state = crate::api::native::testing::server().await;
        stored(&state, 1, "Heat", |_| {}).await;
        state.caches.cold.wait_at_most(Duration::from_secs(5));

        // One place left, for one of them: the other waits for it, and finds
        // the page made when it has it.
        let mut held = all_places_taken(&state).await;
        held.pop();
        let hits = state.caches.searches.l1_tally().hits;

        let (first, second) = tokio::join!(
            answered(&state, "limit=10&sort=title"),
            answered(&state, "limit=10&sort=title")
        );
        assert_eq!(first.status(), StatusCode::OK);
        assert_eq!(second.status(), StatusCode::OK);
        let (first, second) = (
            axum::body::to_bytes(first.into_body(), usize::MAX)
                .await
                .expect("a body"),
            axum::body::to_bytes(second.into_body(), usize::MAX)
                .await
                .expect("a body"),
        );
        assert_eq!(first, second);
        assert_eq!(
            state.caches.searches.l1_tally().hits,
            hits + 1,
            "one made the page, the other found it made"
        );
    }

    #[tokio::test]
    async fn a_seasons_title_and_synopsis_are_read_in_the_language_asked_where_held() {
        let state = crate::api::native::testing::server().await;
        let mut work = MediaItem::empty(MediaKind::Series);
        work.title = "Tidewater Almanac".into();
        work.slug = make_slug(&work.title, None);
        use crate::domain::Translation;

        let season = |number: i32, title: &str, translations: Vec<Translation>| {
            let mut season = crate::db::repo::child::blank_season(number);
            // As a source gave it: a season made by hand is written apart.
            season.is_manual = false;
            season.title = Some(title.into());
            season.overview = Some(format!("{title}, as kept."));
            season.translations = translations;
            season
        };
        let said = |language: &str, title: &str, overview: &str| Translation {
            language: language.into(),
            title: Some(title.into()),
            overview: Some(overview.into()),
            tagline: None,
            is_manual: false,
        };
        work.seasons = vec![
            season(
                1,
                "The Ebb",
                vec![said("fra", "Le Reflux", "La mer se retire.")],
            ),
            // Held in German alone, and with a French title TMDB left empty.
            season(
                2,
                "The Flow",
                vec![
                    said("deu", "Die Flut", "Das Meer kommt."),
                    said("fra", " ", ""),
                ],
            ),
        ];
        repo::item::upsert(
            &state.db,
            ItemWrite {
                item: &work,
                replace_children: true,
            },
        )
        .await
        .expect("stored");

        let read = |language: &'static str| {
            let state = state.clone();
            let id = work.id.clone();
            async move {
                let Json(item) = detail(
                    State(state),
                    admin(),
                    Path(id),
                    Query(DetailQuery {
                        language: Some(language.into()),
                    }),
                )
                .await
                .expect("read");
                item.seasons
                    .iter()
                    .map(|s| {
                        (
                            s.title.clone().unwrap_or_default(),
                            s.overview.clone().unwrap_or_default(),
                        )
                    })
                    .collect::<Vec<_>>()
            }
        };
        let pair = |title: &str, overview: &str| (title.to_string(), overview.to_string());

        assert_eq!(
            read("fr").await,
            [
                pair("Le Reflux", "La mer se retire."),
                pair("The Flow", "The Flow, as kept."),
            ]
        );
        assert_eq!(read("de-DE").await[1], pair("Die Flut", "Das Meer kommt."));
        // The catalogue's own language is the seasons' own.
        assert_eq!(read("en").await[0], pair("The Ebb", "The Ebb, as kept."));
    }

    #[tokio::test]
    async fn the_further_filters_are_checked_before_they_narrow() {
        let state = crate::api::native::testing::server().await;
        stored(&state, 1, "Long", |w| {
            w.runtime = Some(150);
            w.production_countries = vec!["FR".into()];
        })
        .await;
        stored(&state, 2, "Short", |w| w.runtime = Some(80)).await;

        let (long, _) = in_order(&state, "runtimeMin=120&country=fr")
            .await
            .expect("listed");
        assert_eq!(long, ["Long"]);
        let (short, _) = in_order(&state, "runtimeMax=90&sort=runtime")
            .await
            .expect("listed");
        assert_eq!(short, ["Short"]);
        for refused in ["country=France", "region=1", "runtimeMin=-5", "sort=length"] {
            assert!(
                matches!(
                    in_order(&state, refused).await,
                    Err(AppError::BadRequest(_))
                ),
                "{refused} was let through"
            );
        }
    }

    /// A page of the list as JSON, as `asked`.
    async fn page_of(state: &AppState, asked: &str) -> AppResult<Value> {
        let uri: Uri = format!("/items?{asked}").parse().expect("an address");
        let Query(query) = Query::<ListQuery>::try_from_uri(&uri).expect("a query");
        let response = list(State(state.clone()), admin(), Query(query)).await?;
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("a body");
        Ok(serde_json::from_slice(&body).expect("JSON"))
    }

    /// The ids of a page, in its order.
    fn ids(page: &Value) -> Vec<String> {
        page["items"]
            .as_array()
            .expect("items")
            .iter()
            .map(|item| item["id"].as_str().expect("an id").to_string())
            .collect()
    }

    /// Every work of a list, read `limit` at a time by cursor from the first
    /// page on: in order, and how many pages it took.
    async fn by_cursor(state: &AppState, asked: &str, limit: usize) -> (Vec<String>, usize) {
        let mut read = Vec::new();
        let mut cursor: Option<String> = None;
        let mut pages = 0;
        loop {
            let at = cursor
                .as_deref()
                .map(|c| format!("&cursor={}", urlencoding::encode(c)))
                .unwrap_or_default();
            let page = page_of(state, &format!("limit={limit}&{asked}{at}"))
                .await
                .expect("a page");
            pages += 1;
            assert!(pages < 50, "{asked}: the pages never end");
            read.extend(ids(&page));
            match page["nextCursor"].as_str() {
                Some(next) => cursor = Some(next.to_string()),
                None => break,
            }
        }
        (read, pages)
    }

    #[tokio::test]
    async fn the_list_pages_by_cursor_in_every_order_as_it_does_by_offset() {
        let state = crate::api::native::testing::server().await;
        // Ties and gaps in every column a list is ordered by: two works of
        // one title, works with no score, no runtime, no date.
        type Shape = (&'static str, Option<f64>, Option<i32>, Option<&'static str>);
        let shapes: [Shape; 9] = [
            ("Alpha", Some(50.0), Some(90), Some("2001-01-01")),
            ("Bravo", Some(50.0), None, Some("2001-01-01")),
            ("Bravo", Some(50.0), Some(90), None),
            ("Charlie", None, Some(120), Some("1999-05-05")),
            ("Delta", Some(10.5), Some(45), None),
            ("Echo", None, None, None),
            ("Foxtrot", Some(99.25), Some(90), Some("2020-02-02")),
            ("Golf", Some(10.5), Some(200), Some("2020-02-02")),
            ("Hotel", Some(0.0), Some(1), Some("1950-01-01")),
        ];
        for (n, (title, popularity, runtime, released)) in shapes.into_iter().enumerate() {
            stored(&state, n as i64, title, |w| {
                w.popularity = popularity;
                w.runtime = runtime;
                w.in_cinemas = released.map(str::to_string);
                // A second work of one title is another kind: the slug, a
                // title's, is one per kind.
                if n == 2 {
                    w.kind = MediaKind::Series;
                }
                if title == "Golf" {
                    w.kind = MediaKind::Series;
                    w.episodes = (1..=3)
                        .map(|number| crate::domain::Episode {
                            id: String::new(),
                            season_number: 1,
                            episode_number: number,
                            absolute_episode_number: None,
                            aired_after_season_number: None,
                            aired_before_season_number: None,
                            aired_before_episode_number: None,
                            title: format!("Part {number}"),
                            overview: None,
                            air_date: Some(format!("2020-02-0{number}")),
                            air_date_utc: None,
                            runtime: None,
                            finale_type: None,
                            production_code: None,
                            image: None,
                            tvdb_id: None,
                            tmdb_id: None,
                            rating: None,
                            is_manual: false,
                        })
                        .collect();
                }
            })
            .await;
        }

        for sort in [
            "popularity",
            "rating",
            "release",
            "title",
            "added",
            "refreshed",
            "runtime",
            "lastAired",
            "episodes",
        ] {
            for order in ["", "&order=asc", "&order=desc"] {
                let asked = format!("sort={sort}{order}");
                let whole = page_of(&state, &format!("limit=100&{asked}"))
                    .await
                    .expect("the list");
                assert!(whole.get("nextCursor").is_none(), "{asked}: {whole}");
                let (read, pages) = by_cursor(&state, &asked, 2).await;
                assert_eq!(read, ids(&whole), "{asked}");
                assert_eq!(pages, 5, "{asked}");
                // The same, from an offset's page: it says where the next
                // begins too.
                let third = page_of(&state, &format!("limit=2&offset=4&{asked}"))
                    .await
                    .expect("a page");
                assert_eq!(ids(&third), read[4..6], "{asked}");
                let after = third["nextCursor"].as_str().expect("more");
                let fourth = page_of(
                    &state,
                    &format!("limit=2&{asked}&cursor={}", urlencoding::encode(after)),
                )
                .await
                .expect("a page");
                assert_eq!(ids(&fourth), read[6..8], "{asked}");
            }
        }
    }

    #[tokio::test]
    async fn a_cursor_goes_on_past_what_was_added_meanwhile() {
        let state = crate::api::native::testing::server().await;
        for (n, title) in ["A", "B", "C", "D", "E"].into_iter().enumerate() {
            stored(&state, n as i64, title, |w| {
                w.popularity = Some(100.0 - n as f64)
            })
            .await;
        }
        let first = page_of(&state, "limit=2").await.expect("a page");
        let titles = |page: &Value| -> Vec<String> {
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| item["title"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(titles(&first), ["A", "B"]);
        assert_eq!(first["total"], 5);
        let cursor = first["nextCursor"].as_str().expect("more").to_string();

        // Two works ahead of the page read, while the reader reads it.
        stored(&state, 10, "Newer", |w| w.popularity = Some(500.0)).await;
        stored(&state, 11, "Newest", |w| w.popularity = Some(600.0)).await;

        let next = page_of(
            &state,
            &format!("limit=2&cursor={}", urlencoding::encode(&cursor)),
        )
        .await
        .expect("a page");
        assert_eq!(titles(&next), ["C", "D"]);
        assert_eq!(next["total"], 7);
        // An offset would have shown B again, and A.
        let shifted = page_of(&state, "limit=2&offset=2").await.expect("a page");
        assert_eq!(titles(&shifted), ["A", "B"]);
    }

    #[tokio::test]
    async fn a_cursor_is_for_the_list_and_the_order_it_came_from() {
        let state = crate::api::native::testing::server().await;
        for (n, title) in ["Breaking Bad", "Breaking", "The Breaking Point", "Other"]
            .into_iter()
            .enumerate()
        {
            stored(&state, n as i64, title, |w| w.popularity = Some(n as f64)).await;
        }
        let first = page_of(&state, "limit=1&sort=popularity")
            .await
            .expect("a page");
        let cursor = urlencoding::encode(first["nextCursor"].as_str().expect("more")).into_owned();

        for refused in [
            // Another order, or the same order the other way.
            format!("sort=title&cursor={cursor}"),
            format!("sort=popularity&order=asc&cursor={cursor}"),
            // Beside an offset, or written by hand.
            format!("sort=popularity&offset=2&cursor={cursor}"),
            "cursor=nonsense".to_string(),
            // The order alone, and no place in it.
            format!(
                "cursor={}",
                crate::api::cursor::encode(&json!({"sort": "Popularity"}))
            ),
        ] {
            assert!(
                matches!(
                    page_of(&state, &refused).await,
                    Err(AppError::BadRequest(_))
                ),
                "{refused} was let through"
            );
        }

        // A search ranked by relevance pages by cursor too: a count in.
        let (read, pages) = by_cursor(&state, "term=breaking", 1).await;
        let (whole, total) = in_order(&state, "term=breaking").await.expect("listed");
        assert_eq!(total, 3);
        assert_eq!(pages, 3);
        let titles = page_of(&state, "limit=100&term=breaking")
            .await
            .expect("a page");
        assert_eq!(read, ids(&titles));
        assert_eq!(whole, ["Breaking", "Breaking Bad", "The Breaking Point"]);
    }
}
