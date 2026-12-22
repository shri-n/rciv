use serde_json::Value;

use super::{http, json_or_error, year_from_date, SearchDraft, Source};

pub struct Rawg;

fn api_key() -> Result<String, String> {
    crate::keys::get_key("rawg")
        .ok_or_else(|| "RAWG API key is not set. Add one in Settings.".to_string())
}

fn genre_names(v: &Value) -> Vec<String> {
    v.get("genres")
        .and_then(|g| g.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.get("name").and_then(|n| n.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_game(v: &Value) -> Option<SearchDraft> {
    let id = v.get("id")?.as_i64()?;
    let title = v.get("name")?.as_str()?.trim();
    if title.is_empty() {
        return None;
    }
    let playtime = v.get("playtime").and_then(|p| p.as_i64()).filter(|p| *p > 0);
    let released = v.get("released").and_then(|r| r.as_str());
    let mut facts = Vec::new();
    if let Some(m) = v.get("metacritic").and_then(|m| m.as_i64()).filter(|m| *m > 0) {
        facts.push(("Metacritic".to_string(), m.to_string()));
    }
    if let Some(r) = released {
        facts.push(("Released".to_string(), r.to_string()));
    }
    if let Some(devs) = v.get("developers").and_then(|d| d.as_array()) {
        let names: Vec<&str> = devs.iter().filter_map(|d| d.get("name").and_then(|n| n.as_str())).collect();
        if !names.is_empty() {
            facts.push(("Developer".to_string(), names.join(", ")));
        }
    }
    if let Some(pubs) = v.get("publishers").and_then(|d| d.as_array()) {
        let names: Vec<&str> = pubs.iter().filter_map(|d| d.get("name").and_then(|n| n.as_str())).collect();
        if !names.is_empty() {
            facts.push(("Publisher".to_string(), names.join(", ")));
        }
    }
    let overview = v
        .get("description_raw")
        .and_then(|d| d.as_str())
        .or_else(|| v.get("description").and_then(|d| d.as_str()))
        .map(|d| super::clean_html(d))
        .filter(|d| !d.is_empty());
    let rating = v.get("rating").and_then(|r| r.as_f64()).filter(|r| *r > 0.0).map(|r| r * 2.0);
    Some(SearchDraft {
        source: "rawg".into(),
        source_id: id.to_string(),
        kind: "game".into(),
        title: title.to_string(),
        year: released.and_then(year_from_date),
        cover: v
            .get("background_image")
            .and_then(|c| c.as_str())
            .map(String::from),
        total: playtime,
        unit: playtime.map(|_| "h".to_string()),
        overview,
        genres: genre_names(v),
        external_rating: rating,
        facts,
        seasons: vec![],
    })
}

#[async_trait::async_trait]
impl Source for Rawg {

    async fn search(&self, q: &str, _kind: &str) -> Result<Vec<SearchDraft>, String> {
        let key = api_key()?;
        let resp = http()
            .get("https://api.rawg.io/api/games")
            .query(&[("key", key.as_str()), ("search", q), ("page_size", "20")])
            .send()
            .await
            .map_err(|e| format!("Could not reach RAWG: {e}"))?;
        let v = json_or_error(resp, "RAWG").await?;
        let items = v
            .get("results")
            .and_then(|r| r.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(items.iter().filter_map(parse_game).collect())
    }

    async fn get(&self, _kind: &str, id: &str) -> Result<SearchDraft, String> {
        let key = api_key()?;
        let resp = http()
            .get(format!("https://api.rawg.io/api/games/{id}"))
            .query(&[("key", key.as_str())])
            .send()
            .await
            .map_err(|e| format!("Could not reach RAWG: {e}"))?;
        let v = json_or_error(resp, "RAWG").await?;
        parse_game(&v).ok_or_else(|| "RAWG returned incomplete data.".to_string())
    }
}
