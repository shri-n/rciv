use std::sync::OnceLock;

pub mod anilist;
pub mod googlebooks;
pub mod openlibrary;
pub mod rawg;
pub mod search;
pub mod tmdb;

use async_trait::async_trait;

/// A normalized search result / media detail returned by a `Source`.
#[derive(Debug, Clone, Default)]
pub struct SearchDraft {
    pub source: String,
    pub source_id: String,
    /// movie | tv | anime | manga | book | game | comic
    pub kind: String,
    pub title: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub overview: Option<String>,
    pub genres: Vec<String>,
    pub external_rating: Option<f64>,
    pub facts: Vec<(String, String)>,
    /// Imported metadata tags as `(kind, name)`, e.g. `("director", "Denis Villeneuve")`.
    pub tags: Vec<(String, String)>,
    /// True for full detail lookups; search results must not replace rich tags.
    pub detailed: bool,
    pub seasons: Vec<SeasonDraft>,
}

impl SearchDraft {
    pub fn media_id(&self) -> String {
        format!("{}:{}:{}", self.source, self.kind, self.source_id)
    }
}

#[derive(Debug, Clone, Default)]
pub struct SeasonDraft {
    pub season: i64,
    pub title: String,
    pub total: Option<i64>,
    pub cover: Option<String>,
    pub year: Option<i64>,
    pub overview: Option<String>,
}

#[async_trait]
pub trait Source: Send + Sync {
    async fn search(&self, q: &str, kind: &str) -> Result<Vec<SearchDraft>, String>;
    async fn get(&self, kind: &str, id: &str) -> Result<SearchDraft, String>;
}

pub fn http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("rciv/0.1 (personal media tracker)")
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .expect("failed to build http client")
    })
}

/// Append a normalized metadata tag, skipping blanks and case-insensitive duplicates
/// within the same kind.
pub fn add_tag(tags: &mut Vec<(String, String)>, kind: &str, name: &str) {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 160 {
        return;
    }
    if tags
        .iter()
        .any(|(k, n)| k == kind && n.eq_ignore_ascii_case(name))
    {
        return;
    }
    tags.push((kind.to_string(), name.to_string()));
}

pub fn year_from_date(date: &str) -> Option<i64> {
    if date.len() < 4 {
        return None;
    }
    date[..4].parse::<i64>().ok()
}

pub async fn json_or_error(resp: reqwest::Response, service: &str) -> Result<serde_json::Value, String> {
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        let short: String = body.chars().take(180).collect();
        return Err(match status.as_u16() {
            401 | 403 => format!("{service} rejected the API key (HTTP {}). Check it in Settings.", status.as_u16()),
            404 => format!("{service} returned not found (HTTP 404)."),
            429 => format!("{service} is rate limiting requests (HTTP 429). Try again shortly."),
            _ => format!("{service} request failed (HTTP {status}). {short}"),
        });
    }
    resp.json::<serde_json::Value>()
        .await
        .map_err(|e| format!("{service} returned an unexpected response: {e}"))
}

/// Naive HTML tag strip + a handful of entity decodes for API descriptions.
pub fn clean_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push('\n');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let out = out
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–");
    // collapse runs of blank lines
    let mut lines: Vec<&str> = out.lines().map(|l| l.trim()).collect();
    lines.dedup_by(|a, b| a.is_empty() && b.is_empty());
    lines.join("\n").trim().to_string()
}
