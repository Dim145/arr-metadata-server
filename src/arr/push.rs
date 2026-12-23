//! Telling the operator's Sonarr, Radarr and Plex that a work changed here.
//!
//! Sonarr reads a series again twelve hours after it last did, Radarr a film
//! about as often: a title locked here, an episode put right, waits that long
//! to reach them — or for somebody to press their refresh button. With
//! `arr.pushRefresh` on, the change is told instead: the work is found there
//! by the id it is served under (TheTVDB's, or the synthetic one a TMDB-only
//! series or a Fan-Kai is handed, for Sonarr; TMDB's for Radarr; for a work
//! entered by hand that nothing elsewhere names, the number made of its
//! catalogue id, for either) and asked to be read again, `RefreshSeries` or
//! `RefreshMovie`.
//!
//! What changes a work for its clients: a lock put on it, on one of its
//! seasons or its episodes, changed or taken off; an edit of its seasons or
//! episodes; a sync; a refresh that changed what it is served as — not one
//! that found everything as it was, which would have Sonarr read its library
//! again after every sweep. A refresh is the schedule's or one asked for by
//! hand; the fetch a client's own request makes of a work gone stale is not
//! told, since the client asking has the answer already.
//!
//! Gathered by work over a short quiet, so that a burst is one command: an
//! editor locking six fields of a work is told ten seconds after the last of
//! them — or a minute after the first, however long the burst goes on. What
//! is due at once is one command for each of the two, every work's id in it.
//! Each instance tells of the changes made on it, from a loop of its own,
//! kept like the others; what came of each work is written down for the
//! page, and a failure is said in the log. An app that does not answer at all
//! is asked once, not once for each work: the works not yet told of wait for
//! the next pass — for that app alone, the others having been told.
//!
//! A Plex Media Server that takes its metadata from this server's provider
//! is told of the same changes, from the same queue, under the same switch:
//! a series or a film alike, a change to a season or an episode being its
//! series'. Plex has no command for many works: the libraries on this
//! server's agent are read once a pass, each work is looked for in those of
//! its kind under the GUIDs Plex may hold it by, and each item found is asked
//! to refresh ([`super::plex`]). A work Plex does not hold is no error. A
//! merge, which Sonarr or Radarr is told of at once and outside the queue,
//! is told to Plex the same way ([`merged`]).

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::LazyLock,
    time::{Duration, Instant},
};

use serde_json::{Map, Value};

use super::{
    client::{App, Connection, unanswered},
    history::{self, Outcome, Told},
    plex,
};
use crate::{
    db::repo::audit::Action,
    domain::{MediaItem, MediaKind},
    service,
    state::AppState,
};

/// The switch.
pub const SETTING: &str = "arr.pushRefresh";

/// How long a work waits after the last change to it before it is told of.
const QUIET: Duration = Duration::from_secs(10);

/// How long a work that goes on changing waits at most.
const LONGEST: Duration = Duration::from_secs(60);

/// The most works one command carries.
const MOST_PER_COMMAND: usize = 100;

/// The most works waiting at once: past it a change is not told, which the
/// log says — a bulk edit of the whole catalogue is better told by the
/// next refresh than held in memory.
const MOST_WAITING: usize = 10_000;

/// Why a work is told of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// A lock put on it, changed or taken off.
    Lock,
    /// Its seasons or episodes edited by hand, or the work switched on or off.
    Edit,
    /// Asked of some of its sources again.
    Sync,
    /// Refreshed, and served differently since.
    Refresh,
}

impl Reason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lock => "lock",
            Self::Edit => "edit",
            Self::Sync => "sync",
            Self::Refresh => "refresh",
        }
    }
}

/// One work waiting to be told of.
#[derive(Debug)]
struct Pending {
    first: Instant,
    last: Instant,
    reasons: BTreeSet<Reason>,
    /// Whom it waits for: the ones that did not answer when it was last
    /// told, or — `None` — everybody connected, as a change is.
    only: Option<BTreeSet<App>>,
}

impl Pending {
    fn due(&self) -> Instant {
        (self.last + QUIET).min(self.first + LONGEST)
    }
}

/// A work that is due: why, and for whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub id: String,
    pub reasons: Vec<Reason>,
    /// The ones to tell, when it waited for them alone; `None` is everybody
    /// connected.
    pub only: Option<BTreeSet<App>>,
}

impl Due {
    /// A work changed: everybody connected is told.
    #[cfg(test)]
    pub fn new(id: impl Into<String>, reasons: Vec<Reason>) -> Self {
        Self {
            id: id.into(),
            reasons,
            only: None,
        }
    }

    fn is_for(&self, app: App) -> bool {
        self.only.as_ref().is_none_or(|only| only.contains(&app))
    }
}

/// The works waiting, by id.
#[derive(Debug, Default)]
pub struct Waiting {
    works: HashMap<String, Pending>,
}

impl Waiting {
    /// A change to a work, at `now`: everybody connected is to be told of
    /// it. False when too many are waiting to take another.
    pub fn add(&mut self, id: &str, reason: Reason, now: Instant) -> bool {
        self.put(id, reason, None, now)
    }

    /// A work one of them could not be told of, kept at `now` for that one
    /// alone: the others were told, and are not told again for it.
    pub fn add_for(&mut self, id: &str, reason: Reason, app: App, now: Instant) -> bool {
        self.put(id, reason, Some(app), now)
    }

    fn put(&mut self, id: &str, reason: Reason, only: Option<App>, now: Instant) -> bool {
        if let Some(pending) = self.works.get_mut(id) {
            pending.last = now;
            pending.reasons.insert(reason);
            match (only, &mut pending.only) {
                // A change since: everybody is told, whoever it waited for.
                (None, waited) => *waited = None,
                (Some(app), Some(waited)) => {
                    waited.insert(app);
                }
                // It waits for everybody already.
                (Some(_), None) => {}
            }
            return true;
        }
        if self.works.len() >= MOST_WAITING {
            return false;
        }
        self.works.insert(
            id.to_string(),
            Pending {
                first: now,
                last: now,
                reasons: BTreeSet::from([reason]),
                only: only.map(|app| BTreeSet::from([app])),
            },
        );
        true
    }

    /// When the next work is due, if one waits.
    pub fn next_due(&self) -> Option<Instant> {
        self.works.values().map(Pending::due).min()
    }

    /// The works due by `now`, taken out, each with why and for whom — in
    /// the order their first change came in.
    pub fn take_due(&mut self, now: Instant) -> Vec<Due> {
        let mut due: Vec<(Instant, String)> = self
            .works
            .iter()
            .filter(|(_, pending)| pending.due() <= now)
            .map(|(id, pending)| (pending.first, id.clone()))
            .collect();
        due.sort();
        due.into_iter()
            .filter_map(|(_, id)| {
                let pending = self.works.remove(&id)?;
                Some(Due {
                    id,
                    reasons: pending.reasons.into_iter().collect(),
                    only: pending.only,
                })
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.works.len()
    }
}

/// This process's works waiting, and the word that one was added.
struct Queue {
    waiting: parking_lot::Mutex<Waiting>,
    wake: tokio::sync::Notify,
}

static QUEUE: LazyLock<Queue> = LazyLock::new(|| Queue {
    waiting: parking_lot::Mutex::new(Waiting::default()),
    wake: tokio::sync::Notify::new(),
});

/// How many works wait to be told of, on this instance.
pub fn waiting() -> usize {
    QUEUE.waiting.lock().len()
}

/// Tell Sonarr or Radarr of this work, and Plex, soon, when telling is on.
pub fn offer(state: &AppState, id: &str, reason: Reason) {
    if !state.flag(SETTING, false) {
        return;
    }
    if QUEUE.waiting.lock().add(id, reason, Instant::now()) {
        QUEUE.wake.notify_one();
    } else {
        tracing::warn!(
            %id,
            "too many works wait to be told to Sonarr, Radarr and Plex; this one is told at its \
             next change"
        );
    }
}

/// A work one of them could not be told of yet, kept for the next pass —
/// for that one alone. A Plex that is down does not have Sonarr read a
/// series again at every pass, nor a Sonarr that is down, Plex.
fn put_back(app: App, target: &Target) {
    let now = Instant::now();
    let kept = {
        let mut waiting = QUEUE.waiting.lock();
        target
            .kinds
            .iter()
            .all(|reason| waiting.add_for(&target.id, *reason, app, now))
    };
    if kept {
        QUEUE.wake.notify_one();
    } else {
        tracing::warn!(
            id = %target.id,
            app = app.as_str(),
            "too many works wait to be told of; this one is told at its next change"
        );
    }
}

/// What an entry of the trail changed for a work's clients, offered: a lock
/// put, changed or taken off (`override.*`), an edit, a sync — each naming
/// the work by the id its target opens with.
pub fn heard(state: &AppState, action: Action, target: Option<&str>) {
    let reason = match action {
        Action::OverrideSet | Action::OverrideRemoved | Action::OverridesCleared => Reason::Lock,
        Action::ItemUpdated => Reason::Edit,
        Action::ItemSynced => Reason::Sync,
        _ => return,
    };
    if let Some(id) = target.and_then(work_id) {
        offer(state, id, reason);
    }
}

/// The work id a target opens with — `{id}`, or `{id}#{scope}/{field}` for a
/// lock — if it opens with one.
fn work_id(target: &str) -> Option<&str> {
    let id = target.get(..36)?;
    let shaped = id.bytes().enumerate().all(|(i, b)| match i {
        8 | 13 | 18 | 23 => b == b'-',
        _ => b.is_ascii_hexdigit(),
    });
    let ends = target.len() == 36 || target[36..].starts_with('#');
    (shaped && ends).then_some(id)
}

/// A refresh that came back: offered when it changed what the work is
/// served as. Compared only with telling on and the work's Sonarr or Radarr
/// connected, or Plex — it reads both copies whole.
pub fn refreshed(state: &AppState, before: &MediaItem, after: &MediaItem) {
    if !state.flag(SETTING, false)
        || !told_of(after.kind)
            .into_iter()
            .any(|app| Connection::configured(state, app).is_some())
        || !served_differently(before, after)
    {
        return;
    }
    offer(state, &after.id, Reason::Refresh);
}

/// The ones a work of this kind is told to: its Sonarr or its Radarr, and
/// Plex, which holds both kinds.
const fn told_of(kind: MediaKind) -> [App; 2] {
    [App::of(kind), App::Plex]
}

/// What changes at every refresh and is nobody's news: when it was fetched
/// and is due again, the ids its rows are written under — new at each write
/// — a popularity and vote counts that move every day.
const UNSERVED: &[&str] = &[
    "id",
    "createdAt",
    "updatedAt",
    "refreshedAt",
    "refreshAfter",
    "refreshError",
    "popularity",
    "ratings",
    "rating",
];

/// Whether two copies of a work are served differently.
pub fn served_differently(before: &MediaItem, after: &MediaItem) -> bool {
    served(before) != served(after)
}

fn served(item: &MediaItem) -> Value {
    let mut value = serde_json::to_value(item).unwrap_or_default();
    chosen_by_address(&mut value);
    strip(&mut value);
    value
}

/// The pictures chosen to lead with — the work's, each season's — named by
/// their address rather than by the id of the row each is kept under, which
/// a refresh writes anew: what a client is given of a choice is the picture,
/// and the same picture under a new row is no news. Read before the ids are
/// stripped, while they still say which picture each names.
fn chosen_by_address(value: &mut Value) {
    fn name_by_address(holder: &mut Map<String, Value>) {
        let addresses: Vec<(String, Value)> = match holder.get("images") {
            Some(Value::Array(images)) => images
                .iter()
                .filter_map(|image| {
                    let id = image.get("id")?.as_str()?.to_string();
                    Some((id, image.get("url").cloned().unwrap_or(Value::Null)))
                })
                .collect(),
            _ => Vec::new(),
        };
        if let Some(Value::Object(chosen)) = holder.get_mut("primaryImages") {
            for slot in chosen.values_mut() {
                let address = slot.as_str().and_then(|id| {
                    addresses
                        .iter()
                        .find(|(held, _)| held == id)
                        .map(|(_, url)| url.clone())
                });
                *slot = address.unwrap_or(Value::Null);
            }
        }
    }

    let Value::Object(work) = value else {
        return;
    };
    name_by_address(work);
    if let Some(Value::Array(seasons)) = work.get_mut("seasons") {
        for season in seasons {
            if let Value::Object(season) = season {
                name_by_address(season);
            }
        }
    }
}

fn strip(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for key in UNSERVED {
                map.remove(*key);
            }
            map.values_mut().for_each(strip);
        }
        Value::Array(entries) => entries.iter_mut().for_each(strip),
        _ => {}
    }
}

/// Tell what is due, until the process stops.
pub async fn run(state: AppState) {
    loop {
        let next = QUEUE.waiting.lock().next_due();
        match next {
            None => QUEUE.wake.notified().await,
            Some(at) => {
                tokio::select! {
                    () = tokio::time::sleep_until(tokio::time::Instant::from_std(at)) => {}
                    () = QUEUE.wake.notified() => {}
                }
            }
        }

        let due = QUEUE.waiting.lock().take_due(Instant::now());
        if !due.is_empty() {
            send(&state, due).await;
        }
    }
}

/// One work about to be told of.
#[derive(Clone)]
struct Target {
    id: String,
    title: String,
    kind: MediaKind,
    /// The id Sonarr or Radarr is served it under.
    client_id: Option<i64>,
    /// The GUIDs Plex may hold it under, for Plex alone.
    guids: Vec<String>,
    reasons: Vec<String>,
    /// The same reasons, as the queue names them: what a work that could not
    /// be told of yet is offered again for.
    kinds: Vec<Reason>,
}

/// What came of telling one work, as it is written down: Sonarr's, Radarr's
/// or Plex's own id for it when it holds it, how it went, and the command it
/// went in or what went wrong.
type Row = (Target, Option<i64>, Outcome, Option<String>);

/// Tell each app of its works: found there one by one, then asked to read
/// them again — Sonarr and Radarr in one command, Plex an item at a time.
pub async fn send(state: &AppState, due: Vec<Due>) {
    // Switched off while they waited: nobody is told.
    if !state.flag(SETTING, false) {
        return;
    }

    let mut by_app: BTreeMap<App, Vec<Target>> = BTreeMap::new();
    for due in due {
        let item = match service::load(state, &due.id).await {
            Ok(Some(item)) => item,
            // Deleted meanwhile: nothing to tell.
            Ok(None) => continue,
            Err(e) => {
                tracing::warn!(id = %due.id, error = format_args!("{e:#}"), "could not read a work to tell of");
                continue;
            }
        };
        for app in told_of(item.kind) {
            if !due.is_for(app) {
                continue;
            }
            let (client_id, guids) = match (app, item.kind) {
                (App::Plex, _) => (None, plex::guids(&item)),
                (_, MediaKind::Series) => (service::series::client_id(&item), Vec::new()),
                (_, MediaKind::Movie) => (service::movie::client_id(&item), Vec::new()),
            };
            by_app.entry(app).or_default().push(Target {
                id: due.id.clone(),
                title: item.title.clone(),
                kind: item.kind,
                client_id,
                guids,
                reasons: due.reasons.iter().map(|r| r.as_str().to_string()).collect(),
                kinds: due.reasons.clone(),
            });
        }
    }

    for (app, targets) in by_app {
        // Not connected: telling is on for the others.
        let Some(connection) = Connection::configured(state, app) else {
            tracing::debug!(
                app = app.as_str(),
                works = targets.len(),
                "not connected; not told"
            );
            continue;
        };
        match plex::Server::of(&connection) {
            Some(plex) => tell_plex(state, plex, targets).await,
            None => tell(state, &connection, targets).await,
        }
    }
}

/// Tell Plex, when telling is on, of the works a merge or its undo changed,
/// at once and outside the queue, as the merge tells Sonarr or Radarr of
/// them: each looked for under the GUIDs Plex may hold it by, each item found
/// asked to refresh, and what came of it written down. Each work is given as
/// it was served while it held its own ids: a key two of them share is asked
/// under the first alone. Done in the background, and nothing waits for a
/// Plex that does not answer: a merge is told once, each work with its own
/// row.
pub fn merged(state: &AppState, works: &[&MediaItem]) {
    if !state.flag(SETTING, false) || Connection::configured(state, App::Plex).is_none() {
        return;
    }
    let targets = merged_targets(works);
    let state = state.clone();
    tokio::spawn(async move { tell_merged(&state, targets).await });
}

/// The works of a merge as Plex is told of them, with no reason the queue
/// would keep them for.
fn merged_targets(works: &[&MediaItem]) -> Vec<Target> {
    let mut asked: BTreeSet<String> = BTreeSet::new();
    works
        .iter()
        .map(|item| {
            let mut guids = plex::guids(item);
            guids.retain(|guid| asked.insert(guid.clone()));
            Target {
                id: item.id.clone(),
                title: item.title.clone(),
                kind: item.kind,
                client_id: None,
                guids,
                reasons: vec!["merge".to_string()],
                kinds: Vec::new(),
            }
        })
        .collect()
}

/// Tell Plex of each work of a merge on its own, so that each has its row
/// whatever came of the other.
async fn tell_merged(state: &AppState, targets: Vec<Target>) {
    let Some(connection) = Connection::configured(state, App::Plex) else {
        return;
    };
    let Some(plex) = plex::Server::of(&connection) else {
        return;
    };
    for target in targets {
        tell_plex(state, plex, vec![target]).await;
    }
}

/// Tell one app of its works: each found there, then every one found asked to
/// read again in one command.
///
/// An app that does not answer — nobody connects, or it takes too long — is
/// asked once, not once for each work, each waiting out the same timeout and
/// each with a line in the log: the work that found out is written down as
/// failed, and the rest are offered again, to be told at the next pass.
async fn tell(state: &AppState, connection: &Connection, targets: Vec<Target>) {
    let app = connection.app;
    // Each row as written, with what came of it.
    let mut rows: Vec<Row> = Vec::new();
    let mut found: Vec<(Target, i64)> = Vec::new();

    let mut targets = targets.into_iter();
    while let Some(target) = targets.next() {
        let Some(client_id) = target.client_id else {
            let why = format!("no id {} could know it by", app.name());
            rows.push((target, None, Outcome::Absent, Some(why)));
            continue;
        };
        match connection.find(client_id).await {
            Ok(Some(held)) => found.push((target, held.id)),
            Ok(None) => rows.push((target, None, Outcome::Absent, None)),
            Err(e) if unanswered(&e) => {
                // Those already found are put back too: the command that
                // would tell of them goes to the address that just did not
                // answer.
                let why = crate::providers::clip(&format!("{e:#}"), 300);
                let mut back: Vec<Target> = found.drain(..).map(|(target, _)| target).collect();
                back.extend(targets.by_ref());
                tracing::warn!(
                    app = app.as_str(),
                    id = %target.id,
                    error = %why,
                    waiting = back.len(),
                    "nobody answered; the works not yet told of wait for the next pass"
                );
                rows.push((target, None, Outcome::Failed, Some(why)));
                for target in &back {
                    put_back(app, target);
                }
                break;
            }
            Err(e) => {
                let why = crate::providers::clip(&format!("{e:#}"), 300);
                tracing::warn!(app = app.as_str(), id = %target.id, error = %why, "could not find a work to tell of");
                rows.push((target, None, Outcome::Failed, Some(why)));
            }
        }
    }

    let mut found = found.into_iter().peekable();
    while found.peek().is_some() {
        let chunk: Vec<(Target, i64)> = found.by_ref().take(MOST_PER_COMMAND).collect();
        let ids: Vec<i64> = chunk.iter().map(|(_, id)| *id).collect();
        match connection.refresh(&ids).await {
            Ok(command) => {
                tracing::info!(
                    app = app.as_str(),
                    works = ids.len(),
                    ?command,
                    "asked to read works again"
                );
                let said = command.map(|command| format!("command {command}"));
                for (target, arr_id) in chunk {
                    rows.push((target, Some(arr_id), Outcome::Sent, said.clone()));
                }
            }
            Err(e) => {
                let why = crate::providers::clip(&format!("{e:#}"), 300);
                tracing::warn!(app = app.as_str(), works = ids.len(), error = %why, "could not ask to read works again");
                for (target, arr_id) in chunk {
                    rows.push((target, Some(arr_id), Outcome::Failed, Some(why.clone())));
                }
            }
        }
    }

    write_down(state, app, &rows).await;
}

/// What a row says of a work that no library could hold: none of Plex's is
/// on this server's agent.
const NO_LIBRARY: &str = "no library of Plex takes its metadata from this server";

/// The most of a library's title a row carries: it is Plex's to choose.
const TITLE_SHOWN: usize = 60;

/// Tell Plex of its works. Its libraries on this server's agent are read
/// once; each work is then looked for in those of its kind, under every GUID
/// Plex may hold it by, and each item found is asked to refresh — a call an
/// item, Plex having no command for many.
///
/// What goes wrong is written down as Sonarr's and Radarr's is. A Plex that
/// does not answer is asked once: the work that found out is written down as
/// failed, and the rest wait for the next pass. One that answers no — the
/// token refused — is said of each work, and waiting would change nothing.
async fn tell_plex(state: &AppState, plex: plex::Server<'_>, targets: Vec<Target>) {
    let app = App::Plex;
    let mut rows: Vec<Row> = Vec::new();
    let mut targets = targets.into_iter();

    let libraries = match plex.libraries().await {
        Ok(libraries) => libraries,
        Err(e) => {
            let why = crate::providers::clip(&format!("{e:#}"), 300);
            if unanswered(&e) {
                if let Some(first) = targets.next() {
                    let back: Vec<Target> = targets.collect();
                    tracing::warn!(
                        app = app.as_str(),
                        id = %first.id,
                        error = %why,
                        waiting = back.len(),
                        "nobody answered; the works not yet told of wait for the next pass"
                    );
                    rows.push((first, None, Outcome::Failed, Some(why)));
                    for target in &back {
                        put_back(app, target);
                    }
                }
            } else {
                tracing::warn!(
                    app = app.as_str(),
                    works = targets.len(),
                    error = %why,
                    "could not read its libraries"
                );
                rows.extend(
                    targets.map(|target| (target, None, Outcome::Failed, Some(why.clone()))),
                );
            }
            write_down(state, app, &rows).await;
            return;
        }
    };

    if libraries.is_empty() {
        tracing::debug!(
            app = app.as_str(),
            works = targets.len(),
            "none of its libraries is on this server's agent; not told"
        );
        rows.extend(
            targets.map(|target| (target, None, Outcome::Absent, Some(NO_LIBRARY.to_string()))),
        );
        write_down(state, app, &rows).await;
        return;
    }

    let (mut works, mut items) = (0usize, 0usize);
    while let Some(target) = targets.next() {
        match tell_plex_of(plex, &libraries, &target, &mut rows).await {
            Ok(0) => {}
            Ok(asked) => {
                works += 1;
                items += asked;
            }
            Err(e) if unanswered(&e) => {
                let back: Vec<Target> = targets.by_ref().collect();
                tracing::warn!(
                    app = app.as_str(),
                    id = %target.id,
                    error = %crate::providers::clip(&format!("{e:#}"), 300),
                    waiting = back.len(),
                    "nobody answered; the works not yet told of wait for the next pass"
                );
                for target in &back {
                    put_back(app, target);
                }
                break;
            }
            Err(e) => {
                tracing::warn!(
                    app = app.as_str(),
                    id = %target.id,
                    error = %crate::providers::clip(&format!("{e:#}"), 300),
                    "could not ask to refresh a work"
                );
            }
        }
    }
    if items > 0 {
        tracing::info!(app = app.as_str(), works, items, "asked to refresh works");
    }

    write_down(state, app, &rows).await;
}

/// Tell Plex of one work: every item it is filed under, in the libraries of
/// its kind, asked to refresh, and a row written for each — or one row
/// saying Plex does not hold it. How many items were asked; or the call that
/// failed, its row written and the work left there.
async fn tell_plex_of(
    plex: plex::Server<'_>,
    libraries: &[plex::Library],
    target: &Target,
    rows: &mut Vec<Row>,
) -> anyhow::Result<usize> {
    let failed = |e: &anyhow::Error, item: Option<i64>| -> Row {
        let why = crate::providers::clip(&format!("{e:#}"), 300);
        (target.clone(), item, Outcome::Failed, Some(why))
    };

    // Plex's key for each item, and what its row says: the rating key it is
    // filed under, and its library.
    let mut held: Vec<(i64, String)> = Vec::new();
    for library in libraries
        .iter()
        .filter(|library| library.kind == target.kind)
    {
        for guid in &target.guids {
            let found = match plex.held(library, guid).await {
                Ok(found) => found,
                Err(e) => {
                    rows.push(failed(&e, None));
                    return Err(e);
                }
            };
            for item in found {
                if !held.iter().any(|(known, _)| *known == item) {
                    let library = crate::providers::clip(&library.title, TITLE_SHOWN);
                    held.push((item, format!("{}, in {library}", plex::key_of(guid))));
                }
            }
        }
    }

    if held.is_empty() {
        rows.push((target.clone(), None, Outcome::Absent, None));
        return Ok(0);
    }
    let asked = held.len();
    for (item, said) in held {
        if let Err(e) = plex.refresh(item).await {
            rows.push(failed(&e, Some(item)));
            return Err(e);
        }
        rows.push((target.clone(), Some(item), Outcome::Sent, Some(said)));
    }
    Ok(asked)
}

/// What came of telling some works, written down for the page.
async fn write_down(state: &AppState, app: App, rows: &[Row]) {
    let told: Vec<Told<'_>> = rows
        .iter()
        .map(|(target, arr_id, outcome, detail)| Told {
            app,
            media_id: &target.id,
            title: &target.title,
            client_id: target.client_id,
            arr_id: *arr_id,
            outcome: *outcome,
            reasons: &target.reasons,
            detail: detail.as_deref(),
        })
        .collect();
    if let Err(e) = history::add(&state.db, &told).await {
        tracing::warn!(
            error = format_args!("{e:#}"),
            "could not write down what was told"
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{
        arr::{
            client::tests::{Seen, stand_in},
            plex::tests::{Flaws, Shelf, StandIn, plex as plex_holding, plex_with},
        },
        domain::{Episode, ExternalIds},
        settings::Scope,
        wire::plex::IDENTIFIER,
    };

    const SERIES: &str = "0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e5f";

    /// The queue is the process's own, and these tests fill it with the same
    /// works: they take turns, or one's pass sends what another put there.
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    const FILM: &str = "0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e60";

    #[test]
    fn a_burst_is_told_once_after_its_quiet_and_a_stream_after_a_minute() {
        let t0 = Instant::now();
        let at = |seconds: u64| t0 + Duration::from_secs(seconds);
        let mut waiting = Waiting::default();

        // Six locks on one work over four seconds, a sync among them; one
        // edit of another.
        for (second, reason) in [
            (0, Reason::Lock),
            (1, Reason::Lock),
            (2, Reason::Sync),
            (4, Reason::Lock),
        ] {
            assert!(waiting.add(SERIES, reason, at(second)));
        }
        assert!(waiting.add(FILM, Reason::Edit, at(1)));
        assert_eq!(waiting.len(), 2);

        assert!(
            waiting.take_due(at(5)).is_empty(),
            "nothing before the quiet"
        );
        assert_eq!(waiting.next_due(), Some(at(11)));
        assert_eq!(
            waiting.take_due(at(11)),
            vec![Due::new(FILM, vec![Reason::Edit])]
        );
        // One command for the whole burst, with every reason it had.
        assert_eq!(
            waiting.take_due(at(14)),
            vec![Due::new(SERIES, vec![Reason::Lock, Reason::Sync])]
        );
        assert_eq!(waiting.len(), 0);
        assert_eq!(waiting.next_due(), None);

        // A work that changes every five seconds is told a minute after the
        // first change, however long it goes on.
        for second in (0..=70).step_by(5) {
            waiting.add(SERIES, Reason::Lock, at(second));
            let taken = waiting.take_due(at(second));
            if second < 60 {
                assert!(taken.is_empty(), "at {second} s");
            } else {
                assert_eq!(taken.len(), 1, "at {second} s");
                break;
            }
        }
    }

    #[test]
    fn a_work_put_back_waits_for_the_one_that_did_not_answer() {
        let t0 = Instant::now();
        let at = |seconds: u64| t0 + Duration::from_secs(seconds);
        let mut waiting = Waiting::default();

        // Plex did not answer: the work waits for Plex, and Sonarr, which
        // was told, is not told again.
        assert!(waiting.add_for(SERIES, Reason::Lock, App::Plex, at(0)));
        let due = waiting.take_due(at(10));
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].only, Some(BTreeSet::from([App::Plex])));
        assert!(due[0].is_for(App::Plex));
        assert!(!due[0].is_for(App::Sonarr) && !due[0].is_for(App::Radarr));

        // Neither answered: it waits for both, for every reason it had.
        assert!(waiting.add_for(SERIES, Reason::Lock, App::Plex, at(20)));
        assert!(waiting.add_for(SERIES, Reason::Sync, App::Sonarr, at(21)));
        let due = waiting.take_due(at(31));
        assert_eq!(due[0].reasons, [Reason::Lock, Reason::Sync]);
        assert!(due[0].is_for(App::Plex) && due[0].is_for(App::Sonarr));
        assert!(!due[0].is_for(App::Radarr));

        // A change while it waits is everybody's news again; and a work that
        // waits for everybody is not narrowed by one that did not answer.
        assert!(waiting.add_for(SERIES, Reason::Lock, App::Plex, at(40)));
        assert!(waiting.add(SERIES, Reason::Edit, at(41)));
        assert!(waiting.add_for(SERIES, Reason::Edit, App::Sonarr, at(42)));
        let due = waiting.take_due(at(52));
        assert_eq!(due, [Due::new(SERIES, vec![Reason::Lock, Reason::Edit])]);
        assert!(App::ALL.into_iter().all(|app| due[0].is_for(app)));
    }

    #[test]
    fn a_target_names_its_work_by_the_id_it_opens_with() {
        assert_eq!(work_id(SERIES), Some(SERIES));
        assert_eq!(
            work_id(&format!("{SERIES}#episode:1x2/title")),
            Some(SERIES)
        );
        assert_eq!(work_id("admin"), None);
        assert_eq!(work_id(&format!("{SERIES}tail")), None);
    }

    /// A provider's episode, under a row id of its own as every write gives.
    fn episode(season: i32, number: i32, tvdb: i64) -> Episode {
        let mut episode = crate::db::repo::child::blank_episode(season, number);
        episode.id = crate::db::new_id();
        episode.tvdb_id = Some(tvdb);
        episode.is_manual = false;
        episode
    }

    #[test]
    fn a_refresh_that_moved_nothing_served_is_no_change() {
        let mut before = MediaItem::empty(MediaKind::Series);
        before.id = SERIES.into();
        before.title = "Breaking Bad".into();
        before.popularity = Some(150.2);
        before.episodes = vec![episode(1, 1, 349232)];
        before.refreshed_at = Some("2026-10-01T00:00:00.000Z".into());

        // Fetched again: new row ids, a new date, another popularity.
        let mut after = before.clone();
        after.popularity = Some(171.9);
        after.refreshed_at = Some("2026-10-11T00:00:00.000Z".into());
        after.episodes = vec![episode(1, 1, 349232)];
        assert_ne!(before.episodes[0].id, after.episodes[0].id);
        assert!(!served_differently(&before, &after));

        // An episode retitled is news.
        after.episodes[0].title = "Pilot".into();
        assert!(served_differently(&before, &after));
    }

    /// A provider's picture, under a row id of its own as every write gives.
    fn picture(url: &str, season: Option<i32>) -> crate::domain::Image {
        crate::domain::Image {
            id: crate::db::new_id(),
            season_number: season,
            cover_type: crate::domain::CoverType::Poster,
            url: url.into(),
            language: None,
            sort_order: 0,
            source: Some("tmdb".into()),
            is_manual: false,
        }
    }

    /// The work's own pictures and its first season's, each leading with
    /// the first, as a person chose — under the row ids of this write.
    fn written(mut item: MediaItem) -> MediaItem {
        item.images = vec![
            picture("https://img.example/a.jpg", None),
            picture("https://img.example/b.jpg", None),
        ];
        item.primary_images.poster = Some(item.images[0].id.clone());
        let mut season = crate::db::repo::child::blank_season(1);
        season.images = vec![
            picture("https://img.example/s1.jpg", Some(1)),
            picture("https://img.example/s1b.jpg", Some(1)),
        ];
        season.primary_images.poster = Some(season.images[0].id.clone());
        item.seasons = vec![season];
        item
    }

    #[test]
    fn a_picture_chosen_is_the_same_news_under_a_new_row() {
        let mut work = MediaItem::empty(MediaKind::Series);
        work.id = SERIES.into();
        work.title = "Breaking Bad".into();
        let before = written(work.clone());
        // Fetched again: every picture written under a new row id, the
        // choices following them.
        let after = written(work);
        assert_ne!(before.primary_images.poster, after.primary_images.poster);
        assert_ne!(
            before.seasons[0].primary_images.poster,
            after.seasons[0].primary_images.poster
        );
        assert!(!served_differently(&before, &after));

        // Another picture chosen is news.
        let mut other = after.clone();
        other.primary_images.poster = Some(other.images[1].id.clone());
        assert!(served_differently(&before, &other));
        // A season's too.
        let mut other = after;
        other.seasons[0].primary_images.poster = Some(other.seasons[0].images[1].id.clone());
        assert!(served_differently(&before, &other));
    }

    /// A series and a film held here, a Sonarr that holds the series and a
    /// Radarr that does not hold the film.
    async fn setting_up() -> (AppState, Arc<parking_lot::Mutex<Vec<Seen>>>) {
        let state = crate::api::native::testing::server().await;
        let (at, seen) = stand_in(Arc::new(|request: &Seen| {
            match (request.method.as_str(), request.target.as_str()) {
                ("GET", "/api/v3/series?tvdbId=81189") => (
                    200,
                    r#"[{"id":12,"title":"Breaking Bad","tvdbId":81189}]"#.into(),
                ),
                ("GET", _) => (200, "[]".into()),
                ("POST", "/api/v3/command") => (201, r#"{"id":77}"#.into()),
                _ => (404, String::new()),
            }
        }))
        .await;
        for (key, value) in [
            ("arr.sonarrUrl", at.as_str()),
            ("arr.sonarrKey", "sonarr-key-0001"),
            ("arr.radarrUrl", at.as_str()),
            ("arr.radarrKey", "radarr-key-0001"),
            (SETTING, "true"),
        ] {
            state
                .settings
                .set(Scope::Server, "", key, value, None)
                .await
                .unwrap();
        }

        for (id, kind, title, ids) in [
            (
                SERIES,
                MediaKind::Series,
                "Breaking Bad",
                ExternalIds {
                    tvdb: Some(81189),
                    tmdb: Some(1396),
                    ..Default::default()
                },
            ),
            (
                FILM,
                MediaKind::Movie,
                "The Matrix",
                ExternalIds {
                    tmdb: Some(603),
                    ..Default::default()
                },
            ),
        ] {
            let mut item = MediaItem::empty(kind);
            item.id = id.into();
            item.title = title.into();
            item.slug = crate::domain::make_slug(title, None);
            item.created_at = crate::db::now();
            item.updated_at = crate::db::now();
            item.external_ids = ids;
            crate::db::repo::item::upsert(
                &state.db,
                crate::db::repo::item::ItemWrite {
                    item: &item,
                    replace_children: true,
                },
            )
            .await
            .unwrap();
        }
        (state, seen)
    }

    #[tokio::test]
    async fn the_series_is_found_and_told_and_the_film_said_absent() {
        let _turn = TURN.lock().await;
        let (state, seen) = setting_up().await;

        send(
            &state,
            vec![
                Due::new(SERIES, vec![Reason::Lock, Reason::Sync]),
                Due::new(FILM, vec![Reason::Edit]),
            ],
        )
        .await;

        let asked: Vec<(String, String)> = seen
            .lock()
            .iter()
            .map(|s| (s.method.clone(), s.target.clone()))
            .collect();
        assert!(asked.contains(&("GET".into(), "/api/v3/series?tvdbId=81189".into())));
        assert!(asked.contains(&("GET".into(), "/api/v3/movie?tmdbId=603".into())));
        let commands: Vec<Seen> = seen
            .lock()
            .iter()
            .filter(|s| s.method == "POST")
            .cloned()
            .collect();
        assert_eq!(
            commands.len(),
            1,
            "no command for a film Radarr does not hold"
        );
        let body: Value = serde_json::from_str(&commands[0].body).unwrap();
        assert_eq!(body["name"], "RefreshSeries");
        assert_eq!(body["seriesIds"], serde_json::json!([12]));
        assert_eq!(commands[0].key.as_deref(), Some("sonarr-key-0001"));

        let pushes = history::latest(&state.db, 10).await.unwrap();
        let sonarr = pushes.iter().find(|p| p.app == App::Sonarr).unwrap();
        assert_eq!(sonarr.outcome, Outcome::Sent);
        assert_eq!(sonarr.arr_id, Some(12));
        assert_eq!(sonarr.detail.as_deref(), Some("command 77"));
        assert_eq!(sonarr.reasons, ["lock", "sync"]);
        let radarr = pushes.iter().find(|p| p.app == App::Radarr).unwrap();
        assert_eq!(radarr.outcome, Outcome::Absent);
        assert_eq!(radarr.client_id, Some(603));

        // Switched off: nobody is asked anything.
        state
            .settings
            .set(Scope::Server, "", SETTING, "false", None)
            .await
            .unwrap();
        let before = seen.lock().len();
        send(&state, vec![Due::new(SERIES, vec![Reason::Lock])]).await;
        assert_eq!(seen.lock().len(), before);
    }

    /// A film entered by hand that TMDB does not name is looked for in
    /// Radarr under the number it is served under there, rather than said to
    /// have no id Radarr could know it by.
    #[tokio::test]
    async fn a_film_entered_by_hand_is_looked_for_under_the_number_it_is_handed() {
        let _turn = TURN.lock().await;
        let (state, seen) = setting_up().await;
        let mut film = MediaItem::empty(MediaKind::Movie);
        film.title = "Sans Source".into();
        film.slug = "sans-source".into();
        film.is_manual = true;
        crate::db::repo::item::upsert(
            &state.db,
            crate::db::repo::item::ItemWrite {
                item: &film,
                replace_children: true,
            },
        )
        .await
        .unwrap();
        let handed = crate::service::ids::own(&film.id);

        send(&state, vec![Due::new(film.id.clone(), vec![Reason::Edit])]).await;

        let looked_for = format!("/api/v3/movie?tmdbId={handed}");
        assert!(
            seen.lock()
                .iter()
                .any(|s| s.method == "GET" && s.target == looked_for),
            "Radarr was not asked for {looked_for}"
        );
        let pushes = history::latest(&state.db, 10).await.unwrap();
        let radarr = pushes.iter().find(|p| p.app == App::Radarr).unwrap();
        assert_eq!(radarr.client_id, Some(handed));
        assert_eq!(radarr.outcome, Outcome::Absent);
    }

    const SECOND: &str = "0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e61";
    const THIRD: &str = "0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e62";

    /// A series held here, by the id it is served under.
    async fn series(state: &AppState, id: &str, title: &str, tvdb: i64) {
        let mut item = MediaItem::empty(MediaKind::Series);
        item.id = id.into();
        item.title = title.into();
        item.slug = crate::domain::make_slug(title, None);
        item.created_at = crate::db::now();
        item.updated_at = crate::db::now();
        item.external_ids = ExternalIds {
            tvdb: Some(tvdb),
            ..Default::default()
        };
        crate::db::repo::item::upsert(
            &state.db,
            crate::db::repo::item::ItemWrite {
                item: &item,
                replace_children: true,
            },
        )
        .await
        .unwrap();
    }

    /// Counts what this module logs as a warning on the thread that set it up,
    /// while it lives: what a test says "once" with.
    struct Warnings {
        count: Arc<std::sync::atomic::AtomicUsize>,
        _kept: tracing::subscriber::DefaultGuard,
    }

    struct CountWarnings(Arc<std::sync::atomic::AtomicUsize>);

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for CountWarnings {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            let at = event.metadata();
            if *at.level() == tracing::Level::WARN && at.target().ends_with("arr::push") {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        }
    }

    impl Warnings {
        fn counted() -> Self {
            use tracing_subscriber::layer::SubscriberExt as _;

            let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let subscriber = tracing_subscriber::registry().with(CountWarnings(Arc::clone(&count)));
            Self {
                count,
                _kept: tracing::subscriber::set_default(subscriber),
            }
        }

        fn so_far(&self) -> usize {
            self.count.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    /// The reasons a work waits in the queue for, if it waits there.
    fn waits_for(id: &str) -> Option<Vec<Reason>> {
        QUEUE
            .waiting
            .lock()
            .works
            .get(id)
            .map(|pending| pending.reasons.iter().copied().collect())
    }

    /// Whom a work waits in the queue for, if it waits there: `None` within
    /// is everybody connected.
    fn waits_only_for(id: &str) -> Option<Option<Vec<App>>> {
        QUEUE.waiting.lock().works.get(id).map(|pending| {
            pending
                .only
                .as_ref()
                .map(|only| only.iter().copied().collect())
        })
    }

    /// These works taken out of the queue as a pass takes them once their
    /// quiet is over, without waiting for it.
    fn taken(ids: &[&str]) -> Vec<Due> {
        let mut waiting = QUEUE.waiting.lock();
        ids.iter()
            .filter_map(|id| {
                let pending = waiting.works.remove(*id)?;
                Some(Due {
                    id: (*id).to_string(),
                    reasons: pending.reasons.into_iter().collect(),
                    only: pending.only,
                })
            })
            .collect()
    }

    /// What the queue of this process keeps is every test's: each one leaves
    /// its own works out of it.
    fn forget(ids: &[&str]) {
        QUEUE
            .waiting
            .lock()
            .works
            .retain(|id, _| !ids.contains(&id.as_str()));
    }

    #[tokio::test]
    async fn a_sonarr_nobody_answers_is_asked_once_and_the_rest_wait_for_the_next_pass() {
        let _turn = TURN.lock().await;
        let (state, _) = setting_up().await;
        // An address nothing listens at: a port that was free a moment ago.
        let closed = {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        state
            .settings
            .set(Scope::Server, "", "arr.sonarrUrl", &closed, None)
            .await
            .unwrap();
        series(&state, SECOND, "Better Call Saul", 273_181).await;
        series(&state, THIRD, "Dark", 334_551).await;

        let warnings = Warnings::counted();
        send(
            &state,
            vec![
                Due::new(SERIES, vec![Reason::Lock]),
                Due::new(SECOND, vec![Reason::Edit]),
                Due::new(THIRD, vec![Reason::Lock, Reason::Sync]),
            ],
        )
        .await;

        // The first to find out is written down as failed; the others were
        // never looked for, and are not.
        let pushes = history::latest(&state.db, 10).await.unwrap();
        assert_eq!(pushes.len(), 1, "{pushes:?}");
        assert_eq!(pushes[0].outcome, Outcome::Failed);
        assert_eq!(pushes[0].media_id.as_deref(), Some(SERIES));
        assert!(
            pushes[0]
                .detail
                .as_deref()
                .is_some_and(|why| why.contains("could not connect")),
            "{pushes:?}"
        );
        // They wait for the next pass, for what they were told of — and for
        // Sonarr alone.
        assert_eq!(waits_for(SERIES), None, "the failed one is not put back");
        assert_eq!(waits_for(SECOND), Some(vec![Reason::Edit]));
        assert_eq!(waits_for(THIRD), Some(vec![Reason::Lock, Reason::Sync]));
        assert_eq!(waits_only_for(SECOND), Some(Some(vec![App::Sonarr])));
        // One line in the log, not one for each work.
        assert_eq!(warnings.so_far(), 1);

        forget(&[SERIES, SECOND, THIRD]);
    }

    #[tokio::test]
    async fn a_sonarr_that_answers_no_is_asked_for_each_work_and_none_is_put_back() {
        let _turn = TURN.lock().await;
        let (state, _) = setting_up().await;
        let (refusing, asked) = stand_in(Arc::new(|_: &Seen| (401, String::new()))).await;
        state
            .settings
            .set(Scope::Server, "", "arr.sonarrUrl", &refusing, None)
            .await
            .unwrap();
        series(&state, SECOND, "Better Call Saul", 273_181).await;

        let warnings = Warnings::counted();
        send(
            &state,
            vec![
                Due::new(SERIES, vec![Reason::Lock]),
                Due::new(SECOND, vec![Reason::Edit]),
            ],
        )
        .await;

        // An address that answers refused the key, whichever work asks: each
        // is looked for and written down, and waiting would change nothing.
        assert_eq!(asked.lock().len(), 2);
        let pushes = history::latest(&state.db, 10).await.unwrap();
        assert_eq!(pushes.len(), 2);
        assert!(pushes.iter().all(|push| push.outcome == Outcome::Failed));
        assert_eq!(waits_for(SERIES), None);
        assert_eq!(waits_for(SECOND), None);
        assert_eq!(warnings.so_far(), 2);

        forget(&[SERIES, SECOND]);
    }
    // ── Plex ────────────────────────────────────────────────────────────────

    /// The token of the Plex of these tests: nothing else here reads alike.
    const TOKEN: &str = "plex-token-0001-ZqXvB7";

    /// Point the connection to Plex at an address, with a token.
    async fn connect_plex(state: &AppState, at: &str, token: &str) {
        for (key, value) in [("arr.plexUrl", at), ("arr.plexToken", token)] {
            state
                .settings
                .set(Scope::Server, "", key, value, None)
                .await
                .unwrap();
        }
    }

    /// A Plex holding these libraries, connected.
    async fn with_plex(state: &AppState, shelves: Vec<Shelf>) -> StandIn {
        let plex = plex_holding(TOKEN, shelves).await;
        connect_plex(state, &plex.at, TOKEN).await;
        plex
    }

    /// What was written down of Plex, the newest first.
    async fn told_to_plex(state: &AppState) -> Vec<history::Push> {
        history::latest(&state.db, 50)
            .await
            .unwrap()
            .into_iter()
            .filter(|push| push.app == App::Plex)
            .collect()
    }

    /// Every line this thread logs while it lives, each with its fields:
    /// what a test reads to say that the token is in none of them.
    struct Lines {
        said: Arc<parking_lot::Mutex<Vec<String>>>,
        _kept: tracing::subscriber::DefaultGuard,
    }

    struct KeepLines(Arc<parking_lot::Mutex<Vec<String>>>);

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for KeepLines {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            struct Text(String);
            impl tracing::field::Visit for Text {
                fn record_debug(
                    &mut self,
                    field: &tracing::field::Field,
                    value: &dyn std::fmt::Debug,
                ) {
                    use std::fmt::Write as _;
                    let _ = write!(self.0, " {}={value:?}", field.name());
                }
            }
            let at = event.metadata();
            let mut text = Text(format!("{} {}", at.level(), at.target()));
            event.record(&mut text);
            self.0.lock().push(text.0);
        }
    }

    impl Lines {
        fn kept() -> Self {
            use tracing_subscriber::layer::SubscriberExt as _;

            let said = Arc::new(parking_lot::Mutex::new(Vec::new()));
            let subscriber = tracing_subscriber::registry().with(KeepLines(Arc::clone(&said)));
            Self {
                said,
                _kept: tracing::subscriber::set_default(subscriber),
            }
        }

        fn all(&self) -> Vec<String> {
            self.said.lock().clone()
        }
    }

    /// A test's body, given two minutes and no more: one that would never
    /// end fails, and gives its turn back to the others.
    async fn bounded<T>(body: impl Future<Output = T>) -> T {
        tokio::time::timeout(Duration::from_secs(120), body)
            .await
            .expect("the test did not end in two minutes")
    }

    #[tokio::test]
    async fn plex_is_asked_to_refresh_a_series_and_a_film_after_an_edit() {
        let _turn = TURN.lock().await;
        bounded(async {
            let (state, seen) = setting_up().await;
            let plex = with_plex(
                &state,
                vec![
                    Shelf::ours(
                        1,
                        "movie",
                        "Films",
                        &[(501, "movie-tmdb-603"), (502, "movie-tmdb-604")],
                    ),
                    Shelf::ours(
                        2,
                        "show",
                        "Séries",
                        &[(1204, "show-tvdb-81189"), (1377, "show-tvdb-273181")],
                    ),
                    // A library on Plex's own agent, which would answer were it
                    // asked: it is not.
                    Shelf {
                        key: 3,
                        kind: "show",
                        title: "Plex's own",
                        agent: "tv.plex.agents.series",
                        items: vec![(9001, format!("{IDENTIFIER}://show/show-tvdb-81189"))],
                    },
                ],
            )
            .await;

            // An edit of the series and a lock on the film, as the trail hears
            // of them.
            heard(&state, Action::ItemUpdated, Some(SERIES));
            heard(
                &state,
                Action::OverrideSet,
                Some(&format!("{FILM}#item/title")),
            );
            let due = taken(&[SERIES, FILM]);
            assert_eq!(
                due,
                [
                    Due::new(SERIES, vec![Reason::Edit]),
                    Due::new(FILM, vec![Reason::Lock]),
                ]
            );
            send(&state, due).await;

            // One refresh each, of the item Plex files the work under, and of
            // no other; only the libraries on this server's agent were read.
            assert_eq!(plex.refreshed(), [1204, 501]);
            assert_eq!(plex.searched(), [1, 2]);
            assert!(plex.strayed().is_empty(), "{:?}", plex.strayed());
            // The token is a header's on every call, and in no address; Sonarr's
            // key is not sent to Plex, nor Plex's token to Sonarr.
            {
                let asked = plex.asked();
                assert!(asked.iter().all(|s| s.token.as_deref() == Some(TOKEN)));
                assert!(asked.iter().all(|s| s.key.is_none()));
                assert!(asked.iter().all(|s| !s.target.contains(TOKEN)));
                assert!(
                    asked
                        .iter()
                        .filter(|s| s.method == "PUT")
                        .all(|s| s.body.is_empty())
                );
            }
            assert!(seen.lock().iter().all(|s| s.token.is_none()));

            let pushes = told_to_plex(&state).await;
            assert_eq!(pushes.len(), 2, "{pushes:?}");
            let series = pushes
                .iter()
                .find(|p| p.media_id.as_deref() == Some(SERIES))
                .unwrap();
            assert_eq!(series.outcome, Outcome::Sent);
            assert_eq!(series.arr_id, Some(1204));
            assert_eq!(series.client_id, None);
            assert_eq!(series.detail.as_deref(), Some("show-tvdb-81189, in Séries"));
            assert_eq!(series.reasons, ["edit"]);
            let film = pushes
                .iter()
                .find(|p| p.media_id.as_deref() == Some(FILM))
                .unwrap();
            assert_eq!(film.outcome, Outcome::Sent);
            assert_eq!(film.arr_id, Some(501));
            assert_eq!(film.detail.as_deref(), Some("movie-tmdb-603, in Films"));
            assert_eq!(film.reasons, ["lock"]);

            // Sonarr was told as it is without Plex: one command.
            assert_eq!(seen.lock().iter().filter(|s| s.method == "POST").count(), 1);

            // Switched off: Plex is asked nothing.
            state
                .settings
                .set(Scope::Server, "", SETTING, "false", None)
                .await
                .unwrap();
            let before = plex.asked().len();
            heard(&state, Action::ItemUpdated, Some(SERIES));
            assert_eq!(waits_for(SERIES), None);
            send(&state, vec![Due::new(SERIES, vec![Reason::Edit])]).await;
            assert_eq!(plex.asked().len(), before);
        })
        .await;
    }

    #[tokio::test]
    async fn plex_is_asked_under_every_key_it_may_hold_a_work_by_and_in_every_library() {
        let _turn = TURN.lock().await;
        bounded(async {
            let (state, _) = setting_up().await;
            // The series was matched while TMDB alone knew it, and is held again
            // in a second library, under the key of today.
            let plex = with_plex(
                &state,
                vec![
                    Shelf::ours(2, "show", "Séries", &[(1204, "show-tmdb-1396")]),
                    Shelf::ours(4, "show", "Anime", &[(1410, "show-tvdb-81189")]),
                    Shelf::ours(1, "movie", "Films", &[(501, "movie-tmdb-1396")]),
                ],
            )
            .await;

            send(&state, vec![Due::new(SERIES, vec![Reason::Sync])]).await;

            // Both items, once each; the film that shares a number is another
            // work, in a library of another kind, which is not read for a series.
            assert_eq!(plex.refreshed(), [1204, 1410]);
            assert_eq!(plex.searched(), [2, 4]);
            let pushes = told_to_plex(&state).await;
            assert_eq!(pushes.len(), 2, "{pushes:?}");
            assert!(pushes.iter().all(|p| p.outcome == Outcome::Sent));
            let said: BTreeSet<&str> = pushes.iter().filter_map(|p| p.detail.as_deref()).collect();
            assert_eq!(
                said,
                BTreeSet::from(["show-tmdb-1396, in Séries", "show-tvdb-81189, in Anime"])
            );
            assert!(plex.strayed().is_empty(), "{:?}", plex.strayed());
        })
        .await;
    }

    #[tokio::test]
    async fn a_work_plex_does_not_hold_is_asked_nothing_and_is_no_error() {
        let _turn = TURN.lock().await;
        bounded(async {
            let (state, _) = setting_up().await;
            let plex = with_plex(
                &state,
                vec![
                    Shelf::ours(1, "movie", "Films", &[(502, "movie-tmdb-604")]),
                    Shelf::ours(2, "show", "Séries", &[(1377, "show-tvdb-273181")]),
                ],
            )
            .await;

            let warnings = Warnings::counted();
            send(
                &state,
                vec![
                    Due::new(SERIES, vec![Reason::Edit]),
                    Due::new(FILM, vec![Reason::Edit]),
                ],
            )
            .await;

            assert!(plex.refreshed().is_empty(), "nothing is asked to refresh");
            assert!(plex.asked().iter().all(|s| s.method == "GET"));
            assert!(plex.strayed().is_empty(), "{:?}", plex.strayed());
            let pushes = told_to_plex(&state).await;
            assert_eq!(pushes.len(), 2, "{pushes:?}");
            assert!(pushes.iter().all(|p| p.outcome == Outcome::Absent));
            assert!(
                pushes
                    .iter()
                    .all(|p| p.arr_id.is_none() && p.detail.is_none())
            );
            assert_eq!(
                warnings.so_far(),
                0,
                "a work Plex does not hold is no error"
            );
            assert_eq!(waits_for(SERIES), None);
            assert_eq!(waits_for(FILM), None);

            // A Plex none of whose libraries is on this server's agent: none is
            // read, though one holds what would answer, and the row says why.
            let other = with_plex(
                &state,
                vec![Shelf {
                    key: 3,
                    kind: "show",
                    title: "Plex's own",
                    agent: "tv.plex.agents.series",
                    items: vec![(9001, format!("{IDENTIFIER}://show/show-tvdb-81189"))],
                }],
            )
            .await;
            send(&state, vec![Due::new(SERIES, vec![Reason::Edit])]).await;
            assert!(other.searched().is_empty());
            assert!(other.refreshed().is_empty());
            assert!(other.strayed().is_empty(), "{:?}", other.strayed());
            let newest = told_to_plex(&state).await.remove(0);
            assert_eq!(newest.outcome, Outcome::Absent);
            assert_eq!(newest.detail.as_deref(), Some(NO_LIBRARY));
            assert_eq!(warnings.so_far(), 0);
        })
        .await;
    }

    #[tokio::test]
    async fn a_merge_is_told_to_plex_under_the_keys_each_work_was_matched_by() {
        let _turn = TURN.lock().await;
        bounded(async {
            let (state, _) = setting_up().await;
            series(&state, SECOND, "Better Call Saul", 273_181).await;
            // Plex matched the series by TheTVDB's id, and the record merged
            // into it by its catalogue id, while nothing else named it.
            let by_hand = format!("show-id-{SECOND}");
            let plex = with_plex(
                &state,
                vec![Shelf::ours(
                    2,
                    "show",
                    "Séries",
                    &[(1204, "show-tvdb-81189"), (1388, by_hand.as_str())],
                )],
            )
            .await;

            let survivor = service::load(&state, SERIES).await.unwrap().unwrap();
            let mut gone = service::load(&state, SECOND).await.unwrap().unwrap();
            // An id the two share is the survivor's to be asked under.
            gone.external_ids.tmdb = survivor.external_ids.tmdb;

            let targets = merged_targets(&[&survivor, &gone]);
            assert_eq!(
                targets[1].guids,
                [
                    format!("{IDENTIFIER}://show/show-tvdb-273181"),
                    format!("{IDENTIFIER}://show/{by_hand}"),
                ]
            );
            tell_merged(&state, targets).await;

            // Each item once, in the order of the works, and a row each.
            assert_eq!(plex.refreshed(), [1204, 1388]);
            assert!(plex.strayed().is_empty(), "{:?}", plex.strayed());
            let pushes = told_to_plex(&state).await;
            assert_eq!(pushes.len(), 2, "{pushes:?}");
            assert!(pushes.iter().all(|p| p.outcome == Outcome::Sent));
            assert!(pushes.iter().all(|p| p.reasons == ["merge"]));
            let item_of = |id: &str| {
                pushes
                    .iter()
                    .find(|p| p.media_id.as_deref() == Some(id))
                    .and_then(|p| p.arr_id)
            };
            assert_eq!(item_of(SERIES), Some(1204));
            assert_eq!(item_of(SECOND), Some(1388));
            // Told once: neither waits for a next pass.
            assert_eq!(waits_for(SERIES), None);
            assert_eq!(waits_for(SECOND), None);

            // Switched off, a merge asks Plex nothing.
            state
                .settings
                .set(Scope::Server, "", SETTING, "false", None)
                .await
                .unwrap();
            let before = plex.asked().len();
            merged(&state, &[&survivor, &gone]);
            assert_eq!(plex.asked().len(), before);
        })
        .await;
    }

    #[tokio::test]
    async fn the_token_is_in_no_line_of_the_log_and_in_no_row() {
        let _turn = TURN.lock().await;
        bounded(async {
            let (state, _) = setting_up().await;
            series(&state, SECOND, "Better Call Saul", 273_181).await;
            let shelves = || {
                vec![Shelf::ours(
                    2,
                    "show",
                    "Séries",
                    &[(1204, "show-tvdb-81189"), (1377, "show-tvdb-273181")],
                )]
            };
            let both = || {
                vec![
                    Due::new(SERIES, vec![Reason::Lock]),
                    Due::new(SECOND, vec![Reason::Edit]),
                ]
            };
            let lines = Lines::kept();

            // A Plex that fails every refresh, and repeats the token it was sent
            // in what it answers: each work is asked, and written down as failed
            // with the token struck out.
            let failing = plex_with(
                TOKEN,
                shelves(),
                Flaws {
                    repeats_the_token: true,
                    ..Flaws::default()
                },
            )
            .await;
            connect_plex(&state, &failing.at, TOKEN).await;
            send(&state, both()).await;
            assert_eq!(failing.refreshed(), [1204, 1377]);
            let pushes = told_to_plex(&state).await;
            assert_eq!(pushes.len(), 2, "{pushes:?}");
            for push in &pushes {
                assert_eq!(push.outcome, Outcome::Failed);
                assert!(
                    push.arr_id.is_some(),
                    "the item that would not refresh is named"
                );
                let why = push.detail.as_deref().unwrap_or_default();
                assert!(why.contains("X-Plex-Token=***"), "{why}");
            }
            assert_eq!(waits_for(SERIES), None, "an answer is not waited on");
            assert_eq!(waits_for(SECOND), None);

            // One that refuses it, one that is down, and one that takes it.
            let refusing = plex_holding("the-token-plex-wants", shelves()).await;
            connect_plex(&state, &refusing.at, TOKEN).await;
            send(&state, both()).await;
            let closed = {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                format!("http://{}", listener.local_addr().unwrap())
            };
            connect_plex(&state, &closed, TOKEN).await;
            send(&state, both()).await;
            forget(&[SERIES, SECOND]);
            let taking = with_plex(&state, shelves()).await;
            send(&state, both()).await;
            assert_eq!(taking.refreshed(), [1204, 1377]);

            // Sent as a header each time, in no address — and said nowhere.
            for plex in [&failing, &refusing, &taking] {
                let asked = plex.asked();
                assert!(!asked.is_empty());
                assert!(asked.iter().all(|s| s.token.as_deref() == Some(TOKEN)));
                assert!(asked.iter().all(|s| !s.target.contains(TOKEN)));
                assert!(plex.strayed().is_empty(), "{:?}", plex.strayed());
            }
            let said = lines.all();
            assert!(
                said.iter().any(|line| line.starts_with("WARN")),
                "the failures were logged: {said:?}"
            );
            assert!(
                said.iter().all(|line| !line.contains(TOKEN)),
                "the token is in a line of the log: {said:?}"
            );
            let rows =
                serde_json::to_string(&history::latest(&state.db, 50).await.unwrap()).unwrap();
            assert!(!rows.contains(TOKEN), "{rows}");
        })
        .await;
    }

    #[tokio::test]
    async fn a_plex_that_refuses_the_token_is_written_down_for_each_work_and_none_waits() {
        let _turn = TURN.lock().await;
        bounded(async {
            let (state, _) = setting_up().await;
            series(&state, SECOND, "Better Call Saul", 273_181).await;
            let refusing = plex_holding(
                "the-token-plex-wants",
                vec![Shelf::ours(
                    2,
                    "show",
                    "Séries",
                    &[(1204, "show-tvdb-81189")],
                )],
            )
            .await;
            connect_plex(&state, &refusing.at, TOKEN).await;

            let warnings = Warnings::counted();
            send(
                &state,
                vec![
                    Due::new(SERIES, vec![Reason::Lock]),
                    Due::new(SECOND, vec![Reason::Edit]),
                ],
            )
            .await;

            // Asked once for its libraries, it said no: each work is written
            // down as failed, and waiting would change nothing.
            assert_eq!(refusing.asked().len(), 1);
            assert_eq!(refusing.asked()[0].target, "/library/sections");
            assert!(refusing.refreshed().is_empty());
            let pushes = told_to_plex(&state).await;
            assert_eq!(pushes.len(), 2, "{pushes:?}");
            for push in &pushes {
                assert_eq!(push.outcome, Outcome::Failed);
                assert_eq!(push.detail.as_deref(), Some("Plex refused the token"));
            }
            assert_eq!(waits_for(SERIES), None);
            assert_eq!(waits_for(SECOND), None);
            assert_eq!(warnings.so_far(), 1);
            assert!(refusing.strayed().is_empty(), "{:?}", refusing.strayed());
        })
        .await;
    }

    #[tokio::test]
    async fn a_plex_nobody_answers_is_asked_once_and_the_rest_wait_for_it_alone() {
        let _turn = TURN.lock().await;
        bounded(async {
            let (state, seen) = setting_up().await;
            series(&state, SECOND, "Better Call Saul", 273_181).await;
            series(&state, THIRD, "Dark", 334_551).await;
            // An address nothing listens at: a port that was free a moment ago.
            let closed = {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                format!("http://{}", listener.local_addr().unwrap())
            };
            connect_plex(&state, &closed, TOKEN).await;

            let warnings = Warnings::counted();
            send(
                &state,
                vec![
                    Due::new(SERIES, vec![Reason::Lock]),
                    Due::new(SECOND, vec![Reason::Edit]),
                    Due::new(THIRD, vec![Reason::Lock, Reason::Sync]),
                ],
            )
            .await;

            // The first to find out is written down as failed, as a work Sonarr
            // could not be told of is; the others wait — for Plex alone, Sonarr
            // having been told of all three.
            let pushes = told_to_plex(&state).await;
            assert_eq!(pushes.len(), 1, "{pushes:?}");
            assert_eq!(pushes[0].outcome, Outcome::Failed);
            assert_eq!(pushes[0].media_id.as_deref(), Some(SERIES));
            assert!(
                pushes[0]
                    .detail
                    .as_deref()
                    .is_some_and(|why| why.contains("could not connect")),
                "{pushes:?}"
            );
            assert_eq!(waits_for(SERIES), None, "the failed one is not put back");
            assert_eq!(waits_for(SECOND), Some(vec![Reason::Edit]));
            assert_eq!(waits_for(THIRD), Some(vec![Reason::Lock, Reason::Sync]));
            assert_eq!(waits_only_for(SECOND), Some(Some(vec![App::Plex])));
            assert_eq!(waits_only_for(THIRD), Some(Some(vec![App::Plex])));
            // One line in the log, not one for each work.
            assert_eq!(warnings.so_far(), 1);
            let told_sonarr = seen.lock().len();
            assert_eq!(
                seen.lock().iter().filter(|s| s.method == "POST").count(),
                1,
                "the edit reached Sonarr whatever became of Plex"
            );

            // The next pass asks Plex again, and Sonarr nothing.
            send(&state, taken(&[SECOND, THIRD])).await;
            assert_eq!(seen.lock().len(), told_sonarr, "Sonarr is not told twice");
            assert_eq!(told_to_plex(&state).await.len(), 2);
            assert_eq!(waits_for(SECOND), None);
            assert_eq!(waits_only_for(THIRD), Some(Some(vec![App::Plex])));

            // Plex is back: what waited for it is refreshed there.
            let plex = with_plex(
                &state,
                vec![Shelf::ours(
                    2,
                    "show",
                    "Séries",
                    &[(1500, "show-tvdb-334551")],
                )],
            )
            .await;
            send(&state, taken(&[THIRD])).await;
            assert_eq!(plex.refreshed(), [1500]);
            assert_eq!(seen.lock().len(), told_sonarr);
            let newest = told_to_plex(&state).await.remove(0);
            assert_eq!(newest.outcome, Outcome::Sent);
            assert_eq!(newest.reasons, ["lock", "sync"]);
            assert_eq!(waits_for(THIRD), None);
            assert!(plex.strayed().is_empty(), "{:?}", plex.strayed());

            forget(&[SERIES, SECOND, THIRD]);
        })
        .await;
    }

    #[tokio::test]
    async fn a_refresh_that_changed_a_work_is_offered_with_plex_alone_connected() {
        let _turn = TURN.lock().await;
        bounded(async {
            let state = crate::api::native::testing::server().await;
            state
                .settings
                .set(Scope::Server, "", SETTING, "true", None)
                .await
                .unwrap();
            const FOURTH: &str = "0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e63";
            let mut before = MediaItem::empty(MediaKind::Series);
            before.id = FOURTH.into();
            before.title = "Severance".into();
            let mut after = before.clone();
            after.title = "Severance (2022)".into();

            // Nobody connected: the two copies are not even compared.
            refreshed(&state, &before, &after);
            assert_eq!(waits_for(FOURTH), None);

            connect_plex(&state, "http://plex:32400", TOKEN).await;
            refreshed(&state, &before, &before.clone());
            assert_eq!(waits_for(FOURTH), None, "a refresh that changed nothing");
            refreshed(&state, &before, &after);
            assert_eq!(waits_for(FOURTH), Some(vec![Reason::Refresh]));
            assert_eq!(waits_only_for(FOURTH), Some(None));

            forget(&[FOURTH]);
        })
        .await;
    }
}
