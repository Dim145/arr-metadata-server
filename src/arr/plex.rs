//! The operator's own Plex Media Server, asked to refresh an item.
//!
//! A library of Plex's whose agent is this server's provider
//! ([`crate::api::plex`]) shows what the provider answered when Plex last
//! asked: at a scan, at its own refresh every few days, or when somebody
//! presses *Refresh Metadata* there. Asked here to refresh the item, it calls
//! the provider again at once — for the series or the film, and for all that
//! is under it.
//!
//! Three reads and one write are all Plex is ever asked, each carrying
//! `X-Plex-Token` and `Accept: application/json`:
//!
//! - `GET /identity` — who answers, and in which version. Plex answers it to
//!   anybody, so a test asks for the libraries too;
//! - `GET /library/sections` — its libraries. Those whose `agent` is this
//!   provider's identifier ([`IDENTIFIER`]) are looked at, and no other;
//! - `GET /library/sections/{key}/all?guid=` — the items of one library
//!   filed under a GUID, `tv.plex.agents.custom.arrmetadataserver://show/show-tvdb-81189`;
//! - `PUT /library/metadata/{ratingKey}/refresh` — an item, by Plex's own
//!   key for it, asked to refresh.
//!
//! Nothing else, ever: no scan of a library, no match and no unmatch, no
//! edit, no delete. The two numbers put into a path — a library's key, an
//! item's ratingKey — are read as numbers and written as numbers, so that
//! nothing Plex answers can turn one of these calls into another.
//!
//! The address and the token are an administrator's, set on the Sonarr,
//! Radarr & Plex page (`arr.plexUrl`, `arr.plexToken`) and reached as
//! Sonarr's and Radarr's are: see [`super::client`].

use anyhow::{Result, bail};
use serde_json::Value;

use super::client::{App, Connection, SHORT, Status};
use crate::{
    domain::{MediaItem, MediaKind},
    wire::plex::{IDENTIFIER, Key, Work},
};

/// What a Plex Media Server is called in a status.
pub const NAME: &str = "Plex Media Server";

/// A Plex Media Server, as this server reaches it.
#[derive(Clone, Copy, Debug)]
pub struct Server<'a>(&'a Connection);

/// One of its libraries that takes its metadata from this server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    /// Plex's own key for it, which its address is made of.
    key: i64,
    /// Films or series: Plex's `movie` or `show`.
    pub kind: MediaKind,
    pub title: String,
}

impl Library {
    /// A library as Plex lists it, when its agent is this provider and it
    /// holds films or series. One of another agent holds nothing this server
    /// answered for, and is not looked at.
    fn read(entry: &Value) -> Option<Self> {
        if entry.get("agent").and_then(Value::as_str) != Some(IDENTIFIER) {
            return None;
        }
        let kind = match entry.get("type").and_then(Value::as_str)? {
            "movie" => MediaKind::Movie,
            "show" => MediaKind::Series,
            _ => return None,
        };
        Some(Self {
            key: number(entry.get("key")?)?,
            kind,
            title: entry
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string(),
        })
    }
}

impl<'a> Server<'a> {
    /// A connection as a Plex Media Server's, when it is one.
    pub fn of(connection: &'a Connection) -> Option<Self> {
        (connection.app == App::Plex).then_some(Self(connection))
    }

    /// Who answers at the address, in which version, and which of its
    /// libraries take their metadata here. `/identity` is answered to
    /// anybody: the libraries are not, and say whether the token is taken.
    pub async fn status(&self) -> Result<Status> {
        let identity = self.0.get("identity", &[], SHORT).await?;
        let said = |name: &str| {
            identity
                .get("MediaContainer")
                .and_then(|container| container.get(name))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
        };
        // Both, or something else answered that speaks JSON.
        let (Some(version), Some(_)) = (said("version"), said("machineIdentifier")) else {
            bail!("it answered without a version: is this Plex's address?");
        };
        let libraries = self.libraries().await?;

        Ok(Status {
            app_name: NAME.to_string(),
            version: version.to_string(),
            instance_name: None,
            libraries: Some(libraries.into_iter().map(|library| library.title).collect()),
        })
    }

    /// Its libraries that take their metadata from this server.
    pub async fn libraries(&self) -> Result<Vec<Library>> {
        let answer = self.0.get("library/sections", &[], SHORT).await?;
        let Some(container) = answer.get("MediaContainer").filter(|c| c.is_object()) else {
            bail!("it answered something other than its libraries: is this Plex's address?");
        };
        Ok(listed(container, "Directory")
            .filter_map(Library::read)
            .collect())
    }

    /// The items of a library filed under this GUID, by Plex's own keys for
    /// them: one, or none — or two, where Plex was left with a duplicate.
    ///
    /// Each answer is compared with the GUID asked for: a filter Plex did
    /// not apply would hand back the whole library, every item of which
    /// would then be refreshed.
    pub async fn held(&self, library: &Library, guid: &str) -> Result<Vec<i64>> {
        let answer = self
            .0
            .get(
                &format!("library/sections/{}/all", library.key),
                &[("guid", guid.to_string())],
                SHORT,
            )
            .await?;
        Ok(answer
            .get("MediaContainer")
            .map(|container| listed(container, "Metadata"))
            .into_iter()
            .flatten()
            .filter(|item| item.get("guid").and_then(Value::as_str) == Some(guid))
            .filter_map(|item| number(item.get("ratingKey")?))
            .collect())
    }

    /// Ask it to refresh an item, by its own key for it: the one call here
    /// that is not a read.
    pub async fn refresh(&self, rating_key: i64) -> Result<()> {
        self.0
            .put(&format!("library/metadata/{rating_key}/refresh"), SHORT)
            .await
    }
}

/// The entries of a list Plex leaves out when it is empty.
fn listed<'v>(container: &'v Value, name: &str) -> impl Iterator<Item = &'v Value> {
    container
        .get(name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// A number Plex writes as text — a library's key, an item's ratingKey —
/// when it is one: digits and nothing else, since it goes into a path.
fn number(value: &Value) -> Option<i64> {
    let number = match value {
        Value::String(text) if text.bytes().all(|b| b.is_ascii_digit()) => text.parse().ok()?,
        Value::Number(number) => number.as_i64()?,
        _ => return None,
    };
    (number > 0).then_some(number)
}

/// The GUIDs Plex may hold a work under, the likeliest first: the one of
/// the rating key a match is handed today ([`Work::of`]), then one for each
/// other id a key is made of. Plex keeps the key it was handed, so a series
/// matched while only TMDB knew it, or a work entered by hand and given its
/// ids since, is still filed under the older one.
pub fn guids(item: &MediaItem) -> Vec<String> {
    let ids = &item.external_ids;
    let named = match item.kind {
        MediaKind::Movie => vec![ids.tmdb.map(Work::Tmdb), ids.imdb.clone().map(Work::Imdb)],
        MediaKind::Series => vec![
            ids.tvdb.map(Work::Tvdb),
            ids.tmdb.map(Work::Tmdb),
            ids.fankai.map(Work::Fankai),
        ],
    };
    named
        .into_iter()
        .flatten()
        .chain([Work::Held(item.id.clone())])
        .map(|work| match item.kind {
            MediaKind::Movie => Key::Movie(work),
            MediaKind::Series => Key::Show(work),
        })
        .map(|key| key.guid())
        .collect()
}

/// The rating key a GUID of this provider ends with: what a row of the
/// history names the item by.
pub fn key_of(guid: &str) -> &str {
    guid.rsplit('/').next().unwrap_or(guid)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use parking_lot::Mutex;

    use super::*;
    use crate::{
        arr::client::tests::{Seen, stand_in},
        domain::ExternalIds,
    };

    /// A library of the stand-in's: its key, `movie` or `show`, its title,
    /// its agent, and its items — Plex's own key for each, and its GUID.
    pub struct Shelf {
        pub key: i64,
        pub kind: &'static str,
        pub title: &'static str,
        pub agent: &'static str,
        pub items: Vec<(i64, String)>,
    }

    impl Shelf {
        /// A library on this server's agent.
        pub fn ours(
            key: i64,
            kind: &'static str,
            title: &'static str,
            items: &[(i64, &str)],
        ) -> Self {
            Self {
                key,
                kind,
                title,
                agent: IDENTIFIER,
                items: items
                    .iter()
                    .map(|(rating_key, key)| (*rating_key, format!("{IDENTIFIER}://{kind}/{key}")))
                    .collect(),
            }
        }
    }

    /// How the stand-in misbehaves, when a test asks it to.
    #[derive(Clone, Copy, Default)]
    pub struct Flaws {
        /// The `guid` filter is not applied: every item of the library
        /// comes back.
        pub unfiltered: bool,
        /// Every refresh is answered `500`, with the token it was sent in
        /// the answer.
        pub repeats_the_token: bool,
    }

    /// A Plex Media Server small enough to read.
    pub struct StandIn {
        pub at: String,
        seen: Arc<Mutex<Vec<Seen>>>,
    }

    impl StandIn {
        /// Every request it was sent so far, in the order they came: a copy,
        /// so that no test holds the list while it asks for it again. The
        /// list is waited for a moment and no longer — a test that did hold
        /// it fails here, rather than never ending.
        pub fn asked(&self) -> Vec<Seen> {
            self.seen
                .try_lock_for(std::time::Duration::from_secs(5))
                .expect("the stand-in's requests are held elsewhere")
                .clone()
        }

        /// The requests that are none of the four this server may make:
        /// what every test ends on, and expects empty.
        pub fn strayed(&self) -> Vec<String> {
            self.asked()
                .iter()
                .filter(|request| !allowed(&request.method, &request.target))
                .map(|request| format!("{} {}", request.method, request.target))
                .collect()
        }

        /// The items asked to refresh, by Plex's keys, in the order asked.
        pub fn refreshed(&self) -> Vec<i64> {
            self.asked()
                .iter()
                .filter(|request| request.method == "PUT")
                .filter_map(|request| {
                    request
                        .target
                        .strip_prefix("/library/metadata/")?
                        .strip_suffix("/refresh")?
                        .parse()
                        .ok()
                })
                .collect()
        }

        /// The libraries whose items were asked for, by their keys.
        pub fn searched(&self) -> Vec<i64> {
            let mut keys: Vec<i64> = self
                .asked()
                .iter()
                .filter_map(|request| {
                    request
                        .target
                        .strip_prefix("/library/sections/")?
                        .split_once("/all")?
                        .0
                        .parse()
                        .ok()
                })
                .collect();
            keys.sort_unstable();
            keys.dedup();
            keys
        }
    }

    /// Whether a request is one of the four this server may make of Plex.
    fn allowed(method: &str, target: &str) -> bool {
        let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        match (method, path) {
            ("GET", "/identity" | "/library/sections") => query.is_empty(),
            ("GET", path) => {
                path.strip_prefix("/library/sections/")
                    .and_then(|rest| rest.strip_suffix("/all"))
                    .is_some_and(digits)
                    && query.starts_with("guid=")
                    && !query.contains('&')
            }
            ("PUT", path) => {
                path.strip_prefix("/library/metadata/")
                    .and_then(|rest| rest.strip_suffix("/refresh"))
                    .is_some_and(digits)
                    && query.is_empty()
            }
            _ => false,
        }
    }

    /// A stand-in holding these libraries, which takes this token alone.
    pub async fn plex(token: &'static str, shelves: Vec<Shelf>) -> StandIn {
        plex_with(token, shelves, Flaws::default()).await
    }

    pub async fn plex_with(token: &'static str, shelves: Vec<Shelf>, flaws: Flaws) -> StandIn {
        let (at, seen) = stand_in(Arc::new(move |request: &Seen| {
            if !allowed(&request.method, &request.target) {
                return (500, "not a call this server may make".to_string());
            }
            let (path, query) = request
                .target
                .split_once('?')
                .unwrap_or((request.target.as_str(), ""));
            if path == "/identity" {
                return (
                    200,
                    r#"{"MediaContainer":{"size":0,"claimed":true,"machineIdentifier":"0f1e2d3c4b5a69788796a5b4c3d2e1f001234567","version":"1.43.6.10300-0a1b2c3d4"}}"#
                        .to_string(),
                );
            }
            if request.token.as_deref() != Some(token) {
                return (401, "<html><head><title>Unauthorized</title></head></html>".to_string());
            }
            if path == "/library/sections" {
                let listed: Vec<Value> = shelves
                    .iter()
                    .map(|shelf| {
                        serde_json::json!({
                            "key": shelf.key.to_string(),
                            "type": shelf.kind,
                            "title": shelf.title,
                            "agent": shelf.agent,
                            "scanner": "Plex TV Series",
                            "refreshing": false,
                        })
                    })
                    .collect();
                return (
                    200,
                    serde_json::json!({"MediaContainer": {"size": listed.len(), "Directory": listed}})
                        .to_string(),
                );
            }
            if request.method == "PUT" {
                return if flaws.repeats_the_token {
                    (
                        500,
                        format!(
                            "refresh failed for X-Plex-Token={}",
                            request.token.as_deref().unwrap_or_default()
                        ),
                    )
                } else {
                    (200, String::new())
                };
            }
            // The items of one library, filed under the GUID asked for.
            let key: i64 = path
                .trim_start_matches("/library/sections/")
                .trim_end_matches("/all")
                .parse()
                .unwrap_or_default();
            let asked = urlencoding::decode(query.trim_start_matches("guid="))
                .map(|guid| guid.into_owned())
                .unwrap_or_default();
            let Some(shelf) = shelves.iter().find(|shelf| shelf.key == key) else {
                return (404, String::new());
            };
            let held: Vec<Value> = shelf
                .items
                .iter()
                .filter(|(_, guid)| flaws.unfiltered || *guid == asked)
                .map(|(rating_key, guid)| {
                    serde_json::json!({
                        "ratingKey": rating_key.to_string(),
                        "key": format!("/library/metadata/{rating_key}/children"),
                        "guid": guid,
                        "type": shelf.kind,
                        "title": "An item",
                    })
                })
                .collect();
            let mut container = serde_json::json!({"size": held.len(), "librarySectionID": key});
            // Left out when empty, as Plex leaves it.
            if !held.is_empty() {
                container["Metadata"] = Value::Array(held);
            }
            (200, serde_json::json!({"MediaContainer": container}).to_string())
        }))
        .await;
        StandIn { at, seen }
    }

    const TOKEN: &str = "plex-token-of-the-tests";

    fn connection(at: &str, token: &str) -> Connection {
        Connection::new(App::Plex, at, token).expect("a connection")
    }

    #[test]
    fn a_work_is_looked_for_under_every_key_plex_may_hold_it_by() {
        let mut series = MediaItem::empty(MediaKind::Series);
        series.id = "0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e70".into();
        series.external_ids = ExternalIds {
            tvdb: Some(81189),
            tmdb: Some(1396),
            imdb: Some("tt0903747".into()),
            ..Default::default()
        };
        let found = guids(&series);
        assert_eq!(
            found,
            [
                "tv.plex.agents.custom.arrmetadataserver://show/show-tvdb-81189",
                "tv.plex.agents.custom.arrmetadataserver://show/show-tmdb-1396",
                "tv.plex.agents.custom.arrmetadataserver://show/show-id-0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e70",
            ]
        );
        // The first is the key a match is handed today, and every one reads
        // back as a key of this provider.
        assert_eq!(found[0], Key::Show(Work::of(&series)).guid());
        assert!(found.iter().all(|guid| Key::from_guid(guid).is_some()));
        assert_eq!(key_of(&found[0]), "show-tvdb-81189");

        let mut film = MediaItem::empty(MediaKind::Movie);
        film.id = "0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e71".into();
        film.external_ids = ExternalIds {
            tmdb: Some(603),
            imdb: Some("tt0133093".into()),
            tvdb: Some(169),
            ..Default::default()
        };
        let found = guids(&film);
        assert_eq!(
            found,
            [
                "tv.plex.agents.custom.arrmetadataserver://movie/movie-tmdb-603",
                "tv.plex.agents.custom.arrmetadataserver://movie/movie-imdb-tt0133093",
                "tv.plex.agents.custom.arrmetadataserver://movie/movie-id-0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e71",
            ]
        );
        assert_eq!(found[0], Key::Movie(Work::of(&film)).guid());
        assert!(found.iter().all(|guid| Key::from_guid(guid).is_some()));

        // A work entered by hand, which nothing elsewhere names.
        let mut by_hand = MediaItem::empty(MediaKind::Series);
        by_hand.id = "0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e72".into();
        assert_eq!(
            guids(&by_hand),
            [
                "tv.plex.agents.custom.arrmetadataserver://show/show-id-0192aa52-8f62-7cc3-a1f1-6a1b2c3d4e72"
            ]
        );
    }

    #[test]
    fn only_a_number_goes_into_a_path() {
        assert_eq!(number(&serde_json::json!("1204")), Some(1204));
        assert_eq!(number(&serde_json::json!(1204)), Some(1204));
        for odd in [
            serde_json::json!("12/../../sections"),
            serde_json::json!("+12"),
            serde_json::json!("-12"),
            serde_json::json!(""),
            serde_json::json!("12?force=1"),
            serde_json::json!(0),
            serde_json::json!(-3),
            serde_json::json!(1.5),
            serde_json::json!(null),
        ] {
            assert_eq!(number(&odd), None, "{odd}");
        }
    }

    #[tokio::test]
    async fn a_status_says_who_answers_and_which_libraries_are_served_here() {
        let stand_in = plex(
            TOKEN,
            vec![
                Shelf::ours(1, "movie", "Films", &[]),
                Shelf::ours(2, "show", "Séries", &[]),
                Shelf {
                    key: 3,
                    kind: "show",
                    title: "Plex's own",
                    agent: "tv.plex.agents.series",
                    items: Vec::new(),
                },
                // Music is nothing this server answers for, whatever its agent.
                Shelf::ours(4, "artist", "Music", &[]),
            ],
        )
        .await;

        let status = connection(&stand_in.at, TOKEN)
            .status()
            .await
            .expect("an answer");
        assert_eq!(status.app_name, "Plex Media Server");
        assert_eq!(status.version, "1.43.6.10300-0a1b2c3d4");
        assert_eq!(
            status.libraries.as_deref(),
            Some(&["Films".to_string(), "Séries".to_string()][..])
        );
        // The token is a header's, and is in no address.
        let seen = stand_in.asked();
        assert_eq!(
            seen.iter().map(|s| s.target.as_str()).collect::<Vec<_>>(),
            ["/identity", "/library/sections"]
        );
        assert!(seen.iter().all(|s| s.token.as_deref() == Some(TOKEN)));
        assert!(
            seen.iter().all(|s| s.key.is_none()),
            "no X-Api-Key is sent to Plex"
        );
        assert!(
            seen.iter()
                .all(|s| s.accept.as_deref() == Some("application/json"))
        );
        assert!(stand_in.strayed().is_empty(), "{:?}", stand_in.strayed());

        // A token Plex does not take: said, and never repeated.
        let error = connection(&stand_in.at, "another-token-0002")
            .status()
            .await
            .expect_err("refused");
        assert_eq!(format!("{error:#}"), "Plex refused the token");
        assert!(stand_in.strayed().is_empty(), "{:?}", stand_in.strayed());
    }

    #[tokio::test]
    async fn a_sonarr_at_the_address_is_no_plex() {
        // What answers every path with a page, as Sonarr's interface does.
        let (page, _) = stand_in(Arc::new(|_: &Seen| {
            (200, "<!doctype html><html></html>".into())
        }))
        .await;
        let error = connection(&page, TOKEN)
            .status()
            .await
            .expect_err("no Plex");
        assert!(
            format!("{error:#}").contains("is this Plex's address?"),
            "{error:#}"
        );

        // And what speaks JSON, of something else.
        let (other, _) =
            stand_in(Arc::new(|_: &Seen| (200, r#"{"version":"4.0.15"}"#.into()))).await;
        let error = connection(&other, TOKEN)
            .status()
            .await
            .expect_err("no Plex");
        assert!(
            format!("{error:#}").contains("is this Plex's address?"),
            "{error:#}"
        );

        let (gone, _) = stand_in(Arc::new(|_: &Seen| (404, String::new()))).await;
        let error = connection(&gone, TOKEN)
            .status()
            .await
            .expect_err("nothing");
        assert_eq!(
            format!("{error:#}"),
            "nothing answers /identity there: check the address"
        );
    }

    #[tokio::test]
    async fn an_item_is_found_by_its_guid_and_no_other_is_taken_for_it() {
        let shelves = || {
            vec![Shelf::ours(
                2,
                "show",
                "Series",
                &[(1204, "show-tvdb-81189"), (1377, "show-tvdb-273181")],
            )]
        };
        let wanted = "tv.plex.agents.custom.arrmetadataserver://show/show-tvdb-81189";
        let series = Library {
            key: 2,
            kind: MediaKind::Series,
            title: "Series".into(),
        };

        let stand_in = plex(TOKEN, shelves()).await;
        let connection_ = connection(&stand_in.at, TOKEN);
        let server = Server::of(&connection_).expect("a Plex");
        assert_eq!(
            server.libraries().await.unwrap(),
            std::slice::from_ref(&series)
        );
        assert_eq!(server.held(&series, wanted).await.unwrap(), [1204]);
        assert!(
            server
                .held(
                    &series,
                    "tv.plex.agents.custom.arrmetadataserver://show/show-tvdb-1"
                )
                .await
                .unwrap()
                .is_empty()
        );
        // The GUID travels as the value of one parameter, its `:` and `/` escaped.
        let asked = stand_in.asked()[1].target.clone();
        assert_eq!(
            asked,
            "/library/sections/2/all?guid=tv.plex.agents.custom.arrmetadataserver%3A%2F%2Fshow%2Fshow-tvdb-81189"
        );
        server.refresh(1204).await.unwrap();
        assert_eq!(stand_in.refreshed(), [1204]);
        assert!(stand_in.strayed().is_empty(), "{:?}", stand_in.strayed());

        // A Plex that did not apply the filter hands back the whole library:
        // the one item filed under the GUID is kept, and no other.
        let unfiltered = plex_with(
            TOKEN,
            shelves(),
            Flaws {
                unfiltered: true,
                ..Flaws::default()
            },
        )
        .await;
        let connection_ = connection(&unfiltered.at, TOKEN);
        let server = Server::of(&connection_).expect("a Plex");
        assert_eq!(server.held(&series, wanted).await.unwrap(), [1204]);
    }

    #[tokio::test]
    async fn an_answer_that_repeats_the_token_does_not_put_it_in_the_error() {
        let stand_in = plex_with(
            TOKEN,
            vec![Shelf::ours(
                2,
                "show",
                "Series",
                &[(1204, "show-tvdb-81189")],
            )],
            Flaws {
                repeats_the_token: true,
                ..Flaws::default()
            },
        )
        .await;
        let connection_ = connection(&stand_in.at, TOKEN);
        let error = Server::of(&connection_)
            .expect("a Plex")
            .refresh(1204)
            .await
            .expect_err("refused");
        let said = format!("{error:#}");
        assert!(said.contains("X-Plex-Token=***"), "{said}");
        assert!(!said.contains(TOKEN), "{said}");
        assert!(!format!("{connection_:?}").contains(TOKEN));
    }

    #[test]
    fn a_sonarr_is_no_plex_and_plex_keeps_no_library_of_sonarrs_kind() {
        let sonarr =
            Connection::new(App::Sonarr, "http://sonarr:8989", "0123456789abcdef").unwrap();
        assert!(Server::of(&sonarr).is_none());
        // Without a token there is no connection, and the word is Plex's.
        let why = Connection::new(App::Plex, "http://plex:32400", "  ").expect_err("no token");
        assert_eq!(why, "there is no token");
    }

    #[tokio::test]
    async fn plex_is_asked_nothing_of_sonarrs_api() {
        let stand_in = plex(TOKEN, Vec::new()).await;
        let plex = connection(&stand_in.at, TOKEN);
        // The calls of Sonarr's and Radarr's API fail before anything is sent.
        assert!(plex.find(81189).await.is_err());
        assert!(plex.library().await.is_err());
        assert!(plex.refresh(&[12]).await.is_err());
        assert!(stand_in.asked().is_empty());
    }
}
