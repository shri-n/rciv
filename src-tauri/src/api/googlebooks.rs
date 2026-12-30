use serde_json::Value;

use super::{add_tag, http, json_or_error, year_from_date, SearchDraft, Source};

pub struct GoogleBooks;

fn language_label(code: &str) -> String {
    match code {
        "en" => "English".into(),
        "de" => "German".into(),
        "fr" => "French".into(),
        "es" => "Spanish".into(),
        "it" => "Italian".into(),
        "ja" => "Japanese".into(),
        "pt" => "Portuguese".into(),
        "ru" => "Russian".into(),
        "zh" => "Chinese".into(),
        "ko" => "Korean".into(),
        "nl" => "Dutch".into(),
        "sv" => "Swedish".into(),
        "pl" => "Polish".into(),
        "ar" => "Arabic".into(),
        "hi" => "Hindi".into(),
        other => other.to_string(),
    }
}

fn parse_volume(item: &Value, detailed: bool) -> Option<SearchDraft> {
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
    let authors: Vec<String> = info
        .get("authors")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let cover = info
        .pointer("/imageLinks/thumbnail")
        .or_else(|| info.pointer("/imageLinks/smallThumbnail"))
        .and_then(|c| c.as_str())
        .map(|c| c.replace("http://", "https://"));
    let page_count = info.get("pageCount").and_then(|p| p.as_i64()).filter(|p| *p > 0);
    let published = info.get("publishedDate").and_then(|d| d.as_str());
    let mut facts = Vec::new();
    if let Some(p) = published {
        facts.push(("Published".to_string(), p.to_string()));
    }
    if let Some(identifier) = info
        .get("industryIdentifiers")
        .and_then(|i| i.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|x| x.get("type").and_then(|t| t.as_str()) == Some("ISBN_13"))
                .or_else(|| arr.first())
        })
        .and_then(|x| x.get("identifier").and_then(|i| i.as_str()))
    {
        facts.push(("ISBN".to_string(), identifier.to_string()));
    }
    if let Some(count) = info
        .get("ratingsCount")
        .and_then(|r| r.as_i64())
        .filter(|r| *r > 0)
    {
        facts.push(("Ratings".to_string(), count.to_string()));
    }
    let genres: Vec<String> = info
        .get("categories")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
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
        if let Some(publisher) = info.get("publisher").and_then(|p| p.as_str()) {
            add_tag(&mut tags, "publisher", publisher);
        }
        if let Some(lang) = info.get("language").and_then(|l| l.as_str()) {
            add_tag(&mut tags, "language", &language_label(lang));
        }
    }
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
        tags,
        detailed,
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
        Ok(items.iter().filter_map(|i| parse_volume(i, false)).collect())
    }

    async fn get(&self, _kind: &str, id: &str) -> Result<SearchDraft, String> {
        let resp = http()
            .get(format!("https://www.googleapis.com/books/v1/volumes/{id}"))
            .send()
            .await
            .map_err(|e| format!("Could not reach Google Books: {e}"))?;
        let v = json_or_error(resp, "Google Books").await?;
        parse_volume(&v, true).ok_or_else(|| "Google Books returned incomplete data.".to_string())
    }
}
