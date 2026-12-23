//! The refresh scheduler.
//!
//! Any entry carrying at least one external id is refetched on a schedule that
//! follows its status: a running series changes weekly, an ended one never. The
//! refresh replaces provider snapshots and provider-sourced children. It does
//! not touch `media_override`, which is what makes a manual edit permanent.
//!
//! Whatever the schedule says, a work's copy of TMDB's answer is six months
//! old at the most: TMDB's terms of use allow no longer. A work refreshed
//! longer ago than that is given a light refresh by the sweep, after the
//! works that are due — TMDB asked again alone, as a sync asks it, the other
//! sources keeping what they last gave.

use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

use anyhow::Result;
use futures::{FutureExt as _, future::BoxFuture};

use crate::{
    db::{
        repo::{self, job},
        to_rfc3339,
    },
    domain::{MediaItem, MediaKind},
    service::series,
    state::AppState,
    telemetry::trace::of_run,
};

/// Refetch one entry from its provider.
///
/// Returns the refreshed entry, or `None` if there was nothing to refresh from.
///
/// Handed back on the heap, made in this function's own frame, which is gone
/// before the refresh is polled: inline, the whole of it — every provider's
/// state machine — was built in the frame of whoever awaited it, and again in
/// each wrapper around it (`unhurried`, `without_panicking`). A sweep's
/// refresh of a series overflowed the two megabytes of a debug build's tokio
/// worker that way, a minute after a start on a catalogue with works due;
/// see [`crate::providers::noting`] for the same on the Plex match path.
pub fn refresh_one<'a>(
    state: &'a AppState,
    item: &'a MediaItem,
) -> BoxFuture<'a, Result<Option<MediaItem>>> {
    async move {
        let ids = &item.external_ids;

        if ids.is_empty() {
            tracing::debug!(id = %item.id, "nothing to refresh: no external ids");
            return Ok(None);
        }

        let refreshed = match item.kind {
            MediaKind::Series => refresh_series(state, item).await?,
            MediaKind::Movie => refresh_movie(state, item).await?,
        };

        // Served differently since: told to the operator's Sonarr or Radarr,
        // when that is asked for — and when it was written, not previewed.
        if let Some(fresh) = &refreshed
            && !crate::service::is_previewing()
        {
            crate::arr::push::refreshed(state, item, fresh);
        }

        Ok(refreshed)
    }
    .boxed()
}

/// What a refresh of `item` would write over, without writing anything: its
/// sources are asked as a refresh asks them, and what they say is merged and
/// set beside the work as stored. The values a lock holds are left out — no
/// refresh reaches them — and nothing is told: not the work's journal, not
/// its orders, not Sonarr or Radarr. `None` when there is nothing to refresh
/// it from.
pub async fn preview(
    state: &AppState,
    item: &MediaItem,
) -> Result<Option<Vec<crate::db::repo::change::NewChange>>> {
    let (refreshed, found) = crate::service::previewing(refresh_one(state, item)).await;
    Ok(refreshed?.map(|_| found))
}

/// Boxed where it is made, as [`refresh_one`] is, and so is each way it
/// takes: awaited inline, each was built again in the frame of the future
/// that chose it, and with [`refresh_one`] alone boxed a sweep still took
/// half of a debug build's stack.
fn refresh_series<'a>(
    state: &'a AppState,
    item: &'a MediaItem,
) -> BoxFuture<'a, Result<Option<MediaItem>>> {
    let ids = &item.external_ids;

    // A Fan-Kai has one source. It carries no TheTVDB or TMDB id for the
    // others to be asked by, and one given by hand would have them answer for
    // the anime it was cut from.
    if let Some(fankai_id) = ids.fankai {
        return crate::service::gather::fankai_series(state, fankai_id).boxed();
    }

    async move {
        // Both ids are already known here, so every provider is asked at once
        // rather than one resolving the other first.
        if (ids.tmdb.is_some() || ids.tvdb.is_some())
            && let Some(refreshed) = force_series(state, ids.tmdb, ids.tvdb).await?
        {
            return Ok(Some(refreshed));
        }

        // Fetched again, not looked up: the copy held is no refresh. Through
        // the lookup Sonarr's requests take, it came back — fresh as it was,
        // or kept because nobody answered — and a refresh nobody answered was
        // reported as one from a provider.
        if let Some(tvdb_id) = ids.tvdb {
            return series::refetch_by_tvdb_id(state, tvdb_id).await;
        }

        Ok(None)
    }
    .boxed()
}

/// Refetch from every provider, bypassing the local-first ladder. Boxed here,
/// for [`refresh_series`]'s sake.
fn force_series(
    state: &AppState,
    tmdb_id: Option<i64>,
    tvdb_id: Option<i64>,
) -> BoxFuture<'_, Result<Option<MediaItem>>> {
    crate::service::gather::series(state, tmdb_id, tvdb_id).boxed()
}

/// Boxed where it is made, as [`refresh_series`] is.
fn refresh_movie<'a>(
    state: &'a AppState,
    item: &'a MediaItem,
) -> BoxFuture<'a, Result<Option<MediaItem>>> {
    async move {
        let ids = &item.external_ids;

        if ids.tmdb.is_none() && ids.imdb.is_none() {
            return Ok(None);
        }

        let refreshed = crate::service::gather::movie(state, ids.tmdb, ids.imdb.as_deref()).await?;
        // Its collection with it, when the one kept is due.
        if let Some(film) = &refreshed {
            crate::service::collection::keep_for(state, film).await;
        }
        Ok(refreshed)
    }
    .boxed()
}

/// Writes down what a run did to each work, in the order it took them: the
/// detail the history opens under a run's one-line summary. Without a run —
/// one whose row could not be opened — nothing is written, and the work goes
/// on regardless.
pub struct Recorder {
    run: Option<String>,
    position: std::sync::atomic::AtomicI64,
}

impl Recorder {
    pub fn for_run(run: Option<&str>) -> Self {
        Self {
            run: run.map(str::to_string),
            position: std::sync::atomic::AtomicI64::new(0),
        }
    }

    /// One work's outcome, with the work as it was read when it could be.
    /// Losing the note must not stop the work: it is logged, not raised.
    pub async fn note(
        &self,
        db: &crate::db::Db,
        id: &str,
        work: Option<&MediaItem>,
        outcome: job::Outcome,
        note: &str,
    ) {
        let Some(run) = &self.run else { return };
        let position = self
            .position
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let touched = job::Touched {
            id,
            title: work.map(|w| w.title.as_str()),
            kind: work.map(|w| w.kind),
        };
        if let Err(e) = job::add_entry(db, run, position, touched, outcome, Some(note)).await {
            tracing::debug!(%id, error = %e, "could not write down what the run did to a work");
        }
    }

    /// Say how far the run has got, for whoever follows it.
    pub async fn progress(&self, db: &crate::db::Db, detail: &str) {
        let Some(run) = &self.run else { return };
        if let Err(e) = job::progress(db, run, detail).await {
            tracing::debug!(error = %e, "could not say how far the run got");
        }
    }
}

/// Held by whatever is refreshing works in bulk — a sweep, the schedule's or
/// one asked for by hand, or a refresh of everything — so that two never run
/// at once and ask the providers the same thing twice.
static SWEEPING: LazyLock<Arc<tokio::sync::Mutex<()>>> =
    LazyLock::new(|| Arc::new(tokio::sync::Mutex::new(())));

fn busy() -> crate::error::AppError {
    crate::error::AppError::Conflict(
        "works are being refreshed already; its run is in the history".into(),
    )
}

/// What every bulk refresh is held under among several instances.
pub const HOLD: &str = "refresh";

/// One sweep now, as `by` asked, in the background: the run's id at once.
pub async fn sweep_now(state: &AppState, by: &str) -> crate::error::AppResult<Option<String>> {
    let held = SWEEPING.clone().try_lock_owned().map_err(|_| busy())?;
    let shared = state
        .coord
        .hold_for(HOLD, "works are being refreshed")
        .await?;
    let record = job::start_by(&state.db, job::kinds::REFRESH_SWEEP, None, Some(by))
        .await
        .inspect_err(|e| tracing::warn!(error = %e, "could not open a job run"))
        .ok();

    let state = state.clone();
    let id = record.clone();
    tokio::spawn(of_run(
        job::kinds::REFRESH_SWEEP,
        id.as_deref(),
        async move {
            let _held = held;
            let _shared = shared;
            let recorder = Recorder::for_run(record.as_deref());
            close(
                &state,
                record,
                sweep(&state, batch(&state), &recorder).await,
            )
            .await;
        },
    ));

    Ok(id)
}

/// Every work that has an identifier elsewhere, refreshed now, as `by`
/// asked: one pass over them in id order, gently, the run saying how far it
/// has got. It can be stopped between two works, and nothing about the works'
/// own schedule is touched to make it — stopped, the rest simply keep theirs.
pub async fn refresh_everything(
    state: &AppState,
    by: &str,
) -> crate::error::AppResult<Option<String>> {
    let held = SWEEPING.clone().try_lock_owned().map_err(|_| busy())?;
    let shared = state
        .coord
        .hold_for(HOLD, "works are being refreshed")
        .await?;
    let total = repo::item::count_refresh_candidates(&state.db).await?;
    // Not without its record: a run nobody can see is a run nobody can stop.
    let record = job::start_by(&state.db, job::kinds::REFRESH_ALL, None, Some(by)).await?;

    let state = state.clone();
    let id = record.clone();
    tokio::spawn(of_run(
        job::kinds::REFRESH_ALL,
        Some(id.as_str()),
        async move {
            let _held = held;
            let _shared = shared;
            let flag = super::cancel::register(&record);
            match everything(&state, total, &record, &flag).await {
                Ok(Pass::Done(summary)) => close(&state, Some(record), Ok(summary)).await,
                Ok(Pass::Stopped(summary)) => {
                    if let Err(e) = job::stop(&state.db, &record, &summary).await {
                        tracing::warn!(error = %e, "could not close the stopped run");
                    }
                }
                Err(e) => close(&state, Some(record), Err(e)).await,
            }
        },
    ));

    Ok(Some(id))
}

/// The pause between two works of a refresh of everything: providers are
/// asked for thousands of things, and are not in a hurry.
const EVERYTHING_PAUSE: Duration = Duration::from_millis(250);

/// How a pass over everything ended.
enum Pass {
    Done(String),
    Stopped(String),
}

async fn everything(
    state: &AppState,
    total: i64,
    record: &str,
    flag: &super::cancel::Registered,
) -> Result<Pass> {
    let (mut done, mut failed) = (0i64, 0i64);
    let mut after: Option<String> = None;
    let recorder = Recorder::for_run(Some(record));

    loop {
        let batch = repo::item::refresh_candidates(&state.db, after.as_deref(), 25).await?;
        let Some((last, _)) = batch.last() else {
            break;
        };
        after = Some(last.clone());

        for (id, _kind) in batch {
            if flag.stopped() {
                return Ok(Pass::Stopped(format!(
                    "stopped: {done} refreshed, {failed} failed, of {total}"
                )));
            }

            if Box::pin(refresh_due(state, &id, &recorder)).await {
                done += 1;
            } else {
                failed += 1;
            }

            if (done + failed) % 5 == 0
                && let Err(e) = job::progress(
                    &state.db,
                    record,
                    &format!(
                        "{} of {total}: {done} refreshed, {failed} failed",
                        done + failed
                    ),
                )
                .await
            {
                tracing::debug!(error = %e, "could not say how far the refresh got");
            }

            tokio::time::sleep(EVERYTHING_PAUSE).await;
        }
    }

    Ok(Pass::Done(format!(
        "{done} refreshed, {failed} failed, of {total}"
    )))
}

/// Whether works are being refreshed in bulk right now — what tells a run
/// that is still marked running from one a crash left behind.
pub fn is_busy() -> bool {
    SWEEPING.try_lock().is_err()
}

/// Close a run with what came of it.
async fn close(state: &AppState, record: Option<String>, outcome: Result<String>) {
    if let Some(record) = record {
        let closed = match &outcome {
            Ok(summary) => job::finish(&state.db, &record, Some(summary), None).await,
            Err(e) => job::finish(&state.db, &record, None, Some(&format!("{e:#}"))).await,
        };
        if let Err(e) = closed {
            tracing::warn!(error = %e, "could not close the job run");
        }
    }
    if let Err(e) = outcome {
        tracing::error!(error = ?e, "a bulk refresh failed");
    }
}

/// Run the scheduler until the process shuts down.
pub async fn run(state: AppState) {
    // The scheduler always runs. Whether it does anything is a setting now, and
    // it is read on every tick — an operator who turns refresh off, or moves the
    // interval, should not have to restart the server for it to take.
    tracing::info!(
        interval_secs = interval(&state).as_secs(),
        batch = batch(&state),
        enabled = state.flag("refresh.enabled", true),
        "refresh scheduler started"
    );

    // Let the server finish starting before the first sweep — and, among
    // several instances, hear the others announce themselves.
    tokio::time::sleep(Duration::from_secs(30)).await;

    // A run is only ever closed by the task that opened it, so a process killed
    // mid-sweep leaves one behind. Close those before opening any more — this
    // instance's own, among several; not while another instance goes by the
    // same name, whose live runs would be closed with them.
    if state.coord.has_twin() {
        tracing::warn!(
            "runs left open by a previous stop are not closed: another instance goes by this \
             instance's name"
        );
    } else {
        match job::fail_orphaned(&state.db, state.coord.is_multi(), job::process_started()).await {
            Ok(0) => {}
            Ok(closed) => tracing::warn!(closed, "closed job runs left open by a previous stop"),
            Err(e) => tracing::warn!(error = %e, "could not close orphaned job runs"),
        }
    }

    // The tick is the shortest the setting allows, and each wake decides
    // whether the sweep is due — an interval after the last one began, as the
    // history says, inside the window or at the moment the schedule names
    // when one is set. The history rather than this process's memory: a
    // restart, or another instance taking the lead, keeps the cadence.
    let mut ticker = tokio::time::interval(Duration::from_secs(30));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        ticker.tick().await;

        // One rate-limit bucket is kept per address seen; drop the quiet ones.
        // This instance's own, whether or not it leads.
        state.limiter.prune();

        // The rest is the leader's: alone, always this instance; among
        // several, the one holding the lease.
        if !state.coord.leads() {
            continue;
        }

        // Not while works are being refreshed by hand, here or elsewhere:
        // the next tick asks again.
        if state.flag("refresh.enabled", true)
            && sweep_due(&state).await
            && let Ok(_held) = SWEEPING.try_lock()
            && let Some(_shared) = state.coord.hold(HOLD).await
        {
            run_sweep(&state, batch(&state)).await;
        }

        // Below the sweep, and deliberately not inside it. Turning refresh off
        // is a statement about talking to providers, not about housekeeping —
        // and it used to skip all of this, so an operator who switched it off
        // got a rate limiter whose per-address map grew until the process died
        // and an audit table that was never pruned again.
        keep_house(&state).await;
    }
}

/// What the leader lets go of at each tick, whatever the refreshes do:
/// sessions that ended, and what the audit trail, the works' journals, the
/// jobs and the callers hold past their keeping.
///
/// Not the reference lists the relays keep (`relay_document`): few, small,
/// each written over when its service answers it again — and all a relay
/// that asks nobody has to answer with, whatever their age
/// (`api::relay::reference_kept`).
async fn keep_house(state: &AppState) {
    // Expired sessions accumulate otherwise; this is as good a moment as any.
    if let Err(e) = repo::user::purge_expired_sessions(&state.db).await {
        tracing::warn!(error = %e, "could not purge expired sessions");
    }

    prune_audit(state).await;
    prune_changes(state).await;
    prune_jobs(state).await;
    prune_callers(state).await;
    prune_nobodys(state).await;
}

pub fn interval(state: &AppState) -> Duration {
    state
        .settings
        .int_at("refresh.intervalSeconds", None, None)
        .and_then(|n| u64::try_from(n).ok())
        .map(Duration::from_secs)
        .unwrap_or(state.config.refresh.interval)
}

/// What the sweep's own cadence says: an interval after the last one began,
/// whoever started it — now, when there has been none.
pub async fn sweep_clock(state: &AppState) -> Result<super::schedule::Clock> {
    let (last, _) = job::latest(&state.db, job::kinds::REFRESH_SWEEP).await?;
    let began = last
        .and_then(|run| run.started_at)
        .as_deref()
        .and_then(crate::db::parse_rfc3339);
    let every = chrono::Duration::from_std(interval(state)).unwrap_or(chrono::Duration::zero());
    Ok(super::schedule::Clock {
        natural: began.map_or_else(chrono::Utc::now, |at| at + every),
        last_done: began,
        not_before: None,
    })
}

/// Whether the schedule's sweep is due now. A history that cannot be read is
/// no sweep: the next tick asks again.
async fn sweep_due(state: &AppState) -> bool {
    match sweep_clock(state).await {
        Ok(clock) => super::schedule::due(state, job::kinds::REFRESH_SWEEP, clock).await,
        Err(e) => {
            tracing::warn!(error = %e, "could not tell whether a sweep is due");
            false
        }
    }
}

fn batch(state: &AppState) -> i64 {
    state
        .settings
        .int_at("refresh.batchSize", None, None)
        .unwrap_or(i64::from(state.config.refresh.batch_size))
}

/// Run one sweep, recording it as a job so an operator can see it happened.
async fn run_sweep(state: &AppState, batch: i64) {
    let record = match job::start(&state.db, job::kinds::REFRESH_SWEEP, None).await {
        Ok(id) => Some(id),
        Err(e) => {
            // Losing the record must not stop the work.
            tracing::warn!(error = %e, "could not open a job run");
            None
        }
    };

    of_run(job::kinds::REFRESH_SWEEP, record.as_deref(), async {
        let recorder = Recorder::for_run(record.as_deref());
        let outcome = sweep(state, batch, &recorder).await;

        let Some(record) = &record else { return };

        let closed = match &outcome {
            Ok(summary) => job::finish(&state.db, record, Some(summary), None).await,
            Err(e) => job::finish(&state.db, record, None, Some(&e.to_string())).await,
        };

        if let Err(e) = closed {
            tracing::warn!(error = %e, "could not close the job run");
        }

        if let Err(e) = outcome {
            tracing::error!(error = ?e, "refresh sweep failed");
        }
    })
    .await;
}

/// Refresh what is due, returning a one-line summary of what happened; each
/// work taken is written down for the run.
///
/// The works due by their own interval first, then — in what is left of the
/// batch, so that they never take a due work's place — those whose copy of
/// TMDB's answer is six months old ([`crate::service::SIX_MONTHS`]), each
/// asked of TMDB alone. Nothing of the kind without a TMDB key: there is
/// nobody to ask.
async fn sweep(state: &AppState, batch: i64, recorder: &Recorder) -> Result<String> {
    let due = repo::item::due_for_refresh(&state.db, batch).await?;

    let room = batch.clamp(1, 500) - i64::try_from(due.len()).unwrap_or(i64::MAX);
    let aged = if room > 0 && state.tmdb.is_configured() {
        let before = crate::service::six_months_before(chrono::Utc::now());
        repo::item::due_for_light_refresh(&state.db, &before, room).await?
    } else {
        Vec::new()
    };

    if due.is_empty() && aged.is_empty() {
        return Ok("nothing was due".to_string());
    }

    tracing::info!(count = due.len(), aged = aged.len(), "refreshing entries");

    let mut succeeded = 0usize;
    let mut light = 0usize;
    let mut failed = 0usize;
    // How many works were taken, and of how many: what the run says as it
    // goes, in the words a refresh of everything uses.
    let total = due.len() + aged.len();
    let mut taken = 0usize;

    // Each work's branch on the heap, so that the sweep's own future — and
    // the scheduler's task, which holds it — stays small whatever a refresh
    // carries: see [`without_panicking`] for the stack it is polled on.
    for (id, _kind) in due {
        if Box::pin(refresh_due(state, &id, recorder)).await {
            succeeded += 1;
        } else {
            failed += 1;
        }
        taken += 1;
        recorder
            .progress(
                &state.db,
                &format!("{taken} of {total}: {succeeded} refreshed, {failed} failed"),
            )
            .await;
    }

    for (id, _kind) in aged {
        match Box::pin(light_refresh(state, &id, recorder)).await {
            Light::Refreshed => {
                succeeded += 1;
                light += 1;
            }
            // Neither: refreshed meanwhile, or taken again next time.
            Light::Passed => {}
            Light::Failed => failed += 1,
        }
        taken += 1;
        recorder
            .progress(
                &state.db,
                &format!("{taken} of {total}: {succeeded} refreshed, {failed} failed"),
            )
            .await;
    }

    tracing::info!(succeeded, light, failed, "refresh sweep finished");
    // The light refreshes are refreshes: counted with the rest, and told
    // apart in the run's entries.
    Ok(format!("{succeeded} refreshed, {failed} failed"))
}

/// The fixed notes a run leaves on a work, which the interface puts in words.
pub mod notes {
    pub const REFRESHED: &str = "refreshed from a provider";
    pub const KEPT: &str = "no provider answered; the stored entry was kept";
    pub const UNRESOLVED: &str = "no provider could resolve this entry";
    pub const GONE: &str = "gone since it was listed";
    /// A light refresh: TMDB asked again, alone, its copy being six months
    /// old.
    pub const LIGHT: &str = "refreshed from TMDB alone, its copy being six months old";
    /// A light refresh TMDB did not answer.
    pub const TMDB_SILENT: &str = "TMDB did not answer; the stored entry was kept";
    /// A light refresh that found the work written meanwhile: nothing was
    /// written, and it is taken again at the next sweep.
    pub const CHANGED: &str = "changed while syncing; nothing written";
}

/// How a light refresh of one work ended.
enum Light {
    /// TMDB answered, and what it said is written.
    Refreshed,
    /// Nothing to do: gone meanwhile, refreshed meanwhile, or written by
    /// something else while TMDB was asked.
    Passed,
    Failed,
}

/// Ask TMDB alone about a work whose copy of its answer is six months old,
/// as a sync asks it: what it says is weighed against what every other
/// source said last time, and the work's own schedule stands. What happened
/// is written down for the run. Never `?`, for the reason [`refresh_due`]
/// gives.
///
/// A work that never recorded who gave what — refreshed before the server
/// began keeping it — cannot have TMDB's part told from the rest, and is
/// refreshed in full instead, which records it. One TMDB does not answer is
/// marked as a failed refresh is, and so tried again, in full, after the
/// backoff: left as it was, it would head the aged works at every sweep.
async fn light_refresh(state: &AppState, id: &str, recorder: &Recorder) -> Light {
    let mut stored = match repo::item::get(&state.db, id).await {
        Ok(Some(item)) => item,
        Ok(None) => {
            recorder
                .note(&state.db, id, None, job::Outcome::Skipped, notes::GONE)
                .await;
            return Light::Passed;
        }
        Err(e) => {
            tracing::warn!(%id, error = format_args!("{e:#}"), "could not read an entry due a light refresh");
            let why = format!("could not be read: {e}");
            mark_failure(state, id, None, &why).await;
            recorder
                .note(&state.db, id, None, job::Outcome::Failed, &why)
                .await;
            return Light::Failed;
        }
    };

    // Still as the batch listed it: not refreshed since, by hand or by a
    // client's request.
    if !crate::service::due_light(&stored, chrono::Utc::now()) {
        return Light::Passed;
    }

    let provenance = match repo::item::provenance(&state.db, id).await {
        Ok(Some(provenance)) => provenance,
        Ok(None) => {
            return if refresh_due(state, id, recorder).await {
                Light::Refreshed
            } else {
                Light::Failed
            };
        }
        Err(e) => {
            tracing::warn!(%id, error = format_args!("{e:#}"), "could not read where a work's values came from");
            recorder
                .note(
                    &state.db,
                    id,
                    Some(&stored),
                    job::Outcome::Failed,
                    &e.to_string(),
                )
                .await;
            return Light::Failed;
        }
    };

    if let Err(e) = repo::item::load_children(&state.db, &mut stored).await {
        tracing::warn!(%id, error = format_args!("{e:#}"), "could not read an entry due a light refresh");
        recorder
            .note(
                &state.db,
                id,
                Some(&stored),
                job::Outcome::Failed,
                &e.to_string(),
            )
            .await;
        return Light::Failed;
    }

    use crate::service::gather::{ResyncOutcome, resync};
    let asking = [crate::providers::names::TMDB];
    // A refresh, in its journal, though TMDB is asked as a sync asks it. On
    // the heap, so that the wrappers hold a pointer and not three copies of
    // it: see [`refresh_one`].
    let outcome = without_panicking(crate::providers::unhurried(crate::service::asked(
        None,
        Some(crate::db::repo::change::Cause::Refresh),
        Box::pin(resync(state, &stored, &provenance, &asking)),
    )))
    .await;

    let (ended, outcome, note) = match outcome {
        Ok(ResyncOutcome::Synced(done)) => {
            if let Err(e) = repo::item::mark_lightly_refreshed(&state.db, id).await {
                tracing::warn!(%id, error = %e, "could not record the light refresh");
            }
            state.caches.touched(id).await;
            // Served differently since: told to the operator's Sonarr or
            // Radarr, as a full refresh is.
            crate::arr::push::refreshed(state, &stored, &done.item);
            (Light::Refreshed, job::Outcome::Ok, notes::LIGHT.to_string())
        }
        Ok(ResyncOutcome::NoneAnswered) => {
            mark_failure(state, id, Some(&stored), notes::TMDB_SILENT).await;
            (
                Light::Failed,
                job::Outcome::Failed,
                notes::TMDB_SILENT.to_string(),
            )
        }
        Ok(ResyncOutcome::Changed) => (
            Light::Passed,
            job::Outcome::Skipped,
            notes::CHANGED.to_string(),
        ),
        Ok(ResyncOutcome::Gone) => (
            Light::Passed,
            job::Outcome::Skipped,
            notes::GONE.to_string(),
        ),
        Err(e) => {
            tracing::warn!(%id, error = format_args!("{e:#}"), "light refresh failed");
            let why = e.to_string();
            mark_failure(state, id, Some(&stored), &why).await;
            (Light::Failed, job::Outcome::Failed, why)
        }
    };
    recorder
        .note(&state.db, id, Some(&stored), outcome, &note)
        .await;
    ended
}

/// A refresh's future, its panic made an error: a panic refreshing one work
/// — on a provider's answer, in the merge — fails that work, not the sweep.
/// Unwound, it would end the loop that runs every sweep for good, and the
/// work, still first by its deadline, would be the first of the next.
async fn without_panicking<T>(refresh: impl std::future::Future<Output = Result<T>>) -> Result<T> {
    std::panic::AssertUnwindSafe(refresh)
        .catch_unwind()
        .await
        .unwrap_or_else(|panic| {
            let what = panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            Err(anyhow::anyhow!("the refresh panicked: {what}"))
        })
}

/// Refresh one work that is due; whether it came back from a provider. What
/// happened to it is written down for the run.
///
/// Never `?`: a work that cannot be read — a bad override, a corrupt row —
/// would otherwise end the sweep before the rest of the batch was touched,
/// and never have its own deadline pushed out: it sorts first by
/// `refresh_after`, so it would be the first work of every sweep from then
/// on, and nothing in the library would be refreshed again.
async fn refresh_due(state: &AppState, id: &str, recorder: &Recorder) -> bool {
    let item = match crate::service::load(state, id).await {
        Ok(Some(item)) => item,
        // Gone since it was listed.
        Ok(None) => {
            recorder
                .note(&state.db, id, None, job::Outcome::Skipped, notes::GONE)
                .await;
            return true;
        }
        Err(e) => {
            tracing::warn!(%id, error = format_args!("{e:#}"), "could not read an entry due for refresh");
            let why = format!("could not be read: {e}");
            mark_failure(state, id, None, &why).await;
            recorder
                .note(&state.db, id, None, job::Outcome::Failed, &why)
                .await;
            return false;
        }
    };

    // Nobody waits on a sweep: a slow source is given its time here.
    let refreshed = without_panicking(crate::providers::unhurried(refresh_one(state, &item))).await;

    let (came_back, outcome, note) = match refreshed {
        // Answered with what was stored — no provider had it — and still due:
        // pushed out, or it would take the first slot of every sweep.
        Ok(Some(fresh))
            if fresh
                .refresh_after
                .as_deref()
                .is_some_and(|at| at <= crate::db::now().as_str()) =>
        {
            mark_failure(state, id, Some(&item), notes::KEPT).await;
            (false, job::Outcome::Failed, notes::KEPT.to_string())
        }
        // Written, with what the providers that failed gave before: the
        // failure is on the work, and it is tried again sooner.
        Ok(Some(fresh)) if fresh.refresh_error.is_some() => (
            false,
            job::Outcome::Failed,
            fresh.refresh_error.unwrap_or_default(),
        ),
        Ok(Some(_)) => (true, job::Outcome::Ok, notes::REFRESHED.to_string()),
        Ok(None) => {
            // Nothing to refresh from. Push the deadline out so this entry
            // does not occupy a slot in every future batch.
            mark_failure(state, id, Some(&item), notes::UNRESOLVED).await;
            (false, job::Outcome::Failed, notes::UNRESOLVED.to_string())
        }
        Err(e) => {
            tracing::warn!(%id, error = format_args!("{e:#}"), "refresh failed");
            let why = e.to_string();
            mark_failure(state, id, Some(&item), &why).await;
            (false, job::Outcome::Failed, why)
        }
    };
    recorder
        .note(&state.db, id, Some(&item), outcome, &note)
        .await;
    came_back
}

/// Drop job runs past the retention window, which shares the audit setting.
async fn prune_jobs(state: &AppState) {
    let days = state.config.security.audit_retention_days;
    if days == 0 {
        return;
    }

    let Some(cutoff) = days_ago(i64::from(days)) else {
        tracing::warn!(days, "the retention window is too long to be a date");
        return;
    };

    match job::prune(&state.db, &cutoff).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, "pruned job runs"),
        Err(e) => tracing::warn!(error = %e, "could not prune job runs"),
    }
}

/// How often the characters no work lists any more, and the people nobody is
/// credited as, are looked for.
const PRUNE_NOBODYS_EVERY: Duration = Duration::from_secs(3600);

/// When they were last looked for, in this process.
static NOBODYS_PRUNED: std::sync::LazyLock<parking_lot::Mutex<Option<std::time::Instant>>> =
    std::sync::LazyLock::new(Default::default);

/// Forget the characters no work lists any more, and the people no credit
/// names, once an hour: a refresh whose source dropped one leaves its row,
/// which kept its picture named — fetched and held by the media store — for
/// nothing. One a merge that can still be undone names stays, for the undo to
/// put back, and so does everybody entered, put right or merged by hand
/// (`repo::character::prune`, `repo::person::prune`).
async fn prune_nobodys(state: &AppState) {
    {
        let mut last = NOBODYS_PRUNED.lock();
        if last.is_some_and(|at| at.elapsed() < PRUNE_NOBODYS_EVERY) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    let since = match crate::service::merge::undo_days(state) {
        0 => None,
        days => match days_ago(days) {
            Some(since) => Some(since),
            // A window too long to be a date: every merge can be undone.
            None => Some(String::new()),
        },
    };
    match repo::character::prune(&state.db, since.as_deref()).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, "forgot the characters no work lists"),
        Err(e) => tracing::warn!(error = %e, "could not forget the characters no work lists"),
    }
    let Some(written) = days_ago(1) else { return };
    match repo::person::prune(&state.db, &written, since.as_deref()).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, "forgot the people nobody is credited as"),
        Err(e) => tracing::warn!(error = %e, "could not forget the people nobody is credited as"),
    }
}

/// Forget callers nobody has seen for a fortnight.
///
/// The table is meant to answer "what is using this server", not "what ever
/// touched it". A client that has been gone two weeks is not the answer to
/// either question, and its address may well belong to something else by now.
async fn prune_callers(state: &AppState) {
    let Some(cutoff) = days_ago(14) else { return };

    match repo::network::prune(&state.db, &cutoff).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, "forgot callers not seen recently"),
        Err(e) => tracing::warn!(error = %e, "could not prune the callers table"),
    }
}

/// Drop audit entries past the retention window.
///
/// The trail is append-only and grows with use; without this a long-running
/// instance accumulates it forever. `0` days means the operator wants it kept.
async fn prune_audit(state: &AppState) {
    let days = state.config.security.audit_retention_days;
    if days == 0 {
        return;
    }

    let Some(cutoff) = days_ago(i64::from(days)) else {
        tracing::warn!(days, "the retention window is too long to be a date");
        return;
    };

    match repo::audit::prune(&state.db, &cutoff).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, retention_days = days, "pruned audit entries"),
        Err(e) => tracing::warn!(error = %e, "could not prune the audit log"),
    }
}

/// How many days a work's journal keeps a change, when `history.keepDays`
/// says nothing: a year.
pub const HISTORY_KEEP_DAYS: i64 = 365;

/// Drop the changes of the works' journals past their retention,
/// `history.keepDays`: a year unless it is set, and `0` keeps them all.
/// Read at each pass, as the other settings the scheduler reads are.
async fn prune_changes(state: &AppState) {
    let days = state
        .settings
        .int_at("history.keepDays", None, None)
        .unwrap_or(HISTORY_KEEP_DAYS);
    if days <= 0 {
        return;
    }

    let Some(cutoff) = days_ago(days) else {
        tracing::warn!(days, "the journal's retention is too long to be a date");
        return;
    };

    match repo::change::prune(&state.db, &cutoff).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, retention_days = days, "pruned the works' journals"),
        Err(e) => tracing::warn!(error = %e, "could not prune the works' journals"),
    }
}

/// A timestamp that many days ago, or `None` if there is no such date.
///
/// `AMS_AUDIT_RETENTION_DAYS` is an operator-supplied `u32` and chrono panics
/// rather than saturating on a subtraction that leaves the representable range.
/// A typo in a compose file is a bad reason for the process to abort thirty
/// seconds after it starts.
fn days_ago(days: i64) -> Option<String> {
    let delta = chrono::TimeDelta::try_days(days)?;
    chrono::Utc::now().checked_sub_signed(delta).map(to_rfc3339)
}

// ─── the answers kept ────────────────────────────────────────────────────────

/// How old a TMDB answer may be and still be read: TMDB's terms keep what it
/// gives six months at most.
const REPLAYED_WITHIN_DAYS: i64 = 180;

/// Works read a page at a time by [`replay_snapshots`].
const REPLAY_PAGE: i64 = 200;

/// What a pass over the answers kept did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Replayed {
    /// The works filled in from their answers.
    pub filled: usize,
    /// Those whose TMDB answer was too old to read, or could not be.
    pub passed: usize,
}

/// Fill into every work what this version keeps of the answers kept with it
/// and older versions let go — its companies and networks (TMDB's and
/// TheTVDB's, a role at a time as the merge takes them), TMDB's keywords and
/// videos, the language written on each of TMDB's pictures and what TMDB
/// says of them, the department and job of each of its crew — without
/// asking either service: what the next refresh of each would write of
/// them, sooner. A TMDB answer older than six months is not read.
///
/// The rest of TMDB's crew, beyond the kinds kept before, and the seasons'
/// translations wait for that refresh: the first are people to be filed,
/// the second are in the season documents, which are not kept.
pub async fn replay_snapshots(state: &AppState) -> Result<Replayed> {
    let oldest = chrono::Utc::now() - chrono::TimeDelta::days(REPLAYED_WITHIN_DAYS);
    let priority = state.provider_priority();
    let mut done = Replayed::default();
    let mut after: Option<String> = None;
    loop {
        let page = repo::item::answered_by(
            &state.db,
            crate::providers::names::TMDB,
            after.as_deref(),
            REPLAY_PAGE,
        )
        .await?;
        let Some((last, _)) = page.last() else {
            break;
        };
        after = Some(last.clone());
        for (id, fetched_at) in &page {
            let fresh = crate::db::parse_rfc3339(fetched_at).is_some_and(|at| at >= oldest);
            let filled = match fresh {
                true => replay_one(state, id, &priority).await?,
                false => false,
            };
            if filled {
                done.filled += 1;
            } else {
                done.passed += 1;
            }
        }
    }
    Ok(done)
}

/// Fill one work in from its answers kept: whether it was.
async fn replay_one(state: &AppState, id: &str, priority: &[String]) -> Result<bool> {
    use crate::{
        merge::{Contribution, combine},
        providers::{names, tmdb},
    };

    let Some(work) = repo::item::get(&state.db, id).await? else {
        return Ok(false);
    };
    let answers =
        repo::snapshot::texts(&state.db, id, &[names::TMDB, names::TVDB, names::ANILIST]).await?;
    let text = |provider: &str| {
        answers
            .iter()
            .find(|(p, _)| p == provider)
            .and_then(|(_, payload)| serde_json::from_str::<serde_json::Value>(payload).ok())
    };
    let Some(raw) = text(names::TMDB) else {
        return Ok(false);
    };

    let asked_in = crate::providers::lang::base_language(&state.language(None, None)).to_string();
    let limits = tmdb::map::Limits::of(state);
    let mapped = match work.kind {
        MediaKind::Series => match serde_json::from_value::<tmdb::models::Tv>(raw) {
            Ok(mut tv) => {
                tv.asked_in = Some(asked_in);
                tmdb::map::tv_to_item(&tv, &[], limits)
            }
            Err(_) => return Ok(false),
        },
        MediaKind::Movie => match serde_json::from_value::<tmdb::models::Movie>(raw) {
            Ok(mut movie) => {
                movie.asked_in = Some(asked_in);
                tmdb::map::movie_to_item(&movie, limits)
            }
            Err(_) => return Ok(false),
        },
    };

    // A role's companies as the merge takes them: from the first source in
    // the priority that lists any, the other completing them.
    let mut tvdb = MediaItem::empty(work.kind);
    let tvdb_answer = text(names::TVDB);
    if let Some(raw) = &tvdb_answer {
        tvdb.companies = crate::providers::tvdb::companies_of(raw);
    }
    let mut from_tmdb = MediaItem::empty(work.kind);
    from_tmdb.companies = mapped.companies.clone();
    let companies = combine(
        vec![
            Contribution {
                provider: names::TMDB.to_string(),
                item: from_tmdb,
            },
            Contribution {
                provider: names::TVDB.to_string(),
                item: tvdb,
            },
        ],
        priority,
    )
    .map(|merged| merged.companies)
    .unwrap_or_default();

    let (characters, played_by) = replayed_characters(
        state,
        &work,
        tvdb_answer.as_ref(),
        text(names::ANILIST),
        priority,
    )
    .await?;

    let filled = repo::item::Filled {
        characters,
        played_by,
        companies,
        keywords: mapped.keyword_entities.clone(),
        videos: mapped.videos.clone(),
        pictures: mapped
            .images
            .iter()
            .map(|image| {
                (
                    image.url.clone(),
                    image.language.clone(),
                    mapped
                        .image_details
                        .get(&image.url)
                        .copied()
                        .unwrap_or_default(),
                )
            })
            .collect(),
        jobs: mapped
            .credits
            .iter()
            .filter_map(|credit| {
                Some((
                    credit.credit_tmdb_id.clone()?,
                    credit.department.clone()?,
                    credit.job.clone()?,
                ))
            })
            .collect(),
    };
    repo::item::fill_in(&state.db, id, &filled).await?;
    Ok(true)
}

/// The characters a work's answers kept carry — TheTVDB's parts of a series,
/// as many as `tvdb.castLimit` keeps; AniList's characters, where its answer
/// was asked for them — as the merge makes them, each played by the credit
/// of the work as it is held that is its person's; and the person each such
/// credit is filed under. None where neither answer holds any.
async fn replayed_characters(
    state: &AppState,
    work: &MediaItem,
    tvdb: Option<&serde_json::Value>,
    anilist: Option<serde_json::Value>,
    priority: &[String],
) -> Result<(
    Vec<crate::domain::person::CharacterCredit>,
    std::collections::HashMap<String, String>,
)> {
    use crate::{merge::Contribution, providers::names};

    let mut sources: Vec<Contribution> = Vec::new();
    if let Some(raw) = tvdb.filter(|_| work.kind == MediaKind::Series) {
        let limit = crate::providers::tvdb::cast_limit(&state.settings);
        let (credits, known, characters) = crate::providers::tvdb::characters_of(raw, limit);
        let mut item = MediaItem::empty(work.kind);
        item.credits = credits;
        item.people.by_credit = known;
        item.characters = characters;
        sources.push(Contribution {
            provider: names::TVDB.to_string(),
            item,
        });
    }
    if let Some(raw) = anilist {
        // Asked without them, AniList's answer says nothing of its
        // characters: those the work holds stand, rather than be written
        // again without what AniList gave them.
        if !crate::providers::anilist::asked_characters(&raw)
            && !repo::character::of_work(&state.db, &work.id)
                .await?
                .is_empty()
        {
            return Ok(Default::default());
        }
        let mut item = MediaItem::empty(work.kind);
        item.characters = crate::providers::anilist::characters_of(&raw);
        sources.push(Contribution {
            provider: names::ANILIST.to_string(),
            item,
        });
    }
    if sources.iter().all(|s| s.item.characters.is_empty()) {
        return Ok(Default::default());
    }

    let (credits, people) = repo::item::cast(&state.db, &work.id).await?;
    let characters = crate::merge::characters::onto_held(
        (&credits, &people),
        work.original_language.as_deref(),
        sources,
        priority,
    );
    let played_by = credits
        .iter()
        .filter_map(|credit| {
            let person = people.of(credit)?.person_id.clone()?;
            Some((credit.id.clone(), person))
        })
        .collect();
    Ok((characters, played_by))
}

/// Record a failed refresh, and when to try again: see
/// [`crate::service::retry_after_failure`]. `item` is the work as it was read,
/// when it could be.
async fn mark_failure(state: &AppState, id: &str, item: Option<&MediaItem>, error: &str) {
    let next = crate::service::retry_after_failure(item);
    let error = crate::providers::clip(error, crate::service::REFRESH_ERROR_CHARS);

    if let Err(e) = repo::item::mark_refreshed(&state.db, id, Some(&next), Some(&error)).await {
        tracing::warn!(%id, error = %e, "could not record the refresh failure");
    }

    state.caches.touched(id).await;

    // Told when the work starts failing, not at each try while it goes on.
    if item.is_none_or(|item| item.refresh_error.is_none()) {
        crate::service::webhook::refresh_failed(state, id, item, &error);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::{
        Json, Router,
        extract::State,
        http::{StatusCode, Uri},
        response::IntoResponse,
    };
    use chrono::{TimeDelta, Utc};

    use super::*;
    use crate::{
        config,
        db::repo::{
            change::Cause,
            child::{blank_episode, blank_season},
        },
        domain::ExternalIds,
        merge::provenance::{Provenance, Source},
    };

    /// Every provider's address: TMDB's answer for one series, and nothing
    /// else — a 404 for every other path, TheTVDB's, Skyhook's, TVmaze's
    /// included. Each path asked is written down, so a test can say who was
    /// asked.
    struct Providers {
        at: String,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Providers {
        fn asked(&self) -> Vec<String> {
            std::mem::take(&mut *self.asked.lock().expect("the list"))
        }
    }

    async fn providers() -> Providers {
        async fn answer(
            State(asked): State<Arc<Mutex<Vec<String>>>>,
            uri: Uri,
        ) -> axum::response::Response {
            asked.lock().expect("the list").push(uri.path().to_string());
            // A film of a collection, and the collection.
            if uri.path() == "/3/movie/990603" {
                return Json(serde_json::json!({
                    "id": 990_603,
                    "title": "The Matrix, Synced",
                    "release_date": "1999-03-31",
                    "belongs_to_collection": { "id": 992_344, "name": "The Matrix Collection" },
                }))
                .into_response();
            }
            if uri.path() == "/3/collection/992344" {
                return Json(serde_json::json!({
                    "id": 992_344,
                    "name": "The Matrix Collection",
                    "parts": [{ "id": 990_603, "title": "The Matrix, Synced" }],
                }))
                .into_response();
            }
            if uri.path() == "/3/tv/1396" {
                Json(serde_json::json!({
                    "id": 1396,
                    "name": "Breaking Bad",
                    "overview": "New overview from TMDB.",
                    "tagline": "All hail the king.",
                    "status": "Ended",
                    "first_air_date": "2008-01-20",
                    "seasons": [],
                }))
                .into_response()
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        }

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let at = format!("http://{}", listener.local_addr().expect("its address"));
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let app = Router::new()
            .fallback(answer)
            .with_state(Arc::clone(&asked));
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("served");
        });
        Providers { at, asked }
    }

    /// The server, every provider at `at`, TMDB and TheTVDB each given a key
    /// so that both are switched on: as `service::testing::server` makes
    /// one, with a provider that answers.
    pub(super) async fn server(at: &str) -> AppState {
        let mut config = config::Config::from_env().expect("a configuration");
        config.mode = config::Mode::Single;
        config.database = config::Database {
            url: "sqlite::memory:".into(),
            max_connections: 1,
            acquire_timeout: Duration::from_secs(5),
        };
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
            &mut config.plex_themes.upstream,
            &mut config.imdb.datasets,
            &mut config.anime_mapping.url,
        ] {
            *upstream = at.to_string();
        }

        AppState::bootstrap(config).await.expect("a server")
    }

    fn from(provider: &str) -> Source {
        Source {
            from: provider.into(),
            agreed: Vec::new(),
            differed: Vec::new(),
            passed: Vec::new(),
        }
    }

    /// A series as TheTVDB and TMDB described it two hundred days ago —
    /// TheTVDB naming it and numbering its two episodes, TMDB giving the
    /// overview — refreshed then, and due again in a month.
    async fn aged_series(state: &AppState, title: &str, tvdb: i64, tmdb: i64) -> MediaItem {
        let mut item = MediaItem::empty(MediaKind::Series);
        item.id = crate::db::new_id();
        item.title = title.into();
        item.slug = crate::domain::make_slug(title, Some(2008));
        item.overview = Some("Old overview.".into());
        item.status = Some("ended".into());
        item.is_enabled = true;
        item.created_at = crate::db::now();
        item.updated_at = crate::db::now();
        item.external_ids = ExternalIds {
            tvdb: Some(tvdb),
            tmdb: Some(tmdb),
            ..Default::default()
        };
        let given = |season: i32, number: i32| {
            let mut episode = blank_episode(season, number);
            episode.is_manual = false;
            episode
        };
        let mut season = blank_season(1);
        season.is_manual = false;
        item.seasons = vec![season];
        item.episodes = vec![given(1, 1), given(1, 2)];
        item.refreshed_at = Some(to_rfc3339(Utc::now() - TimeDelta::days(200)));
        item.refresh_after = Some(to_rfc3339(Utc::now() + TimeDelta::days(30)));

        let provenance = Provenance {
            fields: [
                ("title".to_string(), from("tvdb")),
                ("overview".to_string(), from("tmdb")),
                ("status".to_string(), from("tmdb")),
            ]
            .into_iter()
            .collect(),
            episodes: Some("tvdb".into()),
            ..Default::default()
        };
        repo::item::upsert_traced(
            &state.db,
            repo::item::ItemWrite {
                item: &item,
                replace_children: true,
            },
            &provenance,
        )
        .await
        .expect("stored");
        item
    }

    /// One sweep, as the scheduler runs it: a task of its own, polled on a
    /// worker thread with the two megabytes of stack tokio gives one — the
    /// same room a sweep has in a running server, which a test's own body,
    /// run under `block_on` on the test thread, would not show.
    async fn swept(state: &AppState, batch: i64, run: Option<&str>) -> String {
        let state = state.clone();
        let run = run.map(str::to_string);
        tokio::spawn(async move {
            let recorder = Recorder::for_run(run.as_deref());
            sweep(&state, batch, &recorder).await.expect("swept")
        })
        .await
        .expect("the sweep's task")
    }

    /// A work's journal, newest first, whole.
    async fn journal(state: &AppState, id: &str) -> Vec<repo::change::Entry> {
        repo::change::list(&state.db, id, &repo::change::Filter::default(), None, 500)
            .await
            .expect("the journal")
            .entries
    }

    /// One refresh of `item`, as `by` asks it, on a task of its own: the
    /// room a refresh has in a running server.
    async fn refreshed_by(state: &AppState, item: &MediaItem, by: Option<&str>) {
        let state = state.clone();
        let item = item.clone();
        let by = by.map(str::to_string);
        tokio::spawn(
            async move { crate::service::asked(by, None, refresh_one(&state, &item)).await },
        )
        .await
        .expect("the refresh's task")
        .expect("refreshed")
        .expect("something to refresh it from");
    }

    /// What a refresh of `item` would change, on a task of its own.
    async fn previewed(state: &AppState, item: &MediaItem) -> Vec<repo::change::NewChange> {
        let state = state.clone();
        let item = item.clone();
        tokio::spawn(async move { preview(&state, &item).await })
            .await
            .expect("the preview's task")
            .expect("previewed")
            .expect("something to refresh it from")
    }

    async fn held(state: &AppState, id: &str) -> MediaItem {
        let mut item = repo::item::get(&state.db, id)
            .await
            .expect("read")
            .expect("held");
        repo::item::load_children(&state.db, &mut item)
            .await
            .expect("its children");
        item
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_sweep_asks_tmdb_alone_about_a_work_whose_copy_of_it_is_six_months_old() {
        let providers = providers().await;
        let state = server(&providers.at).await;
        let series = aged_series(&state, "Breaking Bad", 81189, 1396).await;
        assert_eq!(
            held(&state, &series.id).await.episodes.len(),
            2,
            "stored with its episodes"
        );
        let run = job::start(&state.db, job::kinds::REFRESH_SWEEP, None)
            .await
            .expect("a run");
        providers.asked();
        let started = crate::db::now();

        // Not due by its own interval, and taken all the same: its copy of
        // TMDB's answer is too old.
        assert_eq!(swept(&state, 25, Some(&run)).await, "1 refreshed, 0 failed");

        // Asked of TMDB, and of nobody else: TheTVDB, switched on and
        // numbering the episodes, Skyhook and the rest were left alone.
        let asked = providers.asked();
        assert!(asked.iter().any(|path| path == "/3/tv/1396"), "{asked:?}");
        assert!(
            asked.iter().all(|path| path.starts_with("/3/")),
            "{asked:?}"
        );

        // What TMDB says stands over what it gave before; the list TheTVDB
        // numbers stands as it was.
        let now = held(&state, &series.id).await;
        assert_eq!(now.overview.as_deref(), Some("New overview from TMDB."));
        assert_eq!(now.tagline.as_deref(), Some("All hail the king."));
        assert_eq!(now.title, "Breaking Bad");
        assert_eq!(now.episodes.len(), 2);

        // Its copy is of now, its own schedule stands, and the run says what
        // was done to it.
        assert!(
            now.refreshed_at
                .as_deref()
                .is_some_and(|at| at >= started.as_str())
        );
        assert_eq!(now.refresh_after, series.refresh_after);
        assert_eq!(now.refresh_error, None);
        let entries = job::entries(&state.db, &run, 10).await.expect("entries");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].outcome, job::Outcome::Ok);
        assert_eq!(entries[0].note.as_deref(), Some(notes::LIGHT));

        // The work's journal says what TMDB changed, as a refresh the
        // schedule made: nobody asked for it.
        let written = journal(&state, &series.id).await;
        let overview = written
            .iter()
            .find(|change| change.field == "overview")
            .expect("journaled");
        assert_eq!(overview.cause, Cause::Refresh);
        assert_eq!(overview.actor, None);
        assert_eq!(overview.provider.as_deref(), Some("tmdb"));
        assert_eq!(overview.before, Some(serde_json::json!("Old overview.")));

        // And not again for another six months.
        assert_eq!(swept(&state, 25, Some(&run)).await, "nothing was due");
        assert!(providers.asked().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_refresh_journals_what_it_changed_and_a_preview_of_it_writes_nothing() {
        let providers = providers().await;
        let state = server(&providers.at).await;
        let series = aged_series(&state, "Breaking Bad", 81189, 1396).await;

        let found = previewed(&state, &series).await;
        let overview = found
            .iter()
            .find(|change| change.field == "overview")
            .expect("the overview would change");
        assert_eq!(overview.scope, "item");
        assert_eq!(overview.before, Some(serde_json::json!("Old overview.")));
        assert_eq!(
            overview.after,
            Some(serde_json::json!("New overview from TMDB."))
        );
        assert_eq!(overview.provider.as_deref(), Some("tmdb"));

        // Nothing written: the work as it was, its schedule, no journal, no
        // copy of what TMDB answered.
        let now = held(&state, &series.id).await;
        assert_eq!(now.overview.as_deref(), Some("Old overview."));
        assert_eq!(now.refreshed_at, series.refreshed_at);
        assert_eq!(now.refresh_after, series.refresh_after);
        assert!(journal(&state, &series.id).await.is_empty());
        assert!(
            repo::snapshot::fetched(&state.db, &series.id)
                .await
                .expect("read")
                .is_empty()
        );

        // In earnest, as somebody asked it: what the preview said, written
        // as theirs, each value TMDB's or TheTVDB's as the merge says.
        refreshed_by(&state, &series, Some("admin:alice")).await;
        let written = journal(&state, &series.id).await;
        assert_eq!(written.len(), found.len(), "{written:#?}");
        let overview = written
            .iter()
            .find(|change| change.field == "overview")
            .expect("journaled");
        assert_eq!(overview.cause, Cause::Refresh);
        assert_eq!(overview.actor.as_deref(), Some("admin:alice"));
        assert_eq!(overview.provider.as_deref(), Some("tmdb"));
        assert!(!overview.was_locked);
        assert_eq!(
            held(&state, &series.id).await.overview.as_deref(),
            Some("New overview from TMDB.")
        );

        // Refreshed again, the sources say the same: nothing is written.
        refreshed_by(&state, &series, None).await;
        assert_eq!(journal(&state, &series.id).await.len(), written.len());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_change_under_a_lock_is_journaled_as_held_and_left_out_of_a_preview() {
        let providers = providers().await;
        let state = server(&providers.at).await;
        let series = aged_series(&state, "Breaking Bad", 81189, 1396).await;
        repo::override_field::set(
            &state.db,
            &series.id,
            crate::domain::fields::Scope::Item,
            "overview",
            Some(&serde_json::json!("Mine.")),
            Some("admin:alice"),
        )
        .await
        .expect("locked");
        tokio::time::sleep(Duration::from_millis(3)).await;

        // No refresh reaches it, so none would change it.
        assert!(
            previewed(&state, &series)
                .await
                .iter()
                .all(|change| change.field != "overview")
        );

        // The source's value changes beneath the lock: written, as held by
        // it, and the lock is now one its source moved under.
        refreshed_by(&state, &series, None).await;
        let written = journal(&state, &series.id).await;
        let overview = written
            .iter()
            .find(|change| change.field == "overview")
            .expect("journaled");
        assert!(overview.was_locked);
        assert_eq!(
            overview.after,
            Some(serde_json::json!("New overview from TMDB."))
        );
        assert_eq!(
            repo::change::count_diverging(&state.db, true)
                .await
                .expect("counted"),
            1
        );
        // What is served is the lock's still.
        let served = crate::service::load(&state, &series.id)
            .await
            .expect("read")
            .expect("held");
        assert_eq!(served.overview.as_deref(), Some("Mine."));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_sync_journals_what_it_changed_as_a_sync_and_its_preview_writes_nothing() {
        use crate::service::gather::{ResyncOutcome, resync};

        let providers = providers().await;
        let state = server(&providers.at).await;
        let series = aged_series(&state, "Breaking Bad", 81189, 1396).await;
        let stored = held(&state, &series.id).await;
        let provenance = repo::item::provenance(&state.db, &series.id)
            .await
            .expect("read")
            .expect("recorded");

        let (state_, stored_, provenance_) = (state.clone(), stored.clone(), provenance.clone());
        let (outcome, found) = tokio::spawn(async move {
            crate::service::previewing(resync(
                &state_,
                &stored_,
                &provenance_,
                &[crate::providers::names::TMDB],
            ))
            .await
        })
        .await
        .expect("the preview's task");
        assert!(matches!(outcome, Ok(ResyncOutcome::Synced(_))));
        assert!(found.iter().any(|change| change.field == "overview"));
        assert!(journal(&state, &series.id).await.is_empty());
        assert_eq!(
            held(&state, &series.id).await.overview.as_deref(),
            Some("Old overview.")
        );

        let (state_, stored_, provenance_) = (state.clone(), stored.clone(), provenance.clone());
        let outcome = tokio::spawn(async move {
            crate::service::asked(
                Some("editor:bob".into()),
                None,
                resync(
                    &state_,
                    &stored_,
                    &provenance_,
                    &[crate::providers::names::TMDB],
                ),
            )
            .await
        })
        .await
        .expect("the sync's task");
        assert!(matches!(outcome, Ok(ResyncOutcome::Synced(_))));
        let written = journal(&state, &series.id).await;
        assert_eq!(written.len(), found.len());
        let overview = written
            .iter()
            .find(|change| change.field == "overview")
            .expect("journaled");
        assert_eq!(overview.cause, Cause::Sync);
        assert_eq!(overview.actor.as_deref(), Some("editor:bob"));
        assert_eq!(overview.provider.as_deref(), Some("tmdb"));
    }

    #[tokio::test]
    async fn the_journal_is_pruned_past_its_retention_and_kept_whole_at_nought() {
        let state = server("http://127.0.0.1:9").await;
        let series = aged_series(&state, "Pruned", 81191, 1398).await;
        let write = |days_ago: i64| {
            let state = state.clone();
            let id = series.id.clone();
            async move {
                repo::change::record(
                    &state.db,
                    &id,
                    None,
                    &[repo::change::NewChange {
                        cause: Cause::Refresh,
                        scope: "item".into(),
                        field: "overview".into(),
                        language: String::new(),
                        before: None,
                        after: Some(serde_json::json!(days_ago)),
                        provider: Some("tmdb".into()),
                        was_locked: false,
                    }],
                )
                .await
                .expect("written");
                sqlx::query(
                    state
                        .db
                        .sql("UPDATE media_change SET at = ? WHERE value_after = ?"),
                )
                .bind(to_rfc3339(Utc::now() - TimeDelta::days(days_ago)))
                .bind(days_ago.to_string())
                .execute(state.db.pool())
                .await
                .expect("aged");
            }
        };
        let kept = || {
            let state = state.clone();
            let id = series.id.clone();
            async move {
                let mut ages: Vec<String> = journal(&state, &id)
                    .await
                    .into_iter()
                    .filter_map(|change| change.after.map(|age| age.to_string()))
                    .collect();
                ages.sort();
                ages
            }
        };

        write(400).await;
        write(40).await;
        write(1).await;

        // A year unless it is set.
        prune_changes(&state).await;
        assert_eq!(kept().await, ["1", "40"]);

        // Nought keeps everything.
        state
            .settings
            .set(
                crate::settings::registry::Scope::Server,
                "",
                "history.keepDays",
                "0",
                None,
            )
            .await
            .expect("set");
        write(4000).await;
        prune_changes(&state).await;
        assert_eq!(kept().await, ["1", "40", "4000"]);

        state
            .settings
            .set(
                crate::settings::registry::Scope::Server,
                "",
                "history.keepDays",
                "30",
                None,
            )
            .await
            .expect("set");
        prune_changes(&state).await;
        assert_eq!(kept().await, ["1"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_aged_work_tmdb_does_not_answer_for_is_tried_again_as_a_failed_refresh_is() {
        let providers = providers().await;
        let state = server(&providers.at).await;
        // One TMDB has nothing for: a 404, as for a series deleted there.
        let series = aged_series(&state, "Gone from TMDB", 81190, 1397).await;
        let run = job::start(&state.db, job::kinds::REFRESH_SWEEP, None)
            .await
            .expect("a run");
        providers.asked();
        let started = Utc::now();

        assert_eq!(swept(&state, 25, Some(&run)).await, "0 refreshed, 1 failed");
        let asked = providers.asked();
        assert!(asked.iter().any(|path| path == "/3/tv/1397"), "{asked:?}");
        assert!(
            asked.iter().all(|path| path.starts_with("/3/")),
            "{asked:?}"
        );

        // Marked as a failed refresh is: the failure on the work, and its
        // next refresh — a full one — brought forward to the backoff rather
        // than left a month away, so that it does not head the aged works at
        // every sweep.
        let now = held(&state, &series.id).await;
        assert_eq!(now.overview.as_deref(), Some("Old overview."));
        assert_eq!(now.refresh_error.as_deref(), Some(notes::TMDB_SILENT));
        let due = now
            .refresh_after
            .as_deref()
            .and_then(crate::db::parse_rfc3339)
            .expect("scheduled");
        assert!(due > started && due <= started + TimeDelta::hours(6) + TimeDelta::minutes(1));
        let entries = job::entries(&state.db, &run, 10).await.expect("entries");
        assert_eq!(entries[0].outcome, job::Outcome::Failed);
        assert_eq!(entries[0].note.as_deref(), Some(notes::TMDB_SILENT));

        // Nor is it among the aged works any more.
        let before = crate::service::six_months_before(Utc::now());
        assert!(
            repo::item::due_for_light_refresh(&state.db, &before, 10)
                .await
                .expect("listed")
                .is_empty()
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_aged_works_take_only_the_room_the_due_ones_leave() {
        let providers = providers().await;
        let state = server(&providers.at).await;
        let aged = aged_series(&state, "Breaking Bad", 81189, 1396).await;
        // A Fan-Kai due by its own interval: with Fankai switched off there
        // is nothing to refresh it from, so it takes its slot and fails
        // without asking anybody.
        let mut due = MediaItem::empty(MediaKind::Series);
        due.id = crate::db::new_id();
        due.title = "Horimiya Kaï".into();
        due.slug = crate::domain::make_slug("Horimiya Kaï", None);
        due.is_enabled = true;
        due.created_at = crate::db::now();
        due.updated_at = crate::db::now();
        due.external_ids = ExternalIds {
            fankai: Some(42),
            ..Default::default()
        };
        due.refreshed_at = Some(to_rfc3339(Utc::now() - TimeDelta::days(1)));
        due.refresh_after = Some(to_rfc3339(Utc::now() - TimeDelta::hours(1)));
        repo::item::upsert(
            &state.db,
            repo::item::ItemWrite {
                item: &due,
                replace_children: true,
            },
        )
        .await
        .expect("stored");
        providers.asked();

        // A batch of one: the due work takes it, and the aged one waits.
        assert_eq!(swept(&state, 1, None).await, "0 refreshed, 1 failed");
        assert!(
            providers.asked().is_empty(),
            "nobody was asked about the aged work"
        );
        let before = crate::service::six_months_before(Utc::now());
        let waiting = repo::item::due_for_light_refresh(&state.db, &before, 10)
            .await
            .expect("listed");
        assert_eq!(waiting, [(aged.id.clone(), MediaKind::Series)]);

        // The next sweep, with the due work pushed out to its backoff, has
        // room for it.
        assert_eq!(swept(&state, 1, None).await, "1 refreshed, 0 failed");
        assert!(
            providers.asked().iter().any(|path| path == "/3/tv/1396"),
            "asked of TMDB"
        );
    }

    /// A pass over the answers kept fills a work in from them, asking
    /// nobody: its companies, TheTVDB's studio among them, TMDB's keywords
    /// and videos, what TMDB says of its pictures, its crew's jobs. A TMDB
    /// answer more than six months old is not read.
    /// A collection TMDB has no record of is not asked about again at once:
    /// not by the next page that shows its film, nor by the film's refresh.
    #[tokio::test]
    async fn a_collection_tmdb_has_no_record_of_is_not_asked_about_again_at_once() {
        let providers = providers().await;
        let state = server(&providers.at).await;
        let asked = || {
            providers
                .asked()
                .into_iter()
                .filter(|path| path == "/3/collection/993404")
                .count()
        };

        let absent = crate::service::collection::get(&state, 993_404).await;
        assert!(absent.unwrap().is_none());
        assert_eq!(asked(), 1, "TMDB answered 404");
        let again = crate::service::collection::get(&state, 993_404).await;
        assert!(again.unwrap().is_none());
        assert!(
            crate::service::collection::many(&state, &[993_404])
                .await
                .is_empty()
        );
        let mut film = MediaItem::empty(MediaKind::Movie);
        film.collection_tmdb_id = Some(993_404);
        crate::service::collection::keep_for(&state, &film).await;
        assert_eq!(asked(), 0, "not asked again so soon");
    }

    /// A film synced from TMDB alone keeps its collection as a refresh
    /// keeps it: asked for once, and not again while the one kept is fresh.
    #[tokio::test]
    async fn a_film_synced_keeps_its_collection_as_a_refresh_does() {
        use crate::service::gather::{ResyncOutcome, resync};

        let providers = providers().await;
        let state = server(&providers.at).await;
        let mut film = MediaItem::empty(MediaKind::Movie);
        film.title = "The Matrix, Synced".into();
        film.slug = "the-matrix-synced".into();
        film.external_ids.tmdb = Some(990_603);
        repo::item::upsert_traced(
            &state.db,
            repo::item::ItemWrite {
                item: &film,
                replace_children: true,
            },
            &Provenance::default(),
        )
        .await
        .expect("stored");

        for _ in 0..2 {
            let mut stored = repo::item::get(&state.db, &film.id)
                .await
                .unwrap()
                .expect("the film");
            repo::item::load_children(&state.db, &mut stored)
                .await
                .unwrap();
            let provenance = repo::item::provenance(&state.db, &film.id)
                .await
                .unwrap()
                .unwrap_or_default();
            let outcome = resync(
                &state,
                &stored,
                &provenance,
                &[crate::providers::names::TMDB],
            )
            .await
            .expect("synced");
            assert!(matches!(outcome, ResyncOutcome::Synced(_)));
        }

        let kept = repo::collection::by_tmdb(&state.db, 992_344)
            .await
            .unwrap()
            .expect("its collection, kept");
        assert_eq!(kept.name, "The Matrix Collection");
        assert_eq!(kept.parts.len(), 1);
        let asked = providers.asked();
        assert_eq!(
            asked
                .iter()
                .filter(|p| *p == "/3/collection/992344")
                .count(),
            1,
            "not again while fresh: {asked:?}"
        );
    }

    #[tokio::test]
    async fn the_answers_kept_fill_a_work_in_without_asking_anybody() {
        use crate::domain::{CompanyRole, CoverType, Credit, CreditType, Image};

        // Nobody answers there: anything asked would fail.
        let state = server("http://127.0.0.1:9").await;
        let stored = |title: &str, tmdb: i64| {
            let mut item = MediaItem::empty(MediaKind::Series);
            item.title = title.into();
            item.slug = crate::domain::make_slug(title, None);
            item.external_ids = ExternalIds {
                tmdb: Some(tmdb),
                ..Default::default()
            };
            item.images = vec![Image {
                id: String::new(),
                season_number: None,
                cover_type: CoverType::Poster,
                url: "https://image.tmdb.org/t/p/original/poster.jpg".into(),
                language: None,
                sort_order: 0,
                source: Some("tmdb".into()),
                is_manual: false,
            }];
            item.credits = vec![
                Credit {
                    id: String::new(),
                    credit_type: CreditType::Director,
                    person_name: "A Director".into(),
                    character_name: Some("Director".into()),
                    image: None,
                    tmdb_person_id: Some(66633),
                    credit_tmdb_id: Some(format!("director-{tmdb}")),
                    sort_order: 0,
                    is_manual: false,
                    department: None,
                    job: None,
                },
                Credit {
                    id: String::new(),
                    credit_type: CreditType::Actor,
                    person_name: "Bryan Cranston".into(),
                    character_name: Some("Walter White".into()),
                    image: None,
                    tmdb_person_id: Some(17419),
                    credit_tmdb_id: Some(format!("cast-{tmdb}")),
                    sort_order: 0,
                    is_manual: false,
                    department: None,
                    job: None,
                },
            ];
            item
        };
        let fresh = stored("Replayed From Its Answers", 1396);
        let old = stored("Answered Too Long Ago", 1397);
        for item in [&fresh, &old] {
            repo::item::upsert_traced(
                &state.db,
                repo::item::ItemWrite {
                    item,
                    replace_children: true,
                },
                &Provenance::default(),
            )
            .await
            .expect("stored");
        }
        let tmdb = |tmdb: i64| {
            serde_json::json!({
                "id": tmdb,
                "name": "Replayed",
                "poster_path": "/poster.jpg",
                "networks": [{ "id": 174, "name": "AMC", "logo_path": "/amc.png", "origin_country": "US" }],
                "production_companies": [{ "id": 11073, "name": "Sony Pictures Television" }],
                "keywords": { "results": [{ "id": 1508, "name": "new mexico" }] },
                "videos": { "results": [{ "key": "abc", "site": "YouTube", "type": "Trailer", "official": true }] },
                "images": { "posters": [{ "file_path": "/poster.jpg", "iso_639_1": "en",
                                          "vote_average": 6.8, "vote_count": 21, "width": 2000, "height": 3000 }] },
                "credits": { "cast": [], "crew": [
                    { "id": 66633, "credit_id": format!("director-{tmdb}"), "name": "A Director",
                      "job": "Director", "department": "Directing" }
                ] }
            })
            .to_string()
        };
        let tvdb = serde_json::json!({ "status": "success", "data": {
            "id": 81189, "name": "Replayed",
            "companies": [
                { "id": 389, "name": "AMC", "country": "usa", "companyType": { "companyTypeId": 1 } },
                { "id": 77, "name": "A Studio", "country": "usa", "companyType": { "companyTypeId": 2 } }
            ],
            "characters": [
                { "id": 64178858, "name": "Walter White", "peopleId": 17419, "personName": "Bryan Cranston",
                  "type": 3, "sort": 1, "isFeatured": true, "image": "/banners/actors/walt.jpg" },
                { "id": 64178859, "name": "Skyler White", "peopleId": 269404, "personName": "Anna Gunn",
                  "type": 3, "sort": 2, "isFeatured": true }
            ]
        } })
        .to_string();
        // AniList's, asked for its characters: one of them TheTVDB's too.
        let anilist = serde_json::json!({ "data": { "Media": { "id": 1,
            "characters": { "edges": [
                { "role": "MAIN", "node": { "id": 9_330_001, "name": { "full": "Walter White" } } }
            ] }
        } } })
        .to_string();
        for (item, tmdb_id) in [(&fresh, 1396), (&old, 1397)] {
            repo::snapshot::put(&state.db, &item.id, "tmdb", &tmdb(tmdb_id), None)
                .await
                .expect("kept");
            repo::snapshot::put(&state.db, &item.id, "tvdb", &tvdb, None)
                .await
                .expect("kept");
            repo::snapshot::put(&state.db, &item.id, "anilist", &anilist, None)
                .await
                .expect("kept");
        }
        sqlx::query(state.db.sql(
            "UPDATE media_provider_snapshot SET fetched_at = ? WHERE media_id = ? AND provider = 'tmdb'",
        ))
        .bind(to_rfc3339(Utc::now() - TimeDelta::days(200)))
        .bind(&old.id)
        .execute(state.db.pool())
        .await
        .expect("aged");

        let done = replay_snapshots(&state).await.expect("replayed");
        assert_eq!(
            done,
            Replayed {
                filled: 1,
                passed: 1
            }
        );

        let mut read = repo::item::get(&state.db, &fresh.id)
            .await
            .unwrap()
            .expect("the work");
        repo::item::load_children(&state.db, &mut read)
            .await
            .unwrap();
        let companies: Vec<(CompanyRole, &str, Option<i64>, Option<i64>)> = read
            .companies
            .iter()
            .map(|c| {
                (
                    c.role,
                    c.company.name.as_str(),
                    c.company.tmdb_id,
                    c.company.tvdb_id,
                )
            })
            .collect();
        assert_eq!(
            companies,
            [
                (CompanyRole::Network, "AMC", Some(174), Some(389)),
                (
                    CompanyRole::Production,
                    "Sony Pictures Television",
                    Some(11073),
                    None
                ),
                (CompanyRole::Studio, "A Studio", None, Some(77)),
            ]
        );
        assert_eq!(read.keyword_entities.len(), 1);
        assert_eq!(read.videos.len(), 1);
        assert_eq!(read.images[0].language.as_deref(), Some("eng"));
        let details = read.image_details[&read.images[0].url];
        assert_eq!((details.width, details.vote_count), (Some(2000), Some(21)));
        let director = read
            .credits
            .iter()
            .find(|c| c.credit_type == CreditType::Director)
            .expect("the director");
        assert_eq!(director.department.as_deref(), Some("Directing"));
        assert_eq!(director.job.as_deref(), Some("Director"));

        // TheTVDB's parts and AniList's characters, one character once, each
        // played by the credit held of its person; one whose person holds no
        // credit here played by nobody.
        // Its name, TheTVDB's and AniList's ids, who plays it.
        type Played<'a> = (&'a str, Option<i64>, Option<i64>, Option<&'a str>);
        let played: Vec<Played<'_>> = read
            .characters
            .iter()
            .map(|c| {
                let by = c
                    .credit_id
                    .as_ref()
                    .and_then(|id| read.credits.iter().find(|credit| credit.id == *id))
                    .map(|credit| credit.person_name.as_str());
                (
                    c.character.name.as_str(),
                    c.character.tvdb_id,
                    c.character.anilist_id,
                    by,
                )
            })
            .collect();
        assert_eq!(
            played,
            [
                (
                    "Walter White",
                    Some(64178858),
                    Some(9_330_001),
                    Some("Bryan Cranston")
                ),
                ("Skyler White", Some(64178859), None, None),
            ]
        );

        let mut untouched = repo::item::get(&state.db, &old.id)
            .await
            .unwrap()
            .expect("the other");
        repo::item::load_children(&state.db, &mut untouched)
            .await
            .unwrap();
        assert!(untouched.companies.is_empty() && untouched.videos.is_empty());
        assert!(untouched.characters.is_empty());
        assert!(untouched.credits.iter().all(|c| c.department.is_none()));
    }

    #[tokio::test]
    async fn the_housekeeping_leaves_the_relays_reference_lists_whatever_their_age() {
        use crate::db::repo::relay_document::{self, Document, KEEP_DAYS};

        let state = server("http://127.0.0.1:9").await;
        // TheTVDB's languages and TMDB's configuration, as each answered
        // them more than a year ago: this server has asked nobody since.
        let old = crate::db::to_rfc3339(Utc::now() - TimeDelta::days(2 * KEEP_DAYS + 40));
        for (relay, key, body) in [
            (
                "tvdb",
                "tvdb.test:/v4/languages",
                r#"{"status":"success","data":[{"id":"fra"}]}"#,
            ),
            (
                "tmdb",
                "tmdb.test:/3/configuration",
                r#"{"images":{"base_url":"x"}}"#,
            ),
        ] {
            relay_document::write(
                &state.db,
                relay,
                key,
                &Document {
                    content_type: "application/json".into(),
                    body: body.into(),
                    fetched_at: old.clone(),
                },
            )
            .await
            .expect("kept");
        }

        keep_house(&state).await;

        // What a relay that asks nobody answers with: still there.
        for (service, key, path) in [
            (
                crate::api::relay::Service::Tvdb,
                "tvdb.test:/v4/languages",
                "/v4/languages",
            ),
            (
                crate::api::relay::Service::Tmdb,
                "tmdb.test:/3/configuration",
                "/3/configuration",
            ),
        ] {
            assert!(
                crate::api::relay::reference_kept(&state, service, key, path)
                    .await
                    .is_some(),
                "{path}"
            );
        }
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    /// The sweep's future is what the scheduler's task holds and polls, on
    /// a worker thread with two megabytes of stack: in a debug build an
    /// `async fn` keeps every awaited future inline, and with a work's
    /// whole refresh — the providers' fan-out, the merge, the write — in
    /// it, a sweep's future weighed a hundred kilobytes and a refresh of
    /// everything's the same. The per-work branches are boxed, so the
    /// futures the task holds stay at a few hundred bytes whatever a
    /// refresh grows to.
    ///
    /// So is a work's refresh, and each of the ways it takes: the stack of a
    /// debug build holds a copy of an inline future in the frame of every
    /// wrapper that polls it — `unhurried`, `without_panicking`, the sweep's
    /// branch — and a series' refresh, inline, overflowed the worker's two
    /// megabytes that way a minute after a start, the sweep's own futures
    /// small as they were.
    #[tokio::test]
    async fn the_sweeps_future_stays_small_whatever_a_refresh_carries() {
        let state = super::tests::server("http://127.0.0.1:9").await;
        let recorder = Recorder::for_run(None);
        let flag = super::super::cancel::register("run");
        let series = MediaItem::empty(MediaKind::Series);
        let film = MediaItem::empty(MediaKind::Movie);

        let small = |what: &str, size: usize| {
            assert!(size < 4096, "{what}: {size} bytes");
        };
        small(
            "sweep",
            std::mem::size_of_val(&sweep(&state, 25, &recorder)),
        );
        small("run_sweep", std::mem::size_of_val(&run_sweep(&state, 25)));
        small(
            "everything",
            std::mem::size_of_val(&everything(&state, 1, "run", &flag)),
        );
        for (what, item) in [("a series' refresh", &series), ("a film's", &film)] {
            small(what, std::mem::size_of_val(&refresh_one(&state, item)));
        }
        // So is what a client's request awaits, from under every layer of
        // the server: a work it asks for by its id, fetched on the way.
        for (what, size) in [
            (
                "a series by its id",
                std::mem::size_of_val(&crate::service::series::by_tvdb_id(&state, 1)),
            ),
            (
                "a film by its id",
                std::mem::size_of_val(&crate::service::movie::by_tmdb_id(&state, 1)),
            ),
        ] {
            assert!(size < 12_288, "{what}: {size} bytes");
        }
        small(
            "refresh_series",
            std::mem::size_of_val(&refresh_series(&state, &series)),
        );
        small(
            "refresh_movie",
            std::mem::size_of_val(&refresh_movie(&state, &film)),
        );
        small(
            "force_series",
            std::mem::size_of_val(&force_series(&state, Some(1), Some(1))),
        );
        small(
            "refetch_by_tvdb_id",
            std::mem::size_of_val(&series::refetch_by_tvdb_id(&state, 1)),
        );
    }
}
