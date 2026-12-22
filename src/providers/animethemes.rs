//! AnimeThemes: an anime's opening, for the theme a media server plays.
//!
//! Its catalogue is filed by the entries MyAnimeList and AniList list, one
//! per season or cour, each with its openings and its endings and the sound
//! of them on their own, in Ogg. Asked by the entry that stands for the whole
//! series — the first season's, as AniList and MyAnimeList are — so what a
//! series is given is the opening it began with.
//!
//! Its GraphQL API, `rs.animethemes.moe`: the one it had before, at
//! `api.animethemes.moe`, is retired. No key; ninety requests a minute from
//! one address.

use std::time::Duration;

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    config,
    domain::{MediaItem, MediaKind},
    providers::{Gate, PATIENCE, Pacer},
    service::anime::Chosen,
};

const QUERY: &str = "query ($site: ResourceSite!, $id: [Int!]) {
  filterAnimeByExternalSite(site: $site, id: $id) {
    slug
    themes {
      type
      sequence
      entries {
        version
        nsfw
        spoiler
        videos { nodes { overlap audio { link } } }
      }
    }
  }
}";

/// Ninety requests a minute, and a little to spare.
const GAP: Duration = Duration::from_millis(750);

pub struct AnimeThemesClient {
    http: reqwest::Client,
    endpoint: String,
    pacer: Pacer,
    gate: Gate,
}

impl AnimeThemesClient {
    pub fn new(http: reqwest::Client, cfg: &config::AnimeThemes) -> Self {
        Self {
            http,
            endpoint: cfg.upstream.clone(),
            pacer: Pacer::new(GAP),
            // Spaced already; this is for its `Retry-After`.
            gate: Gate::new("animethemes", "AnimeThemes", 4),
        }
    }

    /// The theme of the series an anime entry stands for: by MyAnimeList's
    /// id where it is known, by AniList's otherwise. `None` when AnimeThemes
    /// lists no such entry, or no theme of it this server can use.
    pub async fn series(&self, entry: Chosen) -> Result<Option<(Value, MediaItem)>> {
        let (site, id) = match (entry.mal, entry.anilist) {
            (Some(id), _) => ("MAL", id),
            (None, Some(id)) => ("ANILIST", id),
            (None, None) => return Ok(None),
        };
        let raw = self.ask(site, id).await?;
        Ok(theme_of(&raw)?.map(|url| {
            let mut item = MediaItem::empty(MediaKind::Series);
            item.theme_music = Some(url);
            (raw, item)
        }))
    }

    async fn ask(&self, site: &str, id: i64) -> Result<Value> {
        if !self.pacer.turn(1, PATIENCE).await {
            anyhow::bail!("AnimeThemes' queue is full; this fetch goes without it");
        }
        let body = json!({ "query": QUERY, "variables": { "site": site, "id": [id] } });
        let (response, _permit) = self
            .gate
            .send(|| {
                self.http
                    .post(&self.endpoint)
                    .header(reqwest::header::ACCEPT, "application/json")
                    .json(&body)
                    .timeout(Duration::from_secs(20))
            })
            .await
            .map_err(|e| anyhow::anyhow!("AnimeThemes request failed: {e}"))?;

        let status = response.status();
        if !status.is_success() {
            let reason = crate::providers::error_text(response).await;
            anyhow::bail!("AnimeThemes returned {status}: {reason}");
        }
        let raw = crate::providers::read_json(response)
            .await
            .context("AnimeThemes returned a body this server could not read")?;
        // GraphQL reports its errors in the body, with a 200.
        if let Some(errors) = raw.get("errors").filter(|e| !e.is_null()) {
            anyhow::bail!(
                "AnimeThemes refused the query: {}",
                crate::providers::clip(&errors.to_string(), crate::providers::MESSAGE_CHARS)
            );
        }
        Ok(raw)
    }
}

#[derive(Deserialize)]
struct Answered {
    data: Data,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Data {
    #[serde(default)]
    filter_anime_by_external_site: Vec<Anime>,
}

#[derive(Deserialize)]
struct Anime {
    #[serde(default)]
    themes: Vec<Theme>,
}

#[derive(Deserialize)]
struct Theme {
    /// `OP`, `ED`, or `IN` for a song within an episode.
    #[serde(rename = "type")]
    kind: String,
    /// Which opening, from 1; none where there is only the one.
    sequence: Option<i64>,
    #[serde(default)]
    entries: Vec<Entry>,
}

/// One cut of a theme: a later one changes its pictures, or its song.
#[derive(Deserialize)]
struct Entry {
    version: Option<i64>,
    #[serde(default)]
    nsfw: bool,
    #[serde(default)]
    spoiler: bool,
    videos: Videos,
}

#[derive(Deserialize)]
struct Videos {
    #[serde(default)]
    nodes: Vec<Video>,
}

#[derive(Deserialize)]
struct Video {
    /// `NONE`, or how the episode runs into it: `TRANS`, `OVER`, whose sound
    /// is not the song's alone.
    overlap: Option<String>,
    audio: Option<Audio>,
}

#[derive(Deserialize)]
struct Audio {
    link: String,
}

/// The address of the sound of the first opening — of the first ending, for
/// an anime with no opening — in its first cut, the episode kept out of it
/// where there is a recording that does.
fn theme_of(raw: &Value) -> Result<Option<String>> {
    let answered = Answered::deserialize(raw)
        .context("could not interpret the AnimeThemes response")?
        .data
        .filter_anime_by_external_site;

    let mut found: Vec<(_, String)> = Vec::new();
    for theme in answered.iter().flat_map(|anime| &anime.themes) {
        let kind = match theme.kind.as_str() {
            "OP" => 0,
            "ED" => 1,
            _ => continue,
        };
        for entry in &theme.entries {
            for video in &entry.videos.nodes {
                let Some(link) = video.audio.as_ref().and_then(|a| secured(&a.link)) else {
                    continue;
                };
                let rank = (
                    kind,
                    theme.sequence.unwrap_or(1),
                    entry.nsfw || entry.spoiler,
                    entry.version.unwrap_or(1),
                    video.overlap.as_deref().is_some_and(|o| o != "NONE"),
                );
                found.push((rank, link));
            }
        }
    }
    // The first of those that rank alike: `min_by_key` keeps it.
    Ok(found
        .into_iter()
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, link)| link))
}

/// AnimeThemes writes its links over plain HTTP and redirects them: asked
/// over HTTPS at once, by this server and by whoever is handed the address.
fn secured(link: &str) -> Option<String> {
    let link = link.trim();
    match link.strip_prefix("http://") {
        Some(rest) => Some(format!("https://{rest}")),
        None => link.starts_with("https://").then(|| link.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(name: &str, overlap: &str) -> Value {
        json!({ "overlap": overlap, "audio": { "link": format!("http://a.animethemes.moe/{name}.ogg") } })
    }

    fn entry(version: i64, videos: Vec<Value>) -> Value {
        json!({ "version": version, "nsfw": false, "spoiler": false, "videos": { "nodes": videos } })
    }

    fn answer(themes: Value) -> Value {
        json!({ "data": { "filterAnimeByExternalSite": [{ "slug": "an_anime", "themes": themes }] } })
    }

    #[test]
    fn the_theme_is_the_first_opening_in_its_first_cut() {
        let raw = answer(json!([
            { "type": "ED", "sequence": 1, "entries": [entry(1, vec![video("ED1", "NONE")])] },
            { "type": "OP", "sequence": 2, "entries": [entry(1, vec![video("OP2", "NONE")])] },
            { "type": "OP", "sequence": 1, "entries": [
                entry(2, vec![video("OP1v2", "NONE")]),
                entry(1, vec![video("OP1-over", "OVER"), video("OP1", "NONE")]),
            ] },
        ]));
        assert_eq!(
            theme_of(&raw).unwrap().as_deref(),
            Some("https://a.animethemes.moe/OP1.ogg")
        );
    }

    #[test]
    fn an_anime_without_an_opening_is_given_its_ending() {
        let raw = answer(json!([
            { "type": "IN", "sequence": null, "entries": [entry(1, vec![video("IN1", "NONE")])] },
            { "type": "ED", "sequence": null, "entries": [entry(1, vec![video("ED1", "TRANS")])] },
        ]));
        assert_eq!(
            theme_of(&raw).unwrap().as_deref(),
            Some("https://a.animethemes.moe/ED1.ogg")
        );
    }

    #[test]
    fn a_cut_that_spoils_or_undresses_the_series_comes_after_one_that_does_not() {
        let mut first = entry(1, vec![video("OP1", "NONE")]);
        first["spoiler"] = json!(true);
        let raw = answer(json!([
            { "type": "OP", "sequence": 1, "entries": [first, entry(2, vec![video("OP1v2", "NONE")])] },
        ]));
        assert_eq!(
            theme_of(&raw).unwrap().as_deref(),
            Some("https://a.animethemes.moe/OP1v2.ogg")
        );
    }

    #[test]
    fn an_anime_with_no_sound_has_no_theme() {
        let silent = json!({ "overlap": "NONE", "audio": null });
        let raw = answer(json!([
            { "type": "OP", "sequence": 1, "entries": [entry(1, vec![silent])] },
        ]));
        assert_eq!(theme_of(&raw).unwrap(), None);
        assert_eq!(theme_of(&answer(json!([]))).unwrap(), None);
        let none = json!({ "data": { "filterAnimeByExternalSite": [] } });
        assert_eq!(theme_of(&none).unwrap(), None);
        assert!(theme_of(&json!({ "data": null })).is_err());
    }

    #[test]
    fn a_link_that_is_no_address_is_no_theme() {
        assert_eq!(secured("ftp://a.animethemes.moe/OP1.ogg"), None);
        assert_eq!(
            secured("https://a.animethemes.moe/OP1.ogg").as_deref(),
            Some("https://a.animethemes.moe/OP1.ogg")
        );
    }
}
