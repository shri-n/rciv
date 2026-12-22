use serde_json::Value;

use super::{http, json_or_error, year_from_date, SearchDraft, Source};

/// Open Library (Internet Archive) — keyless fallback for books when Google Books is unavailable.
pub struct OpenLibrary;

fn parse_doc(doc: &Value) -> Option<SearchDraft> {
    let key = doc.get("key")?.as_str()?;
    let source_id = key.trim_start_matches("/works/").to_string();
    let title = doc.get("title")?.as_str()?.trim();
    if title.is_empty() {
        return None;
    }
    let authors: Vec<String> = doc
        .get("author_name")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let pages = doc
        .get("number_of_pages_median")
        .and_then(|p| p.as_i64())
        .filter(|p| *p > 0);
    let cover = doc
        .get("cover_i")
        .and_then(|c| c.as_i64())
        .map(|c| format!("https://covers.openlibrary.org/b/id/{c}-L.jpg"));
    let year = doc
        .get("first_publish_year")
        .and_then(|y| y.as_i64())
        .or_else(|| doc.get("first_publish_date").and_then(|d| d.as_str()).and_then(year_from_date));
    let mut facts = Vec::new();
    if !authors.is_empty() {
        facts.push(("Author".to_string(), authors.iter().take(4).cloned().collect::<Vec<_>>().join(", ")));
    }
    if let Some(ed) = doc.get("edition_count").and_then(|e| e.as_i64()).filter(|e| *e > 0) {
        facts.push(("Editions".to_string(), ed.to_string()));
    }
    let genres: Vec<String> = doc
        .get("subject")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.as_str().map(String::from))
                .take(6)
                .collect()
        })
        .unwrap_or_default();
    let overview = doc
        .get("description")
        .map(|d| match d {
            Value::String(s) => s.clone(),
            other => other
                .get("value")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
        })
        .filter(|s| !s.trim().is_empty());
    Some(SearchDraft {
        source: "openlibrary".into(),
        source_id,
        kind: "book".into(),
        title: title.to_string(),
        year,
        cover,
        total: pages,
        unit: pages.map(|_| "pg".to_string()),
        overview,
        genres,
        external_rating: None,
        facts,
        seasons: vec![],
    })
}

#[async_trait::async_trait]
impl Source for OpenLibrary {

    async fn search(&self, q: &str, _kind: &str) -> Result<Vec<SearchDraft>, String> {
        let resp = http()
            .get("https://openlibrary.org/search.json")
            .query(&[
                ("q", q),
                ("limit", "20"),
                (
                    "fields",
                    "key,title,author_name,first_publish_year,cover_i,number_of_pages_median,subject,edition_count",
                ),
            ])
            .send()
            .await
            .map_err(|e| format!("Could not reach Open Library: {e}"))?;
        let v = json_or_error(resp, "Open Library").await?;
        let docs = v
            .get("docs")
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();
        Ok(docs.iter().filter_map(parse_doc).collect())
    }

    async fn get(&self, _kind: &str, id: &str) -> Result<SearchDraft, String> {
        let resp = http()
            .get(format!("https://openlibrary.org/works/{id}.json"))
            .send()
            .await
            .map_err(|e| format!("Could not reach Open Library: {e}"))?;
        let v = json_or_error(resp, "Open Library").await?;
        // reuse the search-doc parser by mapping the work payload shape
        let mut doc = v.clone();
        if let Some(obj) = doc.as_object_mut() {
            obj.insert("key".into(), Value::String(format!("/works/{id}")));
            if let Some(covers) = v.get("covers").and_then(|c| c.as_array()) {
                if let Some(first) = covers.first().and_then(|c| c.as_i64()) {
                    obj.insert("cover_i".into(), Value::from(first));
                }
            }
            if let Some(subjects) = v.get("subjects").and_then(|s| s.as_array()) {
                let short: Vec<Value> = subjects.iter().take(6).cloned().collect();
                obj.insert("subject".into(), Value::Array(short));
            }
        }
        parse_doc(&doc).ok_or_else(|| "Open Library returned incomplete data.".to_string())
    }
}
