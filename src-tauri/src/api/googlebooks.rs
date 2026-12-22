use serde_json::Value;

use super::{http, json_or_error, year_from_date, SearchDraft, Source};

pub struct GoogleBooks;

fn parse_volume(item: &Value) -> Option<SearchDraft> {
    let id = item.get("id")?.as_str()?;
    let info = item.get("volumeInfo")?;
    let title = info.get("title")?.as_str()?.trim();
    if title.is_empty() {
        return None;
    }
    let subtitle = info.get("subtitle").and_then(|s| s.as_str()).filter(|s| !s.trim().is_empty());
    let full_title = match subtitle {
        Some(s) => format!("{title}: {s}"),
        None => title.to_string(),
    };
    let authors = info
        .get("authors")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty());
    let cover = info
        .pointer("/imageLinks/thumbnail")
        .or_else(|| info.pointer("/imageLinks/smallThumbnail"))
        .and_then(|c| c.as_str())
        .map(|c| c.replace("http://", "https://"));
    let page_count = info.get("pageCount").and_then(|p| p.as_i64()).filter(|p| *p > 0);
    let published = info.get("publishedDate").and_then(|d| d.as_str());
    let mut facts = Vec::new();
    if let Some(a) = authors {
        facts.push(("Author".to_string(), a));
    }
    if let Some(p) = published {
        facts.push(("Published".to_string(), p.to_string()));
    }
    if let Some(publisher) = info.get("publisher").and_then(|p| p.as_str()) {
        facts.push(("Publisher".to_string(), publisher.to_string()));
    }
    let genres = info
        .get("categories")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.as_str().map(String::from))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let external_rating = info
        .get("averageRating")
        .and_then(|r| r.as_f64())
        .filter(|r| *r > 0.0);
    Some(SearchDraft {
        source: "googlebooks".into(),
        source_id: id.to_string(),
        kind: "book".into(),
        title: full_title,
        year: published.and_then(year_from_date),
        cover,
        total: page_count,
        unit: page_count.map(|_| "pg".to_string()),
        overview: info
            .get("description")
            .and_then(|d| d.as_str())
            .map(String::from),
        genres,
        external_rating,
        facts,
        seasons: vec![],
    })
}

#[async_trait::async_trait]
impl Source for GoogleBooks {

    async fn search(&self, q: &str, _kind: &str) -> Result<Vec<SearchDraft>, String> {
        let resp = http()
            .get("https://www.googleapis.com/books/v1/volumes")
            .query(&[("q", q), ("maxResults", "20"), ("printType", "books")])
            .send()
            .await
            .map_err(|e| format!("Could not reach Google Books: {e}"))?;
        let v = json_or_error(resp, "Google Books").await?;
        let items = v
            .get("items")
            .and_then(|i| i.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(items.iter().filter_map(parse_volume).collect())
    }

    async fn get(&self, _kind: &str, id: &str) -> Result<SearchDraft, String> {
        let resp = http()
            .get(format!("https://www.googleapis.com/books/v1/volumes/{id}"))
            .send()
            .await
            .map_err(|e| format!("Could not reach Google Books: {e}"))?;
        let v = json_or_error(resp, "Google Books").await?;
        parse_volume(&v).ok_or_else(|| "Google Books returned incomplete data.".to_string())
    }
}
