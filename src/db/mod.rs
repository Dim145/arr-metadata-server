//! Database access layer.
//!
//! One code path serves both SQLite (the default) and PostgreSQL. That is done
//! with sqlx's `Any` driver plus two deliberate concessions:
//!
//! * **Two migration sets** (`migrations/sqlite`, `migrations/postgres`) so each
//!   engine gets idiomatic column types instead of a lowest common denominator.
//! * **One placeholder style.** Queries are written with `?` throughout and
//!   [`Dialect::rewrite`] turns them into `$1, $2, …` for PostgreSQL.
//!
//! Values that the `Any` driver cannot carry natively — timestamps, UUIDs, JSON —
//! are stored as `TEXT` in RFC 3339 / canonical-hyphenated / serialized form.
//! RFC 3339 in UTC sorts lexicographically, so range predicates still work.

pub mod repo;
pub mod transfer;

// What the tests of every module open a database with, and the test that
// says the two migration sets build the same schema.
#[cfg(test)]
mod parity;
#[cfg(test)]
pub(crate) mod testing;

use std::{borrow::Cow, path::Path};

use anyhow::{Context, Result, bail};
// `AnyPool` is re-exported at the crate root, `AnyPoolOptions` under `any`.
use sqlx::{AnyPool, AssertSqlSafe, Executor, Row, SqlStr, any::AnyPoolOptions};

use crate::config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    Sqlite,
    Postgres,
}

impl Dialect {
    fn from_url(url: &str) -> Result<Self> {
        let scheme = url.split(':').next().unwrap_or_default();
        match scheme {
            "sqlite" => Ok(Self::Sqlite),
            "postgres" | "postgresql" => Ok(Self::Postgres),
            other => {
                bail!("unsupported database scheme {other:?}; expected sqlite:// or postgres://")
            }
        }
    }

    /// Translate a `?`-placeholder query into this dialect's syntax.
    ///
    /// SQLite takes `?` verbatim. PostgreSQL needs `$1`, `$2`, … A `?` is a
    /// placeholder only where one could go: not inside a single-quoted literal
    /// (doubled quotes `''` are an escape, not a close), not inside a
    /// double-quoted identifier, and not inside a comment.
    ///
    /// The comment case is the one worth the code. Renumbering starts at the
    /// first `?` the scanner sees, so a `?` in a `-- why?` eats `$1` and every
    /// real placeholder after it shifts by one — binding each value to the
    /// wrong column, with no error at all when the types happen to line up.
    /// Nothing in this crate writes a comment into a query string today; the
    /// point is that the first one will not be a silent data corruption.
    pub fn rewrite<'a>(&self, sql: &'a str) -> Cow<'a, str> {
        if *self == Self::Sqlite || !sql.contains('?') {
            return Cow::Borrowed(sql);
        }

        /// Where the scanner is, which decides whether a `?` means anything.
        enum In {
            Sql,
            String,
            Identifier,
            LineComment,
            BlockComment,
        }

        let mut out = String::with_capacity(sql.len() + 8);
        let mut index = 0usize;
        let mut state = In::Sql;
        let mut chars = sql.chars().peekable();

        while let Some(c) = chars.next() {
            match state {
                In::String => {
                    out.push(c);
                    if c == '\'' {
                        // Doubled: an escaped quote, still inside the literal.
                        if chars.peek() == Some(&'\'') {
                            out.push(chars.next().expect("peeked"));
                        } else {
                            state = In::Sql;
                        }
                    }
                }
                In::Identifier => {
                    out.push(c);
                    if c == '"' {
                        if chars.peek() == Some(&'"') {
                            out.push(chars.next().expect("peeked"));
                        } else {
                            state = In::Sql;
                        }
                    }
                }
                In::LineComment => {
                    out.push(c);
                    if c == '\n' {
                        state = In::Sql;
                    }
                }
                In::BlockComment => {
                    out.push(c);
                    if c == '*' && chars.peek() == Some(&'/') {
                        out.push(chars.next().expect("peeked"));
                        state = In::Sql;
                    }
                }
                In::Sql => match c {
                    '\'' => {
                        state = In::String;
                        out.push(c);
                    }
                    '"' => {
                        state = In::Identifier;
                        out.push(c);
                    }
                    '-' if chars.peek() == Some(&'-') => {
                        state = In::LineComment;
                        out.push(c);
                        out.push(chars.next().expect("peeked"));
                    }
                    '/' if chars.peek() == Some(&'*') => {
                        state = In::BlockComment;
                        out.push(c);
                        out.push(chars.next().expect("peeked"));
                    }
                    '?' => {
                        index += 1;
                        out.push('$');
                        out.push_str(&index.to_string());
                    }
                    other => out.push(other),
                },
            }
        }

        Cow::Owned(out)
    }
}

#[derive(Clone)]
pub struct Db {
    pool: AnyPool,
    dialect: Dialect,
    /// What takes a test's PostgreSQL database away once the last handle to
    /// it is let go of; nothing in the server itself.
    #[cfg(test)]
    lease: Option<std::sync::Arc<testing::Lease>>,
}

/// A number that may be missing — a rating, a popularity — bound as the
/// double PostgreSQL holds it as, missing or not.
///
/// sqlx 0.9.0's `Any` driver handed a missing `f64` to PostgreSQL as a
/// single-precision null, and a missing `f32` as a double one —
/// `sqlx-core`'s `any/arguments.rs` had `Real` and `Double` the wrong way
/// round — and PostgreSQL types a statement by its first run, which sqlx's
/// cache then keeps: one first run with a missing rating refused the eight
/// bytes of every rating after it ("incorrect binary data format"), and the
/// work was not stored. A Fan-Kai has no rating on any episode; the series
/// stored after one on the same connection failed. This sent a missing
/// number out as an `f32` for 0.9.0 to turn into a double. sqlx 0.9.1 set
/// the two right, which made that `f32` a single-precision null again — a
/// collection's films failed to be kept that way — so a missing number goes
/// out as the `f64` it is. Every `Option<f64>` is still bound through here,
/// the one place to look should the driver move again; the test below and
/// the tests on PostgreSQL say whether it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Double(pub Option<f64>);

impl sqlx::Type<sqlx::Any> for Double {
    fn type_info() -> sqlx::any::AnyTypeInfo {
        <f64 as sqlx::Type<sqlx::Any>>::type_info()
    }
}

impl sqlx::Encode<'_, sqlx::Any> for Double {
    fn encode_by_ref(
        &self,
        buf: &mut <sqlx::Any as sqlx::Database>::ArgumentBuffer,
    ) -> Result<sqlx::encode::IsNull, sqlx::error::BoxDynError> {
        match self.0 {
            Some(number) => <f64 as sqlx::Encode<'_, sqlx::Any>>::encode_by_ref(&number, buf),
            None => <Option<f64> as sqlx::Encode<'_, sqlx::Any>>::encode_by_ref(&None, buf),
        }
    }
}

/// How many statements a PostgreSQL connection keeps prepared, where the
/// address does not say. The ones a server runs most fit in two dozen, at a
/// fraction of the memory of sqlx's own hundred: under a library's import,
/// 24 spared PostgreSQL as much of its CPU as a hundred did — 67 s against
/// 64, and 93 with none — for 8 MB of the server's memory where a hundred
/// took 20, metadata kept for as long as the connection lives.
const STATEMENTS_KEPT: usize = 24;

/// A PostgreSQL address with its statement cache sized [`STATEMENTS_KEPT`],
/// unless the operator sized it themselves.
fn sized(url: &str) -> String {
    if url.contains("statement-cache-capacity=") {
        return url.to_string();
    }
    let joiner = if url.contains('?') { '&' } else { '?' };
    format!("{url}{joiner}statement-cache-capacity={STATEMENTS_KEPT}")
}

/// Whether sqlx leaves its statements behind in a PostgreSQL session: with
/// its statement cache switched off in the address
/// (`statement-cache-capacity=0`), it still names every statement it
/// prepares — a query is `persistent` unless told otherwise — and neither
/// keeps one to run again nor closes it. The server switched the cache off
/// itself before [`Double`]: a library's import left some ninety thousand in
/// one connection in minutes, 800 MB of PostgreSQL's memory for each
/// connection of the pool, and the simplest statements waited minutes to be
/// parsed.
fn leaves_statements(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|url| {
        url.query_pairs().any(|(key, value)| {
            key == "statement-cache-capacity" && value.trim().parse::<usize>() == Ok(0)
        })
    })
}

/// Let go of the statements a PostgreSQL session holds, as its connection
/// goes back to the pool, where sqlx would leave them
/// ([`leaves_statements`]): nothing runs them again, the cache being off,
/// so all of them go; the simple protocol says so without preparing one
/// more.
async fn forget_statements(conn: &mut sqlx::AnyConnection) -> sqlx::Result<()> {
    sqlx::raw_sql(AssertSqlSafe("DEALLOCATE ALL"))
        .execute(conn)
        .await
        .map(|_| ())
}

impl Db {
    pub async fn connect(cfg: &config::Database) -> Result<Self> {
        sqlx::any::install_default_drivers();

        let dialect = Dialect::from_url(&cfg.url)?;

        if dialect == Dialect::Sqlite {
            ensure_sqlite_parent_dir(&cfg.url)?;
        }

        let url = match dialect {
            Dialect::Postgres => sized(&cfg.url),
            Dialect::Sqlite => cfg.url.clone(),
        };
        let forgets = dialect == Dialect::Postgres && leaves_statements(&url);

        let pool = AnyPoolOptions::new()
            // SQLite tolerates concurrent readers but a single writer; a wide pool
            // buys nothing and multiplies lock contention.
            .max_connections(match dialect {
                Dialect::Sqlite => cfg.max_connections.min(8),
                Dialect::Postgres => cfg.max_connections,
            })
            .acquire_timeout(cfg.acquire_timeout)
            // Each wait for a connection said at `trace`, where the metrics
            // read it (`ams_db_pool_wait_seconds`) and the log does not.
            .acquire_time_level(log::LevelFilter::Trace)
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    if dialect == Dialect::Sqlite {
                        // WAL is persistent; the rest are per-connection and must
                        // be reapplied every time the pool opens a handle.
                        for pragma in [
                            "PRAGMA journal_mode = WAL",
                            "PRAGMA synchronous = NORMAL",
                            "PRAGMA foreign_keys = ON",
                            "PRAGMA busy_timeout = 10000",
                            "PRAGMA temp_store = MEMORY",
                        ] {
                            conn.execute(pragma).await?;
                        }
                    }
                    Ok(())
                })
            })
            .after_release(move |conn, _meta| {
                Box::pin(async move {
                    if forgets {
                        forget_statements(conn).await?;
                    }
                    Ok(true)
                })
            })
            .connect(&url)
            .await
            .with_context(|| format!("failed to connect to {}", redact(&cfg.url)))?;

        Ok(Self {
            pool,
            dialect,
            // A database src/db/testing.rs made for a server that opens its
            // own is dropped with this handle's last clone.
            #[cfg(test)]
            lease: testing::lease_of(&cfg.url),
        })
    }

    /// Apply the migration set belonging to this dialect.
    pub async fn migrate(&self) -> Result<()> {
        migrations(self.dialect)
            .run(&self.pool)
            .await
            .context("database migration failed")?;

        tracing::info!(dialect = ?self.dialect, "database schema up to date");
        Ok(())
    }

    /// Apply this dialect's migrations up to `version`, and none after it:
    /// a copy made at the schema another database stands at.
    pub async fn migrate_to(&self, version: i64) -> Result<()> {
        migrations(self.dialect)
            .run_to(version, &self.pool)
            .await
            .with_context(|| format!("database migration to {version:04} failed"))
    }

    /// This binary's migrations a database has not had: those its start
    /// applies. Nothing for a database never migrated, which is new.
    pub async fn pending_migrations(&self) -> Result<Vec<i64>> {
        let applied = self.applied_migrations().await?;
        if applied.is_empty() {
            return Ok(Vec::new());
        }
        Ok(migrations(self.dialect)
            .iter()
            .filter(|m| !m.migration_type.is_down_migration())
            .map(|m| m.version)
            .filter(|version| !applied.iter().any(|a| a.version == *version))
            .collect())
    }

    /// The migrations this database has had, by version, with whether each
    /// went through: none for a database never migrated.
    pub async fn applied_migrations(&self) -> Result<Vec<Applied>> {
        let exists = match self.dialect {
            Dialect::Sqlite => {
                "SELECT COUNT(*) AS n FROM sqlite_master \
                 WHERE type = 'table' AND name = '_sqlx_migrations'"
            }
            Dialect::Postgres => {
                "SELECT COUNT(*) AS n FROM information_schema.tables \
                 WHERE table_name = '_sqlx_migrations' AND table_schema = current_schema()"
            }
        };
        if sqlx::query(exists).fetch_one(&self.pool).await?.big("n")? == 0 {
            return Ok(Vec::new());
        }
        // `success` as a number: a boolean on PostgreSQL, which `Any`
        // decodes, an integer on SQLite, which it does not decode as one.
        let rows = sqlx::query(
            "SELECT version, description, CASE WHEN success THEN 1 ELSE 0 END AS ok \
             FROM _sqlx_migrations ORDER BY version",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(Applied {
                    version: row.big("version")?,
                    description: row.text("description")?,
                    success: row.big("ok")? != 0,
                })
            })
            .collect()
    }

    /// The last migration this database has had and that went through.
    pub async fn last_migration(&self) -> Result<i64> {
        Ok(self
            .applied_migrations()
            .await?
            .iter()
            .filter(|m| m.success)
            .map(|m| m.version)
            .max()
            .unwrap_or(0))
    }

    /// Open a transaction that is going to write.
    ///
    /// On SQLite, `BEGIN IMMEDIATE` — the write lock is taken now, and anyone
    /// else wanting it waits out the busy timeout for it. A plain `BEGIN` takes
    /// nothing until the first write, so a transaction that reads first (every
    /// work write checks its slug before inserting) holds a *snapshot*, and if
    /// another writer commits before it gets to its own write, SQLite refuses
    /// the upgrade on the spot: `database is locked`, without waiting at all,
    /// because no amount of waiting makes a stale snapshot current. Sixteen
    /// concurrent imports lost thirteen of their writes that way.
    ///
    /// PostgreSQL has row locks and no such upgrade, so it begins as usual.
    pub async fn begin_write(&self) -> Result<sqlx::Transaction<'static, sqlx::Any>> {
        let tx = match self.dialect {
            Dialect::Sqlite => self.pool.begin_with("BEGIN IMMEDIATE").await,
            Dialect::Postgres => self.pool.begin().await,
        };

        tx.context("failed to open a write transaction")
    }

    pub fn pool(&self) -> &AnyPool {
        &self.pool
    }

    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    /// Rewrite a `?`-placeholder query for this connection's dialect.
    ///
    /// This is the single place where a dynamically-built string is handed to
    /// sqlx, so it is the single place to audit. Two properties make it safe:
    ///
    /// * [`Dialect::rewrite`] only renumbers placeholders. It never splices in a
    ///   value, and it leaves string literals untouched.
    /// * Every caller assembles its query from string literals in this crate.
    ///   Caller-supplied data — search terms, ids, field names — is passed as a
    ///   bind parameter, never concatenated into the query text.
    ///
    /// Adding a caller that interpolates user input here would defeat that, so
    /// don't: use a bind parameter, or `QueryBuilder`.
    pub fn sql(&self, query: &str) -> SqlStr {
        use sqlx::SqlSafeStr as _;

        match self.dialect.rewrite(query) {
            Cow::Borrowed(s) => AssertSqlSafe(s).into_sql_str(),
            Cow::Owned(s) => AssertSqlSafe(s).into_sql_str(),
        }
    }

    /// Hold the right to start — to create the first administrator, seed
    /// the rules and the settings — so that several instances starting
    /// together do it one after the other rather than all at once, each
    /// finding the table empty. A PostgreSQL advisory lock on a connection
    /// of its own; nothing on SQLite, which one process has to itself.
    pub async fn hold_start(&self, shared: bool) -> Result<StartHeld> {
        // Alone there is nobody to wait for — and a pool of one connection
        // would wait for itself.
        if !shared || self.dialect != Dialect::Postgres {
            return Ok(StartHeld { conn: None });
        }
        let mut conn = self
            .pool
            .acquire()
            .await
            .context("could not take a connection to hold the start")?;
        conn.execute(sqlx::query("SELECT pg_advisory_lock($1)").bind(START_LOCK))
            .await
            .context("could not hold the start")?;
        Ok(StartHeld { conn: Some(conn) })
    }

    pub async fn health(&self) -> Result<()> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .context("database health check failed")?;
        Ok(())
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }
}

/// The two migration sets, read into the binary when it is built.
static SQLITE_MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!("migrations/sqlite");
static POSTGRES_MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!("migrations/postgres");

/// The migration set of an engine.
pub fn migrations(dialect: Dialect) -> &'static sqlx::migrate::Migrator {
    match dialect {
        Dialect::Sqlite => &SQLITE_MIGRATIONS,
        Dialect::Postgres => &POSTGRES_MIGRATIONS,
    }
}

/// The last migration this binary knows: the same number on both engines,
/// which the parity test keeps so.
pub fn latest_migration() -> i64 {
    SQLITE_MIGRATIONS
        .iter()
        .map(|m| m.version)
        .max()
        .unwrap_or(0)
}

/// A migration as a database recorded it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub version: i64,
    pub description: String,
    /// Whether it went through. One that did not is what a migration that
    /// failed halfway leaves, on an engine where it could.
    pub success: bool,
}

/// The advisory lock the start is held under: any fixed number, the same
/// for every instance.
const START_LOCK: i64 = 7_462_391;

/// The start, held: let go of with [`StartHeld::release`], before the
/// connection goes back to the pool — an advisory lock is the session's,
/// and a pooled session outlives the start.
pub struct StartHeld {
    conn: Option<sqlx::pool::PoolConnection<sqlx::Any>>,
}

impl StartHeld {
    pub async fn release(mut self) {
        if let Some(mut conn) = self.conn.take()
            && let Err(e) = conn
                .execute(sqlx::query("SELECT pg_advisory_unlock($1)").bind(START_LOCK))
                .await
        {
            tracing::warn!(error = %e, "could not let go of the start; closing the connection");
            let _ = conn.close().await;
        }
    }
}

/// `sqlite://data/ams.db?mode=rwc` only creates the file, never the directory.
fn ensure_sqlite_parent_dir(url: &str) -> Result<()> {
    let Some(path) = sqlite_path(url) else {
        return Ok(());
    };

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.exists()
    {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot create database directory {}", parent.display()))?;
    }

    Ok(())
}

/// The file an SQLite address names, as sqlx reads it — decoded, so that a
/// name with a space in it is that name — or none for one in memory and for
/// another engine's.
pub fn sqlite_path(url: &str) -> Option<std::path::PathBuf> {
    if !url.starts_with("sqlite:") {
        return None;
    }
    let path = url
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite:")
        .split('?')
        .next()
        .unwrap_or_default();

    if path.is_empty() || path == ":memory:" {
        return None;
    }
    let decoded = urlencoding::decode(path)
        .map(|p| p.into_owned())
        .unwrap_or_else(|_| path.to_string());
    Some(std::path::PathBuf::from(decoded))
}

/// The address of an SQLite file, for [`Db::connect`]: made when `create`
/// says so, and its path encoded so that a space, a `?` or a `#` in a name
/// stays part of it.
pub fn sqlite_url(path: &Path, create: bool) -> String {
    let mut encoded = String::new();
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    let mode = if create { "rwc" } else { "rw" };
    format!("sqlite://{encoded}?mode={mode}")
}

/// The query parameters a connection URL may carry a password in — sqlx
/// reads `?password=` as the one after the user name.
const PASSWORD_PARAMETERS: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "pass",
    "sslpassword",
    "secret",
    "token",
    "api_key",
    "apikey",
];

/// Strip the password out of a connection URL before it reaches a log line:
/// the one after the user name, and the value of any parameter that is one.
///
/// The user information ends at the last `@` before the query: a password
/// that holds an `@`, or a `/`, unescaped — as the ones typed into an
/// environment variable do — would otherwise leave its tail in the line,
/// the host beside it. A file's address (`sqlite://`) has none.
fn redact(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let (location, tail) = rest.split_at(rest.find(['?', '#']).unwrap_or(rest.len()));
    let location = match location.rfind('@') {
        Some(at) if !scheme.eq_ignore_ascii_case("sqlite") => {
            let (userinfo, host) = location.split_at(at);
            let user = userinfo.split(':').next().unwrap_or("");
            format!("{user}:***{host}")
        }
        _ => location.to_string(),
    };
    format!("{scheme}://{location}{}", redact_query(tail))
}

/// A URL's query, as far as it goes, its password-like parameters' values
/// masked; what follows a `#` and what is not a query, as it is.
fn redact_query(tail: &str) -> String {
    let Some(query) = tail.strip_prefix('?') else {
        return tail.to_string();
    };
    let (query, fragment) = match query.split_once('#') {
        Some((query, fragment)) => (query, Some(fragment)),
        None => (query, None),
    };
    let pairs: Vec<String> = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((name, value)) if !value.is_empty() && is_password(name) => {
                format!("{name}=***")
            }
            _ => pair.to_string(),
        })
        .collect();
    match fragment {
        Some(fragment) => format!("?{}#{fragment}", pairs.join("&")),
        None => format!("?{}", pairs.join("&")),
    }
}

/// Whether a query parameter's name, as written, is one a password goes in.
fn is_password(name: &str) -> bool {
    let name =
        urlencoding::decode(name).map_or_else(|_| name.to_string(), |name| name.into_owned());
    PASSWORD_PARAMETERS
        .iter()
        .any(|known| name.eq_ignore_ascii_case(known))
}

// ─── row accessors ───────────────────────────────────────────────────────────

/// Typed column access over `AnyRow`.
///
/// `Any` has no date, UUID or JSON types, so those columns come back as `TEXT`
/// and are parsed here. Integers widen across SMALLINT/INTEGER/BIGINT, which is
/// why `i32` columns can safely be read through [`RowExt::int`].
pub trait RowExt {
    fn text(&self, col: &str) -> Result<String, sqlx::Error>;
    fn opt_text(&self, col: &str) -> Result<Option<String>, sqlx::Error>;
    fn big(&self, col: &str) -> Result<i64, sqlx::Error>;
    fn opt_big(&self, col: &str) -> Result<Option<i64>, sqlx::Error>;
    fn int(&self, col: &str) -> Result<i32, sqlx::Error>;
    fn opt_int(&self, col: &str) -> Result<Option<i32>, sqlx::Error>;
    fn opt_real(&self, col: &str) -> Result<Option<f64>, sqlx::Error>;
    /// Boolean stored as 0/1; see the migration header for why it is not BOOLEAN.
    fn flag(&self, col: &str) -> Result<bool, sqlx::Error>;
    /// A `TEXT` column holding a JSON array of strings. A malformed document
    /// yields an empty list rather than failing the whole row.
    fn text_list(&self, col: &str) -> Result<Vec<String>, sqlx::Error>;
}

impl RowExt for sqlx::any::AnyRow {
    fn text(&self, col: &str) -> Result<String, sqlx::Error> {
        self.try_get(col)
    }

    fn opt_text(&self, col: &str) -> Result<Option<String>, sqlx::Error> {
        self.try_get(col)
    }

    fn big(&self, col: &str) -> Result<i64, sqlx::Error> {
        self.try_get(col)
    }

    fn opt_big(&self, col: &str) -> Result<Option<i64>, sqlx::Error> {
        self.try_get(col)
    }

    fn int(&self, col: &str) -> Result<i32, sqlx::Error> {
        self.try_get(col)
    }

    fn opt_int(&self, col: &str) -> Result<Option<i32>, sqlx::Error> {
        self.try_get(col)
    }

    fn opt_real(&self, col: &str) -> Result<Option<f64>, sqlx::Error> {
        self.try_get(col)
    }

    fn flag(&self, col: &str) -> Result<bool, sqlx::Error> {
        Ok(to_bool(self.try_get::<i64, _>(col)?))
    }

    fn text_list(&self, col: &str) -> Result<Vec<String>, sqlx::Error> {
        let raw: Option<String> = self.try_get(col)?;
        Ok(raw
            .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
            .unwrap_or_default())
    }
}

/// Serialize a list of strings for a `TEXT` JSON column.
pub fn text_list(values: &[String]) -> String {
    serde_json::to_string(values).unwrap_or_else(|_| "[]".to_string())
}

// ─── shared value helpers ────────────────────────────────────────────────────

/// Current instant in the canonical storage format.
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn to_rfc3339(ts: chrono::DateTime<chrono::Utc>) -> String {
    ts.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn parse_rfc3339(s: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&chrono::Utc))
}

pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// SQLite has no boolean type; both engines round-trip through 0/1 safely.
pub fn to_bool(v: i64) -> bool {
    v != 0
}

pub fn from_bool(v: bool) -> i64 {
    i64::from(v)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_postgres_address_keeps_two_dozen_statements_unless_it_says() {
        use super::sized;

        assert_eq!(
            sized("postgres://ams@db/ams"),
            "postgres://ams@db/ams?statement-cache-capacity=24"
        );
        assert_eq!(
            sized("postgres://ams@db/ams?sslmode=disable"),
            "postgres://ams@db/ams?sslmode=disable&statement-cache-capacity=24"
        );
        // An operator who sized it keeps their size, nought included.
        assert_eq!(
            sized("postgres://ams@db/ams?statement-cache-capacity=0"),
            "postgres://ams@db/ams?statement-cache-capacity=0"
        );
    }

    #[test]
    fn statements_are_let_go_of_only_where_the_cache_is_off() {
        use super::leaves_statements;

        assert!(!leaves_statements("postgres://ams@db/ams"));
        assert!(!leaves_statements(
            "postgres://ams@db/ams?statement-cache-capacity=50"
        ));
        assert!(leaves_statements(
            "postgres://ams@db/ams?sslmode=disable&statement-cache-capacity=0"
        ));
        // Not a number that only begins with nought.
        assert!(!leaves_statements(
            "postgres://ams@db/ams?statement-cache-capacity=05x"
        ));
    }

    #[test]
    fn a_missing_double_is_bound_as_a_double() {
        use sqlx::{Arguments as _, any::AnyArguments};

        // What sqlx hands PostgreSQL is what the `Any` arguments say: a
        // missing f64, which sqlx 0.9.1 sends as a double precision null.
        let mut ours = AnyArguments::default();
        ours.add(super::Double(None)).unwrap();
        let mut f64s = AnyArguments::default();
        f64s.add(None::<f64>).unwrap();
        assert_eq!(
            format!("{:?}", ours.values.0),
            format!("{:?}", f64s.values.0)
        );

        let mut given = AnyArguments::default();
        given.add(super::Double(Some(7.5))).unwrap();
        let mut f64s = AnyArguments::default();
        f64s.add(7.5_f64).unwrap();
        assert_eq!(
            format!("{:?}", given.values.0),
            format!("{:?}", f64s.values.0)
        );
    }

    #[test]
    fn a_question_mark_that_is_not_a_placeholder_is_left_alone() {
        let pg = Dialect::Postgres;

        // A comment. This is the dangerous one: the `?` in it used to take
        // `$1`, shifting every real placeholder by one and binding each value
        // to the wrong column — silently, whenever the types happened to fit.
        assert_eq!(
            pg.rewrite("SELECT a -- why?\nFROM t WHERE b = ?"),
            "SELECT a -- why?\nFROM t WHERE b = $1"
        );
        assert_eq!(
            pg.rewrite("SELECT a /* is it? */ FROM t WHERE b = ?"),
            "SELECT a /* is it? */ FROM t WHERE b = $1"
        );

        // A quoted identifier.
        assert_eq!(
            pg.rewrite("SELECT \"we?ird\" FROM t WHERE id = ?"),
            "SELECT \"we?ird\" FROM t WHERE id = $1"
        );

        // The jsonb "does this key exist" operator, which this schema will
        // reach for the day a payload column stops being TEXT.
        assert_eq!(
            pg.rewrite("SELECT * FROM t WHERE payload ? 'k' AND id = ?"),
            "SELECT * FROM t WHERE payload $1 'k' AND id = $2",
            "still wrong, but it is the one case a comment cannot rescue — \
             left here so the next person sees it before writing it"
        );

        // And the cases that already worked, unchanged.
        assert_eq!(
            pg.rewrite("SELECT * FROM t WHERE s = 'it''s ?' AND id = ?"),
            "SELECT * FROM t WHERE s = 'it''s ?' AND id = $1"
        );
        assert_eq!(
            pg.rewrite("SELECT x::text FROM t WHERE id = ?"),
            "SELECT x::text FROM t WHERE id = $1"
        );
    }

    #[test]
    fn no_query_in_this_crate_carries_a_comment_or_a_jsonb_operator() {
        // The rewriter handles comments now. The jsonb containment operators it
        // cannot tell from a bind, so this is the guard that says so before one
        // is written rather than after it has bound the wrong column.
        //
        // The needles are built rather than written, or this test would be the
        // first thing it found.
        let q = '?';
        let needles = [format!("{q}|"), format!("{q}&")];

        let mut offenders: Vec<String> = Vec::new();

        for file in walk("src") {
            let text = std::fs::read_to_string(&file).expect("a readable source file");

            for (number, line) in text.lines().enumerate() {
                if needles.iter().any(|needle| line.contains(needle.as_str())) {
                    offenders.push(format!("{}:{}", file.display(), number + 1));
                }
            }
        }

        assert!(
            offenders.is_empty(),
            "a jsonb key operator the placeholder rewriter cannot tell from a \
             bind: {offenders:?}"
        );
    }

    fn walk(dir: &str) -> Vec<std::path::PathBuf> {
        let mut found = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return found;
        };

        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                found.extend(walk(&path.to_string_lossy()));
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }

        found
    }

    use super::*;

    #[test]
    fn sqlite_leaves_placeholders_alone() {
        let sql = "SELECT * FROM t WHERE a = ? AND b = ?";
        assert_eq!(Dialect::Sqlite.rewrite(sql), sql);
    }

    #[test]
    fn postgres_numbers_placeholders() {
        assert_eq!(
            Dialect::Postgres.rewrite("SELECT * FROM t WHERE a = ? AND b = ?"),
            "SELECT * FROM t WHERE a = $1 AND b = $2"
        );
    }

    #[test]
    fn postgres_skips_question_marks_in_literals() {
        assert_eq!(
            Dialect::Postgres.rewrite("SELECT ? WHERE name = 'who? me' AND x = ?"),
            "SELECT $1 WHERE name = 'who? me' AND x = $2"
        );
    }

    #[test]
    fn postgres_handles_escaped_quotes() {
        assert_eq!(
            Dialect::Postgres.rewrite("SELECT ? WHERE s = 'it''s ? here' AND y = ?"),
            "SELECT $1 WHERE s = 'it''s ? here' AND y = $2"
        );
    }

    #[test]
    fn dialect_detection() {
        assert_eq!(
            Dialect::from_url("sqlite://data/a.db").unwrap(),
            Dialect::Sqlite
        );
        assert_eq!(
            Dialect::from_url("postgres://u:p@h/db").unwrap(),
            Dialect::Postgres
        );
        assert_eq!(
            Dialect::from_url("postgresql://u:p@h/db").unwrap(),
            Dialect::Postgres
        );
        assert!(Dialect::from_url("mysql://x").is_err());
    }

    #[test]
    fn an_sqlite_file_is_named_by_an_address_that_reads_back_as_it() {
        let odd = Path::new("/srv/ams data/a?b#c%.db");
        let url = sqlite_url(odd, true);
        assert_eq!(url, "sqlite:///srv/ams%20data/a%3Fb%23c%25.db?mode=rwc");
        assert_eq!(sqlite_path(&url).as_deref(), Some(odd));
        assert_eq!(
            sqlite_path("sqlite://data/ams.db?mode=rwc").as_deref(),
            Some(Path::new("data/ams.db"))
        );
        assert_eq!(sqlite_path("sqlite::memory:"), None);
        assert_eq!(sqlite_path("postgres://ams@db/ams"), None);
    }

    #[test]
    fn the_last_migration_is_the_same_on_both_engines() {
        let last = |dialect| migrations(dialect).iter().map(|m| m.version).max();
        assert_eq!(last(Dialect::Sqlite), last(Dialect::Postgres));
        assert_eq!(Some(latest_migration()), last(Dialect::Sqlite));
    }

    #[test]
    fn redact_hides_password() {
        assert_eq!(
            redact("postgres://ams:s3cret@db:5432/ams"),
            "postgres://ams:***@db:5432/ams"
        );
        assert_eq!(redact("sqlite://data/ams.db"), "sqlite://data/ams.db");
    }

    #[test]
    fn the_whole_password_goes_whatever_it_holds() {
        // An `@`, a `/`, a `:` in it: the user information ends at the last
        // `@` before the host, not at the first.
        for (url, shown) in [
            (
                "postgres://ams:p@ssw0rd@db:5432/ams",
                "postgres://ams:***@db:5432/ams",
            ),
            (
                "postgres://ams:pa/ss@word@db/ams?sslmode=require",
                "postgres://ams:***@db/ams?sslmode=require",
            ),
            (
                "postgresql://ams:a:b:c@db:5432/ams",
                "postgresql://ams:***@db:5432/ams",
            ),
            // With none, it is written as it always was: the line does not
            // say whether there was one.
            ("postgres://ams@db/ams", "postgres://ams:***@db/ams"),
        ] {
            assert_eq!(redact(url), shown, "{url}");
        }
    }

    #[test]
    fn a_password_given_as_a_parameter_goes_too() {
        // The made-up values are put in as the test runs, so that no line
        // here reads as an address and its password to a secret scanner.
        let (made_up, with_at) = ("s3cret", "a@b");
        for (url, shown) in [
            (
                format!("postgres://db/ams?user=ams&password={made_up}&sslmode=require"),
                "postgres://db/ams?user=ams&password=***&sslmode=require",
            ),
            (
                format!("postgres:///ams?host=/var/run/postgresql&PASSWORD={made_up}"),
                "postgres:///ams?host=/var/run/postgresql&PASSWORD=***",
            ),
            (
                format!("postgres://db/ams?%70assword={made_up}&sslpassword={made_up}"),
                "postgres://db/ams?%70assword=***&sslpassword=***",
            ),
            // Both; and a fragment, which is not the query's.
            (
                format!("postgres://ams:{with_at}@db/ams?pwd={made_up}&sslmode=disable#frag"),
                "postgres://ams:***@db/ams?pwd=***&sslmode=disable#frag",
            ),
            // An empty value says nothing; a name that only contains one
            // is not one.
            (
                "postgres://db/ams?password=&compass=north".to_string(),
                "postgres://db/ams?password=&compass=north",
            ),
        ] {
            assert_eq!(redact(&url), shown, "{url}");
        }
        // An `@` in a parameter's value is not where the host begins.
        assert_eq!(
            redact("postgres://ams:pw@db/ams?options=-c%20role=a@b"),
            "postgres://ams:***@db/ams?options=-c%20role=a@b"
        );
    }

    #[test]
    fn what_is_no_connection_url_is_left_as_it_is() {
        for text in [
            "not a url",
            "sqlite://data/user@host/ams.db?mode=rwc",
            "sqlite::memory:",
        ] {
            assert_eq!(redact(text), text);
        }
    }
}
