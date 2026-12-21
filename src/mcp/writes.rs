//! The tools that write: what an agent with a key made for it may change,
//! once an administrator has said agents may.
//!
//! Each asks the native API for what a person would ask it, as the key it is
//! called with ([`Facade::send`]): the API checks what is asked, writes it to
//! the work's journal and to the audit trail, tells the other instances. What
//! the tools add is what an agent is not to do, which the API lets a person:
//!
//! - **What somebody set stays.** A field a person — or another key — locked
//!   is not locked over nor lifted, and a value entered by hand is not
//!   changed: only what the sources gave, and what this very key set.
//! - **Texts, dates and numbers**, never what a work *is* or where it leads:
//!   its identifiers, its address on this server, the addresses of its
//!   pictures and its theme, whether it is for adults ([`LOCKABLE`]). A
//!   sentence planted in an overview, taken for an order, cannot have a
//!   picture fetched from an address of its choosing.
//! - **Nothing is deleted**, no two works are merged, and no setting, account
//!   or key is within reach: no tool names one.

use std::collections::HashSet;

use axum::http::Method;
use rmcp::schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    facade::{Facade, Refusal, Writer, segment},
    tools::{Answer, each_of, first, known_id, pick, work},
};
use crate::{
    domain::fields::{Override, Scope},
    jobs::tasks::TaskId,
};

/// The fields an agent may lock, of a work, a season or an episode: named one
/// by one, so that a field added later is a person's until it is written
/// here.
pub(super) const LOCKABLE: &[&str] = &[
    "title",
    "sortTitle",
    "originalTitle",
    "titleQualifier",
    "overview",
    "tagline",
    "status",
    "format",
    "originalLanguage",
    "originalCountry",
    "productionCountries",
    "productionCompanies",
    "network",
    "studio",
    "runtime",
    "year",
    "firstAired",
    "lastAired",
    "inCinemas",
    "physicalRelease",
    "digitalRelease",
    "airTime",
    "airDate",
    "airDateUtc",
    "finaleType",
    "absoluteEpisodeNumber",
    "contentRating",
    "contentRatingCountry",
    "genres",
    "keywords",
];

/// The most works put in a list, or taken out of it, by one call.
const MOST_AT_ONCE: usize = 100;

// ─── what each tool takes ────────────────────────────────────────────────────

/// A film or a series.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Movie,
    Series,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Movie => "movie",
            Self::Series => "series",
        }
    }
}

/// What `discover` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DiscoverArgs {
    /// A title, an identifier — `tvdb:81189`, `tmdb:603`, `imdb:tt0903747` —
    /// or the address of the work's page at TMDB, IMDb or TheTVDB.
    pub query: String,
    /// `movie` or `series`. Both when left out.
    #[serde(default)]
    pub kind: Option<Kind>,
    /// The year a film came out in, to tell two of a title apart.
    #[serde(default)]
    pub year: Option<i32>,
}

/// What `import` takes: a kind, and one identifier.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ImportArgs {
    /// `movie` or `series`: what the identifier is of.
    pub kind: Kind,
    /// TMDB's id of it, as `discover` gives it.
    #[serde(default)]
    pub tmdb_id: Option<i64>,
    /// TheTVDB's id of a series, as `discover` gives it.
    #[serde(default)]
    pub tvdb_id: Option<i64>,
    /// IMDb's id of it, `tt0903747`.
    #[serde(default)]
    pub imdb_id: Option<String>,
    /// Fankai's id of a Fan-Kai, as `discover` gives it.
    #[serde(default)]
    pub fankai_id: Option<i64>,
}

/// What `refresh` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RefreshArgs {
    /// The work's id, as `search` gives it.
    pub id: String,
    /// `true` to be told what the refresh would change, and change nothing.
    #[serde(default)]
    pub dry_run: bool,
}

/// What `lock` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LockArgs {
    /// The work's id, as `search` gives it.
    pub id: String,
    /// Where the value is: `item` for the work itself, `season:3`, or
    /// `episode:3x7` for the third season's seventh. The work itself when
    /// left out.
    #[serde(default)]
    pub scope: Option<String>,
    /// The field, as `item` and `episodes` name it: `title`, `overview`,
    /// `year`, `genres`, `airDate`…
    pub field: String,
    /// What it is to hold, as the field holds it: a text, a whole number, a
    /// day as `YYYY-MM-DD`, or a list of texts for `genres` and `keywords`.
    pub value: Value,
    /// For a title, an overview or a tagline, the one language the value is
    /// in, as a tag: `fr`. Every language when left out.
    #[serde(default)]
    pub language: Option<String>,
}

/// What `unlock` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct UnlockArgs {
    /// The work's id, as `search` gives it.
    pub id: String,
    /// Where the lock is, as `lock` was told: `item`, `season:3`,
    /// `episode:3x7`. The work itself when left out.
    #[serde(default)]
    pub scope: Option<String>,
    /// The field it holds.
    pub field: String,
    /// The language it was set in alone, when it was.
    #[serde(default)]
    pub language: Option<String>,
}

/// What `enable` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EnableArgs {
    /// The work's id, as `search` gives it.
    pub id: String,
    /// `true` to serve the work, `false` to keep it and serve it to nobody.
    pub enabled: bool,
}

/// What `edit_list` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EditListArgs {
    /// The list, by the slug or the id `lists` gives: one whose `mode` is
    /// `manual`.
    pub list: String,
    /// The ids of the works to put at its end, a hundred at most.
    #[serde(default)]
    pub add: Vec<String>,
    /// The ids of the works to take out of it, a hundred at most.
    #[serde(default)]
    pub remove: Vec<String>,
}

/// What `run_task` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RunTaskArgs {
    /// The task, by its name: `refresh.sweep`, `backup.run`…
    pub task: String,
}

// ─── the tools ───────────────────────────────────────────────────────────────

/// What the sources have by a title or an id: what `import` is told. It
/// changes nothing, but it is the sources' quotas it spends.
pub(super) async fn discover(api: &Facade, writer: &Writer<'_>, args: DiscoverArgs) -> Answer {
    let query = args.query.trim();
    if query.is_empty() {
        return Err(Refusal::Asked("query is a title or an identifier".into()));
    }
    let mut asked = vec![("term", query.to_string())];
    if let Some(kind) = args.kind {
        asked.push(("kind", kind.as_str().to_string()));
    }
    if let Some(year) = args.year {
        asked.push(("year", year.to_string()));
    }
    let found = api.get(writer.key(), "/discover", &asked).await?;
    let found = found.as_array().cloned().unwrap_or_default();
    Ok(json!({
        "found": each_of(
            &first(&found, 20),
            &[
                "kind", "title", "year", "overview", "tmdbId", "tvdbId", "imdbId", "fankaiId",
                "stored", "isAdult",
            ],
        ),
    }))
}

/// A work fetched from the sources and kept.
pub(super) async fn import(api: &Facade, writer: &Writer<'_>, args: ImportArgs) -> Answer {
    let given = [
        args.tmdb_id.is_some(),
        args.tvdb_id.is_some(),
        args.imdb_id.is_some(),
        args.fankai_id.is_some(),
    ];
    // One: two ids that are not of one work would import whichever the API
    // looks at first, and say nothing of the other.
    if given.into_iter().filter(|given| *given).count() != 1 {
        return Err(Refusal::Asked(
            "give one identifier, as `discover` gives it: tmdbId, tvdbId, imdbId or fankaiId"
                .into(),
        ));
    }
    let imported = api
        .send(
            writer,
            Method::POST,
            "/discover/import",
            Some(json!({
                "kind": args.kind.as_str(),
                "tmdbId": args.tmdb_id,
                "tvdbId": args.tvdb_id,
                "imdbId": args.imdb_id,
                "fankaiId": args.fankai_id,
            })),
        )
        .await
        .map_err(|refusal| match refusal {
            Refusal::NotFound(_) => Refusal::NotFound(
                "no source has a work under that identifier: `discover` finds it by its title"
                    .into(),
            ),
            other => other,
        })?;
    Ok(json!({ "imported": brief(&imported) }))
}

/// A work asked of its sources again.
pub(super) async fn refresh(api: &Facade, writer: &Writer<'_>, args: RefreshArgs) -> Answer {
    let held = work(api, writer.key(), &args.id, None).await?;
    let path = format!("{}/refresh", address(&held)?);
    if args.dry_run {
        let said = api
            .send(writer, Method::POST, &format!("{path}?dryRun=1"), None)
            .await?;
        return Ok(json!({
            "work": pick(&held, &["id", "kind", "title", "year"]),
            "wouldChange": said["changes"],
        }));
    }
    let refreshed = api.send(writer, Method::POST, &path, None).await?;
    Ok(json!({ "refreshed": brief(&refreshed) }))
}

/// A field given a value, and kept from every refresh.
pub(super) async fn lock(api: &Facade, writer: &Writer<'_>, args: LockArgs) -> Answer {
    let at = Place::of(args.scope.as_deref(), &args.field, args.language.as_deref())?;
    if !LOCKABLE.contains(&at.field) {
        return Err(Refusal::Asked(format!(
            "an agent does not lock {:?}: {}",
            at.field,
            LOCKABLE
                .iter()
                .filter(|name| at.scope.field(name).is_some())
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    // An empty value is a value the API locks, and an agent that leaves one
    // out has more often lost it than meant it.
    let value = super::server::seen(args.value);
    if value.is_null() {
        return Err(Refusal::Asked(
            "value is what the field is to hold; emptying one is left to a person".into(),
        ));
    }

    let held = work(api, writer.key(), &args.id, None).await?;
    if entered_by_hand(&held, at.scope) {
        return Err(Refusal::Asked(
            "that was entered by hand, and what a person set is not an agent's to change".into(),
        ));
    }
    // A lock in every language stands over a text in one, so somebody's
    // keeps an agent from both.
    if let Some(theirs) = locks(api, writer, &held)
        .await?
        .iter()
        .find(|lock| at.stands_over(lock) && !writer.set(lock))
    {
        return Err(somebodys(theirs));
    }

    let set = api
        .send(
            writer,
            Method::PUT,
            &format!("{}/overrides", address(&held)?),
            Some(json!({
                "scope": at.scope.to_string(),
                "field": at.field,
                "language": at.language,
                "value": value,
            })),
        )
        .await?;
    Ok(json!({
        "work": pick(&held, &["id", "kind", "title", "year"]),
        "locked": { "scope": at.scope.to_string(), "field": at.field, "language": at.language,
                    "value": value },
        "lockedFields": set["lockedFields"],
    }))
}

/// A lock this key set, lifted: the field is the sources' again.
pub(super) async fn unlock(api: &Facade, writer: &Writer<'_>, args: UnlockArgs) -> Answer {
    let at = Place::of(args.scope.as_deref(), &args.field, args.language.as_deref())?;
    let held = work(api, writer.key(), &args.id, None).await?;
    let locks = locks(api, writer, &held).await?;
    let Some(lock) = locks.iter().find(|lock| at.is(lock)) else {
        return Err(Refusal::NotFound(format!(
            "{:?} is not locked there: `item` lists the work's locked fields",
            at.field
        )));
    };
    if !writer.set(lock) {
        return Err(somebodys(lock));
    }

    let mut path = format!(
        "{}/overrides/{}/{}",
        address(&held)?,
        segment(&lock.scope),
        segment(&lock.field)
    );
    if let Some(language) = &at.language {
        path.push_str("?language=");
        path.push_str(&segment(language));
    }
    api.send(writer, Method::DELETE, &path, None).await?;
    Ok(json!({
        "work": pick(&held, &["id", "kind", "title", "year"]),
        "unlocked": { "scope": lock.scope, "field": lock.field, "language": at.language },
    }))
}

/// A work served, or kept and served to nobody.
pub(super) async fn enable(api: &Facade, writer: &Writer<'_>, args: EnableArgs) -> Answer {
    let held = work(api, writer.key(), &args.id, None).await?;
    let updated = api
        .send(
            writer,
            Method::PATCH,
            &address(&held)?,
            Some(json!({ "isEnabled": args.enabled })),
        )
        .await?;
    Ok(json!({ "work": pick(&updated, &["id", "kind", "title", "year", "isEnabled"]) }))
}

/// Works put in a hand-made list, or taken out of it: the others stay, in
/// their order.
pub(super) async fn edit_list(api: &Facade, writer: &Writer<'_>, args: EditListArgs) -> Answer {
    if args.add.is_empty() && args.remove.is_empty() {
        return Err(Refusal::Asked(
            "say which works to `add`, or to `remove`, by their ids".into(),
        ));
    }
    if args.add.len() > MOST_AT_ONCE || args.remove.len() > MOST_AT_ONCE {
        return Err(Refusal::Asked(format!(
            "at most {MOST_AT_ONCE} works are added, or removed, at once"
        )));
    }
    let path = format!("/lists/{}", segment(&args.list));
    let one = api.get(writer.key(), &path, &[]).await?;
    if one["list"]["mode"] != "manual" {
        return Err(Refusal::Asked(
            "that list is composed by a filter, and has no members of its own".into(),
        ));
    }

    // The whole of it, switched off works included: who may write is shown
    // every member, and what is sent back takes the place of what was there.
    let before: Vec<&str> = one["items"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|work| work["id"].as_str())
        .collect();
    let (members, added, removed) = edited(&before, &args.add, &args.remove);
    let list = if added == 0 && removed == 0 {
        one["list"].clone()
    } else {
        api.send(
            writer,
            Method::PUT,
            &format!("{path}/items"),
            Some(json!({ "items": members })),
        )
        .await?
    };
    Ok(json!({
        "list": pick(&list, &["id", "slug", "name", "kind", "isPublic"]),
        "added": added,
        "removed": removed,
        "works": members.len(),
    }))
}

/// A background task started now, in the background.
pub(super) async fn run_task(api: &Facade, writer: &Writer<'_>, args: RunTaskArgs) -> Answer {
    let name = args.task.trim();
    if !runnable().any(|task| task == name) {
        return Err(Refusal::NotFound(format!(
            "no task is called {name:?}: {}",
            runnable().collect::<Vec<_>>().join(", ")
        )));
    }
    let started = api
        .send(
            writer,
            Method::POST,
            &format!("/tasks/{}/run", segment(name)),
            None,
        )
        .await?;
    Ok(json!({
        "started": name,
        "jobId": started["jobId"],
        "then": "It runs in the background: `health` lists the latest runs and how each went.",
    }))
}

/// The tasks an agent may start, by their names: all of them but the batch
/// of an import, which is started with its lines.
pub(super) fn runnable() -> impl Iterator<Item = &'static str> {
    TaskId::ALL
        .into_iter()
        .filter(|task| *task != TaskId::ImportBatch)
        .map(TaskId::as_str)
}

// ─── what they rest on ───────────────────────────────────────────────────────

/// Where a lock is, or would be: of the work, a season or an episode, on a
/// field, in one language or in all of them.
#[derive(Debug)]
struct Place<'a> {
    scope: Scope,
    field: &'a str,
    /// As translations are filed, `fra`: what the API names a lock's by.
    language: Option<String>,
}

impl<'a> Place<'a> {
    fn of(scope: Option<&str>, field: &'a str, language: Option<&str>) -> Result<Self, Refusal> {
        let scope = match scope.map(str::trim).filter(|scope| !scope.is_empty()) {
            None => Scope::Item,
            Some(scope) => scope.parse().map_err(|_| {
                Refusal::Asked("scope is `item`, `season:3` or `episode:3x7`".into())
            })?,
        };
        let language = match language.map(str::trim).filter(|tag| !tag.is_empty()) {
            None => None,
            Some(tag) => {
                let filed = crate::service::language::normalize(tag);
                if filed.is_empty() {
                    return Err(Refusal::Asked("language is a tag: `fr`, `ja`".into()));
                }
                Some(filed)
            }
        };
        Ok(Self {
            scope,
            field: field.trim(),
            language,
        })
    }

    /// Whether a lock is on the same field of the same thing.
    fn same_field(&self, lock: &Override) -> bool {
        lock.field == self.field && lock.scope == self.scope.to_string()
    }

    /// Whether this is that very lock.
    fn is(&self, lock: &Override) -> bool {
        self.same_field(lock) && in_language(lock) == self.language.as_deref()
    }

    /// Whether a value set here would be served in that lock's stead: the
    /// same one, or the one in every language beside a text in one.
    fn stands_over(&self, lock: &Override) -> bool {
        self.is(lock) || (self.same_field(lock) && in_language(lock).is_none())
    }
}

/// The one language a lock holds in, when it holds in one.
fn in_language(lock: &Override) -> Option<&str> {
    lock.language.as_deref().filter(|tag| !tag.is_empty())
}

/// The locks of a work, with who set each.
async fn locks(api: &Facade, writer: &Writer<'_>, held: &Value) -> Result<Vec<Override>, Refusal> {
    let locks = api
        .get(writer.key(), &format!("{}/overrides", address(held)?), &[])
        .await?;
    // Not read, not taken for "none": a lock missed is one written over.
    serde_json::from_value(locks)
        .map_err(|_| Refusal::Failed("the work's locks could not be read".into()))
}

/// What an agent is told of a lock that is not its own.
fn somebodys(lock: &Override) -> Refusal {
    Refusal::Asked(format!(
        "{} is locked by {}, not by this key: what somebody else set is theirs to change",
        lock.field,
        lock.updated_by.as_deref().unwrap_or("a person"),
    ))
}

/// Whether a work, or the season or the episode of it a scope names, was
/// entered by hand rather than given by a source.
fn entered_by_hand(held: &Value, scope: Scope) -> bool {
    let by_hand = |entries: &Value, is_it: &dyn Fn(&Value) -> bool| {
        entries
            .as_array()
            .is_some_and(|all| all.iter().any(|one| is_it(one) && one["isManual"] == true))
    };
    held["isManual"] == true
        || match scope {
            Scope::Item => false,
            Scope::Season(number) => by_hand(&held["seasons"], &|s| s["seasonNumber"] == number),
            Scope::Episode { season, episode } => by_hand(&held["episodes"], &|e| {
                e["seasonNumber"] == season && e["episodeNumber"] == episode
            }),
        }
}

/// The members of a list once changed — those there but for the ones taken
/// out, then those put in that were not there — and how many came and went.
fn edited(before: &[&str], add: &[String], remove: &[String]) -> (Vec<String>, usize, usize) {
    let out: HashSet<&str> = remove.iter().map(|id| id.trim()).collect();
    let mut members: Vec<String> = before
        .iter()
        .filter(|id| !out.contains(**id))
        .map(|id| (*id).to_string())
        .collect();
    let removed = before.len() - members.len();
    let mut there: HashSet<String> = members.iter().cloned().collect();
    let kept = members.len();
    for id in add.iter().map(|id| id.trim()) {
        if there.insert(id.to_string()) {
            members.push(id.to_string());
        }
    }
    let added = members.len() - kept;
    (members, added, removed)
}

/// Where the API has a work an answer of its own gave.
fn address(held: &Value) -> Result<String, Refusal> {
    let id = held["id"]
        .as_str()
        .ok_or_else(|| Refusal::Failed("the work came without its id".into()))?;
    Ok(format!("/items/{}", segment(known_id(id)?)))
}

/// A work as a tool that changed it hands it back: enough to see that it is
/// the one meant.
fn brief(work: &Value) -> Value {
    pick(
        work,
        &[
            "id",
            "kind",
            "title",
            "originalTitle",
            "year",
            "status",
            "overview",
            "externalIds",
            "lockedFields",
            "isEnabled",
            "refreshedAt",
            "refreshError",
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock_of(scope: &str, field: &str, language: Option<&str>) -> Override {
        Override {
            scope: scope.into(),
            field: field.into(),
            language: language.map(str::to_string),
            value: Some(json!("x")),
            updated_at: String::new(),
            updated_by: Some("admin:alice".into()),
        }
    }

    #[test]
    fn every_field_an_agent_may_lock_is_one_and_leads_nowhere() {
        let season = Scope::Season(1);
        let episode = Scope::Episode {
            season: 1,
            episode: 1,
        };
        for name in LOCKABLE {
            assert!(
                [Scope::Item, season, episode]
                    .iter()
                    .any(|scope| scope.field(name).is_some()),
                "{name} is no field"
            );
        }
        // What a work is, where it leads and who may see it stay a person's.
        for name in [
            "externalIds",
            "slug",
            "tmdbId",
            "tvdbId",
            "collectionTmdbId",
            "primaryPoster",
            "primaryFanart",
            "image",
            "themeMusic",
            "homepage",
            "trailerYoutubeId",
            "isAdult",
        ] {
            assert!(!LOCKABLE.contains(&name), "{name}");
        }
    }

    #[test]
    fn a_place_is_told_as_the_api_tells_it() {
        let at = Place::of(Some(" episode:3x7 "), " title ", Some("fr-FR")).unwrap();
        assert_eq!(at.scope.to_string(), "episode:3x7");
        assert_eq!((at.field, at.language.as_deref()), ("title", Some("fra")));
        let whole = Place::of(None, "title", Some(" ")).unwrap();
        assert_eq!((whole.scope, whole.language), (Scope::Item, None));

        // A child's scope — a credit, a picture — is none an agent is given.
        for scope in [
            "credit:actor:tmdb:1",
            "image:https://x.example/a.jpg",
            "all",
        ] {
            assert!(matches!(
                Place::of(Some(scope), "hidden", None),
                Err(Refusal::Asked(_))
            ));
        }
        assert!(Place::of(None, "title", Some("not a language")).is_err());
    }

    #[test]
    fn a_text_in_one_language_does_not_go_round_a_lock_in_all() {
        let french = Place::of(None, "title", Some("fr")).unwrap();
        let every = Place::of(None, "title", None).unwrap();
        let held_in_all = lock_of("item", "title", None);
        let held_in_french = lock_of("item", "title", Some("fra"));
        let held_in_german = lock_of("item", "title", Some("deu"));

        assert!(french.stands_over(&held_in_all));
        assert!(french.stands_over(&held_in_french));
        assert!(!french.stands_over(&held_in_german));
        assert!(every.stands_over(&held_in_all));
        // One in every language leaves the text locked in one where it is.
        assert!(!every.stands_over(&held_in_french));
        // Lifting is of the very lock.
        assert!(!french.is(&held_in_all));
        assert!(!every.is(&lock_of("season:1", "title", None)));
        assert!(!every.is(&lock_of("item", "overview", None)));
    }

    #[test]
    fn a_list_keeps_the_members_nobody_named() {
        let add = ["c".to_string(), " d ".into(), "d".into(), "a".into()];
        let remove = ["b".to_string(), "z".into()];
        assert_eq!(
            edited(&["a", "b", "c"], &add, &remove),
            (vec!["a".into(), "c".into(), "d".into()], 1, 1)
        );
        // One named both ways is moved to the end.
        assert_eq!(
            edited(&["a", "b"], &["a".to_string()], &["a".to_string()]),
            (vec!["b".into(), "a".into()], 1, 1)
        );
    }

    #[test]
    fn a_season_added_by_hand_is_a_persons() {
        let held = json!({
            "isManual": false,
            "seasons": [{"seasonNumber": 1}, {"seasonNumber": 2, "isManual": true}],
            "episodes": [{"seasonNumber": 1, "episodeNumber": 4, "isManual": true}],
        });
        let episode = |episode| Scope::Episode { season: 1, episode };
        assert!(!entered_by_hand(&held, Scope::Item));
        assert!(!entered_by_hand(&held, Scope::Season(1)));
        assert!(entered_by_hand(&held, Scope::Season(2)));
        assert!(entered_by_hand(&held, episode(4)));
        assert!(!entered_by_hand(&held, episode(5)));
        assert!(entered_by_hand(
            &json!({"isManual": true}),
            Scope::Season(9)
        ));
    }

    #[test]
    fn a_batch_of_works_is_no_task_to_start() {
        assert!(runnable().any(|task| task == "refresh.sweep"));
        assert!(runnable().all(|task| task != "import.batch"));
    }
}
