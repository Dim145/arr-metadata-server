//! What a refresh changed of a work that a person waits for: a season it did
//! not have, its status, the day an episode or a film to come is due.
//!
//! Three facts — `item.season_added`, `item.status_changed` and
//! `item.date_moved` — found where a refresh writes the work: [`before`]
//! reads it as the write begins, [`tell`] sets that beside the work as it is
//! served once written. Both are what the catalogue serves, the stored row
//! with its locks laid over it, and not what a source answered: a field a
//! lock holds is served the same before and after, whatever its source said
//! beneath it, and so is never told of.
//!
//! The work is read before its write only where somebody would be told
//! ([`wanted`]): the read is a whole one, made under the work's lock at
//! every refresh. And what was found is told whether or not the steps that
//! follow the write went well ([`tell_as_written`]): the work is written by
//! then, and the next refresh, starting from it, would find nothing.
//!
//! Nothing else finds them. A work imported or entered by hand has no copy
//! to set beside; an edit, a restore, a file of locks and a merge of two
//! works write by other ways, which do not pass here. A refresh that is only
//! previewed tells nothing, as it writes nothing.
//!
//! Each is told once per work and refresh, to the destinations that name it,
//! with the work and what changed in fields beside the line a person reads
//! (`docs/notifications.md` gives each payload).

use std::collections::{BTreeSet, HashMap};

use chrono::{NaiveDate, Utc};
use serde_json::{Map, Value, json};

use super::{Fact, SYSTEM, Told, at_now, owe_once, wants};
use crate::{
    db::repo,
    domain::{Episode, MediaItem, MediaKind},
    merge::provenance::Provenance,
    state::AppState,
};

/// The facts found here.
const FACTS: [Fact; 3] = [Fact::SeasonAdded, Fact::StatusChanged, Fact::DateMoved];

/// The most episodes an `item.date_moved` lists; its `total` says how many
/// moved.
pub const MOST_EPISODES: usize = 20;

/// The most lines a chat is shown beneath the headline.
const MOST_LINES: usize = 5;

/// The most seasons a headline names one by one.
const MOST_NAMED: usize = 5;

/// A work as the catalogue served it when a refresh began to write it.
pub struct Before(Box<MediaItem>);

/// The work as served now, for a refresh about to write it — or nothing,
/// when nothing would be told: no destination switched on names one of the
/// three facts, or the refresh is only previewed.
///
/// Read through [`crate::service::load`], the read every answer is made
/// from, and under the lock the write holds: what is set beside the work as
/// written is what the last request before the write was given.
pub async fn before(state: &AppState, id: &str) -> Option<Before> {
    // On the heap, as the read below.
    if crate::service::is_previewing() || !Box::pin(wanted(state)).await {
        return None;
    }
    // On the heap: awaited inside a refresh's write, whose future every
    // caller of a refresh holds.
    match Box::pin(crate::service::load(state, id)).await {
        Ok(found) => found.map(|item| Before(Box::new(item))),
        Err(e) => {
            tracing::warn!(
                %id,
                error = format_args!("{e:#}"),
                "could not read the work as served before its refresh; what the refresh changes of it is not told"
            );
            None
        }
    }
}

/// Whether one of the three facts would be told now: what a refresh asks
/// before it reads the work to set beside what it writes.
async fn wanted(state: &AppState) -> bool {
    wanted_among(state, state.coord.is_multi()).await
}

/// [`wanted`], for an instance alone or one among `several`.
///
/// Alone, the destinations as last read are the destinations — every change
/// to them is made here, and read again at once — and nothing is asked.
/// Among several, one may have been added, ticked or switched off elsewhere
/// a moment ago: the table is asked, for the events of those switched on
/// and nothing else, at each refresh. One light query, and exact: a copy
/// kept for a while would tell of a change late, or read a work for nobody.
async fn wanted_among(state: &AppState, several: bool) -> bool {
    let named = |events: &[String]| {
        FACTS
            .iter()
            .any(|fact| super::wanted(events, fact.as_str()))
    };
    if !several {
        return FACTS.iter().any(|fact| wants(state, *fact));
    }
    match repo::webhook::events_wanted(&state.db).await {
        Ok(destinations) => destinations.iter().any(|events| named(events)),
        Err(e) => {
            // Nor could what is found be owed: the same table says to whom.
            tracing::warn!(
                error = format_args!("{e:#}"),
                "the destinations could not be read; what the refresh changes of the work is not told"
            );
            false
        }
    }
}

/// Whether a write put another source's episode list in the place of the
/// one the work held, as the two records of the work say: `was` is who gave
/// what of it as it was served, `is` as it is written, and each names the
/// source its episodes and their numbering are from
/// ([`Provenance::episodes`], the list the merge took for its spine).
///
/// What a refresh says of itself — TheTVDB silent for long enough that TMDB
/// numbers the series, or back — does not cover every such write: a series
/// TMDB numbered for want of a TheTVDB id is numbered by TheTVDB from the
/// refresh that follows its finding one, and no counter of silences moved.
/// The sources that number as TheTVDB does (`merge::TVDB_NUMBERED`) are one
/// hand; a work with no list on one side, or no record, changed none.
pub fn handed_over(was: Option<&Provenance>, is: &Provenance) -> bool {
    fn hand(record: &Provenance) -> Option<&str> {
        let by = record.episodes.as_deref()?;
        Some(match crate::merge::TVDB_NUMBERED.contains(&by) {
            true => crate::providers::names::TVDB,
            false => by,
        })
    }
    matches!((was.and_then(hand), hand(is)), (Some(was), Some(is)) if was != is)
}

/// [`tell`], for a work written whose write did not end well: a step that
/// follows the write failed, and the work as it is served now was not
/// handed back. It is written all the same, and what the refresh changed of
/// it is no less true — nor would the next refresh, starting from the work
/// as written, find any of it. Read again and told, as far as it can be
/// read: the failure is the caller's to return, this adds none.
pub async fn tell_as_written(state: &AppState, before: Option<Before>, id: &str, rebased: bool) {
    if before.is_none() {
        return;
    }
    // On the heap, as the read before the write.
    match Box::pin(crate::service::load(state, id)).await {
        Ok(Some(after)) => tell(state, before, &after, rebased).await,
        Ok(None) => {}
        Err(e) => tracing::warn!(
            %id,
            error = format_args!("{e:#}"),
            "could not read the work as served after its refresh; what the refresh changed of it is not told"
        ),
    }
}

/// Tell what the refresh that wrote `after` changed of the work as it was
/// served `before`: owed, when this returns, to every destination that
/// names the fact. `rebased` says the refresh handed the series' numbering
/// from one source to the other — it said so itself, or the records of the
/// work do ([`handed_over`]): its seasons and its episodes are then another
/// source's list, not the same list changed, and only its status is set
/// beside what it was.
pub async fn tell(state: &AppState, before: Option<Before>, after: &MediaItem, rebased: bool) {
    let Some(Before(before)) = before else {
        return;
    };
    let today = crate::jobs::schedule::zone(state).local(Utc::now()).date();
    let found = found(&before, after, today, rebased);
    if found.is_empty() {
        return;
    }
    // On the heap, as the read before it.
    Box::pin(async {
        for found in found {
            // The fact, the work and the copy of it this started from: what
            // another instance refreshing the work at this moment finds too.
            let key = format!(
                "{}\n{}\n{}",
                found.fact.as_str(),
                after.id,
                before.updated_at
            );
            let told = Told {
                event: found.fact.as_str().to_string(),
                actor: Some(SYSTEM.to_string()),
                target: Some(after.id.clone()),
                detail: Some(found.detail),
                at: at_now(),
                count: None,
                data: Some(found.data),
            };
            owe_once(state, &told, &key).await;
        }
    })
    .await;
}

/// One fact found: the lines a person reads — the first says it whole — and
/// its fields.
#[derive(Debug)]
struct Found {
    fact: Fact,
    detail: String,
    data: Map<String, Value>,
}

impl Found {
    fn new(fact: Fact, lines: Vec<String>, work: &MediaItem, fields: Value) -> Self {
        let mut data = Map::new();
        data.insert("work".into(), work_of(work));
        if let Value::Object(fields) = fields {
            data.extend(fields);
        }
        Self {
            fact,
            detail: lines.join("\n"),
            data,
        }
    }
}

/// What changed between the work as it was served and as it is, `today`
/// being the day in the schedules' time zone.
fn found(before: &MediaItem, after: &MediaItem, today: NaiveDate, rebased: bool) -> Vec<Found> {
    // A work its sources were never asked about — entered by hand, then
    // given an id — is made by its first refresh, not changed by it.
    if before.refreshed_at.is_none() || before.kind != after.kind {
        return Vec::new();
    }

    let mut found = Vec::new();
    let series = after.kind == MediaKind::Series && !rebased;
    let added = match series {
        true => seasons_added(before, after),
        false => BTreeSet::new(),
    };
    if !added.is_empty() {
        found.push(season_added(after, &added));
    }
    found.extend(status_changed(before, after));
    match after.kind {
        MediaKind::Series if series => found.extend(episodes_moved(before, after, today, &added)),
        MediaKind::Series => {}
        MediaKind::Movie => found.extend(release_moved(before, after, today)),
    }
    found
}

/// The work, as each of the three facts carries it.
fn work_of(item: &MediaItem) -> Value {
    json!({
        "id": item.id,
        "kind": item.kind.as_str(),
        "title": item.title,
        "year": item.year,
        "externalIds": item.external_ids,
    })
}

// ─── a season added ──────────────────────────────────────────────────────────

/// The seasons a work has: those listed, and those its episodes are in.
fn seasons_of(item: &MediaItem) -> BTreeSet<i32> {
    item.seasons
        .iter()
        .map(|season| season.season_number)
        .chain(item.episodes.iter().map(|episode| episode.season_number))
        .collect()
}

/// The seasons the work has now and had not: the specials, season 0, are
/// not a season anybody waits for.
fn seasons_added(before: &MediaItem, after: &MediaItem) -> BTreeSet<i32> {
    let had = seasons_of(before);
    seasons_of(after)
        .into_iter()
        .filter(|number| *number > 0 && !had.contains(number))
        .collect()
}

/// `item.season_added`: each season added with its name, how many of its
/// episodes are known and the day the first airs, when one is known.
fn season_added(after: &MediaItem, added: &BTreeSet<i32>) -> Found {
    let mut seasons = Vec::new();
    let mut lines = Vec::new();
    for &number in added {
        let listed = after.seasons.iter().find(|s| s.season_number == number);
        let episodes = || after.episodes.iter().filter(|e| e.season_number == number);
        let name = listed
            .and_then(|season| season.title.as_deref())
            .map(str::trim)
            .filter(|name| !name.is_empty());
        let known = episodes().count();
        let first = listed
            .and_then(|season| day(season.air_date.as_deref()))
            .or_else(|| episodes().filter_map(|e| day(e.air_date.as_deref())).min());

        // Its name where it says more than its number does.
        let mut line = format!("Season {number}");
        if let Some(name) = name.filter(|name| !name.eq_ignore_ascii_case(&line)) {
            line.push_str(&format!(" “{name}”"));
        }
        line.push_str(&match known {
            0 => ": no episode known yet".to_string(),
            1 => ": 1 episode".to_string(),
            known => format!(": {known} episodes"),
        });
        if let Some(first) = first {
            line.push_str(&format!(", from {}", said(first)));
        }
        lines.push(line);

        seasons.push(json!({
            "number": number,
            "name": name,
            "episodes": known,
            "firstAired": first.map(|day| day.to_string()),
        }));
    }

    let numbers: Vec<i32> = added.iter().copied().collect();
    let headline = match numbers.as_slice() {
        [one] => format!("{}: season {one} added", after.title),
        few if few.len() <= MOST_NAMED => {
            format!("{}: seasons {} added", after.title, listed(few))
        }
        many => format!("{}: {} seasons added", after.title, many.len()),
    };
    Found::new(
        Fact::SeasonAdded,
        under(headline, lines),
        after,
        json!({ "seasons": seasons }),
    )
}

/// Numbers as a sentence lists them: `2 and 3`, `2, 3 and 4`.
fn listed(numbers: &[i32]) -> String {
    let said: Vec<String> = numbers.iter().map(i32::to_string).collect();
    match said.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => said.concat(),
    }
}

// ─── a status changed ────────────────────────────────────────────────────────

/// `item.status_changed`: the status the work had and the one it has, in
/// the catalogue's own values. One that had none, or has none now, has not
/// changed its status: it was given one, or lost it.
fn status_changed(before: &MediaItem, after: &MediaItem) -> Option<Found> {
    let known = |item: &MediaItem| {
        item.status
            .as_deref()
            .map(str::trim)
            .filter(|status| !status.is_empty())
            .map(str::to_string)
    };
    let (was, is) = (known(before)?, known(after)?);
    if was == is {
        return None;
    }
    let headline = format!(
        "{}: {} → {}",
        after.title,
        status_said(&was),
        status_said(&is)
    );
    Some(Found::new(
        Fact::StatusChanged,
        vec![headline],
        after,
        json!({ "before": was, "after": is }),
    ))
}

/// A status as the interface words it in English; one it has no word for,
/// as it is.
fn status_said(status: &str) -> &str {
    match status {
        "continuing" => "Continuing",
        "ended" => "Ended",
        "upcoming" => "Upcoming",
        "deleted" => "Removed",
        "tba" => "To be announced",
        "announced" => "Announced",
        "inCinemas" => "In cinemas",
        "released" => "Released",
        other => other,
    }
}

// ─── a date moved ────────────────────────────────────────────────────────────

/// The day a date kept as text names: `2026-12-18`, alone or at the head of
/// an instant.
fn day(date: Option<&str>) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(date?.trim().get(..10)?, "%Y-%m-%d").ok()
}

/// A day as a line says it: `18 Dec 2026`.
fn said(day: NaiveDate) -> String {
    day.format("%-d %b %Y").to_string()
}

/// Whether a date that went from `was` to `is` is told: it changed, and one
/// of the two is today or later. A day already past, corrected to another
/// day past, is a correction nobody waits for.
fn moved(was: Option<NaiveDate>, is: Option<NaiveDate>, today: NaiveDate) -> bool {
    was != is && [was, is].into_iter().flatten().any(|day| day >= today)
}

/// What became of a date: `16 Jan 2026 → 23 Jan 2026`, `airs 23 Jan 2026`
/// for one first given — `given` is the verb — or `16 Jan 2026 → no date`.
fn dates_said(was: Option<NaiveDate>, is: Option<NaiveDate>, given: &str) -> String {
    match (was, is) {
        (Some(was), Some(is)) => format!("{} → {}", said(was), said(is)),
        (None, Some(is)) => format!("{given} {}", said(is)),
        (Some(was), None) => format!("{} → no date", said(was)),
        (None, None) => "no date".to_string(),
    }
}

/// The episodes held, by what says which each is.
struct Held<'a> {
    by_tvdb: HashMap<i64, &'a Episode>,
    by_tmdb: HashMap<i64, &'a Episode>,
    by_number: HashMap<(i32, i32), &'a Episode>,
}

impl<'a> Held<'a> {
    fn of(episodes: &'a [Episode]) -> Self {
        let mut held = Self {
            by_tvdb: HashMap::new(),
            by_tmdb: HashMap::new(),
            by_number: HashMap::new(),
        };
        for episode in episodes {
            if let Some(id) = episode.tvdb_id {
                held.by_tvdb.entry(id).or_insert(episode);
            }
            if let Some(id) = episode.tmdb_id {
                held.by_tmdb.entry(id).or_insert(episode);
            }
            held.by_number
                .entry((episode.season_number, episode.episode_number))
                .or_insert(episode);
        }
        held
    }

    /// The episode held that `episode` is: the one with TheTVDB's id for
    /// it, or TMDB's, or — where no id says they are two — the one at its
    /// number. An episode renumbered is found by its id, and one put at the
    /// number of another is not taken for it.
    fn find(&self, episode: &Episode) -> Option<&'a Episode> {
        if let Some(held) = episode.tvdb_id.and_then(|id| self.by_tvdb.get(&id)) {
            return Some(held);
        }
        if let Some(held) = episode.tmdb_id.and_then(|id| self.by_tmdb.get(&id)) {
            return Some(held);
        }
        let held = self
            .by_number
            .get(&(episode.season_number, episode.episode_number))?;
        let two = |a: Option<i64>, b: Option<i64>| matches!((a, b), (Some(a), Some(b)) if a != b);
        (!two(held.tvdb_id, episode.tvdb_id) && !two(held.tmdb_id, episode.tmdb_id))
            .then_some(*held)
    }
}

/// `item.date_moved` for a series: the episodes held before whose air date
/// changed, where the day it had or the day it has is today or later. One
/// that had no day and is given one to come is among them, with no day
/// before. The episodes of a season this refresh added are that season's
/// news, and an episode the copy did not hold is new, not moved.
fn episodes_moved(
    before: &MediaItem,
    after: &MediaItem,
    today: NaiveDate,
    added: &BTreeSet<i32>,
) -> Option<Found> {
    struct Moved<'a> {
        episode: &'a Episode,
        was: Option<NaiveDate>,
        is: Option<NaiveDate>,
    }

    let held = Held::of(&before.episodes);
    let mut all: Vec<Moved<'_>> = after
        .episodes
        .iter()
        .filter(|episode| !added.contains(&episode.season_number))
        .filter_map(|episode| {
            let was = day(held.find(episode)?.air_date.as_deref());
            let is = day(episode.air_date.as_deref());
            moved(was, is, today).then_some(Moved { episode, was, is })
        })
        .collect();
    if all.is_empty() {
        return None;
    }
    // In the order they air, the specials after the seasons.
    all.sort_by_key(|moved| {
        let episode = moved.episode;
        (
            episode.season_number == 0,
            episode.season_number,
            episode.episode_number,
        )
    });

    let total = all.len();
    let code = |episode: &Episode| {
        format!(
            "S{:02}E{:02}",
            episode.season_number, episode.episode_number
        )
    };
    let lines = match all.as_slice() {
        [one] => vec![format!(
            "{} {}: {}",
            after.title,
            code(one.episode),
            dates_said(one.was, one.is, "airs")
        )],
        several => {
            let verb = match several.iter().all(|moved| moved.was.is_none()) {
                true => "set",
                false => "moved",
            };
            let lines = several
                .iter()
                .map(|moved| {
                    format!(
                        "{}: {}",
                        code(moved.episode),
                        dates_said(moved.was, moved.is, "airs")
                    )
                })
                .collect();
            under(format!("{}: {total} air dates {verb}", after.title), lines)
        }
    };

    let episodes: Vec<Value> = all
        .iter()
        .take(MOST_EPISODES)
        .map(|moved| {
            let title = moved.episode.title.trim();
            json!({
                "season": moved.episode.season_number,
                "episode": moved.episode.episode_number,
                "title": (!title.is_empty()).then_some(title),
                "before": moved.was.map(|day| day.to_string()),
                "after": moved.is.map(|day| day.to_string()),
            })
        })
        .collect();
    Some(Found::new(
        Fact::DateMoved,
        lines,
        after,
        json!({ "episodes": episodes, "total": total }),
    ))
}

/// One of the days a film is out, the film's own and not each country's:
/// the field of the work that holds it, as the API names it, and what a
/// line calls it.
struct Release {
    field: &'static str,
    said: &'static str,
    of: fn(&MediaItem) -> &Option<String>,
}

/// The days a film is out, in the order they come: in cinemas, then to
/// watch at home.
const RELEASES: [Release; 3] = [
    Release {
        field: "inCinemas",
        said: "in cinemas",
        of: |film| &film.in_cinemas,
    },
    Release {
        field: "digitalRelease",
        said: "digital release",
        of: |film| &film.digital_release,
    },
    Release {
        field: "physicalRelease",
        said: "physical release",
        of: |film| &film.physical_release,
    },
];

/// `item.date_moved` for a film: each of its releases whose day changed,
/// where the day it had or the day it has is today or later.
///
/// Each is set beside itself — the day in cinemas beside the day in
/// cinemas, the digital release beside the digital release. Set beside
/// "the day it is out", whichever of the three that is, a film known by its
/// digital release alone that is given the day it was in cinemas, years
/// ago, was told to have moved from one to the other.
fn release_moved(before: &MediaItem, after: &MediaItem, today: NaiveDate) -> Option<Found> {
    struct Moved {
        release: &'static Release,
        was: Option<NaiveDate>,
        is: Option<NaiveDate>,
    }
    /// `18 Dec 2026 → 17 Dec 2027`, or the day alone for one first given.
    fn days_said(moved: &Moved) -> String {
        match (moved.was, moved.is) {
            (None, Some(is)) => said(is),
            (was, is) => dates_said(was, is, ""),
        }
    }

    let all: Vec<Moved> = RELEASES
        .iter()
        .filter_map(|release| {
            let was = day((release.of)(before).as_deref());
            let is = day((release.of)(after).as_deref());
            moved(was, is, today).then_some(Moved { release, was, is })
        })
        .collect();

    let lines = match all.as_slice() {
        [] => return None,
        [one] => vec![format!(
            "{}: {} {}",
            after.title,
            one.release.said,
            days_said(one)
        )],
        several => {
            let verb = match several.iter().all(|moved| moved.was.is_none()) {
                true => "set",
                false => "moved",
            };
            let lines = several
                .iter()
                .map(|moved| format!("{}: {}", capitalised(moved.release.said), days_said(moved)))
                .collect();
            under(
                format!("{}: {} release dates {verb}", after.title, several.len()),
                lines,
            )
        }
    };
    let releases: Vec<Value> = all
        .iter()
        .map(|moved| {
            json!({
                "field": moved.release.field,
                "before": moved.was.map(|day| day.to_string()),
                "after": moved.is.map(|day| day.to_string()),
            })
        })
        .collect();
    Some(Found::new(
        Fact::DateMoved,
        lines,
        after,
        json!({ "releases": releases }),
    ))
}

/// A few words with a capital to begin a line with.
fn capitalised(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// A headline and the lines beneath it, as many as a chat is shown: the
/// rest are counted.
fn under(headline: String, mut lines: Vec<String>) -> Vec<String> {
    let more = lines.len().saturating_sub(MOST_LINES);
    lines.truncate(MOST_LINES);
    if more > 0 {
        lines.push(format!("and {more} more"));
    }
    lines.insert(0, headline);
    lines
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, Mutex},
        time::Duration,
    };

    use axum::{
        Json, Router,
        extract::State,
        http::{StatusCode, Uri},
        response::IntoResponse,
    };
    use chrono::Days;

    use super::*;
    use crate::{
        config,
        db::repo::{
            self,
            child::{blank_episode, blank_season},
            webhook::{Destination, NewDestination},
        },
        domain::fields::Scope,
        service::webhook::{DEFAULT_EVENTS, Kind, names_in},
    };

    // ─── set side by side ────────────────────────────────────────────────────

    fn on(date: &str) -> NaiveDate {
        NaiveDate::parse_from_str(date, "%Y-%m-%d").expect("a day")
    }

    /// The day the comparisons below are made on.
    fn today() -> NaiveDate {
        on("2026-12-22")
    }

    /// A series refreshed once, with a first season of three episodes: one
    /// aired, one to come on 16 January, one with no day yet.
    fn series(title: &str) -> MediaItem {
        let mut item = MediaItem::empty(MediaKind::Series);
        item.title = title.into();
        item.year = Some(2026);
        item.status = Some("continuing".into());
        item.refreshed_at = Some("2026-12-01T00:00:00.000Z".into());
        item.external_ids.tvdb = Some(424_536);
        let mut season = blank_season(1);
        season.title = Some("Season 1".into());
        item.seasons = vec![season];
        item.episodes = vec![
            episode(1, 1, Some("2026-12-04"), 101),
            episode(1, 2, Some("2027-01-16"), 102),
            episode(1, 3, None, 103),
        ];
        item
    }

    fn episode(season: i32, number: i32, air_date: Option<&str>, tvdb: i64) -> Episode {
        let mut episode = blank_episode(season, number);
        episode.is_manual = false;
        episode.title = format!("Episode {number}");
        episode.air_date = air_date.map(str::to_string);
        episode.tvdb_id = Some(tvdb);
        episode
    }

    fn film(title: &str, in_cinemas: Option<&str>) -> MediaItem {
        let mut item = MediaItem::empty(MediaKind::Movie);
        item.title = title.into();
        item.status = Some("announced".into());
        item.refreshed_at = Some("2026-12-01T00:00:00.000Z".into());
        item.external_ids.tmdb = Some(693_134);
        item.in_cinemas = in_cinemas.map(str::to_string);
        item
    }

    fn facts(found: &[Found]) -> Vec<&'static str> {
        found.iter().map(|found| found.fact.as_str()).collect()
    }

    #[test]
    fn a_season_the_series_had_not_is_told_with_what_is_known_of_it() {
        let before = series("Frieren");
        let mut after = before.clone();
        let mut second = blank_season(2);
        second.title = Some("The Northern Lands".into());
        after.seasons.push(second);
        after.episodes.push(episode(2, 1, Some("2027-10-08"), 201));
        after.episodes.push(episode(2, 2, Some("2027-10-15"), 202));
        // The specials are not a season anybody waits for.
        after.seasons.push(blank_season(0));
        after.episodes.push(episode(0, 1, Some("2027-03-01"), 901));

        let found = found(&before, &after, today(), false);
        // Its episodes, new with it, are its news alone: no date moved.
        assert_eq!(facts(&found), ["item.season_added"]);
        assert_eq!(
            found[0].detail,
            "Frieren: season 2 added\nSeason 2 “The Northern Lands”: 2 episodes, from 8 Oct 2027"
        );
        assert_eq!(
            Value::Object(found[0].data.clone()),
            json!({
                "work": {
                    "id": after.id,
                    "kind": "series",
                    "title": "Frieren",
                    "year": 2026,
                    "externalIds": { "tvdb": 424_536 },
                },
                "seasons": [{
                    "number": 2,
                    "name": "The Northern Lands",
                    "episodes": 2,
                    "firstAired": "2027-10-08",
                }],
            })
        );

        // Several, and one nothing is known of yet.
        after.seasons.push(blank_season(3));
        let found = super::found(&before, &after, today(), false);
        assert_eq!(
            found[0].detail,
            "Frieren: seasons 2 and 3 added\n\
             Season 2 “The Northern Lands”: 2 episodes, from 8 Oct 2027\n\
             Season 3: no episode known yet"
        );
        assert_eq!(listed(&[2, 3, 4]), "2, 3 and 4");

        // The specials alone are no news.
        let mut specials = before.clone();
        specials.seasons.push(blank_season(0));
        assert!(super::found(&before, &specials, today(), false).is_empty());
    }

    #[test]
    fn a_status_that_changed_is_told_in_the_catalogues_values() {
        let before = series("The Bear");
        let mut after = before.clone();
        after.status = Some("ended".into());

        let found = found(&before, &after, today(), false);
        assert_eq!(facts(&found), ["item.status_changed"]);
        assert_eq!(found[0].detail, "The Bear: Continuing → Ended");
        assert_eq!(found[0].data["before"], "continuing");
        assert_eq!(found[0].data["after"], "ended");
        assert_eq!(found[0].data["work"]["title"], "The Bear");

        // A film that came out.
        let was = film("Dune: Part Three", Some("2026-12-18"));
        let mut is = was.clone();
        is.status = Some("inCinemas".into());
        let found = super::found(&was, &is, today(), false);
        assert_eq!(found[0].detail, "Dune: Part Three: Announced → In cinemas");

        // One given a status it had not, or left without, did not change it.
        let mut none = before.clone();
        none.status = None;
        assert!(super::found(&none, &before, today(), false).is_empty());
        assert!(super::found(&before, &none, today(), false).is_empty());
    }

    #[test]
    fn a_date_to_come_that_moved_is_told_and_a_past_one_corrected_is_not() {
        let before = series("Frieren");

        // The day already past, corrected: nobody waits for it.
        let mut after = before.clone();
        after.episodes[0].air_date = Some("2026-12-05".into());
        assert!(found(&before, &after, today(), false).is_empty());

        // The one to come, a week later.
        after.episodes[1].air_date = Some("2027-01-23".into());
        let found = found(&before, &after, today(), false);
        assert_eq!(facts(&found), ["item.date_moved"]);
        assert_eq!(found[0].detail, "Frieren S01E02: 16 Jan 2027 → 23 Jan 2027");
        assert_eq!(
            Value::Object(found[0].data.clone()),
            json!({
                "work": {
                    "id": after.id,
                    "kind": "series",
                    "title": "Frieren",
                    "year": 2026,
                    "externalIds": { "tvdb": 424_536 },
                },
                "episodes": [{
                    "season": 1,
                    "episode": 2,
                    "title": "Episode 2",
                    "before": "2027-01-16",
                    "after": "2027-01-23",
                }],
                "total": 1,
            })
        );

        // The one that had no day, given one to come: with no day before.
        let mut given = before.clone();
        given.episodes[2].air_date = Some("2027-01-30".into());
        let found = super::found(&before, &given, today(), false);
        assert_eq!(found[0].detail, "Frieren S01E03: airs 30 Jan 2027");
        assert_eq!(found[0].data["episodes"][0]["before"], Value::Null);
        assert_eq!(found[0].data["episodes"][0]["after"], "2027-01-30");

        // Given a day already past, it was not to come.
        let mut aired = before.clone();
        aired.episodes[2].air_date = Some("2026-12-11".into());
        assert!(super::found(&before, &aired, today(), false).is_empty());

        // Today is still to come; and a day to come withdrawn is told.
        let mut withdrawn = before.clone();
        withdrawn.episodes[0].air_date = Some("2026-12-22".into());
        withdrawn.episodes[1].air_date = None;
        let found = super::found(&before, &withdrawn, today(), false);
        assert_eq!(
            found[0].detail,
            "Frieren: 2 air dates moved\n\
             S01E01: 4 Dec 2026 → 22 Dec 2026\n\
             S01E02: 16 Jan 2027 → no date"
        );
    }

    #[test]
    fn an_episode_is_followed_by_its_id_and_a_new_one_at_its_number_is_not_it() {
        let before = series("Frieren");

        // Renumbered, and its day the same: nothing moved.
        let mut after = before.clone();
        after.episodes[1].episode_number = 5;
        assert!(found(&before, &after, today(), false).is_empty());

        // Another episode at the number, with a day of its own: new, not
        // moved.
        let mut after = before.clone();
        after.episodes[1] = episode(1, 2, Some("2027-02-06"), 777);
        assert!(found(&before, &after, today(), false).is_empty());

        // With no id on either side, the number says which it is.
        let mut plain = before.clone();
        for episode in &mut plain.episodes {
            episode.tvdb_id = None;
        }
        let mut after = plain.clone();
        after.episodes[1].air_date = Some("2027-01-17".into());
        assert_eq!(
            found(&plain, &after, today(), false)[0].detail,
            "Frieren S01E02: 16 Jan 2027 → 17 Jan 2027"
        );
    }

    #[test]
    fn the_episodes_moved_are_listed_up_to_a_point_and_counted_whole() {
        let mut before = series("One Piece");
        before.episodes = (1..=23)
            .map(|n| episode(1, n, None, 1000 + i64::from(n)))
            .collect();
        let mut after = before.clone();
        for (n, episode) in after.episodes.iter_mut().enumerate() {
            let day = on("2027-01-03") + Days::new(7 * n as u64);
            episode.air_date = Some(day.to_string());
        }

        let found = found(&before, &after, today(), false);
        assert_eq!(found[0].data["total"], 23);
        assert_eq!(
            found[0].data["episodes"].as_array().map(Vec::len),
            Some(MOST_EPISODES)
        );
        let lines: Vec<&str> = found[0].detail.lines().collect();
        assert_eq!(lines[0], "One Piece: 23 air dates set");
        assert_eq!(lines[1], "S01E01: airs 3 Jan 2027");
        assert_eq!(lines.len(), 1 + MOST_LINES + 1);
        assert_eq!(lines[MOST_LINES + 1], "and 18 more");
    }

    #[test]
    fn a_films_release_that_moved_is_told_each_set_beside_itself() {
        let before = film("Dune: Part Three", Some("2026-12-18"));
        let mut after = before.clone();
        after.in_cinemas = Some("2027-12-17".into());

        // The day it had is past, the day it has is to come.
        let found = found(&before, &after, today(), false);
        assert_eq!(facts(&found), ["item.date_moved"]);
        assert_eq!(
            found[0].detail,
            "Dune: Part Three: in cinemas 18 Dec 2026 → 17 Dec 2027"
        );
        assert_eq!(
            found[0].data["releases"],
            json!([{ "field": "inCinemas", "before": "2026-12-18", "after": "2027-12-17" }])
        );
        assert_eq!(found[0].data["work"]["externalIds"]["tmdb"], 693_134);

        // Two days past: a correction.
        let mut corrected = before.clone();
        corrected.in_cinemas = Some("2026-12-16".into());
        assert!(super::found(&before, &corrected, today(), false).is_empty());

        // One with no day, given one — out at home, for want of a cinema.
        let undated = film("Untitled", None);
        let mut dated = undated.clone();
        dated.digital_release = Some("2027-03-05".into());
        let found = super::found(&undated, &dated, today(), false);
        assert_eq!(found[0].detail, "Untitled: digital release 5 Mar 2027");
        assert_eq!(
            found[0].data["releases"],
            json!([{ "field": "digitalRelease", "before": null, "after": "2027-03-05" }])
        );
    }

    #[test]
    fn a_films_days_of_two_kinds_are_never_set_beside_each_other() {
        // Known by its digital release to come alone, and given the day it
        // was in cinemas, years ago: its digital release has not moved, and
        // a day long past given is no news — where the first day of any
        // kind set beside the first day of any kind said it had moved from
        // March 2027 to June 2019.
        let mut home = film("Straight To Streaming", None);
        home.digital_release = Some("2027-03-05".into());
        let mut dated = home.clone();
        dated.in_cinemas = Some("2019-06-01".into());
        assert!(found(&home, &dated, today(), false).is_empty());
        // And losing it again is none either.
        assert!(found(&dated, &home, today(), false).is_empty());

        // In cinemas already, its digital release moved: told, though the
        // day the catalogue shows first for it has not.
        let mut out = film("Dune: Part Three", Some("2026-12-18"));
        out.digital_release = Some("2027-02-02".into());
        let mut later = out.clone();
        later.digital_release = Some("2027-03-09".into());
        let found = super::found(&out, &later, today(), false);
        assert_eq!(facts(&found), ["item.date_moved"]);
        assert_eq!(
            found[0].detail,
            "Dune: Part Three: digital release 2 Feb 2027 → 9 Mar 2027"
        );
        assert_eq!(
            found[0].data["releases"],
            json!([{ "field": "digitalRelease", "before": "2027-02-02", "after": "2027-03-09" }])
        );

        // Several at once, each beside itself, in the order they come.
        later.in_cinemas = Some("2027-01-08".into());
        later.physical_release = Some("2027-04-20".into());
        let found = super::found(&out, &later, today(), false);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].detail,
            "Dune: Part Three: 3 release dates moved\n\
             In cinemas: 18 Dec 2026 → 8 Jan 2027\n\
             Digital release: 2 Feb 2027 → 9 Mar 2027\n\
             Physical release: 20 Apr 2027"
        );
        assert_eq!(
            found[0].data["releases"],
            json!([
                { "field": "inCinemas", "before": "2026-12-18", "after": "2027-01-08" },
                { "field": "digitalRelease", "before": "2027-02-02", "after": "2027-03-09" },
                { "field": "physicalRelease", "before": null, "after": "2027-04-20" },
            ])
        );
    }

    #[test]
    fn who_the_episodes_are_from_says_whether_the_numbering_changed_hands() {
        let by = |provider: Option<&str>| Provenance {
            episodes: provider.map(str::to_string),
            ..Provenance::default()
        };
        // TMDB's list where TheTVDB's was, or the other way: another list.
        assert!(handed_over(Some(&by(Some("tmdb"))), &by(Some("tvdb"))));
        assert!(handed_over(Some(&by(Some("tvdb"))), &by(Some("tmdb"))));
        assert!(handed_over(Some(&by(Some("tmdb"))), &by(Some("skyhook"))));
        // TheTVDB's numbering from TheTVDB or from Skyhook: one hand.
        assert!(!handed_over(Some(&by(Some("tvdb"))), &by(Some("skyhook"))));
        assert!(!handed_over(Some(&by(Some("tmdb"))), &by(Some("tmdb"))));
        // No list before, none now, or no record of the work as it was:
        // its first seasons are seasons it gained.
        assert!(!handed_over(Some(&by(None)), &by(Some("tvdb"))));
        assert!(!handed_over(Some(&by(Some("tvdb"))), &by(None)));
        assert!(!handed_over(None, &by(Some("tvdb"))));
    }

    #[test]
    fn a_first_gathering_tells_nothing_and_a_numbering_handed_over_only_the_status() {
        // Entered by hand, never refreshed: its first refresh makes it.
        let mut before = series("Entered By Hand");
        before.refreshed_at = None;
        before.seasons.clear();
        before.episodes.clear();
        let after = series("Entered By Hand");
        assert!(found(&before, &after, today(), false).is_empty());

        // Another source's list in the place of the one held: its seasons
        // and its days are not this list changed.
        let before = series("Handed Over");
        let mut after = before.clone();
        after.status = Some("ended".into());
        after.seasons.push(blank_season(2));
        after.episodes[1].air_date = Some("2027-02-01".into());
        assert_eq!(
            facts(&found(&before, &after, today(), true)),
            ["item.status_changed"]
        );
        assert_eq!(
            facts(&found(&before, &after, today(), false)),
            [
                "item.season_added",
                "item.status_changed",
                "item.date_moved"
            ]
        );
    }

    // ─── a refresh, its sources standing in ──────────────────────────────────

    /// Every provider's address: what [`Answers`] holds for a path, and a
    /// 404 for every other.
    #[derive(Clone, Default)]
    struct Answers(Arc<Mutex<HashMap<String, Value>>>);

    impl Answers {
        fn set(&self, path: &str, answer: Value) {
            self.0
                .lock()
                .expect("the answers")
                .insert(path.to_string(), answer);
        }

        /// TMDB's answer for a series and for each of its seasons, given as
        /// its number and the day each of its episodes airs.
        fn series(
            &self,
            id: i64,
            title: &str,
            status: &str,
            seasons: &[(i32, Vec<Option<String>>)],
        ) {
            let listed: Vec<Value> = seasons
                .iter()
                .map(|(number, days)| {
                    json!({
                        "id": id * 100 + i64::from(*number),
                        "season_number": number,
                        "name": format!("Season {number}"),
                        "air_date": days.first().cloned().flatten(),
                    })
                })
                .collect();
            self.set(
                &format!("/3/tv/{id}"),
                json!({
                    "id": id,
                    "name": title,
                    "status": status,
                    "first_air_date": "2020-01-03",
                    "seasons": listed,
                }),
            );
            for (number, days) in seasons {
                let episodes: Vec<Value> = days
                    .iter()
                    .zip(1..)
                    .map(|(day, n)| {
                        json!({
                            // Within what PostgreSQL keeps an id in: four bytes.
                            "id": id * 1_000 + i64::from(*number) * 100 + n,
                            "season_number": number,
                            "episode_number": n,
                            // Named: `Episode 2` is TMDB's stand-in for no name,
                            // and is taken for none.
                            "name": format!("Hour {n}"),
                            "air_date": day,
                        })
                    })
                    .collect();
                self.set(
                    &format!("/3/tv/{id}/season/{number}"),
                    json!({ "season_number": number, "episodes": episodes }),
                );
            }
        }

        /// Change the answer held for a path.
        fn amend(&self, path: &str, change: impl FnOnce(&mut Value)) {
            let mut held = self.0.lock().expect("the answers");
            change(held.get_mut(path).expect("an answer to change"));
        }

        /// TMDB's answer for a film.
        fn film(&self, id: i64, title: &str, status: &str, release: &str) {
            self.set(
                &format!("/3/movie/{id}"),
                json!({ "id": id, "title": title, "status": status, "release_date": release }),
            );
        }
    }

    /// The server, on the engine the tests run on, every provider at an
    /// address that answers what [`Answers`] holds; and a destination told
    /// of what a new one is told of.
    async fn server() -> (AppState, Answers, Destination) {
        async fn answer(State(answers): State<Answers>, uri: Uri) -> axum::response::Response {
            let held = answers
                .0
                .lock()
                .expect("the answers")
                .get(uri.path())
                .cloned();
            match held {
                Some(answer) => Json(answer).into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            }
        }

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let at = format!("http://{}", listener.local_addr().expect("its address"));
        let answers = Answers::default();
        let app = Router::new().fallback(answer).with_state(answers.clone());
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("served");
        });

        let mut config = config::Config::from_env().expect("a configuration");
        config.mode = config::Mode::Single;
        config.database = crate::db::testing::database().await;
        config.security.bootstrap_admin = None;
        config.cache.redis_url = None;
        config.media.storage = config::MediaStorage::Off;
        config.clients = None;
        config.tmdb.api_key = Some("key".into());
        config.tmdb.language = "en-US".into();
        config.tvdb.api_key = Some("key".into());
        config.tvdb.enabled = true;
        for upstream in [
            &mut config.tmdb.upstream,
            &mut config.tvdb.upstream,
            &mut config.fanart.upstream,
            &mut config.skyhook.upstream,
            &mut config.sonarr_services.upstream,
            &mut config.sonarr_services.xem_upstream,
            &mut config.radarr_metadata.upstream,
            &mut config.tvmaze.upstream,
            &mut config.anilist.upstream,
            &mut config.mal.upstream,
            &mut config.mal.jikan_upstream,
            &mut config.mal.tenrai_upstream,
            &mut config.fankai.upstream,
            &mut config.fankai_wiki.upstream,
            &mut config.animethemes.upstream,
            &mut config.imdb.datasets,
            &mut config.anime_mapping.url,
        ] {
            upstream.clone_from(&at);
        }
        let state = AppState::bootstrap(config).await.expect("a server");

        let destination = repo::webhook::create(
            &state.db,
            &NewDestination {
                name: "program",
                kind: Kind::Standard.as_str(),
                url: "https://hooks.example.com/in",
                secret: Some("whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD"),
                events: &names_in(DEFAULT_EVENTS),
                enabled: true,
                grouped: false,
            },
        )
        .await
        .expect("a destination");
        state.webhooks.reload(&state.db).await.expect("read");
        (state, answers, destination)
    }

    /// A day so many days from today, as a source gives one.
    fn in_days(days: i64) -> Option<String> {
        let today = Utc::now().date_naive();
        let day = match days >= 0 {
            true => today + Days::new(days.unsigned_abs()),
            false => today - Days::new(days.unsigned_abs()),
        };
        Some(day.to_string())
    }

    /// What the destination was told since the server started, oldest
    /// first.
    async fn told(state: &AppState, destination: &Destination) -> Vec<Told> {
        let (owed, _) = repo::webhook::log(&state.db, &destination.id, 100, 0)
            .await
            .expect("its log");
        owed.iter()
            .rev()
            .map(|delivery| serde_json::from_str(&delivery.payload).expect("what was told"))
            .collect()
    }

    /// A series imported by its TMDB id, on a task of its own: the room a
    /// fetch has in a running server.
    async fn imported_series(state: &AppState, tmdb: i64) -> MediaItem {
        let state = state.clone();
        tokio::spawn(async move { crate::service::series::by_tmdb_id(&state, tmdb).await })
            .await
            .expect("the import's task")
            .expect("imported")
            .expect("a series")
    }

    async fn imported_film(state: &AppState, tmdb: i64) -> MediaItem {
        let state = state.clone();
        tokio::spawn(async move { crate::service::movie::by_tmdb_id(&state, tmdb).await })
            .await
            .expect("the import's task")
            .expect("imported")
            .expect("a film")
    }

    /// One refresh of the work, as the schedule makes it, on a task of its
    /// own.
    async fn refreshed(state: &AppState, id: &str) -> MediaItem {
        let state = state.clone();
        let id = id.to_string();
        tokio::spawn(async move {
            let item = crate::service::load(&state, &id)
                .await
                .expect("read")
                .expect("held");
            crate::jobs::refresh::refresh_one(&state, &item).await
        })
        .await
        .expect("the refresh's task")
        .expect("refreshed")
        .expect("something to refresh it from")
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_import_tells_nothing_and_a_refresh_that_brings_a_season_tells_of_it_once() {
        let (state, answers, destination) = server().await;
        let first = vec![in_days(-400), in_days(-393)];
        answers.series(
            930_001,
            "Changes: A Season Added",
            "Returning Series",
            &[(1, first.clone())],
        );

        // Imported: its season is not one it gained.
        let series = imported_series(&state, 930_001).await;
        assert_eq!(series.episodes.len(), 2);
        assert!(told(&state, &destination).await.is_empty());

        // Refreshed with nothing new: nothing.
        refreshed(&state, &series.id).await;
        assert!(told(&state, &destination).await.is_empty());

        // TMDB lists a second season, and the specials.
        answers.series(
            930_001,
            "Changes: A Season Added",
            "Returning Series",
            &[
                (0, vec![in_days(20)]),
                (1, first),
                (2, vec![in_days(30), in_days(37), None]),
            ],
        );
        let now = refreshed(&state, &series.id).await;
        assert_eq!(now.episodes.len(), 6);

        let said = told(&state, &destination).await;
        assert_eq!(said.len(), 1, "{said:#?}");
        assert_eq!(said[0].event, "item.season_added");
        assert_eq!(said[0].actor.as_deref(), Some("system"));
        assert_eq!(said[0].target.as_deref(), Some(series.id.as_str()));
        let detail = said[0].detail.clone().unwrap_or_default();
        assert!(
            detail.starts_with(
                "Changes: A Season Added: season 2 added\nSeason 2: 3 episodes, from "
            ),
            "{detail}"
        );
        let data = said[0].data.clone().expect("its fields");
        assert_eq!(data["work"]["id"], series.id.as_str());
        assert_eq!(data["work"]["kind"], "series");
        assert_eq!(data["work"]["title"], "Changes: A Season Added");
        assert_eq!(data["work"]["externalIds"]["tmdb"], 930_001);
        assert_eq!(
            data["seasons"],
            json!([{
                "number": 2,
                "name": "Season 2",
                "episodes": 3,
                "firstAired": in_days(30),
            }])
        );

        // Refreshed again, the season is one it has.
        refreshed(&state, &series.id).await;
        assert_eq!(told(&state, &destination).await.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_status_a_refresh_changes_is_told_and_one_only_previewed_is_not() {
        let (state, answers, destination) = server().await;
        let aired = vec![in_days(-400)];
        answers.series(
            930_002,
            "Changes: A Status",
            "Returning Series",
            &[(1, aired.clone())],
        );
        let series = imported_series(&state, 930_002).await;
        assert_eq!(series.status.as_deref(), Some("continuing"));

        answers.series(930_002, "Changes: A Status", "Ended", &[(1, aired)]);

        // Previewed, nothing is written and nothing told.
        let (state_, id) = (state.clone(), series.id.clone());
        tokio::spawn(async move {
            let item = crate::service::load(&state_, &id)
                .await
                .expect("read")
                .expect("held");
            crate::jobs::refresh::preview(&state_, &item).await
        })
        .await
        .expect("the preview's task")
        .expect("previewed");
        assert!(told(&state, &destination).await.is_empty());

        let now = refreshed(&state, &series.id).await;
        assert_eq!(now.status.as_deref(), Some("ended"));
        let said = told(&state, &destination).await;
        assert_eq!(said.len(), 1, "{said:#?}");
        assert_eq!(said[0].event, "item.status_changed");
        assert_eq!(
            said[0].detail.as_deref(),
            Some("Changes: A Status: Continuing → Ended")
        );
        let data = said[0].data.clone().expect("its fields");
        assert_eq!(data["before"], "continuing");
        assert_eq!(data["after"], "ended");
        assert_eq!(data["work"]["id"], series.id.as_str());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_date_to_come_moved_and_one_first_given_are_told_together_and_a_past_one_is_not() {
        let (state, answers, destination) = server().await;
        answers.series(
            930_003,
            "Changes: Dates",
            "Returning Series",
            &[(1, vec![in_days(-30), in_days(20), None])],
        );
        let series = imported_series(&state, 930_003).await;

        // The day already past, corrected: nothing.
        answers.series(
            930_003,
            "Changes: Dates",
            "Returning Series",
            &[(1, vec![in_days(-29), in_days(20), None])],
        );
        let now = refreshed(&state, &series.id).await;
        assert_eq!(now.episodes[0].air_date, in_days(-29));
        assert!(told(&state, &destination).await.is_empty());

        // The one to come a week later, and the third given its day.
        answers.series(
            930_003,
            "Changes: Dates",
            "Returning Series",
            &[(1, vec![in_days(-29), in_days(27), in_days(34)])],
        );
        refreshed(&state, &series.id).await;
        let said = told(&state, &destination).await;
        assert_eq!(said.len(), 1, "{said:#?}");
        assert_eq!(said[0].event, "item.date_moved");
        let detail = said[0].detail.clone().unwrap_or_default();
        assert!(
            detail.starts_with("Changes: Dates: 2 air dates moved\nS01E02: "),
            "{detail}"
        );
        let data = said[0].data.clone().expect("its fields");
        assert_eq!(data["total"], 2);
        assert_eq!(
            data["episodes"],
            json!([
                {
                    "season": 1,
                    "episode": 2,
                    "title": "Hour 2",
                    "before": in_days(20),
                    "after": in_days(27),
                },
                {
                    "season": 1,
                    "episode": 3,
                    "title": "Hour 3",
                    "before": null,
                    "after": in_days(34),
                },
            ])
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn what_a_lock_holds_is_served_the_same_and_not_told_of() {
        let (state, answers, destination) = server().await;
        answers.series(
            930_004,
            "Changes: Under Locks",
            "Returning Series",
            &[(1, vec![in_days(-30), in_days(20)])],
        );
        let series = imported_series(&state, 930_004).await;

        // Its status and the day of its episode to come, locked.
        repo::override_field::set(
            &state.db,
            &series.id,
            Scope::Item,
            "status",
            Some(&json!("continuing")),
            Some("admin:alice"),
        )
        .await
        .expect("locked");
        repo::override_field::set(
            &state.db,
            &series.id,
            Scope::Episode {
                season: 1,
                episode: 2,
            },
            "airDate",
            Some(&json!(in_days(20))),
            Some("admin:alice"),
        )
        .await
        .expect("locked");
        state.caches.touched(&series.id).await;
        tokio::time::sleep(Duration::from_millis(3)).await;

        // Both change at the source, beneath the locks.
        answers.series(
            930_004,
            "Changes: Under Locks",
            "Ended",
            &[(1, vec![in_days(-30), in_days(41)])],
        );
        let now = refreshed(&state, &series.id).await;
        assert_eq!(now.status.as_deref(), Some("continuing"));
        assert_eq!(now.episodes[1].air_date, in_days(20));
        // Written beneath them all the same.
        let stored = repo::item::get(&state.db, &series.id)
            .await
            .expect("read")
            .expect("held");
        assert_eq!(stored.status.as_deref(), Some("ended"));
        assert!(told(&state, &destination).await.is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_films_release_a_refresh_moves_is_told() {
        let (state, answers, destination) = server().await;
        let was = in_days(60).unwrap_or_default();
        let is = in_days(425).unwrap_or_default();
        answers.film(930_005, "Changes: A Release", "Post Production", &was);
        let film = imported_film(&state, 930_005).await;
        assert_eq!(film.in_cinemas.as_deref(), Some(was.as_str()));
        assert!(told(&state, &destination).await.is_empty());

        answers.film(930_005, "Changes: A Release", "Post Production", &is);
        refreshed(&state, &film.id).await;
        let said = told(&state, &destination).await;
        assert_eq!(said.len(), 1, "{said:#?}");
        assert_eq!(said[0].event, "item.date_moved");
        let data = said[0].data.clone().expect("its fields");
        assert_eq!(data["work"]["kind"], "movie");
        assert_eq!(data["work"]["externalIds"]["tmdb"], 930_005);
        assert_eq!(
            data["releases"],
            json!([{ "field": "inCinemas", "before": was, "after": is }])
        );
        let headline = format!(
            "Changes: A Release: in cinemas {} → {}",
            said_of(&was),
            said_of(&is)
        );
        assert_eq!(said[0].detail.as_deref(), Some(headline.as_str()));
    }

    fn said_of(date: &str) -> String {
        said(on(date))
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_sync_tells_what_it_changed_as_a_refresh_does() {
        use crate::service::gather::{ResyncOutcome, resync};

        let (state, answers, destination) = server().await;
        let aired = vec![in_days(-400)];
        answers.series(
            930_006,
            "Changes: Synced",
            "Returning Series",
            &[(1, aired.clone())],
        );
        let series = imported_series(&state, 930_006).await;
        answers.series(930_006, "Changes: Synced", "Ended", &[(1, aired)]);

        let mut stored = repo::item::get(&state.db, &series.id)
            .await
            .expect("read")
            .expect("held");
        repo::item::load_children(&state.db, &mut stored)
            .await
            .expect("its children");
        let provenance = repo::item::provenance(&state.db, &series.id)
            .await
            .expect("read")
            .expect("recorded");
        let state_ = state.clone();
        let outcome = tokio::spawn(async move {
            resync(
                &state_,
                &stored,
                &provenance,
                &[crate::providers::names::TMDB],
            )
            .await
        })
        .await
        .expect("the sync's task");
        assert!(matches!(outcome, Ok(ResyncOutcome::Synced(_))));

        let said = told(&state, &destination).await;
        assert_eq!(said.len(), 1, "{said:#?}");
        assert_eq!(said[0].event, "item.status_changed");
        assert_eq!(
            said[0].detail.as_deref(),
            Some("Changes: Synced: Continuing → Ended")
        );
    }

    /// Who the record of the work says its episodes are from.
    async fn numbered_by(state: &AppState, id: &str) -> Option<String> {
        repo::item::provenance(&state.db, id)
            .await
            .expect("read")
            .and_then(|record| record.episodes)
    }

    /// The events a destination was told of, oldest first.
    async fn events_told(state: &AppState, destination: &Destination) -> Vec<String> {
        told(state, destination)
            .await
            .into_iter()
            .map(|told| told.event)
            .collect()
    }

    /// A series TMDB alone knew, and numbered, comes to be known by
    /// TheTVDB, which numbers it from then on — its third episode the first
    /// of a second season, a week later. No refresh counted a silence and
    /// none says it handed the numbering over: the two records of the work
    /// do. Its status is told; the season and the day that differ between
    /// the two lists are not this list changed.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_series_thetvdb_comes_to_number_in_tmdbs_place_is_told_of_its_status_alone() {
        let (state, answers, destination) = server().await;
        let tmdbs = vec![in_days(-400), in_days(-393), in_days(20)];
        answers.series(
            930_011,
            "Changes: Handed To TheTVDB",
            "Returning Series",
            &[(1, tmdbs.clone())],
        );
        let series = imported_series(&state, 930_011).await;
        assert_eq!(series.external_ids.tvdb, None);
        assert_eq!(
            numbered_by(&state, &series.id).await.as_deref(),
            Some("tmdb")
        );
        assert!(told(&state, &destination).await.is_empty());

        // TMDB learns its TheTVDB id, and both call it ended.
        answers.series(
            930_011,
            "Changes: Handed To TheTVDB",
            "Ended",
            &[(1, tmdbs)],
        );
        answers.amend("/3/tv/930011", |answer| {
            answer["external_ids"] = json!({ "tvdb_id": 930_911 });
        });
        answers.set("/login", json!({ "data": { "token": "t" } }));
        answers.set(
            "/series/930911/extended",
            json!({ "data": {
                "id": 930_911,
                "name": "Changes: Handed To TheTVDB",
                "status": { "name": "Ended" },
                "seasons": [
                    { "id": 9_309_101, "number": 1, "type": { "type": "official" } },
                    { "id": 9_309_102, "number": 2, "type": { "type": "official" } }
                ],
                "remoteIds": [{ "id": "930011", "sourceName": "TheMovieDB.com" }]
            } }),
        );
        answers.set(
            "/series/930911/episodes/official/eng",
            json!({ "data": { "episodes": [
                { "id": 9_309_111, "seasonNumber": 1, "number": 1, "name": "Hour 1", "aired": in_days(-400) },
                { "id": 9_309_112, "seasonNumber": 1, "number": 2, "name": "Hour 2", "aired": in_days(-393) },
                { "id": 9_309_113, "seasonNumber": 2, "number": 1, "name": "Hour 3", "aired": in_days(27) }
            ] }, "links": { "next": null } }),
        );

        // The refresh that finds the id, and the one that asks TheTVDB with
        // it: one, or two.
        let mut now = refreshed(&state, &series.id).await;
        if numbered_by(&state, &series.id).await.as_deref() != Some("tvdb") {
            now = refreshed(&state, &series.id).await;
        }
        assert_eq!(now.id, series.id);
        assert_eq!(now.external_ids.tvdb, Some(930_911));
        assert_eq!(
            numbered_by(&state, &series.id).await.as_deref(),
            Some("tvdb")
        );
        // TheTVDB's list, in the place of TMDB's: a second season, and a
        // day to come that is another.
        let numbers: Vec<(i32, i32)> = now
            .episodes
            .iter()
            .map(|e| (e.season_number, e.episode_number))
            .collect();
        assert_eq!(numbers, [(1, 1), (1, 2), (2, 1)]);
        assert_eq!(now.episodes[2].air_date, in_days(27));
        assert_eq!(now.status.as_deref(), Some("ended"));

        assert_eq!(
            events_told(&state, &destination).await,
            ["item.status_changed"]
        );

        // Numbered by TheTVDB from here on, what its list gains is told.
        answers.amend("/series/930911/episodes/official/eng", |answer| {
            answer["data"]["episodes"][2]["aired"] = json!(in_days(34));
        });
        refreshed(&state, &series.id).await;
        assert_eq!(
            events_told(&state, &destination).await,
            ["item.status_changed", "item.date_moved"]
        );
    }

    /// The work is written, and a step that follows the write fails — here
    /// the keeping of what its sources answered: the refresh fails, and
    /// what it changed of the work is told all the same. Kept quiet, it was
    /// never told: the next refresh starts from the work as written.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn what_a_refresh_changed_is_told_though_a_step_after_its_write_fails() {
        let (state, answers, destination) = server().await;
        let aired = vec![in_days(-400)];
        answers.series(
            930_012,
            "Changes: Written Then Failed",
            "Returning Series",
            &[(1, aired.clone())],
        );
        let series = imported_series(&state, 930_012).await;
        answers.series(
            930_012,
            "Changes: Written Then Failed",
            "Ended",
            &[(1, aired.clone()), (2, vec![in_days(30)])],
        );

        // Where the sources' answers are kept is gone.
        sqlx::query("ALTER TABLE media_provider_snapshot RENAME TO snapshots_put_away")
            .execute(state.db.pool())
            .await
            .expect("put away");

        let (state_, id) = (state.clone(), series.id.clone());
        let outcome = tokio::spawn(async move {
            let item = crate::service::load(&state_, &id)
                .await
                .expect("read")
                .expect("held");
            crate::jobs::refresh::refresh_one(&state_, &item).await
        })
        .await
        .expect("the refresh's task");
        assert!(outcome.is_err(), "the failure is the refresh's still");

        // Written, and served as written…
        let served = crate::service::load(&state, &series.id)
            .await
            .expect("read")
            .expect("held");
        assert_eq!(served.status.as_deref(), Some("ended"));
        assert_eq!(served.episodes.len(), 2);
        // …and told: two findings of one refresh, owed in the same instant,
        // so in no order a reader may count on.
        let mut owed = events_told(&state, &destination).await;
        owed.sort();
        assert_eq!(owed, ["item.season_added", "item.status_changed"]);

        // The next refresh, which goes well, finds nothing more to tell.
        sqlx::query("ALTER TABLE snapshots_put_away RENAME TO media_provider_snapshot")
            .execute(state.db.pool())
            .await
            .expect("put back");
        refreshed(&state, &series.id).await;
        assert_eq!(events_told(&state, &destination).await.len(), 2);
    }

    /// The read made before a refresh's write is a whole one, under the
    /// work's lock: made only where a destination switched on names one of
    /// the three. Alone the destinations as last read say so; among several
    /// instances the table does, at each refresh, and it is not assumed to
    /// hold one.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_work_is_read_before_its_refresh_only_where_a_destination_names_one_of_the_three() {
        let (state, answers, destination) = server().await;
        answers.series(
            930_013,
            "Changes: Read For Somebody",
            "Returning Series",
            &[(1, vec![in_days(-400)])],
        );
        let series = imported_series(&state, 930_013).await;
        let named = |events: &'static str| {
            let (state, mut destination) = (state.clone(), destination.clone());
            async move {
                destination.events = names_in(events);
                assert!(
                    repo::webhook::save(&state.db, &destination)
                        .await
                        .expect("saved")
                );
            }
        };

        // A destination names them: read.
        assert!(before(&state, &series.id).await.is_some());
        assert!(wanted_among(&state, false).await && wanted_among(&state, true).await);

        // It names none of the three any more: not read — alone, nor among
        // several, where every refresh read the work whoever was told.
        named("item.imported,refresh.failed").await;
        state.webhooks.reload(&state.db).await.expect("read");
        assert!(before(&state, &series.id).await.is_none());
        assert!(!wanted_among(&state, false).await);
        assert!(!wanted_among(&state, true).await);

        // Another instance ticks one of them: this one has not read the
        // destinations again, and the table says so at once.
        named("item.imported,item.date_moved").await;
        assert!(!wanted_among(&state, false).await, "as last read here");
        assert!(wanted_among(&state, true).await, "as the table says now");

        // Every event is these three too; and switched off, none.
        named("*").await;
        assert!(wanted_among(&state, true).await);
        repo::webhook::switch_off(&state.db, &destination.id, "its address is gone")
            .await
            .expect("switched off");
        assert!(!wanted_among(&state, true).await);
    }

    /// Two refreshes of one work made at the same moment — two instances —
    /// both read it as it was, both find what changed, and both tell it, at
    /// once and on one database: owed once.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn what_two_find_at_once_is_owed_once_and_only_to_who_names_it() {
        let (state, _answers, wanting) = server().await;
        let other = repo::webhook::create(
            &state.db,
            &NewDestination {
                name: "trail",
                kind: Kind::Json.as_str(),
                url: "https://hooks.example.com/trail",
                secret: None,
                events: &names_in("item.imported,refresh.failed"),
                enabled: true,
                grouped: false,
            },
        )
        .await
        .expect("a destination");
        state.webhooks.reload(&state.db).await.expect("read");

        let before = series("Changes: Found Twice");
        let mut after = before.clone();
        after.status = Some("ended".into());

        // Each round, two tellers start together from one copy of the work;
        // a round later, the copy is another, and what is found another
        // event.
        const ROUNDS: usize = 6;
        let mut messages = BTreeSet::new();
        for round in 0..ROUNDS {
            let mut copy = before.clone();
            copy.updated_at = format!("2027-01-0{}T00:00:00.000Z", round + 1);
            let together = Arc::new(tokio::sync::Barrier::new(2));
            let tellers: Vec<_> = (0..2)
                .map(|_| {
                    let (state, copy, after) = (state.clone(), copy.clone(), after.clone());
                    let together = Arc::clone(&together);
                    tokio::spawn(async move {
                        together.wait().await;
                        tell(&state, Some(Before(Box::new(copy))), &after, false).await;
                    })
                })
                .collect();
            for teller in tellers {
                teller.await.expect("a teller");
            }

            let (owed, total) = repo::webhook::log(&state.db, &wanting.id, 50, 0)
                .await
                .expect("its log");
            assert_eq!(total, (round + 1) as i64, "one more, and only one");
            for delivery in &owed {
                assert!(delivery.message_id.starts_with("msg_"));
                assert!(!delivery.message_id.contains('.'));
                messages.insert(delivery.message_id.clone());
            }
        }
        assert_eq!(messages.len(), ROUNDS, "a message of its own each round");

        // Not named, not told.
        let (_, total) = repo::webhook::log(&state.db, &other.id, 10, 0)
            .await
            .expect("its log");
        assert_eq!(total, 0);

        // Nothing read before, nothing told.
        tell(&state, None, &after, false).await;
        let (_, total) = repo::webhook::log(&state.db, &wanting.id, 50, 0)
            .await
            .expect("its log");
        assert_eq!(total, ROUNDS as i64);
    }
}
