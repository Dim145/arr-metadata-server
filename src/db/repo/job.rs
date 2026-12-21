//! Background work, recorded so an operator can see what the scheduler did.
//!
//! One row per *run*, not per item: a sweep touching twenty-five entries is one
//! job with a summary, because twenty-five rows every fifteen minutes would bury
//! the one that failed. A refresh someone asked for by hand gets its own row,
//! since that is a thing a person is waiting on.

use std::sync::OnceLock;

use anyhow::Result;
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    db::{Db, RowExt, new_id, now},
    domain::MediaKind,
};

/// What this instance is called, written on every run it opens: set once at
/// start. Before that, runs are opened with no instance — the tests', say.
static INSTANCE: OnceLock<String> = OnceLock::new();

/// When this process started, as runs are dated: set with its name, before
/// it opens any. What tells a run a previous life left open from one this
/// process opened and is still running.
static STARTED: OnceLock<String> = OnceLock::new();

pub fn name_instance(name: &str) {
    let _ = INSTANCE.set(name.to_string());
    let _ = STARTED.set(now());
}

fn instance() -> Option<&'static str> {
    INSTANCE.get().map(String::as_str)
}

/// When this process started, once it is named.
pub fn process_started() -> Option<&'static str> {
    STARTED.get().map(String::as_str)
}

/// Where a run stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
// Named explicitly: an account, an asset, a delivery and a restore each have
// a `Status` too, and utoipa keys schemas on the leaf name alone.
#[schema(as = JobStatus)]
pub enum Status {
    Running,
    Succeeded,
    Failed,
    /// Asked to stop partway, and did: neither a success nor a failure.
    Stopped,
}

impl Status {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }

    /// A status as the history stores it. One this version does not know —
    /// none was ever written but these four, though the table's check
    /// admits `queued` — reads as a failure: not running, so nothing waits
    /// on it, and not a success either.
    fn parse(text: &str) -> Self {
        match text {
            "running" => Self::Running,
            "succeeded" => Self::Succeeded,
            "stopped" => Self::Stopped,
            _ => Self::Failed,
        }
    }
}

/// What kind of work ran.
pub mod kinds {
    /// A scheduled sweep over everything due a refresh.
    pub const REFRESH_SWEEP: &str = "refresh.sweep";
    /// One entry refreshed because someone asked.
    pub const REFRESH_ITEM: &str = "refresh.item";
    /// The anime identifier list, downloaded whole.
    pub const IMPORT_ANIME: &str = "import.anime";
    /// IMDb's ratings, downloaded whole.
    pub const IMPORT_IMDB: &str = "import.imdb";
    /// The titles IMDb gives each work by region, read through whole.
    pub const IMDB_AKAS: &str = "imdb.akas";
    /// The episodes IMDb lists of each series, read through whole.
    pub const IMDB_EPISODES: &str = "imdb.episodes";
    /// TVmaze's index of every series it lists: read whole the first time,
    /// then the series it changed since.
    pub const IMPORT_TVMAZE: &str = "import.tvmaze";
    /// Wikidata's links between the sites' ids, read through whole.
    pub const IMPORT_WIKIDATA: &str = "import.wikidata";
    /// TheTVDB's feed of the series it deleted or merged into others, read
    /// for those held here.
    pub const TVDB_DELETED: &str = "tvdb.deleted";
    /// Every work with an identifier elsewhere, refreshed at once, by hand.
    pub const REFRESH_ALL: &str = "refresh.all";
    /// The `.nfo` documents, written for the whole library.
    pub const EXPORT_NFO: &str = "export.nfo";
    /// Every picture and theme the catalogue points at, fetched and kept.
    pub const MEDIA_STORE: &str = "media.store";
    /// The media nobody points at any more, forgotten and deleted.
    pub const MEDIA_SWEEP: &str = "media.sweep";
    /// The clients' certificate, looked at and renewed when it is time.
    pub const TLS_RENEW: &str = "tls.renew";
    /// GitHub asked whether a newer release is out.
    pub const UPDATE_CHECK: &str = "update.check";
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub kind: String,
    /// What it acted on: an item id, or nothing for a sweep.
    #[schema(required)]
    pub target: Option<String>,
    pub status: Status,
    #[schema(required)]
    pub started_at: Option<String>,
    #[schema(required)]
    pub finished_at: Option<String>,
    #[schema(required)]
    pub error: Option<String>,
    #[schema(required)]
    pub detail: Option<String>,
    pub created_at: String,
    /// Who started it, as the journal names them; nothing for the schedule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub triggered_by: Option<String>,
    /// Which instance ran it, among several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// The work it acted on, while it is held.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work: Option<crate::db::repo::item::WorkRef>,
}

/// Open a job row the schedule started and return its id. Mark it done with
/// [`finish`].
pub async fn start(db: &Db, kind: &str, target: Option<&str>) -> Result<String> {
    start_by(db, kind, target, None).await
}

/// Open a job row somebody started — `by` as the journal names them.
pub async fn start_by(
    db: &Db,
    kind: &str,
    target: Option<&str>,
    by: Option<&str>,
) -> Result<String> {
    let id = new_id();
    let at = now();

    sqlx::query(db.sql(
        "INSERT INTO job_run (id, kind, target, status, started_at, created_at, triggered_by, instance)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    ))
    .bind(&id)
    .bind(kind)
    .bind(target)
    .bind(Status::Running.as_str())
    .bind(&at)
    .bind(&at)
    .bind(by)
    .bind(instance())
    .execute(db.pool())
    .await?;

    Ok(id)
}

/// Close a run that was asked to stop, saying how far it got.
pub async fn stop(db: &Db, id: &str, detail: &str) -> Result<()> {
    sqlx::query(db.sql(
        "UPDATE job_run SET status = ?, finished_at = ?, detail = ?, error = NULL WHERE id = ?",
    ))
    .bind(Status::Stopped.as_str())
    .bind(now())
    .bind(detail)
    .bind(id)
    .execute(db.pool())
    .await?;

    Ok(())
}

/// Say how far a run has got, while it runs.
pub async fn progress(db: &Db, id: &str, detail: &str) -> Result<()> {
    sqlx::query(db.sql("UPDATE job_run SET detail = ? WHERE id = ? AND status = 'running'"))
        .bind(detail)
        .bind(id)
        .execute(db.pool())
        .await?;

    Ok(())
}

const COLUMNS: &str = "id, kind, target, status, started_at, finished_at, error, detail, \
                       created_at, triggered_by, instance";

fn map(row: &sqlx::any::AnyRow) -> Result<Job> {
    Ok(Job {
        id: row.text("id")?,
        kind: row.text("kind")?,
        target: row.opt_text("target")?,
        status: Status::parse(&row.text("status")?),
        started_at: row.opt_text("started_at")?,
        finished_at: row.opt_text("finished_at")?,
        error: row.opt_text("error")?,
        detail: row.opt_text("detail")?,
        created_at: row.text("created_at")?,
        triggered_by: row.opt_text("triggered_by")?,
        instance: row.opt_text("instance")?,
        work: None,
    })
}

pub async fn get(db: &Db, id: &str) -> Result<Option<Job>> {
    let row = sqlx::query(db.sql(&format!("SELECT {COLUMNS} FROM job_run WHERE id = ?")))
        .bind(id)
        .fetch_optional(db.pool())
        .await?;

    row.as_ref().map(map).transpose()
}

/// A kind's latest run, whatever its outcome, and when it last succeeded.
pub async fn latest(db: &Db, kind: &str) -> Result<(Option<Job>, Option<String>)> {
    let last = sqlx::query(db.sql(&format!(
        "SELECT {COLUMNS} FROM job_run WHERE kind = ? ORDER BY created_at DESC, id DESC LIMIT 1"
    )))
    .bind(kind)
    .fetch_optional(db.pool())
    .await?;

    let succeeded =
        sqlx::query(db.sql(
            "SELECT MAX(finished_at) AS at FROM job_run WHERE kind = ? AND status = 'succeeded'",
        ))
        .bind(kind)
        .fetch_one(db.pool())
        .await?;

    Ok((
        last.as_ref().map(map).transpose()?,
        succeeded.opt_text("at")?,
    ))
}

/// The newest run of any kind: what tells a page following the history that
/// it moved.
pub async fn newest_id(db: &Db) -> Result<Option<String>> {
    let row =
        sqlx::query(db.sql("SELECT id FROM job_run ORDER BY created_at DESC, id DESC LIMIT 1"))
            .fetch_optional(db.pool())
            .await?;
    Ok(row.map(|row| row.text("id")).transpose()?)
}

/// The runs in progress, each with what it last said of itself, and the
/// newest run of all, as one text: what changes whenever a run starts, says
/// how far it got, or ends. Cheap enough to ask every second.
pub async fn pulse(db: &Db) -> Result<String> {
    let rows =
        sqlx::query(db.sql("SELECT id, detail FROM job_run WHERE status = 'running' ORDER BY id"))
            .fetch_all(db.pool())
            .await?;
    let mut text = newest_id(db).await?.unwrap_or_default();
    for row in &rows {
        text.push('|');
        text.push_str(&row.text("id")?);
        text.push('=');
        text.push_str(&row.opt_text("detail")?.unwrap_or_default());
    }
    Ok(text)
}

/// Close a job row. `error` decides whether it succeeded.
pub async fn finish(db: &Db, id: &str, detail: Option<&str>, error: Option<&str>) -> Result<()> {
    let status = if let Some(why) = error {
        crate::telemetry::trace::run_failed(why);
        Status::Failed
    } else {
        Status::Succeeded
    };

    sqlx::query(
        db.sql(
            "UPDATE job_run SET status = ?, finished_at = ?, detail = ?, error = ? WHERE id = ?",
        ),
    )
    .bind(status.as_str())
    .bind(now())
    .bind(detail)
    .bind(error)
    .bind(id)
    .execute(db.pool())
    .await?;

    Ok(())
}

#[derive(Debug, Default)]
pub struct Query {
    pub kind: Option<String>,
    pub status: Option<String>,
    /// `schedule`, or `person` for the runs somebody started.
    pub by: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

/// The conditions a query puts on the runs, and what they are bound to.
fn filtered(q: &Query) -> Result<(String, sqlx::any::AnyArguments)> {
    use sqlx::{Arguments, any::AnyArguments};

    let mut sql = String::from(" WHERE 1 = 1");
    let mut args = AnyArguments::default();

    let bind = |args: &mut AnyArguments, value: String| -> Result<()> {
        args.add(value).map_err(|e| anyhow::anyhow!("{e}"))
    };

    if let Some(kind) = &q.kind {
        sql.push_str(" AND kind = ?");
        bind(&mut args, kind.clone())?;
    }
    if let Some(status) = &q.status {
        sql.push_str(" AND status = ?");
        bind(&mut args, status.clone())?;
    }
    match q.by.as_deref() {
        Some("schedule") => sql.push_str(" AND triggered_by IS NULL"),
        Some("person") => sql.push_str(" AND triggered_by IS NOT NULL"),
        _ => {}
    }

    Ok((sql, args))
}

pub async fn list(db: &Db, q: &Query) -> Result<Vec<Job>> {
    use sqlx::Arguments;

    let (conditions, mut args) = filtered(q)?;
    let mut sql = format!("SELECT {COLUMNS} FROM job_run{conditions}");

    // Ids are UUIDv7, so they break a timestamp tie in creation order.
    sql.push_str(" ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?");
    args.add(q.limit.clamp(1, 500))
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    args.add(q.offset.max(0))
        .map_err(|e| anyhow::anyhow!("{e}"))?;

    let rows = sqlx::query_with(db.sql(&sql), args)
        .fetch_all(db.pool())
        .await?;

    rows.iter().map(map).collect()
}

/// How many runs a query's conditions match, however many pages of them.
pub async fn count_matching(db: &Db, q: &Query) -> Result<i64> {
    let (conditions, args) = filtered(q)?;
    let row = sqlx::query_with(
        db.sql(&format!("SELECT COUNT(*) AS n FROM job_run{conditions}")),
        args,
    )
    .fetch_one(db.pool())
    .await?;

    Ok(row.big("n")?)
}

/// How many runs the log holds of each kind, in each state.
pub async fn counts(db: &Db) -> Result<Vec<(String, String, i64)>> {
    let rows = sqlx::query(db.sql(
        "SELECT kind, status, COUNT(*) AS n FROM job_run GROUP BY kind, status ORDER BY kind, status",
    ))
    .fetch_all(db.pool())
    .await?;
    rows.iter()
        .map(|row| Ok((row.text("kind")?, row.text("status")?, row.big("n")?)))
        .collect()
}

pub async fn count(db: &Db) -> Result<i64> {
    let row = sqlx::query(db.sql("SELECT COUNT(*) AS n FROM job_run"))
        .fetch_one(db.pool())
        .await?;

    Ok(row.big("n")?)
}

/// Drop runs older than `cutoff` (RFC 3339), and what they wrote down.
pub async fn prune(db: &Db, cutoff: &str) -> Result<u64> {
    sqlx::query(db.sql(
        "DELETE FROM job_entry WHERE job_id IN (SELECT id FROM job_run WHERE created_at < ?)",
    ))
    .bind(cutoff)
    .execute(db.pool())
    .await?;

    let result = sqlx::query(db.sql("DELETE FROM job_run WHERE created_at < ?"))
        .bind(cutoff)
        .execute(db.pool())
        .await?;

    Ok(result.rows_affected())
}

// ── What a run did to each work ─────────────────────────────────────────

/// How a run's work on one entry ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
// Named explicitly: a push to Sonarr or Radarr and a test of a destination
// each end in an `Outcome` too, and utoipa keys schemas on the leaf name alone.
#[schema(as = JobOutcome)]
pub enum Outcome {
    /// Done: refreshed from a provider.
    Ok,
    Failed,
    /// Nothing to do: gone meanwhile, or nothing to refresh from.
    Skipped,
    /// Fetched and stored for the first time: the seed's, from the
    /// operator's own library.
    Imported,
    /// An archive made: a backup's.
    Written,
    /// An archive taken away, past those the schedule keeps.
    Removed,
}

impl Outcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Imported => "imported",
            Self::Written => "written",
            Self::Removed => "removed",
        }
    }

    /// An outcome as the history stores it. One this version does not
    /// know — a later version's — reads as skipped: something was done
    /// that this one cannot say, and nothing it should count as a failure.
    fn parse(text: &str) -> Self {
        match text {
            "ok" => Self::Ok,
            "failed" => Self::Failed,
            "imported" => Self::Imported,
            "written" => Self::Written,
            "removed" => Self::Removed,
            _ => Self::Skipped,
        }
    }
}

/// A work as a run names it: its id, and its title and kind as they stood,
/// kept so the run reads the same once the work is gone.
pub struct Touched<'a> {
    /// Empty for a work not held here — one of a library no provider had.
    pub id: &'a str,
    pub title: Option<&'a str>,
    pub kind: Option<MediaKind>,
}

/// What a run did to one work: the detail behind its summary, one row a
/// work, in the order they were taken.
#[derive(Clone, Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
// Named explicitly: a line of a season's chart is an `Entry` too, and utoipa
// keys schemas on the leaf name alone.
#[schema(as = JobEntry)]
pub struct Entry {
    pub id: String,
    /// The work's id — which may name nothing any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_id: Option<String>,
    /// Its title and kind when the run took it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<MediaKind>,
    /// `ok`, `failed`, `skipped` — or `imported`, the seed's: a work of
    /// Sonarr's or Radarr's library fetched and stored for the first time;
    /// `written` and `removed`, a backup's: the archive it made, and those
    /// past the ones its schedule keeps.
    pub outcome: Outcome,
    /// What happened: one of the fixed notes the interface knows, or the
    /// error as the provider said it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub created_at: String,
}

/// The most of a note that is kept: an error is worth its first lines.
const NOTE_LIMIT: usize = 500;

/// Write down what a run did to one work.
pub async fn add_entry(
    db: &Db,
    job_id: &str,
    position: i64,
    work: Touched<'_>,
    outcome: Outcome,
    note: Option<&str>,
) -> Result<()> {
    let note = note.map(|note| {
        if note.chars().count() > NOTE_LIMIT {
            let mut cut: String = note.chars().take(NOTE_LIMIT).collect();
            cut.push('…');
            cut
        } else {
            note.to_string()
        }
    });
    sqlx::query(db.sql(
        "INSERT INTO job_entry (id, job_id, position, media_id, title, kind, outcome, note, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    ))
    .bind(new_id())
    .bind(job_id)
    .bind(position)
    .bind((!work.id.is_empty()).then_some(work.id))
    .bind(work.title)
    .bind(work.kind.map(MediaKind::as_str))
    .bind(outcome.as_str())
    .bind(note)
    .bind(now())
    .execute(db.pool())
    .await?;
    Ok(())
}

/// What a run did, in the order it did it — the first `limit` works.
pub async fn entries(db: &Db, job_id: &str, limit: i64) -> Result<Vec<Entry>> {
    let rows = sqlx::query(db.sql(
        "SELECT id, media_id, title, kind, outcome, note, created_at
         FROM job_entry WHERE job_id = ? ORDER BY position ASC LIMIT ?",
    ))
    .bind(job_id)
    .bind(limit.clamp(1, 5_000))
    .fetch_all(db.pool())
    .await?;

    rows.iter()
        .map(|row| {
            Ok(Entry {
                id: row.text("id")?,
                media_id: row.opt_text("media_id")?,
                title: row.opt_text("title")?,
                // Only ever written from a work's kind; another word is no
                // kind this version can name, and is left out.
                kind: row.opt_text("kind")?.and_then(|kind| kind.parse().ok()),
                outcome: Outcome::parse(&row.text("outcome")?),
                note: row.opt_text("note")?,
                created_at: row.text("created_at")?,
            })
        })
        .collect()
}

/// How many works a run wrote down.
pub async fn count_entries(db: &Db, job_id: &str) -> Result<i64> {
    let row = sqlx::query(db.sql("SELECT COUNT(*) AS n FROM job_entry WHERE job_id = ?"))
        .bind(job_id)
        .fetch_one(db.pool())
        .await?;
    Ok(row.big("n")?)
}

#[cfg(test)]
mod entry_tests {
    use super::*;
    use crate::db::testing::db;

    #[tokio::test]
    async fn a_run_writes_down_each_work_in_order_and_is_pruned_with_them() {
        let db = db().await;
        let run = start(&db, kinds::REFRESH_SWEEP, None).await.unwrap();

        let touched = |id: &'static str, title: &'static str| Touched {
            id,
            title: Some(title),
            kind: Some(MediaKind::Series),
        };
        add_entry(
            &db,
            &run,
            0,
            touched("a", "First"),
            Outcome::Ok,
            Some("refreshed from a provider"),
        )
        .await
        .unwrap();
        let long = "x".repeat(2_000);
        add_entry(
            &db,
            &run,
            1,
            touched("b", "Second"),
            Outcome::Failed,
            Some(&long),
        )
        .await
        .unwrap();
        add_entry(
            &db,
            &run,
            2,
            Touched {
                id: "c",
                title: None,
                kind: None,
            },
            Outcome::Skipped,
            None,
        )
        .await
        .unwrap();
        finish(&db, &run, Some("1 refreshed, 1 failed"), None)
            .await
            .unwrap();

        let listed = entries(&db, &run, 10).await.unwrap();
        assert_eq!(count_entries(&db, &run).await.unwrap(), 3);
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].title.as_deref(), Some("First"));
        assert_eq!(listed[0].outcome, Outcome::Ok);
        assert_eq!(listed[1].outcome, Outcome::Failed);
        // A long error is kept to its first lines, and marked as cut.
        let note = listed[1].note.as_deref().unwrap();
        assert_eq!(note.chars().count(), NOTE_LIMIT + 1);
        assert!(note.ends_with('…'));
        assert_eq!(listed[2].media_id.as_deref(), Some("c"));
        assert!(listed[2].title.is_none());
        // The first two only, when asked for two.
        assert_eq!(entries(&db, &run, 2).await.unwrap().len(), 2);

        // Pruned with the run: nothing of it is left behind.
        let far_future = "2999-01-01T00:00:00Z";
        assert_eq!(prune(&db, far_future).await.unwrap(), 1);
        assert_eq!(count_entries(&db, &run).await.unwrap(), 0);
        assert!(get(&db, &run).await.unwrap().is_none());
    }
}

/// Close any run still marked running that a previous life of this process
/// left open: every one of them, alone — a job row is only ever closed by
/// the task that opened it, so a process killed mid-sweep leaves one behind,
/// and without this they accumulate as permanently-running phantoms in the
/// UI. Among several instances, only what this instance's previous life
/// opened, or what no instance claims: another instance's runs are its own —
/// alive, it is running them; gone, the leader closes them.
///
/// Only runs opened before `started` — when this process started, see
/// [`process_started`] — when it is given: the cleanup runs a little after
/// the start, and the runs this process opened meanwhile — the anime list's
/// import, a refresh asked for at once — are alive. Closed as failed, the
/// history showed a failure and then, from the same run, a success.
pub async fn fail_orphaned(db: &Db, own_only: bool, started: Option<&str>) -> Result<u64> {
    let mut sql = String::from(
        "UPDATE job_run
         SET status = 'failed', finished_at = ?,
             error = 'the server stopped while this was running'
         WHERE status = 'running'",
    );
    if own_only {
        sql.push_str(" AND (instance IS NULL OR instance = ?)");
    }
    if started.is_some() {
        sql.push_str(" AND started_at < ?");
    }

    let mut query = sqlx::query(db.sql(&sql)).bind(now());
    if own_only {
        query = query.bind(instance());
    }
    if let Some(started) = started {
        query = query.bind(started);
    }

    Ok(query.execute(db.pool()).await?.rows_affected())
}

/// The runs still marked running by instances other than `except`.
pub async fn running_elsewhere(db: &Db, except: &str) -> Result<Vec<Job>> {
    let rows = sqlx::query(db.sql(&format!(
        "SELECT {COLUMNS} FROM job_run
         WHERE status = 'running' AND instance IS NOT NULL AND instance <> ?"
    )))
    .bind(except)
    .fetch_all(db.pool())
    .await?;
    rows.iter().map(map).collect()
}

/// Close a run whose instance is gone. How many rows that was: none when
/// it ended meanwhile.
pub async fn fail_gone(db: &Db, id: &str) -> Result<u64> {
    let done = sqlx::query(db.sql(
        "UPDATE job_run
         SET status = 'failed', finished_at = ?, error = 'the instance running this stopped'
         WHERE id = ? AND status = 'running'",
    ))
    .bind(now())
    .bind(id)
    .execute(db.pool())
    .await?;
    Ok(done.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::testing::db;

    #[test]
    fn a_status_and_an_outcome_are_sent_as_they_are_stored() {
        for status in [
            Status::Running,
            Status::Succeeded,
            Status::Failed,
            Status::Stopped,
        ] {
            assert_eq!(serde_json::to_value(status).unwrap(), status.as_str());
            assert_eq!(Status::parse(status.as_str()), status);
        }
        for outcome in [
            Outcome::Ok,
            Outcome::Failed,
            Outcome::Skipped,
            Outcome::Imported,
            Outcome::Written,
            Outcome::Removed,
        ] {
            assert_eq!(serde_json::to_value(outcome).unwrap(), outcome.as_str());
            assert_eq!(Outcome::parse(outcome.as_str()), outcome);
        }
    }

    #[tokio::test]
    async fn a_run_in_words_this_version_does_not_know_still_reads() {
        let db = db().await;
        let run = start(&db, kinds::REFRESH_SWEEP, None).await.unwrap();
        // The table's check admits `queued`, though no version wrote it; an
        // entry's outcome and kind are checked by nothing but the server.
        sqlx::query(db.sql("UPDATE job_run SET status = 'queued' WHERE id = ?"))
            .bind(&run)
            .execute(db.pool())
            .await
            .unwrap();
        sqlx::query(db.sql(
            "INSERT INTO job_entry (id, job_id, position, title, kind, outcome, created_at)
             VALUES ('later', ?, 0, 'From a later version', 'anime', 'archived', ?)",
        ))
        .bind(&run)
        .bind(now())
        .execute(db.pool())
        .await
        .unwrap();

        let read = get(&db, &run).await.unwrap().expect("the run");
        assert_eq!(read.status, Status::Failed);
        let listed = entries(&db, &run, 10).await.unwrap();
        assert_eq!(listed[0].outcome, Outcome::Skipped);
        assert_eq!(listed[0].kind, None);
        assert_eq!(listed[0].title.as_deref(), Some("From a later version"));
    }

    #[tokio::test]
    async fn runs_are_counted_by_kind_and_state() {
        let db = db().await;
        assert!(counts(&db).await.unwrap().is_empty());

        let done = start(&db, kinds::REFRESH_ITEM, Some("x")).await.unwrap();
        finish(&db, &done, Some("refreshed"), None).await.unwrap();
        let failed = start(&db, kinds::REFRESH_ITEM, Some("y")).await.unwrap();
        finish(&db, &failed, None, Some("no provider"))
            .await
            .unwrap();
        start(&db, kinds::REFRESH_ITEM, Some("z")).await.unwrap();

        let by = counts(&db).await.unwrap();
        let of = |status: &str| {
            by.iter()
                .find(|(k, s, _)| k == kinds::REFRESH_ITEM && s == status)
                .map(|(_, _, n)| *n)
        };
        assert_eq!(of("succeeded"), Some(1));
        assert_eq!(of("failed"), Some(1));
        assert_eq!(of("running"), Some(1));
    }

    #[tokio::test]
    async fn a_job_records_its_outcome() {
        let db = db().await;

        let ok = start(&db, kinds::REFRESH_SWEEP, None).await.unwrap();
        finish(&db, &ok, Some("12 refreshed"), None).await.unwrap();

        let bad = start(&db, kinds::REFRESH_ITEM, Some("item-1"))
            .await
            .unwrap();
        finish(&db, &bad, None, Some("the provider timed out"))
            .await
            .unwrap();

        let jobs = list(
            &db,
            &Query {
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(jobs.len(), 2);

        let failed = jobs.iter().find(|j| j.status == Status::Failed).unwrap();
        assert_eq!(failed.kind, kinds::REFRESH_ITEM);
        assert_eq!(failed.target.as_deref(), Some("item-1"));
        assert_eq!(failed.error.as_deref(), Some("the provider timed out"));
        assert!(failed.finished_at.is_some());

        let succeeded = jobs.iter().find(|j| j.status == Status::Succeeded).unwrap();
        assert_eq!(succeeded.detail.as_deref(), Some("12 refreshed"));
        assert!(succeeded.error.is_none());
    }

    #[tokio::test]
    async fn jobs_can_be_filtered() {
        let db = db().await;

        finish(
            &db,
            &start(&db, kinds::REFRESH_SWEEP, None).await.unwrap(),
            None,
            None,
        )
        .await
        .unwrap();
        start(&db, kinds::REFRESH_ITEM, Some("x")).await.unwrap();

        let sweeps = list(
            &db,
            &Query {
                kind: Some(kinds::REFRESH_SWEEP.into()),
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(sweeps.len(), 1);

        let running = list(
            &db,
            &Query {
                status: Some("running".into()),
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].kind, kinds::REFRESH_ITEM);
    }

    #[tokio::test]
    async fn a_run_left_open_by_a_crash_is_closed_at_startup() {
        let db = db().await;
        start(&db, kinds::REFRESH_SWEEP, None).await.unwrap();

        assert_eq!(fail_orphaned(&db, false, None).await.unwrap(), 1);

        let jobs = list(
            &db,
            &Query {
                limit: 10,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(jobs[0].status, Status::Failed);
        assert!(jobs[0].error.as_deref().unwrap().contains("stopped"));

        // Running it again must not touch the row it already closed.
        assert_eq!(fail_orphaned(&db, false, None).await.unwrap(), 0);
    }

    /// The cleanup closes what a previous life left open, not what this one
    /// opened before it ran: the anime list's import at twenty seconds was
    /// marked failed at thirty, and then succeeded.
    #[tokio::test]
    async fn a_run_this_process_opened_is_not_taken_for_one_a_crash_left() {
        let db = db().await;
        let left = start(&db, kinds::REFRESH_SWEEP, None).await.unwrap();
        sqlx::query(db.sql("UPDATE job_run SET started_at = ? WHERE id = ?"))
            .bind("2000-01-01T00:00:00Z")
            .bind(&left)
            .execute(db.pool())
            .await
            .unwrap();
        let alive = start(&db, kinds::IMPORT_ANIME, None).await.unwrap();

        // This process started between the two.
        let started = "2001-01-01T00:00:00Z";
        assert_eq!(fail_orphaned(&db, false, Some(started)).await.unwrap(), 1);
        assert_eq!(fail_orphaned(&db, true, Some(started)).await.unwrap(), 0);
        assert_eq!(
            get(&db, &left).await.unwrap().unwrap().status,
            Status::Failed
        );
        assert_eq!(
            get(&db, &alive).await.unwrap().unwrap().status,
            Status::Running
        );
    }

    /// Another instance's run is its own: alone every run is closed at the
    /// start, among several only this instance's, and the leader closes
    /// one whose instance is gone.
    #[tokio::test]
    async fn another_instances_run_is_left_to_it_or_to_the_leader() {
        let db = db().await;
        let id = start(&db, kinds::MEDIA_STORE, None).await.unwrap();
        sqlx::query(db.sql("UPDATE job_run SET instance = 'b' WHERE id = ?"))
            .bind(&id)
            .execute(db.pool())
            .await
            .unwrap();
        assert_eq!(
            fail_orphaned(&db, true, None).await.unwrap(),
            0,
            "b's, not this instance's"
        );
        let elsewhere = running_elsewhere(&db, "a").await.unwrap();
        assert_eq!(elsewhere.len(), 1);
        assert_eq!(elsewhere[0].instance.as_deref(), Some("b"));
        assert!(running_elsewhere(&db, "b").await.unwrap().is_empty());
        assert_eq!(fail_gone(&db, &id).await.unwrap(), 1);
        assert_eq!(fail_gone(&db, &id).await.unwrap(), 0, "closed already");
        assert_eq!(get(&db, &id).await.unwrap().unwrap().status, Status::Failed);
    }
}
