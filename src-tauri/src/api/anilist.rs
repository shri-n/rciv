use serde_json::{json, Value};

use super::{clean_html, http, year_from_date, SearchDraft, Source};

pub struct AniList;

const FIELDS: &str = r#"
  id
  title { romaji english }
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

#[async_trait::async_trait]
impl Source for AniList {

    async fn search(&self, q: &str, kind: &str) -> Result<Vec<SearchDraft>, String> {
        let media_type = match kind {
            "anime" => "ANIME",
            "manga" => "MANGA",
            _ => return Ok(vec![]),
        };
        let query = format!(
            "query ($search: String, $type: MediaType) {{ Page(perPage: 20) {{ media(search: $search, type: $type, sort: SEARCH_MATCH) {{ {FIELDS} }} }} }}"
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
        Ok(items.iter().filter_map(|m| parse_media(m, kind)).collect())
    }

    async fn get(&self, kind: &str, id: &str) -> Result<SearchDraft, String> {
        let media_type = match kind {
            "anime" => "ANIME",
            "manga" => "MANGA",
            _ => return Err(format!("AniList does not handle kind '{kind}'")),
        };
        let id_num: i64 = id.parse().map_err(|_| "Invalid AniList id".to_string())?;
        let query = format!(
            "query ($id: Int, $type: MediaType) {{ Media(id: $id, type: $type) {{ {FIELDS} }} }}"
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
        parse_media(media, kind).ok_or_else(|| "AniList media was incomplete.".to_string())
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

fn parse_media(m: &Value, kind: &str) -> Option<SearchDraft> {
    let id = m.get("id")?.as_i64()?;
    let title = m
        .pointer("/title/english")
        .and_then(|t| t.as_str())
        .filter(|t| !t.trim().is_empty())
        .or_else(|| m.pointer("/title/romaji").and_then(|t| t.as_str()))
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
        seasons: vec![],
    })
}

// keep year_from_date imported for future use (e.g. season air dates)
#[allow(dead_code)]
fn _year(date: &str) -> Option<i64> {
    year_from_date(date)
}
