use serde_json::{json, Value};

use super::{add_tag, clean_html, http, year_from_date, SearchDraft, Source};

pub struct AniList;

const SEARCH_FIELDS: &str = r#"
  id
  title { romaji english native }
  coverImage { large }
  startDate { year }
  episodes
  chapters
  volumes
  genres
  description(asHtml: false)
  averageScore
  format
  status
"#;

const DETAIL_FIELDS: &str = r#"
  id
  title { romaji english native }
  synonyms
  coverImage { large }
  bannerImage
  startDate { year month day }
  endDate { year month day }
  episodes
  chapters
  volumes
  duration
  genres
  tags { name rank isMediaSpoiler }
  description(asHtml: false)
  averageScore
  meanScore
  popularity
  favourites
  format
  status
  source
  season
  seasonYear
  studios { edges { isMain node { name } } }
  staff(perPage: 10) { edges { role node { name { full } } } }
  characters(perPage: 12) {
    edges {
      role
      node { name { full } }
      voiceActors(language: JAPANESE) { name { full } }
    }
  }
"#;

#[async_trait::async_trait]
impl Source for AniList {

    async fn search(&self, q: &str, kind: &str) -> Result<Vec<SearchDraft>, String> {
        let media_type = match kind {
            "anime" => "ANIME",
            "manga" => "MANGA",
            _ => return Ok(vec![]),
        };
        let query = format!(
            "query ($search: String, $type: MediaType) {{ Page(perPage: 20) {{ media(search: $search, type: $type, sort: SEARCH_MATCH) {{ {SEARCH_FIELDS} }} }} }}"
        );
        let body = json!({ "query": query, "variables": { "search": q, "type": media_type } });
        let resp = http()
            .post("https://graphql.anilist.co")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Could not reach AniList: {e}"))?;
        let status = resp.status();
        let v: Value = resp
            .json()
            .await
            .map_err(|e| format!("AniList returned an unexpected response: {e}"))?;
        if !status.is_success() {
            let msg = v
                .pointer("/errors/0/message")
                .and_then(|m| m.as_str())
                .unwrap_or("request failed");
            return Err(if status.as_u16() == 429 {
                "AniList is rate limiting requests. Try again shortly.".to_string()
            } else {
                format!("AniList error (HTTP {}): {msg}", status.as_u16())
            });
        }
        let items = v
            .pointer("/data/Page/media")
            .and_then(|m| m.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|m| parse_media(m, kind, false))
            .collect())
    }

    async fn get(&self, kind: &str, id: &str) -> Result<SearchDraft, String> {
        let media_type = match kind {
            "anime" => "ANIME",
            "manga" => "MANGA",
            _ => return Err(format!("AniList does not handle kind '{kind}'")),
        };
        let id_num: i64 = id.parse().map_err(|_| "Invalid AniList id".to_string())?;
        let query = format!(
            "query ($id: Int, $type: MediaType) {{ Media(id: $id, type: $type) {{ {DETAIL_FIELDS} }} }}"
        );
        let body = json!({ "query": query, "variables": { "id": id_num, "type": media_type } });
        let resp = http()
            .post("https://graphql.anilist.co")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Could not reach AniList: {e}"))?;
        let status = resp.status();
        let v: Value = resp
            .json()
            .await
            .map_err(|e| format!("AniList returned an unexpected response: {e}"))?;
        if !status.is_success() {
            return Err(format!("AniList request failed (HTTP {})", status.as_u16()));
        }
        let media = v
            .pointer("/data/Media")
            .ok_or_else(|| "AniList returned no media for that id.".to_string())?;
        parse_media(media, kind, true).ok_or_else(|| "AniList media was incomplete.".to_string())
    }
}

fn format_label(format: &str) -> String {
    match format {
        "TV" => "TV".into(),
        "TV_SHORT" => "TV Short".into(),
        "MOVIE" => "Movie".into(),
        "SPECIAL" => "Special".into(),
        "OVA" => "OVA".into(),
        "ONA" => "ONA".into(),
        "MUSIC" => "Music".into(),
        "MANGA" => "Manga".into(),
        "NOVEL" => "Light Novel".into(),
        "ONE_SHOT" => "One Shot".into(),
        other => other.replace('_', " "),
    }
}

fn source_label(source: &str) -> String {
    match source {
        "ORIGINAL" => "Original".into(),
        "MANGA" => "Manga".into(),
        "LIGHT_NOVEL" => "Light Novel".into(),
        "VISUAL_NOVEL" => "Visual Novel".into(),
        "VIDEO_GAME" => "Video Game".into(),
        "WEB_NOVEL" => "Web Novel".into(),
        "NOVEL" => "Novel".into(),
        "DOUJINSHI" => "Doujinshi".into(),
        "ANIME" => "Anime".into(),
        "LIVE_ACTION" => "Live Action".into(),
        "GAME" => "Game".into(),
        "MULTIMEDIA" => "Multimedia".into(),
        "OTHER" => "Other".into(),
        other => other.replace('_', " "),
    }
}

fn date_label(d: &Value) -> Option<String> {
    let year = d.get("year").and_then(|y| y.as_i64())?;
    let month = d.get("month").and_then(|m| m.as_i64());
    let day = d.get("day").and_then(|n| n.as_i64());
    Some(match (month, day) {
        (Some(m), Some(day)) => format!("{year}-{m:02}-{day:02}"),
        (Some(m), None) => format!("{year}-{m:02}"),
        _ => year.to_string(),
    })
}

fn parse_media(m: &Value, kind: &str, detailed: bool) -> Option<SearchDraft> {
    let id = m.get("id")?.as_i64()?;
    let title = m
        .pointer("/title/english")
        .and_then(|t| t.as_str())
        .filter(|t| !t.trim().is_empty())
        .or_else(|| {
            m.pointer("/title/romaji")
                .and_then(|t| t.as_str())
                .filter(|t| !t.trim().is_empty())
        })
        .or_else(|| m.pointer("/title/native").and_then(|t| t.as_str()))
        .unwrap_or("Untitled");
    let (total, unit) = if kind == "anime" {
        (m.get("episodes").and_then(|e| e.as_i64()).filter(|e| *e > 0), Some("ep"))
    } else {
        (
            m.get("chapters").and_then(|c| c.as_i64()).filter(|c| *c > 0),
            Some("ch"),
        )
    };
    let mut facts = Vec::new();
    if let Some(fmt) = m.get("format").and_then(|f| f.as_str()) {
        facts.push(("Format".to_string(), format_label(fmt)));
    }
    if kind == "manga" {
        if let Some(vols) = m.get("volumes").and_then(|v| v.as_i64()).filter(|v| *v > 0) {
            facts.push(("Volumes".to_string(), vols.to_string()));
        }
    }
    if let Some(status) = m.get("status").and_then(|s| s.as_str()) {
        let label = match status {
            "FINISHED" => "Finished",
            "RELEASING" => "Releasing",
            "NOT_YET_RELEASED" => "Not yet released",
            "CANCELLED" => "Cancelled",
            "HIATUS" => "Hiatus",
            other => other,
        };
        facts.push(("Status".to_string(), label.to_string()));
    }
    let genres = m
        .get("genres")
        .and_then(|g| g.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.as_str().map(String::from))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let mut tags: Vec<(String, String)> = Vec::new();
    for g in &genres {
        add_tag(&mut tags, "genre", g);
    }

    if detailed {
        if let Some(duration) = m.get("duration").and_then(|d| d.as_i64()).filter(|d| *d > 0) {
            facts.push(("Duration".to_string(), format!("{duration} min")));
        }
        if let Some(season) = m.get("season").and_then(|s| s.as_str()) {
            let label = match m.get("seasonYear").and_then(|y| y.as_i64()) {
                Some(year) => format!("{} {}", season.replace('_', " ").to_lowercase(), year),
                None => season.replace('_', " ").to_lowercase(),
            };
            facts.push(("Season".to_string(), label));
        }
        if let Some(source) = m.get("source").and_then(|s| s.as_str()) {
            facts.push(("Source".to_string(), source_label(source)));
        }
        if let Some(start) = m.get("startDate").and_then(date_label) {
            facts.push(("Start date".to_string(), start));
        }
        if let Some(end) = m.get("endDate").and_then(date_label) {
            facts.push(("End date".to_string(), end));
        }
        if let Some(native) = m
            .pointer("/title/native")
            .and_then(|t| t.as_str())
            .filter(|t| !t.trim().is_empty() && *t != title)
        {
            facts.push(("Native title".to_string(), native.to_string()));
        }
        if let Some(syns) = m.get("synonyms").and_then(|s| s.as_array()) {
            let names: Vec<&str> = syns
                .iter()
                .take(4)
                .filter_map(|s| s.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if !names.is_empty() {
                facts.push(("Also known as".to_string(), names.join(", ")));
            }
        }
        if let Some(pop) = m.get("popularity").and_then(|p| p.as_i64()).filter(|p| *p > 0) {
            facts.push(("Popularity".to_string(), pop.to_string()));
        }
        if let Some(favs) = m.get("favourites").and_then(|p| p.as_i64()).filter(|p| *p > 0) {
            facts.push(("Favourites".to_string(), favs.to_string()));
        }
        if let Some(mean) = m.get("meanScore").and_then(|s| s.as_f64()).filter(|s| *s > 0.0) {
            facts.push(("Mean score".to_string(), format!("{:.1}", mean / 10.0)));
        }

        if let Some(tag_arr) = m.get("tags").and_then(|t| t.as_array()) {
            for t in tag_arr.iter().take(20) {
                if t.get("isMediaSpoiler").and_then(|s| s.as_bool()).unwrap_or(false) {
                    continue;
                }
                if let Some(name) = t.get("name").and_then(|n| n.as_str()) {
                    add_tag(&mut tags, "tag", name);
                }
            }
        }
        if let Some(edges) = m
            .pointer("/studios/edges")
            .and_then(|s| s.as_array())
        {
            for edge in edges.iter().take(8) {
                if let Some(name) = edge.pointer("/node/name").and_then(|n| n.as_str()) {
                    add_tag(&mut tags, "studio", name);
                }
            }
        }
        if let Some(edges) = m.pointer("/staff/edges").and_then(|s| s.as_array()) {
            for edge in edges {
                let Some(name) = edge
                    .pointer("/node/name/full")
                    .and_then(|n| n.as_str())
                    .filter(|n| !n.trim().is_empty())
                else {
                    continue;
                };
                let role = edge
                    .get("role")
                    .and_then(|r| r.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let before = tags.len();
                if role.contains("original creator") || role.contains("original story") {
                    add_tag(&mut tags, "creator", name);
                }
                if role.contains("director") {
                    add_tag(&mut tags, "director", name);
                }
                if role.contains("series composition")
                    || role.contains("script")
                    || role.contains("screenplay")
                {
                    add_tag(&mut tags, "writer", name);
                }
                if kind == "manga" {
                    if role.contains("story") {
                        add_tag(&mut tags, "author", name);
                    }
                    if role.contains("art") {
                        add_tag(&mut tags, "artist", name);
                    }
                } else if role.contains("story") && !role.contains("original") {
                    add_tag(&mut tags, "writer", name);
                }
                if tags.len() == before {
                    add_tag(&mut tags, "staff", name);
                }
            }
        }
        if let Some(edges) = m.pointer("/characters/edges").and_then(|c| c.as_array()) {
            for edge in edges.iter().take(12) {
                if let Some(name) = edge
                    .pointer("/node/name/full")
                    .and_then(|n| n.as_str())
                    .filter(|n| !n.trim().is_empty())
                {
                    add_tag(&mut tags, "character", name);
                }
                if let Some(vas) = edge.get("voiceActors").and_then(|v| v.as_array()) {
                    for va in vas {
                        if let Some(name) = va
                            .pointer("/name/full")
                            .and_then(|n| n.as_str())
                            .filter(|n| !n.trim().is_empty())
                        {
                            add_tag(&mut tags, "voice_actor", name);
                        }
                    }
                }
            }
        }
    }

    let external_rating = m
        .get("averageScore")
        .and_then(|s| s.as_f64())
        .filter(|s| *s > 0.0)
        .map(|s| s / 10.0);
    Some(SearchDraft {
        source: "anilist".into(),
        source_id: id.to_string(),
        kind: kind.into(),
        title: title.to_string(),
        year: m.pointer("/startDate/year").and_then(|y| y.as_i64()),
        cover: m
            .pointer("/coverImage/large")
            .and_then(|c| c.as_str())
            .map(String::from),
        total,
        unit: total.map(|_| unit.unwrap_or("ep").to_string()),
        overview: m
            .get("description")
            .and_then(|d| d.as_str())
            .map(clean_html)
            .filter(|d| !d.is_empty()),
        genres,
        external_rating,
        facts,
        tags,
        detailed,
        seasons: vec![],
    })
}

// keep year_from_date imported for future use (e.g. season air dates)
#[allow(dead_code)]
fn _year(date: &str) -> Option<i64> {
    year_from_date(date)
}
