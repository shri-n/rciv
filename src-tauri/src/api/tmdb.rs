use serde_json::Value;

use super::{add_tag, http, json_or_error, year_from_date, SearchDraft, SeasonDraft, Source};

pub struct Tmdb;

fn api_key() -> Result<String, String> {
    crate::keys::get_key("tmdb")
        .ok_or_else(|| "TMDB API key is not set. Add one in Settings.".to_string())
}

fn cover(poster_path: Option<&Value>) -> Option<String> {
    poster_path
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|p| format!("https://image.tmdb.org/t/p/w500{p}"))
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

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty())
}

fn add_named_objects(
    tags: &mut Vec<(String, String)>,
    v: &Value,
    key: &str,
    field: &str,
    kind: &str,
    max: usize,
) {
    if let Some(arr) = v.get(key).and_then(|x| x.as_array()) {
        for item in arr.iter().take(max) {
            if let Some(name) = str_field(item, field) {
                add_tag(tags, kind, name);
            }
        }
    }
}

fn add_crew(tags: &mut Vec<(String, String)>, v: &Value, key: &str) {
    let Some(crew) = v.get(key).and_then(|x| x.as_array()) else {
        return;
    };
    for person in crew {
        let Some(name) = str_field(person, "name") else {
            continue;
        };
        let job = str_field(person, "job").unwrap_or("");
        match job {
            "Director" => add_tag(tags, "director", name),
            "Writer" | "Screenplay" | "Story" | "Teleplay" | "Author" | "Novel" => {
                add_tag(tags, "writer", name)
            }
            _ => {}
        }
    }
}

fn add_cast(tags: &mut Vec<(String, String)>, v: &Value, key: &str, max: usize) {
    let Some(cast) = v.get(key).and_then(|x| x.as_array()) else {
        return;
    };
    for (i, person) in cast.iter().take(max).enumerate() {
        if let Some(name) = str_field(person, "name") {
            add_tag(tags, "cast", name);
        }
        if i < 10 {
            if let Some(character) = str_field(person, "character") {
                add_tag(tags, "character", character);
            }
        }
        // TV aggregate_credits stores characters under roles[].
        if let Some(roles) = person.get("roles").and_then(|x| x.as_array()) {
            for role in roles.iter().take(2) {
                if i < 10 {
                    if let Some(character) = str_field(role, "character") {
                        add_tag(tags, "character", character);
                    }
                }
            }
        }
    }
}

fn add_keywords(tags: &mut Vec<(String, String)>, v: &Value) {
    let arr = v
        .pointer("/keywords/keywords")
        .or_else(|| v.pointer("/keywords/results"))
        .and_then(|x| x.as_array());
    if let Some(arr) = arr {
        for item in arr.iter().take(20) {
            if let Some(name) = str_field(item, "name") {
                add_tag(tags, "keyword", name);
            }
        }
    }
}

fn add_languages(tags: &mut Vec<(String, String)>, v: &Value) {
    if let Some(arr) = v.get("spoken_languages").and_then(|x| x.as_array()) {
        for item in arr.iter().take(10) {
            let name = str_field(item, "english_name").or_else(|| str_field(item, "name"));
            if let Some(name) = name {
                add_tag(tags, "language", name);
            }
        }
    }
}

fn add_countries(tags: &mut Vec<(String, String)>, v: &Value) {
    if let Some(arr) = v.get("production_countries").and_then(|x| x.as_array()) {
        for item in arr.iter().take(10) {
            if let Some(name) = str_field(item, "name") {
                add_tag(tags, "country", name);
            }
        }
    }
}

fn movie_certification(v: &Value) -> Option<String> {
    let results = v.pointer("/release_dates/results")?.as_array()?;
    let region = results
        .iter()
        .find(|r| str_field(r, "iso_3166_1") == Some("US"))
        .or_else(|| results.first())?;
    let releases = region.get("release_dates")?.as_array()?;
    for rd in releases {
        if let Some(cert) = str_field(rd, "certification") {
            return Some(cert.to_string());
        }
    }
    None
}

fn tv_content_rating(v: &Value) -> Option<String> {
    let results = v.pointer("/content_ratings/results")?.as_array()?;
    let region = results
        .iter()
        .find(|r| str_field(r, "iso_3166_1") == Some("US"))
        .or_else(|| results.first())?;
    str_field(region, "rating").map(String::from)
}

fn money(n: i64) -> String {
    let raw = n.to_string();
    let mut out = String::new();
    for (i, ch) in raw.chars().enumerate() {
        if i > 0 && (raw.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("${out}")
}

fn add_base_tags(tags: &mut Vec<(String, String)>, genres: &[String]) {
    for g in genres {
        add_tag(tags, "genre", g);
    }
}

async fn search_impl(
    q: &str,
    kind: &str,
    year: Option<i64>,
) -> Result<Vec<SearchDraft>, String> {
        let key = api_key()?;
        let (path, media_kind) = match kind {
            "movie" => ("search/movie", "movie"),
            "tv" => ("search/tv", "tv"),
            _ => return Ok(vec![]),
        };
        let url = format!("https://api.themoviedb.org/3/{path}");
        let mut params: Vec<(&str, String)> = vec![
            ("api_key", key.clone()),
            ("query", q.to_string()),
            ("include_adult", "false".to_string()),
            ("page", "1".to_string()),
        ];
        if let Some(y) = year {
            let key = if media_kind == "movie" { "year" } else { "first_air_date_year" };
            params.push((key, y.to_string()));
        }
        let resp = http()
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(|e| format!("Could not reach TMDB: {e}"))?;
        let v = json_or_error(resp, "TMDB").await?;
        let results = v
            .get("results")
            .and_then(|r| r.as_array())
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for r in results {
            let (title_key, date_key) = if media_kind == "movie" {
                ("title", "release_date")
            } else {
                ("name", "first_air_date")
            };
            let Some(title) = str_field(&r, title_key) else {
                continue;
            };
            let Some(id) = r.get("id").and_then(|x| x.as_i64()) else {
                continue;
            };
            let rating = r.get("vote_average").and_then(|x| x.as_f64()).filter(|x| *x > 0.0);
            out.push(SearchDraft {
                source: "tmdb".into(),
                source_id: id.to_string(),
                kind: media_kind.into(),
                title: title.to_string(),
                year: str_field(&r, date_key).and_then(year_from_date),
                cover: cover(r.get("poster_path")),
                total: None,
                unit: None,
                overview: str_field(&r, "overview").map(String::from),
                genres: vec![],
                external_rating: rating,
                facts: vec![],
                tags: vec![],
                detailed: false,
                seasons: vec![],
            });
        }
        Ok(out)
}

/// Search with an optional release/first-air year filter (used by legacy source matching).
pub async fn search_year(
    q: &str,
    kind: &str,
    year: Option<i64>,
) -> Result<Vec<SearchDraft>, String> {
    search_impl(q, kind, year).await
}

#[async_trait::async_trait]
impl Source for Tmdb {

    async fn search(&self, q: &str, kind: &str) -> Result<Vec<SearchDraft>, String> {
        search_impl(q, kind, None).await
    }

    async fn get(&self, kind: &str, id: &str) -> Result<SearchDraft, String> {
        let key = api_key()?;
        let (url, append) = match kind {
            "movie" => (
                format!("https://api.themoviedb.org/3/movie/{id}"),
                "credits,keywords,release_dates,external_ids",
            ),
            "tv" => (
                format!("https://api.themoviedb.org/3/tv/{id}"),
                "aggregate_credits,credits,keywords,content_ratings,external_ids",
            ),
            _ => return Err(format!("TMDB does not handle kind '{kind}'")),
        };
        let resp = http()
            .get(&url)
            .query(&[
                ("api_key", key.as_str()),
                ("append_to_response", append),
            ])
            .send()
            .await
            .map_err(|e| format!("Could not reach TMDB: {e}"))?;
        let v = json_or_error(resp, "TMDB").await?;
        let rating = v.get("vote_average").and_then(|x| x.as_f64()).filter(|x| *x > 0.0);
        let overview = str_field(&v, "overview").map(String::from);
        let genres = genre_names(&v);
        let mut facts: Vec<(String, String)> = Vec::new();
        let mut tags: Vec<(String, String)> = Vec::new();
        add_base_tags(&mut tags, &genres);

        if kind == "movie" {
            let title = str_field(&v, "title").unwrap_or("Untitled").to_string();
            let runtime = v.get("runtime").and_then(|x| x.as_i64()).filter(|x| *x > 0);
            if let Some(rt) = runtime {
                facts.push(("Runtime".into(), format!("{} min", rt)));
            }
            if let Some(tagline) = str_field(&v, "tagline") {
                facts.push(("Tagline".into(), tagline.to_string()));
            }
            if let Some(status) = str_field(&v, "status") {
                facts.push(("Status".into(), status.to_string()));
            }
            if let Some(release_date) = str_field(&v, "release_date") {
                facts.push(("Released".into(), release_date.to_string()));
            }
            if let Some(original) = str_field(&v, "original_title") {
                if original != title {
                    facts.push(("Original title".into(), original.to_string()));
                }
            }
            if let Some(cert) = movie_certification(&v) {
                facts.push(("Certification".into(), cert));
            }
            if let Some(budget) = v.get("budget").and_then(|x| x.as_i64()).filter(|x| *x > 0) {
                facts.push(("Budget".into(), money(budget)));
            }
            if let Some(revenue) = v.get("revenue").and_then(|x| x.as_i64()).filter(|x| *x > 0) {
                facts.push(("Revenue".into(), money(revenue)));
            }
            if let Some(imdb) = v.pointer("/external_ids/imdb_id").and_then(|x| x.as_str()) {
                if !imdb.trim().is_empty() {
                    facts.push(("IMDb".into(), imdb.to_string()));
                }
            }
            if let Some(homepage) = str_field(&v, "homepage") {
                facts.push(("Website".into(), homepage.to_string()));
            }

            if let Some(credits) = v.get("credits") {
                add_crew(&mut tags, credits, "crew");
                add_cast(&mut tags, credits, "cast", 12);
            }
            add_named_objects(&mut tags, &v, "production_companies", "name", "company", 10);
            add_countries(&mut tags, &v);
            add_languages(&mut tags, &v);
            add_keywords(&mut tags, &v);
            if let Some(name) = v.pointer("/belongs_to_collection/name").and_then(|x| x.as_str()) {
                add_tag(&mut tags, "franchise", name);
            }

            return Ok(SearchDraft {
                source: "tmdb".into(),
                source_id: id.to_string(),
                kind: "movie".into(),
                title,
                year: str_field(&v, "release_date").and_then(year_from_date),
                cover: cover(v.get("poster_path")),
                total: runtime,
                unit: runtime.map(|_| "min".to_string()),
                overview,
                genres,
                external_rating: rating,
                facts,
                tags,
                detailed: true,
                seasons: vec![],
            });
        }

        // TV
        let title = str_field(&v, "name").unwrap_or("Untitled").to_string();
        let mut seasons: Vec<SeasonDraft> = v
            .get("seasons")
            .and_then(|s| s.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| {
                        let number = s.get("season_number").and_then(|n| n.as_i64())?;
                        let count = s.get("episode_count").and_then(|n| n.as_i64()).unwrap_or(0);
                        if number < 1 || count <= 0 {
                            return None;
                        }
                        Some(SeasonDraft {
                            season: number,
                            title: str_field(s, "name")
                                .map(String::from)
                                .unwrap_or_else(|| format!("Season {number}")),
                            total: Some(count),
                            cover: cover(s.get("poster_path")),
                            year: str_field(s, "air_date").and_then(year_from_date),
                            overview: str_field(s, "overview").map(String::from),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        seasons.sort_by_key(|s| s.season);
        let season_episode_sum: i64 = seasons.iter().filter_map(|s| s.total).sum();
        let total = v
            .get("number_of_episodes")
            .and_then(|n| n.as_i64())
            .filter(|n| *n > 0)
            .or(if season_episode_sum > 0 { Some(season_episode_sum) } else { None });
        if let Some(n) = v.get("number_of_seasons").and_then(|n| n.as_i64()) {
            facts.push(("Seasons".into(), n.to_string()));
        }
        if let Some(n) = total {
            facts.push(("Episodes".into(), n.to_string()));
        }
        if let Some(s) = str_field(&v, "status") {
            facts.push(("Status".into(), s.to_string()));
        }
        if let Some(d) = str_field(&v, "first_air_date") {
            facts.push(("First aired".into(), d.to_string()));
        }
        if let Some(d) = str_field(&v, "last_air_date") {
            facts.push(("Last aired".into(), d.to_string()));
        }
        if let Some(tagline) = str_field(&v, "tagline") {
            facts.push(("Tagline".into(), tagline.to_string()));
        }
        if let Some(rt) = v
            .get("episode_run_time")
            .and_then(|x| x.as_array())
            .and_then(|a| a.first())
            .and_then(|x| x.as_i64())
            .filter(|x| *x > 0)
        {
            facts.push(("Episode runtime".into(), format!("{rt} min")));
        }
        if let Some(orig) = str_field(&v, "original_name") {
            if orig != title {
                facts.push(("Original title".into(), orig.to_string()));
            }
        }
        if let Some(cert) = tv_content_rating(&v) {
            facts.push(("Content rating".into(), cert));
        }
        if let Some(imdb) = v.pointer("/external_ids/imdb_id").and_then(|x| x.as_str()) {
            if !imdb.trim().is_empty() {
                facts.push(("IMDb".into(), imdb.to_string()));
            }
        }
        if let Some(homepage) = str_field(&v, "homepage") {
            facts.push(("Website".into(), homepage.to_string()));
        }

        if let Some(created) = v.get("created_by").and_then(|x| x.as_array()) {
            for p in created.iter().take(8) {
                if let Some(name) = str_field(p, "name") {
                    add_tag(&mut tags, "creator", name);
                }
            }
        }
        if let Some(ac) = v.get("aggregate_credits") {
            add_cast(&mut tags, ac, "cast", 12);
        }
        if let Some(credits) = v.get("credits") {
            add_crew(&mut tags, credits, "crew");
        }
        add_named_objects(&mut tags, &v, "networks", "name", "network", 8);
        add_named_objects(&mut tags, &v, "production_companies", "name", "company", 10);
        add_countries(&mut tags, &v);
        add_languages(&mut tags, &v);
        add_keywords(&mut tags, &v);

        Ok(SearchDraft {
            source: "tmdb".into(),
            source_id: id.to_string(),
            kind: "tv".into(),
            title,
            year: str_field(&v, "first_air_date").and_then(year_from_date),
            cover: cover(v.get("poster_path")),
            total,
            unit: total.map(|_| "ep".to_string()),
            overview,
            genres,
            external_rating: rating,
            facts,
            tags,
            detailed: true,
            seasons,
        })
    }
}
