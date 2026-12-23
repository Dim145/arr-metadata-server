//! The reference lists the relays keep in the database (migration 0047):
//! TMDB's configuration, genres, certifications and watch-provider regions,
//! TheTVDB's languages, genres, types and statuses — what a client asks for
//! first and cannot start without. Read when the service fails and the
//! memory holds nothing, not even a stale copy (`api::relay::stand_in`).
//!
//! Never AniList's: its terms want nothing stored, and the table refuses
//! any relay but TMDB's and TheTVDB's. Nothing older than [`KEEP_DAYS`]
//! stands in for a service that fails ([`cutoff`]); none is deleted for its
//! age all the same — each is written over when its service answers it
//! again, and a relay that never asks its service (`local-only`) answers
//! with the one kept, however old (`api::relay::reference_kept`). No relay
//! keeps more than [`MOST_ROWS`], the oldest going first ([`write`]).

use anyhow::Result;

use crate::db::{Db, RowExt, to_rfc3339};

/// The most days a document stands in for a service that fails: TMDB's
/// terms allow six months, and TheTVDB's lists keep to the same rule. Not
/// how long it is kept: nothing deletes one for its age.
pub const KEEP_DAYS: i64 = 180;

/// The most documents one relay keeps. Its reference lists are a few dozen,
/// each in the handful of languages its clients read it in: well under this.
/// What asks for more — the same lists asked in a language made up for each
/// request — is not a client, and finds the oldest gone to make room.
pub const MOST_ROWS: i64 = 512;

/// A document kept, as the service answered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub content_type: String,
    /// The document as the service wrote it: JSON.
    pub body: String,
    /// When the service answered it, RFC 3339.
    pub fetched_at: String,
}

/// The instant before which a document no longer stands in: [`KEEP_DAYS`]
/// ago.
pub fn cutoff() -> String {
    to_rfc3339(chrono::Utc::now() - chrono::TimeDelta::days(KEEP_DAYS))
}

/// Keep a document `relay` was answered — `tmdb` or `tvdb` — under `key`,
/// in place of whatever was kept under it; and, past [`MOST_ROWS`] of that
/// relay's, let the oldest go — by the instant each was fetched at, so a
/// document answered now is the last to be let go.
pub async fn write(db: &Db, relay: &str, key: &str, document: &Document) -> Result<()> {
    sqlx::query(db.sql(
        "INSERT INTO relay_document (relay, cache_key, content_type, body, fetched_at)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (relay, cache_key) DO UPDATE
         SET content_type = excluded.content_type, body = excluded.body,
             fetched_at = excluded.fetched_at",
    ))
    .bind(relay)
    .bind(key)
    .bind(&document.content_type)
    .bind(&document.body)
    .bind(&document.fetched_at)
    .execute(db.pool())
    .await?;

    sqlx::query(db.sql(
        "DELETE FROM relay_document
          WHERE relay = ?
            AND cache_key NOT IN (
                SELECT cache_key FROM relay_document
                 WHERE relay = ?
                 ORDER BY fetched_at DESC, cache_key
                 LIMIT ?)",
    ))
    .bind(relay)
    .bind(relay)
    .bind(MOST_ROWS)
    .execute(db.pool())
    .await?;
    Ok(())
}

/// The document `relay` kept under `key`, unless it was fetched before
/// `not_before` — [`cutoff`], for one that may still stand in; the empty
/// string, for one of any age.
pub async fn read(db: &Db, relay: &str, key: &str, not_before: &str) -> Result<Option<Document>> {
    let row = sqlx::query(db.sql(
        "SELECT content_type, body, fetched_at FROM relay_document
          WHERE relay = ? AND cache_key = ? AND fetched_at >= ?",
    ))
    .bind(relay)
    .bind(key)
    .bind(not_before)
    .fetch_optional(db.pool())
    .await?;

    row.map(|row| {
        Ok(Document {
            content_type: row.text("content_type")?,
            body: row.text("body")?,
            fetched_at: row.text("fetched_at")?,
        })
    })
    .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{now, testing::db};

    fn document(body: &str, fetched_at: &str) -> Document {
        Document {
            content_type: "application/json;charset=utf-8".into(),
            body: body.into(),
            fetched_at: fetched_at.into(),
        }
    }

    #[tokio::test]
    async fn a_reference_list_is_kept_read_back_and_written_over() {
        let db = db().await;
        let key = "https://api.themoviedb.org:/3/genre/movie/list?language=fr-FR";
        assert_eq!(read(&db, "tmdb", key, &cutoff()).await.unwrap(), None);

        let first = document(r#"{"genres":[{"id":28,"name":"Action"}]}"#, &now());
        write(&db, "tmdb", key, &first).await.unwrap();
        assert_eq!(
            read(&db, "tmdb", key, &cutoff()).await.unwrap(),
            Some(first)
        );
        // Another relay's, and another key, are other documents.
        assert_eq!(read(&db, "tvdb", key, &cutoff()).await.unwrap(), None);
        assert_eq!(
            read(&db, "tmdb", "/3/genre/tv/list", &cutoff())
                .await
                .unwrap(),
            None
        );

        let second = document(r#"{"genres":[]}"#, &now());
        write(&db, "tmdb", key, &second).await.unwrap();
        assert_eq!(
            read(&db, "tmdb", key, &cutoff()).await.unwrap(),
            Some(second)
        );
    }

    #[tokio::test]
    async fn a_list_past_six_months_no_longer_stands_in_and_is_kept_all_the_same() {
        let db = db().await;
        let old = to_rfc3339(chrono::Utc::now() - chrono::TimeDelta::days(KEEP_DAYS + 1));
        let recent = to_rfc3339(chrono::Utc::now() - chrono::TimeDelta::days(KEEP_DAYS - 1));
        write(&db, "tvdb", "/v4/languages", &document("[]", &old))
            .await
            .unwrap();
        write(&db, "tvdb", "/v4/genres", &document("[]", &recent))
            .await
            .unwrap();

        assert_eq!(
            read(&db, "tvdb", "/v4/languages", &cutoff()).await.unwrap(),
            None,
            "past standing in"
        );
        assert!(
            read(&db, "tvdb", "/v4/genres", &cutoff())
                .await
                .unwrap()
                .is_some()
        );

        // Kept whatever its age, for a relay that asks nobody; and another
        // list written beside it takes nothing away.
        write(&db, "tvdb", "/v4/countries", &document("[]", &now()))
            .await
            .unwrap();
        write(&db, "tmdb", "/3/configuration", &document("{}", &now()))
            .await
            .unwrap();
        assert_eq!(
            read(&db, "tvdb", "/v4/languages", "")
                .await
                .unwrap()
                .map(|kept| kept.fetched_at),
            Some(old)
        );
        assert_eq!(rows_of(&db, "tvdb").await, 3);
    }

    async fn rows_of(db: &Db, relay: &str) -> i64 {
        sqlx::query_scalar(db.sql("SELECT COUNT(*) FROM relay_document WHERE relay = ?"))
            .bind(relay)
            .fetch_one(db.pool())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_relay_keeps_no_more_than_its_share_and_the_oldest_go_first() {
        let db = db().await;
        // A day old and younger, each a minute after the one before.
        let at = |n: i64| {
            to_rfc3339(
                chrono::Utc::now() - chrono::TimeDelta::days(1) + chrono::TimeDelta::minutes(n),
            )
        };
        let key = |n: i64| format!("/3/genre/movie/list?language=l{n}");
        let surplus = 20;
        for n in 0..MOST_ROWS + surplus {
            write(&db, "tmdb", &key(n), &document("{}", &at(n)))
                .await
                .unwrap();
        }
        // The other relay's share is its own.
        write(&db, "tvdb", "/v4/languages", &document("[]", &at(0)))
            .await
            .unwrap();

        assert_eq!(rows_of(&db, "tmdb").await, MOST_ROWS);
        assert_eq!(rows_of(&db, "tvdb").await, 1);
        for gone in [0, surplus - 1] {
            assert_eq!(
                read(&db, "tmdb", &key(gone), &cutoff()).await.unwrap(),
                None,
                "{gone}, among the oldest"
            );
        }
        for kept in [surplus, MOST_ROWS + surplus - 1] {
            assert!(
                read(&db, "tmdb", &key(kept), &cutoff())
                    .await
                    .unwrap()
                    .is_some(),
                "{kept}, among the youngest"
            );
        }

        // A list written over is the same row, and costs the others nothing;
        // once more, it is the youngest of them all.
        write(&db, "tmdb", &key(surplus), &document("[1]", &now()))
            .await
            .unwrap();
        assert_eq!(rows_of(&db, "tmdb").await, MOST_ROWS);
        write(&db, "tmdb", "/3/configuration", &document("{}", &now()))
            .await
            .unwrap();
        assert_eq!(rows_of(&db, "tmdb").await, MOST_ROWS);
        assert!(
            read(&db, "tmdb", "/3/configuration", &cutoff())
                .await
                .unwrap()
                .is_some()
        );
        assert_eq!(
            read(&db, "tmdb", &key(surplus), &cutoff())
                .await
                .unwrap()
                .map(|kept| kept.body),
            Some("[1]".into()),
            "written over, so no longer the oldest"
        );
        assert_eq!(
            read(&db, "tmdb", &key(surplus + 1), &cutoff())
                .await
                .unwrap(),
            None,
            "the oldest now"
        );
    }

    #[tokio::test]
    async fn anilist_is_never_kept() {
        let db = db().await;
        assert!(
            write(&db, "anilist", "q", &document("{}", &now()))
                .await
                .is_err(),
            "the table refuses any relay but TMDB's and TheTVDB's"
        );
    }
}
