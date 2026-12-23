//! What fetches the media in line, and what sweeps the ones nobody points
//! at any more.
//!
//! One worker from the start, woken by whatever puts an address in line and
//! looking on its own every half minute, taking a few at a time. The task
//! "store everything" does the same with a record and a way to stop it; the
//! two share a lock, so a batch is never fetched twice. The sweep runs on
//! its own schedule, daily, and on request.

use std::{
    collections::HashSet,
    sync::{Arc, LazyLock},
    time::Duration,
};

use anyhow::{Context, Result};
use bytes::Bytes;

use crate::{
    db::repo::{
        self,
        asset::{Asset, Claim, Kind, Status, Stored, Thumb, Wanted},
        job,
    },
    error::{AppError, AppResult},
    jobs::cancel,
    state::AppState,
    telemetry::trace::of_run,
};

use super::{file, store::Store};

/// How many fetches at once: enough to be quick, few enough that a provider
/// sees a reader, not a crawler.
const AT_ONCE: usize = 4;
/// How many are taken from the line at a time.
const BATCH: i64 = 16;
/// How long the worker sleeps between looks, when nothing rang.
const LOOK_EVERY: Duration = Duration::from_secs(30);
/// The tries an address gets before it is given up on.
const MAX_ATTEMPTS: i32 = 5;
/// The sweep's own schedule.
pub const SWEEP_EVERY: Duration = Duration::from_secs(24 * 3600);
/// How often the schedule looks whether one is due.
const SWEEP_TICK: Duration = Duration::from_secs(60);
/// When this server started looking after the media, as near as matters.
static STARTED: LazyLock<chrono::DateTime<chrono::Utc>> = LazyLock::new(chrono::Utc::now);
/// A file the store lists that no row names is left this long: it may be
/// one just put there whose row is about to be written.
const ORPHAN_GRACE: chrono::Duration = chrono::Duration::hours(1);

/// Held by whatever is fetching: the worker for a batch, the task for its
/// whole run.
static STORING: LazyLock<Arc<tokio::sync::Mutex<()>>> =
    LazyLock::new(|| Arc::new(tokio::sync::Mutex::new(())));
static SWEEPING: LazyLock<Arc<tokio::sync::Mutex<()>>> =
    LazyLock::new(|| Arc::new(tokio::sync::Mutex::new(())));

pub fn is_storing() -> bool {
    STORING.try_lock().is_err()
}

pub fn is_sweeping() -> bool {
    SWEEPING.try_lock().is_err()
}

/// Fetching held off for as long as what this returns is kept: no batch
/// starts on this instance, and no other instance runs "store everything".
/// Refused while either is under way — what a reset needs, so that nothing
/// it forgets is stored again behind it.
pub async fn hold_off_fetching(
    state: &AppState,
) -> AppResult<(tokio::sync::OwnedMutexGuard<()>, crate::coord::Held)> {
    let held = STORING
        .clone()
        .try_lock_owned()
        .map_err(|_| busy("media are being fetched"))?;
    let shared = state
        .coord
        .hold_for(job::kinds::MEDIA_STORE, "media are being fetched")
        .await?;
    Ok((held, shared))
}

/// The worker: from the start, for as long as the server runs.
pub async fn run(state: AppState) {
    if !state.media.is_on() {
        return;
    }

    loop {
        // Woken, or looking on its own.
        let _ = tokio::time::timeout(LOOK_EVERY, state.media.notify.notified()).await;

        if !state.flag("media.store", true) {
            continue;
        }
        // A task is fetching everything: it will get to these.
        let Ok(_held) = STORING.try_lock() else {
            continue;
        };

        loop {
            match batch(&state).await {
                Ok(0) => break,
                Ok(n) if n < BATCH as usize => break,
                Ok(_) => continue,
                Err(e) => {
                    tracing::warn!(
                        error = format_args!("{e:#}"),
                        "the media worker could not read its line"
                    );
                    break;
                }
            }
        }
    }
}

/// One look at the line, as the worker takes it.
#[cfg(test)]
pub(crate) async fn pass(state: &AppState) -> Result<usize> {
    batch(state).await
}

/// Fetch the next few in line. How many were taken.
async fn batch(state: &AppState) -> Result<usize> {
    let due = repo::asset::due(&state.db, BATCH).await?;
    if due.is_empty() {
        return Ok(0);
    }
    let taken = due.len();
    let (stored, failed) = fetch_all(state, due, None).await;
    // None of them taken — another instance's, or a claim that could not be
    // made: the line is looked at again on the next ring, not at once.
    Ok(if stored + failed == 0 { 0 } else { taken })
}

/// Fetch these, a few at a time — each claimed first, so that among
/// several instances no two fetch the same. How many were stored, and how
/// many failed.
async fn fetch_all(
    state: &AppState,
    assets: Vec<Asset>,
    flag: Option<&cancel::Registered>,
) -> (usize, usize) {
    use futures::StreamExt as _;

    let outcomes: Vec<Option<bool>> = futures::stream::iter(assets)
        .map(|asset| async move {
            if flag.is_some_and(|f| f.stopped()) {
                return Some(false);
            }
            // This try, counted as it is taken, and the next put off as a
            // failure would put it off: one that never comes back is not
            // taken again at once.
            let tries = asset.attempts + 1;
            match repo::asset::claim(
                &state.db,
                &asset.id,
                &state.coord.instance.name,
                MAX_ATTEMPTS,
                &retry_after(tries),
            )
            .await
            {
                Ok(Claim::Taken) => Some(fetch_one(state, &asset, tries).await),
                Ok(Claim::GivenUp) => {
                    tracing::warn!(
                        origin = %asset.origin,
                        "a medium was given up on: every fetch of it was cut short"
                    );
                    crate::service::webhook::media_failed(
                        state,
                        &asset,
                        "every fetch of it was cut short",
                    )
                    .await;
                    Some(false)
                }
                // Another instance got there first, or it was forgotten.
                Ok(Claim::Lost) => None,
                Err(e) => {
                    tracing::warn!(error = %e, "could not claim a medium in line");
                    None
                }
            }
        })
        .buffer_unordered(AT_ONCE)
        .collect()
        .await;
    let outcomes: Vec<bool> = outcomes.into_iter().flatten().collect();

    // Whatever cards were drawn of these works are drawn again with the
    // copies kept.
    state.caches.searches.invalidate_all().await;

    let stored = outcomes.iter().filter(|ok| **ok).count();
    (stored, outcomes.len() - stored)
}

/// When a try that failed — or never came back — is made again: an hour
/// after the first, then two, four, eight; a day at most.
fn retry_after(tries: i32) -> String {
    let hours = 2i64.pow(u32::try_from(tries - 1).unwrap_or(0)).min(24);
    crate::db::to_rfc3339(chrono::Utc::now() + chrono::Duration::hours(hours))
}

/// Fetch one, store it, note it — or note why not. Whether it was stored.
/// `tries` counts this one.
async fn fetch_one(state: &AppState, asset: &Asset, tries: i32) -> bool {
    match store_one(state, asset).await {
        Ok(()) => {
            if let Some(work) = &asset.wanted_by {
                state.caches.touched(work).await;
            }
            true
        }
        Err(e) => {
            // An address that answers with the wrong thing is given up on at
            // once, and filed past every try, so "try everything again"
            // passes it by: asking again would get the same answer.
            let unfit = matches!(e, Trouble::Unfit(_));
            let next = (!unfit && tries < MAX_ATTEMPTS).then(|| retry_after(tries));
            tracing::info!(
                origin = %asset.origin,
                attempts = if unfit { repo::asset::UNFIT } else { tries },
                error = %e,
                "a medium could not be fetched"
            );
            let error = e.to_string();
            let error = truncated(&error, 300);
            if let Err(e) =
                repo::asset::mark_failed(&state.db, &asset.id, error, next.as_deref(), unfit).await
            {
                tracing::warn!(error = %e, "could not note the failure");
            }
            // Its last try spent. One that answered with the wrong thing is
            // given up on at once, and not told: a dead link is no news.
            if !unfit && next.is_none() {
                crate::service::webhook::media_failed(state, asset, error).await;
            }
            false
        }
    }
}

fn truncated(text: &str, max: usize) -> &str {
    match text.char_indices().nth(max) {
        Some((at, _)) => &text[..at],
        None => text,
    }
}

/// Why one was not stored: see [`super::fetch::Failure`].
enum Trouble {
    Unfit(String),
    Passing(anyhow::Error),
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unfit(why) => f.write_str(why),
            Self::Passing(e) => write!(f, "{e:#}"),
        }
    }
}

impl From<anyhow::Error> for Trouble {
    fn from(e: anyhow::Error) -> Self {
        Self::Passing(e)
    }
}

async fn store_one(state: &AppState, asset: &Asset) -> Result<(), Trouble> {
    let store = state.media.store().context("no media store")?;
    let fetched = super::fetch::download(state, &asset.origin, asset.kind)
        .await
        .map_err(|e| match e {
            super::fetch::Failure::Unfit(why) => Trouble::Unfit(why),
            super::fetch::Failure::Passing(e) => Trouble::Passing(e),
        })?;
    let (key, sha256) = file::key_for(&fetched.bytes, fetched.inspected.ext);
    // The row names the bytes before they are put: nothing that deletes a
    // file nobody names takes them meanwhile. Forgotten already — a reset,
    // a sweep — there is nothing to keep them for.
    if !repo::asset::reserve_key(&state.db, &asset.id, &key).await? {
        return Ok(());
    }
    // What the work has the picture as decides the copy made of it now.
    let cover = match asset.kind {
        Kind::Image => repo::asset::cover_of(&state.db, &asset.origin)
            .await
            .unwrap_or_else(|e| {
                tracing::debug!(error = %e, "could not tell what a picture is to its work");
                None
            }),
        Kind::Audio => None,
    };
    let kept = keep(
        store,
        key,
        sha256,
        fetched.bytes,
        &fetched.inspected,
        cover,
        state.flag("media.webp", false),
    )
    .await?;
    note_kept(state, store, &asset.id, &asset.origin, &kept).await?;
    Ok(())
}

/// Write on its row what was kept of a medium, and remember it. Forgotten
/// meanwhile, it is not remembered either: the bytes are the next sweep's
/// to remove.
async fn note_kept(
    state: &AppState,
    store: &Store,
    id: &str,
    origin: &str,
    kept: &Kept,
) -> Result<()> {
    if repo::asset::mark_stored(&state.db, id, &kept.as_row()).await? {
        settle(store, kept).await;
        note_copies(state, kept).await;
        state
            .media
            .remember(origin, &kept.key, kept.thumb, kept.content_type);
        state.media.describe(&kept.key, kept.look());
    }
    Ok(())
}

/// File in the store what its source fetched itself, under the address a
/// work keeps it by: a theme of Plex's library, whose address as a work
/// keeps it answers nobody, and whose sound is fetched from one Plex signs
/// for the day (`service::gather`). Filed as the worker files what it
/// fetches — the row names the bytes before they are put — and not at all
/// when the store holds it already.
///
/// Never the worker's to fetch: its row is held from the moment it is in
/// line ([`hold_for_source`]).
pub async fn file_from_source(
    state: &AppState,
    origin: &str,
    wanted_by: Option<&str>,
    bytes: Vec<u8>,
    inspected: &file::Inspected,
) -> Result<()> {
    let store = state.media.store().context("no media store")?;
    let Some(row) = hold_for_source(state, origin, inspected.kind, wanted_by).await? else {
        return Ok(());
    };
    let (key, sha256) = file::key_for(&bytes, inspected.ext);
    // The row names the bytes before they are put. One a worker took in the
    // instant before it was held has been given up by now, as an address
    // that answers nobody: in line again, for its key to be filed.
    if !repo::asset::reserve_key(&state.db, &row.id, &key).await? {
        repo::asset::retry(&state.db, &row.id).await?;
        if !repo::asset::reserve_key(&state.db, &row.id, &key).await? {
            anyhow::bail!("the row of what was fetched was forgotten meanwhile");
        }
    }
    let kept = keep(
        store,
        key,
        sha256,
        Bytes::from(bytes),
        inspected,
        None,
        false,
    )
    .await?;
    note_kept(state, store, &row.id, origin, &kept).await
}

/// The row what a source fetches itself is filed under: in line, and held
/// there as a worker holds what it is fetching, so that no worker takes it.
/// One that did would try its address, be answered by nobody, and give the
/// row up as failed while its bytes were being put — the theme then missing
/// until the series' next refresh. `None` when the store holds it already,
/// which this instance's index is then told.
///
/// Held by the worker's own claim, a moment after the row is written: the
/// statement between the two is all a worker has to take it in, and one
/// that does is made up for where the key is reserved
/// ([`file_from_source`]).
pub(crate) async fn hold_for_source(
    state: &AppState,
    origin: &str,
    kind: Kind,
    wanted_by: Option<&str>,
) -> Result<Option<Asset>> {
    let wanted = Wanted {
        origin,
        kind,
        wanted_by,
    };
    let new = repo::asset::enqueue(&state.db, &[wanted]).await? > 0;
    let row = repo::asset::by_origin(&state.db, origin)
        .await?
        .context("the row of what was fetched was forgotten meanwhile")?;
    // Kept already, by another instance: only this one's index did not know.
    if row.status == Status::Stored
        && let (Some(key), Some(content_type)) = (&row.key, &row.content_type)
    {
        state.media.remember(origin, key, row.thumb, content_type);
        return Ok(None);
    }
    // One given up on, or put off after a filing that never ended, is in
    // line again: only one in line can be held.
    if !new {
        repo::asset::retry(&state.db, &row.id).await?;
    }
    // Not taken, it is held already — by that filing, or by the worker of
    // the instant before — and filed all the same.
    let claim = repo::asset::claim(
        &state.db,
        &row.id,
        &state.coord.instance.name,
        MAX_ATTEMPTS,
        &retry_after(1),
    )
    .await?;
    if claim != Claim::Taken {
        tracing::debug!(?claim, "the row of what a source fetched was held already");
    }
    Ok(Some(row))
}

/// What was kept of some bytes.
pub struct Kept {
    pub key: String,
    pub sha256: String,
    pub content_type: &'static str,
    pub bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// No thumbnail is made any more: the copies are.
    pub thumb: Thumb,
    /// A picture's placeholder, when one could be worked out: its colour
    /// and its ThumbHash, as the row keeps them.
    pub color: Option<String>,
    pub thumbhash: Option<String>,
    /// What this version did to the picture: see
    /// [`super::variants::PREPARED`]. Nothing for a sound.
    pub prepared: i64,
    /// The bytes put, and the copies made of them, held until the row
    /// naming them is written: see [`settle`].
    data: Bytes,
    copies: Vec<KeptCopy>,
}

/// A copy put beside the picture as it was kept.
struct KeptCopy {
    key: String,
    content_type: &'static str,
    width: u32,
    height: u32,
    format: super::variants::Format,
    data: Bytes,
}

impl Kept {
    pub fn as_row(&self) -> Stored<'_> {
        Stored {
            key: &self.key,
            content_type: self.content_type,
            bytes: self.bytes,
            sha256: &self.sha256,
            width: self.width,
            height: self.height,
            thumb: self.thumb,
            color: self.color.as_deref(),
            thumbhash: self.thumbhash.as_deref(),
            prepared: self.prepared,
        }
    }

    /// What a page is told of the picture, for the index in memory.
    pub fn look(&self) -> super::Look {
        super::Look::of_row(&repo::asset::Indexed {
            origin: String::new(),
            key: self.key.clone(),
            thumb: self.thumb,
            width: self.width,
            height: self.height,
            color: self.color.clone(),
            thumbhash: self.thumbhash.clone(),
        })
    }
}

/// Put bytes in the store under their key — `file::key_for`'s — and, for a
/// picture, work out its placeholder and, while the WebP copies are on
/// (`webp`, as `media.webp` says), put beside it the copy its kind is first
/// asked for: a poster's 480, a background's 1280, by `cover`. Put every
/// time, though the same picture from two providers may be there already:
/// the same key is the same bytes, and a put is what tells a sweep that
/// looked a moment ago that they are wanted.
///
/// A picture the decoders here cannot read — or panic on, which is caught —
/// is kept all the same, and served whole.
pub async fn keep(
    store: &Store,
    key: String,
    sha256: String,
    bytes: Bytes,
    inspected: &file::Inspected,
    cover: Option<crate::domain::CoverType>,
    webp: bool,
) -> Result<Kept> {
    let size = i64::try_from(bytes.len()).unwrap_or(i64::MAX);
    store
        .put(&key, bytes.clone(), inspected.content_type)
        .await?;

    let mut kept = Kept {
        key,
        sha256,
        content_type: inspected.content_type,
        bytes: size,
        width: inspected.width.and_then(|w| i32::try_from(w).ok()),
        height: inspected.height.and_then(|h| i32::try_from(h).ok()),
        thumb: Thumb::None,
        color: None,
        thumbhash: None,
        prepared: 0,
        data: bytes.clone(),
        copies: Vec::new(),
    };
    if inspected.kind != Kind::Image {
        return Ok(kept);
    }

    let prepared =
        super::variants::off_thread(move || super::variants::prepare(&bytes, cover, webp)).await;
    // Done either way: a picture that cannot be read now never will be.
    kept.prepared = super::variants::PREPARED;
    match prepared {
        Ok(prepared) => {
            if let Some(placeholder) = &prepared.placeholder {
                kept.color = Some(placeholder.color_hex());
                kept.thumbhash = Some(placeholder.thumbhash_base64());
            }
            for copy in prepared.copies {
                let copy_key = copy.key(&kept.sha256);
                let content_type = copy.content_type();
                let data = Bytes::from(copy.bytes);
                store.put(&copy_key, data.clone(), content_type).await?;
                kept.copies.push(KeptCopy {
                    key: copy_key,
                    content_type,
                    width: copy.width,
                    height: copy.height,
                    format: copy.format,
                    data,
                });
            }
        }
        Err(e) => tracing::debug!(
            key = %kept.key,
            error = format_args!("{e:#}"),
            "no copy of the picture: it is served whole"
        ),
    }
    Ok(kept)
}

/// Note the copies put beside a picture kept, once its row is written.
/// Quiet: a copy not noted is made again when it is next asked for.
pub async fn note_copies(state: &AppState, kept: &Kept) {
    for copy in &kept.copies {
        let variant = repo::asset::Variant {
            key: copy.key.clone(),
            stem: kept.sha256.clone(),
            width: i32::try_from(copy.width).unwrap_or(i32::MAX),
            height: i32::try_from(copy.height).unwrap_or(i32::MAX),
            format: copy.format.as_str().to_string(),
            bytes: i64::try_from(copy.data.len()).unwrap_or(i64::MAX),
        };
        if let Err(e) = repo::asset::add_variant(&state.db, &variant).await {
            tracing::warn!(key = %copy.key, error = %e, "could not note a copy made");
        }
    }
}

/// Once the row naming them is written: the files are in the store, or are
/// put back. A removal or a sweep that looked before the row was written
/// may have taken them in between; after it, none will. Quiet — the files
/// were put a moment ago, and a store that cannot be asked now is said so
/// in the log.
pub async fn settle(store: &Store, kept: &Kept) {
    if let Err(e) = settle_files(store, kept).await {
        tracing::warn!(
            key = %kept.key,
            error = format_args!("{e:#}"),
            "could not make sure a medium kept is in the store"
        );
    }
}

async fn settle_files(store: &Store, kept: &Kept) -> Result<()> {
    if !store.exists(&kept.key).await? {
        tracing::info!(key = %kept.key, "a medium was taken from under its row; put back");
        store
            .put(&kept.key, kept.data.clone(), kept.content_type)
            .await?;
    }
    for copy in &kept.copies {
        if !store.exists(&copy.key).await? {
            store
                .put(&copy.key, copy.data.clone(), copy.content_type)
                .await?;
        }
    }
    Ok(())
}

/// Delete a key's files — the bytes, their thumbnail, every copy made of
/// them — unless a row still names the key: another holding the same bytes,
/// or one in line for them whose fetch is under way. Called once the row
/// they were kept for is gone. Best effort: what could not be deleted is
/// said in the log and left to the sweep's pass over the store. How many
/// went.
pub async fn delete_files(state: &AppState, store: &Store, key: &str, thumb: Thumb) -> usize {
    match repo::asset::key_named(&state.db, key).await {
        Ok(false) => {}
        Ok(true) => return 0,
        Err(e) => {
            tracing::warn!(key, error = %e, "could not tell whether a medium's file is still named");
            return 0;
        }
    }
    let stem = file::stem_of(key).to_string();
    let copies = repo::asset::variants_of(&state.db, &stem)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!(key, error = %e, "could not list a picture's copies; the sweep will");
            Vec::new()
        });
    let mut gone = 0;
    for copy in &copies {
        match store.delete(&copy.key).await {
            Ok(()) => {
                gone += 1;
                if let Err(e) = repo::asset::delete_variant(&state.db, &copy.key).await {
                    tracing::debug!(key = %copy.key, error = %e, "could not forget a copy");
                }
            }
            Err(e) => tracing::warn!(
                key = %copy.key,
                error = format_args!("{e:#}"),
                "could not delete a copy's file; the sweep will"
            ),
        }
    }
    for key in file::thumb_key(key, thumb)
        .into_iter()
        .chain(std::iter::once(key.to_string()))
    {
        match store.delete(&key).await {
            Ok(()) => gone += 1,
            Err(e) => tracing::warn!(
                key,
                error = format_args!("{e:#}"),
                "could not delete a medium's file; the sweep will"
            ),
        }
    }
    gone
}

fn busy(what: &str) -> AppError {
    AppError::Conflict(format!("{what} already; wait for it to end, or stop it"))
}

/// Everything not kept yet, fetched now, as `by` asked: every address the
/// catalogue holds is put in line, then the line is worked through, the run
/// saying how far it has got. It can be stopped between two batches.
pub async fn store_all(state: &AppState, by: &str) -> AppResult<Option<String>> {
    if !state.media.is_on() {
        return Err(AppError::Disabled {
            code: "media_off",
            message: "no media store is configured".into(),
        });
    }
    let held = STORING
        .clone()
        .try_lock_owned()
        .map_err(|_| busy("media are being fetched"))?;
    let shared = state
        .coord
        .hold_for(job::kinds::MEDIA_STORE, "media are being fetched")
        .await?;
    let record = job::start_by(&state.db, job::kinds::MEDIA_STORE, None, Some(by)).await?;

    let state = state.clone();
    let id = record.clone();
    tokio::spawn(of_run(
        job::kinds::MEDIA_STORE,
        Some(id.as_str()),
        async move {
            let _held = held;
            let _shared = shared;
            let flag = cancel::register(&record);
            let outcome = everything(&state, &record, &flag).await;
            close(&state, &record, outcome).await;
        },
    ));

    Ok(Some(id))
}

/// How a pass ended.
enum Pass {
    Done(String),
    Stopped(String),
}

async fn everything(state: &AppState, record: &str, flag: &cancel::Registered) -> Result<Pass> {
    let people = state.flag("media.people", true);
    let audio = state.flag("media.audio", true);

    // Everything the catalogue points at that no row knows, in line — and
    // everything given up on, asked again.
    let unknown = repo::asset::unknown_origins(&state.db, people, audio).await?;
    let wanted: Vec<repo::asset::Wanted<'_>> = unknown
        .iter()
        // Not what would fail at once: an SVG logo, an address of this
        // server's own.
        .filter(|(origin, _)| super::fetch::fetchable(origin, state.media.guard))
        .map(|(origin, kind)| repo::asset::Wanted {
            origin,
            kind: *kind,
            wanted_by: None,
        })
        .collect();
    for slice in wanted.chunks(500) {
        repo::asset::enqueue(&state.db, slice).await?;
    }
    repo::asset::retry_troubled(&state.db).await?;

    let total = repo::asset::pending_count(&state.db).await?;
    let (mut stored, mut failed) = (0usize, 0usize);

    loop {
        if flag.stopped() {
            return Ok(Pass::Stopped(format!(
                "stopped: {stored} stored, {failed} failed, of {total}"
            )));
        }
        let due = repo::asset::due(&state.db, BATCH).await?;
        if due.is_empty() {
            break;
        }
        let (ok, ko) = fetch_all(state, due, Some(flag)).await;
        stored += ok;
        failed += ko;
        // Every one of them taken by another instance, or not to be taken:
        // asking again at once would be asked the same.
        if ok + ko == 0 {
            break;
        }

        if let Err(e) = job::progress(
            &state.db,
            record,
            &format!(
                "{} of {total}: {stored} stored, {failed} failed",
                stored + failed
            ),
        )
        .await
        {
            tracing::debug!(error = %e, "could not say how far the fetch got");
        }
    }

    Ok(Pass::Done(format!(
        "{stored} stored, {failed} failed, of {total}"
    )))
}

async fn close(state: &AppState, record: &str, outcome: Result<Pass>) {
    let closed = match outcome {
        Ok(Pass::Done(summary)) => job::finish(&state.db, record, Some(&summary), None).await,
        Ok(Pass::Stopped(summary)) => job::stop(&state.db, record, &summary).await,
        Err(e) => {
            tracing::warn!(error = format_args!("{e:#}"), "a media run failed");
            job::finish(&state.db, record, None, Some(&format!("{e:#}"))).await
        }
    };
    if let Err(e) = closed {
        tracing::warn!(error = %e, "could not close the media run");
    }
}

/// The sweep, on request.
pub async fn sweep_now(state: &AppState, by: &str) -> AppResult<Option<String>> {
    if !state.media.is_on() {
        return Err(AppError::Disabled {
            code: "media_off",
            message: "no media store is configured".into(),
        });
    }
    let held = SWEEPING
        .clone()
        .try_lock_owned()
        .map_err(|_| busy("the media are being swept"))?;
    let shared = state
        .coord
        .hold_for(job::kinds::MEDIA_SWEEP, "the media are being swept")
        .await?;
    let record = job::start_by(&state.db, job::kinds::MEDIA_SWEEP, None, Some(by)).await?;

    let state = state.clone();
    let id = record.clone();
    tokio::spawn(of_run(
        job::kinds::MEDIA_SWEEP,
        Some(id.as_str()),
        async move {
            let _held = held;
            let _shared = shared;
            let outcome = sweep(&state).await.map(Pass::Done);
            close(&state, &record, outcome).await;
        },
    ));

    Ok(Some(id))
}

/// The media's schedules: the sweep's, and the night's AVIF copies — see
/// [`crate::jobs::media::run_nights`] — side by side.
pub async fn run_sweeps(state: AppState) {
    if !state.media.is_on() {
        return;
    }
    tokio::join!(sweeps(state.clone()), crate::jobs::media::run_nights(state));
}

/// The sweep, on its schedule: a day after the last, and an hour after the
/// start, so a server that runs a day at a time still sweeps. The leader's
/// to run; the others look again in an hour.
async fn sweeps(state: AppState) {
    loop {
        tokio::time::sleep(SWEEP_TICK).await;
        if !state.coord.leads() || is_sweeping() || !sweep_due(&state).await {
            continue;
        }
        if let Ok(held) = SWEEPING.clone().try_lock_owned()
            && let Some(shared) = state.coord.hold(job::kinds::MEDIA_SWEEP).await
        {
            let record = job::start_by(&state.db, job::kinds::MEDIA_SWEEP, None, None)
                .await
                .inspect_err(|e| tracing::warn!(error = %e, "could not open the sweep's run"))
                .ok();
            of_run(job::kinds::MEDIA_SWEEP, record.as_deref(), async {
                let outcome = sweep(&state).await.map(Pass::Done);
                match &record {
                    Some(record) => close(&state, record, outcome).await,
                    None => {
                        if let Err(e) = outcome {
                            tracing::warn!(error = format_args!("{e:#}"), "the media sweep failed");
                        }
                    }
                }
            })
            .await;
            drop(shared);
            drop(held);
        }
    }
}

/// What the sweep's own cadence says: a day after the last one began, whoever
/// asked for it, and not in the hour the server starts in.
pub async fn sweep_clock(state: &AppState) -> Result<crate::jobs::schedule::Clock> {
    let (last, _) = job::latest(&state.db, job::kinds::MEDIA_SWEEP).await?;
    let began = last
        .and_then(|run| run.started_at)
        .as_deref()
        .and_then(crate::db::parse_rfc3339);
    let day = chrono::Duration::from_std(SWEEP_EVERY).unwrap_or(chrono::Duration::days(1));
    Ok(crate::jobs::schedule::Clock {
        natural: began.map_or_else(chrono::Utc::now, |at| at + day),
        last_done: began,
        not_before: Some(*STARTED + chrono::Duration::hours(1)),
    })
}

async fn sweep_due(state: &AppState) -> bool {
    match sweep_clock(state).await {
        Ok(clock) => crate::jobs::schedule::due(state, job::kinds::MEDIA_SWEEP, clock).await,
        Err(e) => {
            tracing::warn!(error = %e, "could not tell whether a media sweep is due");
            false
        }
    }
}

/// Forget what nobody points at any more, and delete what nobody names.
///
/// A row goes when no work's rows hold its address, no selection has it for
/// its cover and no locked value does — asked again as it is deleted, since
/// something may have come to name it since the list was read — once it has
/// had its hour: an upload's row is written a moment before what points at
/// it. Its file goes with it, and the copies made of it, unless another row
/// holds the same bytes. A copy whose picture no row holds goes too. Then
/// the store is listed, and a file no row names — one whose row was lost
/// between the put and the write, say, or a copy of a picture gone — goes
/// too, once it has had its hour: asked again just before it goes, of the
/// rows and of the store, as a row may have been written for it, or the
/// file put again, since the list was read. One that cannot be deleted is
/// counted and passed by; the rest are still swept.
pub async fn sweep(state: &AppState) -> Result<String> {
    let store = state.media.store().context("no media store")?;
    let cutoff = chrono::Utc::now() - ORPHAN_GRACE;

    let locked = locked_addresses(state).await?;
    let lost =
        repo::asset::unreferenced(&state.db, &locked, &crate::db::to_rfc3339(cutoff)).await?;
    let (mut rows, mut files, mut troubles) = (0usize, 0usize, 0usize);
    for asset in &lost {
        match repo::asset::delete_unless_referenced(&state.db, asset).await {
            Ok(true) => {
                state.media.forget(&asset.origin);
                rows += 1;
                if let Some(key) = &asset.key {
                    files += delete_files(state, store, key, asset.thumb).await;
                }
            }
            // Named again since the list was read.
            Ok(false) => {}
            Err(e) => {
                tracing::warn!(origin = %asset.origin, error = %e, "the sweep could not forget a medium");
                troubles += 1;
            }
        }
    }

    let held = repo::asset::held_stems(&state.db).await?;
    // The copies whose picture no row holds: a picture removed while a page
    // was having one made, say.
    let cutoff_text = crate::db::to_rfc3339(cutoff);
    for copy in repo::asset::orphan_variants(&state.db, &held, &cutoff_text).await? {
        match store.delete(&copy.key).await {
            Ok(()) => {
                files += 1;
                if let Err(e) = repo::asset::delete_variant(&state.db, &copy.key).await {
                    tracing::warn!(key = %copy.key, error = %e, "the sweep could not forget a copy");
                    troubles += 1;
                }
            }
            Err(e) => {
                tracing::warn!(
                    key = %copy.key,
                    error = format_args!("{e:#}"),
                    "the sweep could not remove a copy"
                );
                troubles += 1;
            }
        }
    }

    let listed = match store.list_all().await {
        Ok(listed) => listed,
        Err(e) => {
            tracing::warn!(
                error = format_args!("{e:#}"),
                "the sweep could not list the store"
            );
            troubles += 1;
            Vec::new()
        }
    };
    for (key, modified) in listed {
        if modified >= cutoff || held.contains(file::stem_of(&key)) {
            continue;
        }
        let outcome = match orphaned(state, store, &key, cutoff).await {
            Ok(true) => store.delete(&key).await.map(|()| true),
            other => other,
        };
        if matches!(outcome, Ok(true)) && file::is_made(&key) {
            // A copy's row, if it has one, goes with its file.
            if let Err(e) = repo::asset::delete_variant(&state.db, &key).await {
                tracing::debug!(key, error = %e, "could not forget a copy removed");
            }
        }
        match outcome {
            Ok(true) => files += 1,
            Ok(false) => {}
            Err(e) => {
                tracing::warn!(
                    key,
                    error = format_args!("{e:#}"),
                    "the sweep could not remove a file"
                );
                troubles += 1;
            }
        }
    }

    let mut summary = format!("{rows} forgotten, {files} files removed");
    if troubles > 0 {
        summary.push_str(&format!(", {troubles} could not be (see the log)"));
    }
    Ok(summary)
}

/// Whether a file the store listed is still nobody's, asked just before it
/// goes: no row names its bytes, and nothing has put it there again since
/// `cutoff`.
async fn orphaned(
    state: &AppState,
    store: &Store,
    key: &str,
    cutoff: chrono::DateTime<chrono::Utc>,
) -> Result<bool> {
    if repo::asset::stem_named(&state.db, file::stem_of(key)).await? {
        return Ok(false);
    }
    Ok(store.modified(key).await?.is_some_and(|at| at < cutoff))
}

/// The addresses locked values hold: a still put on an episode by hand,
/// a theme put on a work. Not what the sweep looks through in SQL, since a
/// locked value is JSON.
async fn locked_addresses(state: &AppState) -> Result<HashSet<String>> {
    let mut out = HashSet::new();
    for (_, locked) in repo::override_field::all(&state.db).await? {
        if super::ADDRESS_FIELDS.contains(&locked.field.as_str())
            && let Some(serde_json::Value::String(url)) = locked.value
        {
            out.insert(state.media.unlocalize(&url));
        }
    }
    Ok(out)
}
