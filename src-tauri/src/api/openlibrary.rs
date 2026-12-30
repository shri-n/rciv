use serde_json::Value;

use super::{add_tag, http, json_or_error, year_from_date, SearchDraft, Source};

/// Open Library (Internet Archive) — keyless fallback for books when Google Books is unavailable.
pub struct OpenLibrary;

fn language_label(code: &str) -> String {
    match code {
        "eng" | "en" => "English".into(),
        "ger" | "deu" | "de" => "German".into(),
        "fre" | "fra" | "fr" => "French".into(),
        "spa" | "es" => "Spanish".into(),
        "ita" | "it" => "Italian".into(),
        "jpn" | "ja" => "Japanese".into(),
        "por" | "pt" => "Portuguese".into(),
        "rus" | "ru" => "Russian".into(),
        "chi" | "zho" | "zh" => "Chinese".into(),
        "kor" | "ko" => "Korean".into(),
        "dut" | "nld" | "nl" => "Dutch".into(),
        "swe" | "sv" => "Swedish".into(),
        "pol" | "pl" => "Polish".into(),
        "ara" | "ar" => "Arabic".into(),
        "hin" | "hi" => "Hindi".into(),
        other => other.to_string(),
    }
}

fn parse_doc(doc: &Value, detailed: bool) -> Option<SearchDraft> {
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
                .filter_map(|a| a.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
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
    if let Some(ed) = doc.get("edition_count").and_then(|e| e.as_i64()).filter(|e| *e > 0) {
        facts.push(("Editions".to_string(), ed.to_string()));
    }
    if let Some(isbn) = doc
        .get("isbn")
        .and_then(|i| i.as_array())
        .and_then(|arr| arr.first())
        .and_then(|s| s.as_str())
    {
        facts.push(("ISBN".to_string(), isbn.to_string()));
    }
    let genres: Vec<String> = doc
        .get("subject")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.as_str().map(String::from))
                .take(8)
                .collect()
        })
        .unwrap_or_default();
    let mut tags: Vec<(String, String)> = Vec::new();
    for g in &genres {
        add_tag(&mut tags, "genre", g);
    }
    for a in &authors {
        add_tag(&mut tags, "author", a);
    }
    if detailed {
        if let Some(pub_names) = doc.get("publisher").and_then(|p| p.as_array()) {
            let first = pub_names
                .iter()
                .filter_map(|p| p.as_str())
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .take(3);
            for p in first {
                add_tag(&mut tags, "publisher", p);
            }
        } else if let Some(p) = doc.get("publisher").and_then(|p| p.as_str()) {
            add_tag(&mut tags, "publisher", p);
        }
        if let Some(langs) = doc.get("language").and_then(|l| l.as_array()) {
            for lang in langs.iter().take(3).filter_map(|l| l.as_str()) {
                add_tag(&mut tags, "language", &language_label(lang));
            }
        } else if let Some(lang) = doc.get("language").and_then(|l| l.as_str()) {
            add_tag(&mut tags, "language", &language_label(lang));
        }
    }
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
        tags,
        detailed,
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
                    "key,title,author_name,first_publish_year,cover_i,number_of_pages_median,subject,edition_count,publisher,language,isbn",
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
        Ok(docs.iter().filter_map(|d| parse_doc(d, false)).collect())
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
                let short: Vec<Value> = subjects.iter().take(8).cloned().collect();
                obj.insert("subject".into(), Value::Array(short));
            }
            if let Some(subject_people) = v.get("subject_people").and_then(|s| s.as_array()) {
                let short: Vec<Value> = subject_people.iter().take(10).cloned().collect();
                obj.insert("author_name".into(), Value::Array(short));
            }
            if let Some(publishers) = v.get("publishers").and_then(|p| p.as_array()) {
                let short: Vec<Value> = publishers.iter().take(3).cloned().collect();
                obj.insert("publisher".into(), Value::Array(short));
            }
            if let Some(languages) = v.get("languages").and_then(|l| l.as_array()) {
                let short: Vec<Value> = languages.iter().take(3).cloned().collect();
                obj.insert("language".into(), Value::Array(short));
            }
        }
        parse_doc(&doc, true).ok_or_else(|| "Open Library returned incomplete data.".to_string())
    }
}
