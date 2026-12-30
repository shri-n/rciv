use serde_json::Value;

use super::{add_tag, http, json_or_error, year_from_date, SearchDraft, Source};

pub struct Rawg;

fn api_key() -> Result<String, String> {
    crate::keys::get_key("rawg")
        .ok_or_else(|| "RAWG API key is not set. Add one in Settings.".to_string())
}

fn add_names(tags: &mut Vec<(String, String)>, v: &Value, key: &str, kind: &str, max: usize) {
    let Some(arr) = v.get(key).and_then(|x| x.as_array()) else {
        return;
    };
    for item in arr.iter().take(max) {
        let name = item
            .get("name")
            .and_then(|n| n.as_str())
            .or_else(|| item.as_str());
        if let Some(name) = name {
            add_tag(tags, kind, name);
        }
    }
}

fn add_nested_names(
    tags: &mut Vec<(String, String)>,
    v: &Value,
    key: &str,
    nested: &str,
    kind: &str,
    max: usize,
) {
    let Some(arr) = v.get(key).and_then(|x| x.as_array()) else {
        return;
    };
    for item in arr.iter().take(max) {
        if let Some(name) = item
            .get(nested)
            .and_then(|n| n.get("name"))
            .and_then(|n| n.as_str())
            .or_else(|| item.get("name").and_then(|n| n.as_str()))
        {
            add_tag(tags, kind, name);
        }
    }
}

fn parse_game(v: &Value, detailed: bool) -> Option<SearchDraft> {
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
    if let Some(esrb) = v
        .pointer("/esrb_rating/name")
        .and_then(|n| n.as_str())
        .filter(|n| !n.trim().is_empty())
    {
        facts.push(("ESRB".to_string(), esrb.to_string()));
    }
    if detailed {
        if let Some(site) = v.get("website").and_then(|w| w.as_str()).filter(|w| !w.trim().is_empty()) {
            facts.push(("Website".to_string(), site.to_string()));
        }
        if let Some(n) = v.get("achievements_count").and_then(|a| a.as_i64()).filter(|n| *n > 0) {
            facts.push(("Achievements".to_string(), n.to_string()));
        }
        if let Some(n) = v.get("ratings_count").and_then(|a| a.as_i64()).filter(|n| *n > 0) {
            facts.push(("Ratings".to_string(), n.to_string()));
        }
        if let Some(additions) = v.get("additions_count").and_then(|a| a.as_i64()).filter(|n| *n > 0) {
            facts.push(("DLC / additions".to_string(), additions.to_string()));
        }
    }
    let overview = v
        .get("description_raw")
        .and_then(|d| d.as_str())
        .or_else(|| v.get("description").and_then(|d| d.as_str()))
        .map(|d| super::clean_html(d))
        .filter(|d| !d.is_empty());
    let genres: Vec<String> = v
        .get("genres")
        .and_then(|g| g.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.get("name").and_then(|n| n.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let mut tags = Vec::new();
    for g in &genres {
        add_tag(&mut tags, "genre", g);
    }
    add_names(&mut tags, v, "developers", "developer", 8);
    add_names(&mut tags, v, "publishers", "publisher", 8);
    add_names(&mut tags, v, "tags", "tag", 20);
    add_names(&mut tags, v, "game_series", "series", 5);
    add_names(&mut tags, v, "creators", "creator", 8);
    add_nested_names(&mut tags, v, "platforms", "platform", "platform", 12);
    add_nested_names(&mut tags, v, "stores", "store", "store", 12);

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
        genres,
        external_rating: rating,
        facts,
        tags,
        detailed,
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
        Ok(items.iter().filter_map(|g| parse_game(g, false)).collect())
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
        parse_game(&v, true).ok_or_else(|| "RAWG returned incomplete data.".to_string())
    }
}
