//! Plex's theme library: the theme music of a series, as Plex's own agent
//! gives it to a Plex Media Server.
//!
//! Plex's cloud, never a Plex Media Server. Its metadata service,
//! `metadata.provider.plex.tv`, says which show an id of TMDB's, TheTVDB's or
//! IMDb's stands for, and with it, for about six series in ten, the address
//! of thirty seconds of MP3 at `tvthemes.plexapp.com`. Asked with a Plex
//! account token and with nothing else of the operator's; a film has no
//! theme there.
//!
//! The address is signed and expires, and answers 403 without its
//! signature: it is one to fetch the sound from now, not one to keep. What a
//! work keeps is the address without its signature — what the theme is
//! filed under here ([`Theme::lasting`]) — and what serves it is the copy of
//! the sound in the media store.
//!
//! Nothing of this is documented by Plex, and it changed once already: the
//! open addresses the library had, `tvthemes.plexapp.com/<TheTVDB id>.mp3`,
//! were closed in December 2026. Five hundred requests are allowed in a
//! window Plex does not name.

use std::time::Duration;

use anyhow::{Context, Result};
use reqwest::header::HeaderValue;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    config,
    domain::ExternalIds,
    providers::{Gate, PATIENCE, Pacer},
};

/// Where Plex keeps its themes: the one origin a theme is fetched from.
pub const THEMES_AT: &str = "https://tvthemes.plexapp.com";

/// What the signature of a theme's address travels in.
const SIGNATURE: &str = "verify";

/// How long what Plex said of a series is taken for what it still says: a
/// series it has no theme for is not asked about at every refresh, nor one
/// whose theme is kept here.
pub const REMEMBERED_DAYS: i64 = 30;

/// A show, as Plex numbers the kinds of what it describes.
const SHOW: &str = "2";

/// One lookup a second at the most: the limit's window is not known.
const GAP: Duration = Duration::from_secs(1);

/// How long the lookup is given in a background task, which nobody waits
/// on, and how long the sound is.
const LOOKUP: Duration = Duration::from_secs(20);
const SOUND: Duration = Duration::from_secs(60);

/// How long Plex's theme library is given in all — its turn in the queue,
/// the lookup and the sound together — while a client waits on this server:
/// Sonarr adding a series, Plex's own agent matching one, each cut at
/// `AMS_REQUEST_TIMEOUT` with the series not stored if this server has not
/// answered by then. A theme is no reason to keep either waiting: past this
/// the series goes without, nothing is remembered of Plex's silence, and the
/// next refresh — which nobody waits on, and is given [`LOOKUP`] and
/// [`SOUND`] — asks again.
pub const WAITED_FOR: Duration = Duration::from_secs(5);

pub struct PlexThemesClient {
    http: reqwest::Client,
    endpoint: String,
    /// The origin the themes are fetched at: see [`config::PlexThemes`].
    audio: String,
    /// The operator's account token, as the header carrying it.
    token: Option<HeaderValue>,
    /// The same, to keep it out of whatever Plex's answer is quoted in.
    secret: Option<String>,
    pacer: Pacer,
    gate: Gate,
    /// [`WAITED_FOR`], in milliseconds: a test's stand-in stalls for less.
    waited_for_ms: std::sync::atomic::AtomicU64,
}

/// A theme Plex has for a series.
#[derive(Clone, PartialEq, Eq)]
pub struct Theme {
    /// Where the sound is fetched now: signed, and good for a while.
    signed: String,
    /// What the theme is kept under: the same address, unsigned. Not one
    /// that answers.
    pub lasting: String,
}

/// Without the signed address: a theme printed in a log or a panic says
/// which it is, never what fetches it.
impl std::fmt::Debug for Theme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Theme")
            .field("lasting", &self.lasting)
            .finish_non_exhaustive()
    }
}

/// What Plex answered for a series.
pub struct Found {
    /// What is kept of the answer: when and by what id Plex was asked, and
    /// the theme's address without its signature.
    pub payload: Value,
    pub theme: Option<Theme>,
}

/// As [`Theme`] is printed: what is kept, which holds no signature.
impl std::fmt::Debug for Found {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Found")
            .field("payload", &self.payload)
            .field("theme", &self.theme)
            .finish()
    }
}

/// How long the fetch under way goes on asking Plex: see [`WAITED_FOR`].
/// One for the lookup and the sound of a series, which share it.
#[derive(Clone, Copy, Debug)]
pub struct Wait {
    /// When a client's fetch stops waiting; none for a background task's.
    until: Option<tokio::time::Instant>,
}

/// Plex was not waited for any longer: a client is waiting on this server.
#[derive(Debug)]
pub struct NotWaitedFor;

impl std::fmt::Display for NotWaitedFor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "Plex's theme library was not waited for any longer, a client waiting on this \
             server; the next refresh asks it again",
        )
    }
}

impl std::error::Error for NotWaitedFor {}

impl Wait {
    /// What is left of it; nothing to count for a background task.
    fn left(&self) -> Option<Duration> {
        self.until
            .map(|until| until.saturating_duration_since(tokio::time::Instant::now()))
    }

    /// How far off a turn in the queue may be and still be taken: a client's
    /// fetch takes none further off than half of what it has left, which
    /// would not see the lookup and the sound through.
    fn for_a_turn(&self) -> Duration {
        self.left()
            .map_or(PATIENCE, |left| (left / 2).min(PATIENCE))
    }

    /// `asking`, for as long as is left: cut there, it is [`NotWaitedFor`],
    /// and counted as a call Plex did not answer.
    async fn over<T>(&self, asking: impl Future<Output = Result<T>>) -> Result<T> {
        let Some(until) = self.until else {
            return asking.await;
        };
        let started = std::time::Instant::now();
        match tokio::time::timeout_at(until, asking).await {
            Ok(asked) => asked,
            Err(_) => {
                crate::metrics::upstream("plex", started, None);
                Err(anyhow::Error::new(NotWaitedFor))
            }
        }
    }
}

impl PlexThemesClient {
    pub fn new(http: reqwest::Client, cfg: &config::PlexThemes) -> Self {
        let secret = cfg
            .token
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty());
        let token = secret.and_then(|secret| {
            let mut value = HeaderValue::from_str(secret).ok()?;
            value.set_sensitive(true);
            Some(value)
        });
        if secret.is_some() && token.is_none() {
            tracing::warn!(
                "the Plex account token holds a character no header may carry; Plex's theme \
                 library is not asked"
            );
        }
        Self {
            http,
            endpoint: cfg.upstream.trim_end_matches('/').to_string(),
            audio: cfg.audio.clone(),
            token,
            secret: secret.map(str::to_string),
            pacer: Pacer::new(GAP),
            // Spaced already; this is for its `Retry-After`.
            gate: Gate::new("plex", "Plex", 2),
            waited_for_ms: std::sync::atomic::AtomicU64::new(
                u64::try_from(WAITED_FOR.as_millis()).unwrap_or(u64::MAX),
            ),
        }
    }

    /// Whether there is a token to ask with.
    pub fn is_configured(&self) -> bool {
        self.token.is_some()
    }

    /// The origin a theme is fetched at, and the one a kept address is at.
    pub fn themes_at(&self) -> &str {
        &self.audio
    }

    /// How long the fetch that begins now goes on asking Plex, its turn, the
    /// lookup and the sound together: [`WAITED_FOR`] from now when a client
    /// waits on it, and as long as each call takes in a background task
    /// (`providers::unhurried`).
    pub fn wait(&self) -> Wait {
        let waited_for = Duration::from_millis(
            self.waited_for_ms
                .load(std::sync::atomic::Ordering::Relaxed),
        );
        Wait {
            until: (!crate::providers::is_unhurried())
                .then(|| tokio::time::Instant::now() + waited_for),
        }
    }

    /// Have a client's fetch wait this long, in place of [`WAITED_FOR`].
    #[cfg(test)]
    pub fn wait_for_at_most(&self, waited_for: Duration) {
        self.waited_for_ms.store(
            u64::try_from(waited_for.as_millis()).unwrap_or(u64::MAX),
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    /// What Plex has for the series these ids stand for: one lookup, by one
    /// id. `None` without a token, or without an id Plex knows shows by.
    /// A theme anywhere but in the theme library is an error: it is not
    /// fetched, and not taken for Plex having none. So is a lookup `wait`
    /// ran out on ([`NotWaitedFor`]).
    pub async fn series(&self, ids: &ExternalIds, wait: &Wait) -> Result<Option<Found>> {
        let (Some(token), Some(guid)) = (&self.token, guid_of(ids)) else {
            return Ok(None);
        };
        let raw = self.ask(token, &guid, wait).await?;
        Found::in_answer(&raw, &guid, &self.audio).map(Some)
    }

    async fn ask(&self, token: &HeaderValue, guid: &str, wait: &Wait) -> Result<Value> {
        // Declined before it is taken: a turn nobody uses is a second in
        // which nobody else asks.
        if !self.pacer.turn(1, wait.for_a_turn()).await {
            anyhow::bail!("Plex's queue is full; this fetch goes without it");
        }
        wait.over(async {
            // The token in a header, and at this address alone: never in the
            // address itself, which is what a log and an error are written
            // from.
            let (response, _permit) = self
                .gate
                .send(|| {
                    self.http
                        .get(format!("{}/library/metadata/matches", self.endpoint))
                        .query(&[("type", SHOW), ("guid", guid)])
                        .header("X-Plex-Token", token.clone())
                        .header(reqwest::header::ACCEPT, "application/json")
                        .timeout(LOOKUP)
                })
                .await
                .map_err(|e| anyhow::anyhow!("Plex request failed: {e}"))?;

            let status = response.status();
            if status == reqwest::StatusCode::UNAUTHORIZED {
                anyhow::bail!("Plex refused the account token (401)");
            }
            if !status.is_success() {
                // What Plex said, without the token should it have said it
                // back.
                let token: Vec<&str> = self.secret.as_deref().into_iter().collect();
                let reason = crate::providers::error_text_without(response, &token).await;
                anyhow::bail!("Plex returned {status}: {reason}");
            }
            crate::providers::read_json(response)
                .await
                .context("Plex returned a body this server could not read")
        })
        .await
    }

    /// The sound of a theme, fetched where Plex signed for it, with no
    /// token: the address is checked once more to be in the theme library,
    /// and a redirect out of it is not followed. For as long as `wait` has
    /// left, which the lookup began.
    pub async fn sound(&self, theme: &Theme, wait: &Wait) -> Result<Vec<u8>> {
        if !crate::outbound::same_origin(&theme.signed, &self.audio) {
            anyhow::bail!("the theme is not in Plex's theme library; it is not fetched");
        }
        wait.over(async {
            // Sent as it is, counted and not traced: a span is written with
            // the address asked, and this one's signature is in it. Nor is
            // the address in what is said of a failure.
            let started = std::time::Instant::now();
            let sent = self
                .http
                .get(&theme.signed)
                .header(reqwest::header::ACCEPT, "audio/*;q=1.0, */*;q=0.1")
                .timeout(SOUND)
                .send()
                .await;
            crate::metrics::upstream("plex", started, sent.as_ref().ok().map(|r| r.status()));
            let response = sent.map_err(|e| {
                anyhow::anyhow!(
                    "Plex's theme could not be fetched: {}",
                    crate::providers::describe_request_error(&e)
                )
            })?;

            let status = response.status();
            if !status.is_success() {
                anyhow::bail!("Plex's theme library returned {status}");
            }
            let limit = crate::media::file::max_bytes(crate::db::repo::asset::Kind::Audio);
            let sound = crate::providers::read_body(response, limit)
                .await
                .context("Plex's theme could not be read")?;
            if sound.is_empty() {
                anyhow::bail!("Plex's theme library answered nothing");
            }
            Ok(sound)
        })
        .await
    }
}

impl Found {
    /// What an answer of Plex's to a lookup by `guid` comes to, asked now:
    /// the theme of the show asked about, and what is kept of the answer.
    fn in_answer(raw: &Value, guid: &str, audio: &str) -> Result<Self> {
        let theme = match theme_in(raw, guid) {
            Some(address) => Some(Theme::at(&address, audio).context(
                "Plex named a theme that is not in its theme library; it is not fetched",
            )?),
            None => None,
        };
        Ok(Self {
            payload: kept(
                &crate::db::now(),
                guid,
                theme.as_ref().map(|theme| theme.lasting.as_str()),
            ),
            theme,
        })
    }
}

impl Theme {
    /// A theme at `address`, when that is in the theme library — at
    /// `audio`'s origin: its scheme, which is https, its host and its port —
    /// and names a file there, with nobody's name or password in it.
    /// Anything else is refused: an address Plex's answer holds is fetched
    /// from inside the network this server is on.
    fn at(address: &str, audio: &str) -> Result<Self> {
        let address = address.trim();
        let parsed = url::Url::parse(address).ok();
        let in_library = parsed.as_ref().is_some_and(|url| {
            crate::outbound::same_origin(address, audio)
                && url.username().is_empty()
                && url.password().is_none()
                && url.path().len() > 1
        });
        let Some(mut lasting) = parsed.filter(|_| in_library) else {
            anyhow::bail!("not an address of Plex's theme library");
        };
        lasting.set_query(None);
        lasting.set_fragment(None);
        Ok(Self {
            signed: address.to_string(),
            lasting: lasting.to_string(),
        })
    }
}

/// Whether an address is a theme of Plex's as a work keeps it: in the theme
/// library, and without a signature. One that answers 403 to anybody: the
/// media store never fetches it, its source does, from the address Plex
/// signs when asked.
pub fn is_unsigned_theme(url: &str) -> bool {
    crate::outbound::same_origin(url, THEMES_AT)
        && url::Url::parse(url.trim())
            .is_ok_and(|url| !url.query_pairs().any(|(name, _)| name == SIGNATURE))
}

/// The id Plex is asked by, as it writes one: TMDB's first, which is the one
/// its own agent matches by, then TheTVDB's, which it is letting go of, then
/// IMDb's.
fn guid_of(ids: &ExternalIds) -> Option<String> {
    let imdb = ids
        .imdb
        .as_deref()
        .map(str::trim)
        .filter(|id| id.starts_with("tt") && id[2..].bytes().all(|b| b.is_ascii_digit()));
    match (ids.tmdb, ids.tvdb, imdb) {
        (Some(id), _, _) if id > 0 => Some(format!("tmdb://{id}")),
        (_, Some(id), _) if id > 0 => Some(format!("tvdb://{id}")),
        (_, _, Some(id)) if id.len() > 2 => Some(format!("imdb://{id}")),
        _ => None,
    }
}

#[derive(Deserialize)]
struct Answered {
    #[serde(rename = "MediaContainer")]
    container: Container,
}

#[derive(Deserialize)]
struct Container {
    #[serde(rename = "Metadata", default)]
    metadata: Vec<Described>,
}

#[derive(Deserialize)]
struct Described {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    theme: Option<String>,
    #[serde(rename = "Guid", default)]
    guids: Vec<Guid>,
}

#[derive(Deserialize)]
struct Guid {
    #[serde(default)]
    id: String,
}

/// The address of the theme in Plex's answer: the first thing it matched,
/// when that is a show and, where Plex lists its ids, the one asked about.
/// `None` when Plex matched nothing, or has no theme for what it matched.
fn theme_in(raw: &Value, guid: &str) -> Option<String> {
    let answered = Answered::deserialize(raw).ok()?;
    let show = answered.container.metadata.into_iter().next()?;
    let asked = show.guids.is_empty()
        || show
            .guids
            .iter()
            .any(|g| g.id.trim().eq_ignore_ascii_case(guid));
    if show.kind != "show" || !asked {
        return None;
    }
    show.theme
        .map(|theme| theme.trim().to_string())
        .filter(|theme| !theme.is_empty())
}

/// What is kept of an answer of Plex's: when it was asked (`at`) and by what
/// id (`guid`), and the address the theme of the show asked about is kept
/// under — without its signature, and in the theme library ([`Theme::at`]) —
/// where it has one.
///
/// Written here, in the shape Plex answers in, and nothing of it copied
/// from the answer: a snapshot is read by whoever may read the work, and
/// what Plex says is Plex's to choose — the signed address a second time, in
/// a field this server has never heard of, or the token it was asked with,
/// said back. Only what [`Remembered::read`] reads is in it.
fn kept(at: &str, guid: &str, lasting: Option<&str>) -> Value {
    let shows = match lasting {
        Some(lasting) => json!([{ "type": "show", "Guid": [{ "id": guid }], "theme": lasting }]),
        None => json!([]),
    };
    json!({
        "asked": { "at": at, "by": guid },
        "MediaContainer": { "Metadata": shows },
    })
}

/// What Plex said of a series the last time it was asked, as the snapshot
/// kept of it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remembered {
    pub asked: chrono::DateTime<chrono::Utc>,
    /// The theme it had, by the address it is kept under.
    pub theme: Option<String>,
    payload: Value,
}

impl Remembered {
    /// Read from what was kept ([`Found::payload`], as text). `None` when
    /// that does not say when Plex was asked: nothing is remembered.
    pub fn read(text: &str, audio: &str) -> Option<Self> {
        let payload: Value = serde_json::from_str(text).ok()?;
        let at = payload.pointer("/asked/at").and_then(Value::as_str)?;
        let asked = crate::db::parse_rfc3339(at)?;
        let guid = payload
            .pointer("/asked/by")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let theme = theme_in(&payload, guid)
            .and_then(|address| Theme::at(&address, audio).ok())
            .map(|theme| theme.lasting);
        Some(Self {
            asked,
            // Kept again, it is what was read of it and no more.
            payload: kept(at, guid, theme.as_deref()),
            theme,
        })
    }

    /// Whether it is recent enough to stand for what Plex says now.
    pub fn is_fresh(&self) -> bool {
        let age = chrono::Utc::now() - self.asked;
        age >= chrono::TimeDelta::zero() && age < chrono::TimeDelta::days(REMEMBERED_DAYS)
    }

    /// What was read of it, to keep again.
    pub fn into_payload(self) -> Value {
        self.payload
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        extract::State,
        http::{HeaderMap, StatusCode, Uri},
        response::IntoResponse,
    };

    use super::*;

    const SIGNED: &str = "https://tvthemes.plexapp.com/5d9c086c46115600200aa2fe.mp3?verify=1798675200-kYp0fJ3Q1b0aXoQ6m2sVt8uY4wZc5dEe7gHh9iJj1kL";

    fn answer(theme: Option<&str>) -> Value {
        let mut show = json!({
            "type": "show",
            "title": "A Series",
            "year": 2011,
            "guid": "plex://show/5d9c086c46115600200aa2fe",
            "Guid": [
                { "id": "imdb://tt0944947" },
                { "id": "tmdb://1399" },
                { "id": "tvdb://121361" },
            ],
        });
        if let Some(theme) = theme {
            show["theme"] = json!(theme);
        }
        json!({ "MediaContainer": { "size": 1, "Metadata": [show] } })
    }

    fn ids(tmdb: Option<i64>, tvdb: Option<i64>, imdb: Option<&str>) -> ExternalIds {
        ExternalIds {
            tmdb,
            tvdb,
            imdb: imdb.map(String::from),
            ..ExternalIds::default()
        }
    }

    #[test]
    fn a_series_is_asked_about_by_tmdbs_id_first() {
        assert_eq!(
            guid_of(&ids(Some(1399), Some(121_361), Some("tt0944947"))).as_deref(),
            Some("tmdb://1399")
        );
        assert_eq!(
            guid_of(&ids(None, Some(121_361), Some("tt0944947"))).as_deref(),
            Some("tvdb://121361")
        );
        assert_eq!(
            guid_of(&ids(None, None, Some("tt0944947"))).as_deref(),
            Some("imdb://tt0944947")
        );
        // Nothing Plex knows a show by, or nothing that is an id at all.
        assert_eq!(guid_of(&ids(None, None, None)), None);
        assert_eq!(guid_of(&ids(Some(0), None, Some("tt"))), None);
        assert_eq!(guid_of(&ids(None, None, Some("nm0000001&x=1"))), None);
    }

    #[test]
    fn the_theme_of_the_show_asked_about_is_read() {
        let raw = answer(Some(SIGNED));
        assert_eq!(theme_in(&raw, "tmdb://1399").as_deref(), Some(SIGNED));
        assert_eq!(theme_in(&raw, "imdb://TT0944947").as_deref(), Some(SIGNED));

        // No theme, nothing matched, and a body that is something else.
        assert_eq!(theme_in(&answer(None), "tmdb://1399"), None);
        assert_eq!(theme_in(&answer(Some("  ")), "tmdb://1399"), None);
        let empty = json!({ "MediaContainer": { "size": 0, "Metadata": [] } });
        assert_eq!(theme_in(&empty, "tmdb://1399"), None);
        assert_eq!(
            theme_in(&json!({ "MediaContainer": {} }), "tmdb://1399"),
            None
        );
        assert_eq!(theme_in(&json!({ "error": "no" }), "tmdb://1399"), None);

        // Another show than the one asked about, and what is no show.
        assert_eq!(theme_in(&raw, "tmdb://66732"), None);
        let mut film = answer(Some(SIGNED));
        film["MediaContainer"]["Metadata"][0]["type"] = json!("movie");
        assert_eq!(theme_in(&film, "tmdb://1399"), None);

        // Plex listing no id of the show: what it matched is what was asked.
        let mut bare = answer(Some(SIGNED));
        bare["MediaContainer"]["Metadata"][0]
            .as_object_mut()
            .unwrap()
            .remove("Guid");
        assert_eq!(theme_in(&bare, "tmdb://1399").as_deref(), Some(SIGNED));
    }

    #[test]
    fn a_theme_is_kept_under_its_address_without_the_signature() {
        let theme = Theme::at(SIGNED, THEMES_AT).expect("a theme");
        assert_eq!(theme.signed, SIGNED);
        assert_eq!(
            theme.lasting,
            "https://tvthemes.plexapp.com/5d9c086c46115600200aa2fe.mp3"
        );
        // Kept, it is what the media store leaves to its source; signed, it
        // is an address like any other.
        assert!(is_unsigned_theme(&theme.lasting));
        assert!(!is_unsigned_theme(SIGNED));
        assert!(!is_unsigned_theme(
            "https://v.animethemes.moe/audio/Series-OP1.ogg"
        ));
        assert!(!is_unsigned_theme("upload:0190"));
    }

    #[test]
    fn a_theme_anywhere_but_in_the_theme_library_is_refused() {
        for elsewhere in [
            "https://example.org/5d9c086c46115600200aa2fe.mp3?verify=1-a",
            "https://tvthemes.plexapp.com.example.org/a.mp3?verify=1-a",
            "https://example.org/tvthemes.plexapp.com/a.mp3",
            // Not over https, another port, and somebody's name in it.
            "http://tvthemes.plexapp.com/a.mp3?verify=1-a",
            "https://tvthemes.plexapp.com:8443/a.mp3?verify=1-a",
            "https://tvthemes.plexapp.com@example.org/a.mp3",
            "https://someone:secret@tvthemes.plexapp.com/a.mp3",
            // An address only this server reaches, no file, and no address.
            "http://169.254.169.254/latest/meta-data/",
            "http://127.0.0.1:32400/library/sections",
            "https://tvthemes.plexapp.com/",
            "https://tvthemes.plexapp.com",
            "file:///etc/passwd",
            "/5d9c086c46115600200aa2fe.mp3",
            "",
        ] {
            assert!(Theme::at(elsewhere, THEMES_AT).is_err(), "{elsewhere}");
        }
    }

    /// What is kept of an answer, as the text a snapshot holds.
    fn kept_of(raw: &Value) -> String {
        Found::in_answer(raw, "tmdb://1399", THEMES_AT)
            .expect("an answer")
            .payload
            .to_string()
    }

    #[test]
    fn what_is_kept_of_an_answer_holds_no_signature_and_is_read_back() {
        let kept_text = kept_of(&answer(Some(SIGNED)));
        assert!(!kept_text.contains("verify"), "{kept_text}");
        assert!(!kept_text.contains("kYp0fJ3Q1b0a"), "{kept_text}");

        let remembered = Remembered::read(&kept_text, THEMES_AT).expect("remembered");
        assert_eq!(
            remembered.theme.as_deref(),
            Some("https://tvthemes.plexapp.com/5d9c086c46115600200aa2fe.mp3")
        );
        assert!(remembered.is_fresh());
        // Kept again, it is the same.
        assert_eq!(remembered.into_payload().to_string(), kept_text);

        // No theme: none is remembered.
        let none = kept_of(&answer(None));
        let remembered = Remembered::read(&none, THEMES_AT).expect("remembered");
        assert_eq!(remembered.theme, None);
        assert!(remembered.is_fresh());
        // A theme that is not Plex's to give is no answer to keep at all.
        let elsewhere = answer(Some("https://example.org/a.mp3?verify=1-a"));
        assert!(Found::in_answer(&elsewhere, "tmdb://1399", THEMES_AT).is_err());

        // Asked long ago, it stands for nothing; nor does what says no date.
        let mut old: Value = serde_json::from_str(&kept_text).unwrap();
        old["asked"]["at"] = json!(crate::db::to_rfc3339(
            chrono::Utc::now() - chrono::TimeDelta::days(REMEMBERED_DAYS + 1)
        ));
        let remembered = Remembered::read(&old.to_string(), THEMES_AT).expect("remembered");
        assert!(!remembered.is_fresh());
        assert!(Remembered::read(&answer(Some(SIGNED)).to_string(), THEMES_AT).is_none());
        assert!(Remembered::read("not json", THEMES_AT).is_none());
    }

    /// Only what is read back is kept, and written here: an answer that
    /// says the signed address a second time, in a field of its own, or
    /// says back the token it was asked with, leaves neither in the
    /// snapshot — nor in what a log would print of it.
    #[test]
    fn nothing_of_an_answer_is_kept_but_what_is_read_back() {
        let mut raw = answer(Some(SIGNED));
        let show = &mut raw["MediaContainer"]["Metadata"][0];
        show["themeUrl"] = json!(SIGNED);
        show["Media"] = json!([{ "Part": [{ "key": SIGNED, "token": TOKEN }] }]);
        show["Guid"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "id": format!("token://{TOKEN}") }));
        raw["MediaContainer"]["Metadata"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "type": "show", "theme": SIGNED, "title": TOKEN }));
        raw["MediaContainer"]["identifier"] = json!(format!("asked with X-Plex-Token {TOKEN}"));
        raw["X-Plex-Token"] = json!(TOKEN);

        let found = Found::in_answer(&raw, "tmdb://1399", THEMES_AT).expect("an answer");
        let kept_text = found.payload.to_string();
        for leaked in ["verify", "kYp0fJ3Q1b0a", TOKEN, "themeUrl", "A Series"] {
            assert!(!kept_text.contains(leaked), "{leaked} in {kept_text}");
        }
        // What it holds: when and by what Plex was asked, and the theme.
        let mut held = found.payload.clone();
        assert!(held["asked"]["at"].is_string());
        held["asked"]["at"] = json!("then");
        assert_eq!(
            held,
            json!({
                "asked": { "at": "then", "by": "tmdb://1399" },
                "MediaContainer": { "Metadata": [{
                    "type": "show",
                    "Guid": [{ "id": "tmdb://1399" }],
                    "theme": "https://tvthemes.plexapp.com/5d9c086c46115600200aa2fe.mp3",
                }] },
            })
        );

        // One kept before only what is read back was: read, and kept again,
        // it is no more than that either.
        let mut before = raw.clone();
        before["asked"] = json!({ "at": crate::db::now(), "by": "tmdb://1399" });
        let again = Remembered::read(&before.to_string(), THEMES_AT)
            .expect("remembered")
            .into_payload()
            .to_string();
        for leaked in ["verify", "kYp0fJ3Q1b0a", TOKEN] {
            assert!(!again.contains(leaked), "{leaked} in {again}");
        }

        // Printed, a theme says what it is kept under and nothing else.
        let printed = format!("{found:?} {:?}", found.theme.as_ref().expect("a theme"));
        assert!(
            printed.contains("5d9c086c46115600200aa2fe.mp3"),
            "{printed}"
        );
        assert!(!printed.contains("verify"), "{printed}");
        assert!(!printed.contains("kYp0fJ3Q1b0a"), "{printed}");
    }

    /// What a stand-in was asked: the path and query, and the token it was
    /// asked with, if any.
    type Asked = Arc<parking_lot::Mutex<Vec<(String, Option<String>)>>>;

    #[derive(Clone)]
    struct StandIn {
        asked: Asked,
        answer: Arc<parking_lot::Mutex<(u16, Value)>>,
        /// How long it keeps whoever asks waiting before it answers.
        stalls: Arc<parking_lot::Mutex<Duration>>,
    }

    async fn heard(
        State(stand_in): State<StandIn>,
        uri: Uri,
        headers: HeaderMap,
    ) -> impl IntoResponse {
        let token = headers
            .get("x-plex-token")
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        stand_in.asked.lock().push((uri.to_string(), token));
        let stalls = *stand_in.stalls.lock();
        tokio::time::sleep(stalls).await;
        if uri.path().ends_with(".mp3") {
            // An MP3, as its first bytes say.
            return (
                StatusCode::OK,
                [(axum::http::header::CONTENT_TYPE, "audio/mpeg")],
                b"ID3\x03\0\0\0\0\0\x0athe sound of a theme".to_vec(),
            )
                .into_response();
        }
        let (status, body) = stand_in.answer.lock().clone();
        (
            StatusCode::from_u16(status).expect("a status"),
            axum::Json(body),
        )
            .into_response()
    }

    /// A stand-in at an address of its own: Plex's metadata service, or its
    /// theme library.
    async fn stand_in() -> (String, StandIn) {
        let stand_in = StandIn {
            asked: Arc::default(),
            answer: Arc::new(parking_lot::Mutex::new((200, Value::Null))),
            stalls: Arc::default(),
        };
        let app = axum::Router::new()
            .fallback(heard)
            .with_state(stand_in.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let at = format!("http://{}", listener.local_addr().expect("its address"));
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        (at, stand_in)
    }

    const TOKEN: &str = "stand-in-plex-token-9f2c";

    fn client(metadata: &str, audio: &str, token: Option<&str>) -> PlexThemesClient {
        PlexThemesClient::new(
            reqwest::Client::new(),
            &config::PlexThemes {
                upstream: metadata.to_string(),
                audio: audio.to_string(),
                token: token.map(String::from),
                enabled: true,
            },
        )
    }

    /// The token goes to the metadata service, in a header, and nowhere
    /// else: not into the address asked, and not to the theme library.
    #[tokio::test]
    async fn the_token_goes_to_the_metadata_service_and_never_to_the_theme_library() {
        let (metadata_at, metadata) = stand_in().await;
        let (audio_at, audio) = stand_in().await;
        *metadata.answer.lock() = (
            200,
            answer(Some(&format!(
                "{audio_at}/5d9c086c.mp3?verify=1798675200-signed"
            ))),
        );
        let plex = client(&metadata_at, &audio_at, Some(TOKEN));

        let found = plex
            .series(&ids(Some(1399), Some(121_361), None), &plex.wait())
            .await
            .expect("asked")
            .expect("an answer");
        let theme = found.theme.expect("a theme");
        assert_eq!(theme.lasting, format!("{audio_at}/5d9c086c.mp3"));
        assert!(!found.payload.to_string().contains("verify"));
        assert!(!found.payload.to_string().contains(TOKEN));

        let sound = plex.sound(&theme, &plex.wait()).await.expect("the sound");
        assert!(sound.starts_with(b"ID3"));

        let asked = metadata.asked.lock().clone();
        assert_eq!(asked.len(), 1, "{asked:?}");
        let (address, token) = &asked[0];
        assert_eq!(token.as_deref(), Some(TOKEN));
        assert!(
            address.starts_with("/library/metadata/matches?"),
            "{address}"
        );
        assert!(address.contains("type=2"), "{address}");
        assert!(address.contains("guid=tmdb%3A%2F%2F1399"), "{address}");
        assert!(!address.contains(TOKEN), "{address}");

        let fetched = audio.asked.lock().clone();
        assert_eq!(fetched.len(), 1, "{fetched:?}");
        assert_eq!(fetched[0].0, "/5d9c086c.mp3?verify=1798675200-signed");
        assert_eq!(fetched[0].1, None, "the theme library was sent the token");
    }

    /// A theme Plex names somewhere else is not fetched: the lookup fails,
    /// and nothing is asked of the address named.
    #[tokio::test]
    async fn a_theme_on_another_host_is_never_fetched() {
        let (metadata_at, metadata) = stand_in().await;
        let (audio_at, _audio) = stand_in().await;
        let (elsewhere_at, elsewhere) = stand_in().await;
        *metadata.answer.lock() = (
            200,
            answer(Some(&format!("{elsewhere_at}/a.mp3?verify=1-signed"))),
        );
        let plex = client(&metadata_at, &audio_at, Some(TOKEN));

        let refused = plex
            .series(&ids(Some(1399), None, None), &plex.wait())
            .await
            .expect_err("refused");
        let said = format!("{refused:#}");
        assert!(said.contains("not in its theme library"), "{said}");
        assert!(!said.contains(TOKEN), "{said}");
        assert!(!said.contains("verify"), "{said}");

        // Nor one made up for an address the library is not at.
        let forged = Theme {
            signed: format!("{elsewhere_at}/a.mp3?verify=1-signed"),
            lasting: format!("{audio_at}/a.mp3"),
        };
        assert!(plex.sound(&forged, &plex.wait()).await.is_err());
        assert!(elsewhere.asked.lock().is_empty());
    }

    /// Without a token nothing is asked; a token Plex refuses, and a token
    /// Plex says back, are in no error.
    #[tokio::test]
    async fn the_token_is_in_no_error() {
        let (metadata_at, metadata) = stand_in().await;
        let (audio_at, _audio) = stand_in().await;

        let without = client(&metadata_at, &audio_at, None);
        assert!(!without.is_configured());
        let asked = without
            .series(&ids(Some(1399), None, None), &without.wait())
            .await;
        assert!(asked.expect("not asked").is_none());
        let blank = client(&metadata_at, &audio_at, Some("  "));
        assert!(!blank.is_configured());
        assert!(metadata.asked.lock().is_empty());

        let plex = client(&metadata_at, &audio_at, Some(TOKEN));
        assert!(plex.is_configured());
        // No id to ask by: not asked either.
        let asked = plex.series(&ids(None, None, None), &plex.wait()).await;
        assert!(asked.expect("not asked").is_none());
        assert!(metadata.asked.lock().is_empty());

        *metadata.answer.lock() = (401, json!({ "error": "unauthorized" }));
        let refused = plex
            .series(&ids(Some(1399), None, None), &plex.wait())
            .await
            .expect_err("refused");
        let said = format!("{refused:#}");
        assert!(said.contains("401"), "{said}");
        assert!(!said.contains(TOKEN), "{said}");

        *metadata.answer.lock() = (
            500,
            json!({ "error": format!("no session for X-Plex-Token {TOKEN}") }),
        );
        let failed = plex
            .series(&ids(Some(1399), None, None), &plex.wait())
            .await
            .expect_err("failed");
        let said = format!("{failed:#}");
        assert!(said.contains("500"), "{said}");
        assert!(said.contains("***"), "{said}");
        assert!(!said.contains(TOKEN), "{said}");
        // Nor as the log would write the client itself.
        crate::telemetry::redact_also(TOKEN);
        assert!(!crate::telemetry::redact(&format!("{:?}", plex.token)).contains(TOKEN));
    }

    /// The token Plex says back is struck out before its answer is cut to
    /// a message: lying across the cut, it leaves no beginning of itself.
    #[tokio::test]
    async fn the_token_said_back_across_the_cut_of_a_message_is_not_in_it() {
        let (metadata_at, metadata) = stand_in().await;
        let (audio_at, _audio) = stand_in().await;
        let plex = client(&metadata_at, &audio_at, Some(TOKEN));

        // The answer is `{"error":"…"}`: the token's first nine characters
        // are the last of what a message keeps of it.
        let filler = "n".repeat(crate::providers::MESSAGE_CHARS - 20);
        *metadata.answer.lock() = (500, json!({ "error": format!("{filler} {TOKEN} unknown") }));
        let failed = plex
            .series(&ids(Some(1399), None, None), &plex.wait())
            .await
            .expect_err("failed");
        let said = format!("{failed:#}");
        assert!(said.contains("500"), "{said}");
        assert!(said.ends_with('…'), "{said}");
        assert!(!said.contains("stand-in"), "{said}");
        assert_eq!(metadata.asked.lock()[0].1.as_deref(), Some(TOKEN));
    }

    /// While a client waits on this server, Plex is given a few seconds in
    /// all — the lookup and the sound together — and is then gone without;
    /// a background task, which nobody waits on, waits for both.
    #[tokio::test]
    async fn a_client_waits_on_plex_a_moment_and_a_background_task_as_long_as_it_takes() {
        let (metadata_at, metadata) = stand_in().await;
        let (audio_at, audio) = stand_in().await;
        *metadata.answer.lock() = (
            200,
            answer(Some(&format!("{audio_at}/5d9c086c.mp3?verify=1-signed"))),
        );
        let plex = client(&metadata_at, &audio_at, Some(TOKEN));
        plex.wait_for_at_most(Duration::from_millis(400));
        let series = ids(Some(1399), None, None);
        let cut_short = |e: &anyhow::Error| e.downcast_ref::<NotWaitedFor>().is_some();
        const STALLED: Duration = Duration::from_secs(20);

        // A lookup that does not come back: cut, well before it would have.
        *metadata.stalls.lock() = STALLED;
        let started = std::time::Instant::now();
        let cut = plex
            .series(&series, &plex.wait())
            .await
            .expect_err("not waited for");
        assert!(cut_short(&cut), "{cut:#}");
        assert!(started.elapsed() < STALLED / 2, "{:?}", started.elapsed());

        // The next turn is a second off, further than a client's fetch has
        // left: declined at once, and nothing asked.
        *metadata.stalls.lock() = Duration::ZERO;
        let started = std::time::Instant::now();
        let declined = plex
            .series(&series, &plex.wait())
            .await
            .expect_err("declined");
        assert!(format!("{declined:#}").contains("queue is full"));
        assert!(started.elapsed() < Duration::from_millis(300));
        assert_eq!(metadata.asked.lock().len(), 1);

        // A background task waits for its turn, and for the answer.
        *metadata.stalls.lock() = Duration::from_millis(600);
        let found = crate::providers::unhurried(async { plex.series(&series, &plex.wait()).await })
            .await
            .expect("asked")
            .expect("an answer");
        let theme = found.theme.expect("a theme");
        assert_eq!(metadata.asked.lock().len(), 2);

        // The sound, the same: a client's wait runs out on it, and the one
        // its lookup began has nothing more for it than what was left.
        *audio.stalls.lock() = STALLED;
        let started = std::time::Instant::now();
        let cut = plex
            .sound(&theme, &plex.wait())
            .await
            .expect_err("not waited for");
        assert!(cut_short(&cut), "{cut:#}");
        assert!(started.elapsed() < STALLED / 2, "{:?}", started.elapsed());
        let spent = plex.wait();
        tokio::time::sleep(Duration::from_millis(450)).await;
        *audio.stalls.lock() = Duration::ZERO;
        assert!(cut_short(
            &plex.sound(&theme, &spent).await.expect_err("spent")
        ));

        *audio.stalls.lock() = Duration::from_millis(600);
        let sound = crate::providers::unhurried(async { plex.sound(&theme, &plex.wait()).await })
            .await
            .expect("the sound");
        assert!(sound.starts_with(b"ID3"));
    }
}
