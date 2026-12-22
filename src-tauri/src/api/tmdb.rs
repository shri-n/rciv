use serde_json::Value;

use super::{http, json_or_error, year_from_date, SearchDraft, SeasonDraft, Source};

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

#[async_trait::async_trait]
impl Source for Tmdb {

    async fn search(&self, q: &str, kind: &str) -> Result<Vec<SearchDraft>, String> {
        let key = api_key()?;
        let (path, media_kind) = match kind {
            "movie" => ("search/movie", "movie"),
            "tv" => ("search/tv", "tv"),
            _ => return Ok(vec![]),
        };
        let url = format!("https://api.themoviedb.org/3/{path}");
        let resp = http()
            .get(&url)
            .query(&[
                ("api_key", key.as_str()),
                ("query", q),
                ("include_adult", "false"),
                ("page", "1"),
            ])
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
                seasons: vec![],
            });
        }
        Ok(out)
    }

    async fn get(&self, kind: &str, id: &str) -> Result<SearchDraft, String> {
        let key = api_key()?;
        let url = match kind {
            "movie" => format!("https://api.themoviedb.org/3/movie/{id}"),
            "tv" => format!("https://api.themoviedb.org/3/tv/{id}"),
            _ => return Err(format!("TMDB does not handle kind '{kind}'")),
        };
        let resp = http()
            .get(&url)
            .query(&[("api_key", key.as_str())])
            .send()
            .await
            .map_err(|e| format!("Could not reach TMDB: {e}"))?;
        let v = json_or_error(resp, "TMDB").await?;
        let rating = v.get("vote_average").and_then(|x| x.as_f64()).filter(|x| *x > 0.0);
        let overview = str_field(&v, "overview").map(String::from);
        let genres = genre_names(&v);
        let mut facts: Vec<(String, String)> = Vec::new();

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
            seasons,
        })
    }
}
