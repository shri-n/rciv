use crate::api::{
    anilist::AniList, googlebooks::GoogleBooks, openlibrary::OpenLibrary, rawg::Rawg, tmdb::Tmdb,
    SearchDraft, Source,
};

async fn search_books(q: &str) -> Result<Vec<SearchDraft>, String> {
    match GoogleBooks.search(q, "book").await {
        Ok(v) if !v.is_empty() => Ok(v),
        Ok(_) => OpenLibrary.search(q, "book").await,
        Err(google_err) => match OpenLibrary.search(q, "book").await {
            Ok(v) if !v.is_empty() => Ok(v),
            Ok(_) => Err(google_err),
            Err(_) => Err(google_err),
        },
    }
}

/// Search the adapters for the given kind. `kind` may be "all" / "" to query every source.
/// When "all" is used, sources without keys are skipped instead of failing the whole search.
pub async fn search(kind: &str, q: &str) -> Result<Vec<SearchDraft>, String> {
    let kind = if kind.is_empty() { "all" } else { kind };
    match kind {
        "movie" | "tv" => Tmdb.search(q, kind).await,
        "anime" | "manga" => AniList.search(q, kind).await,
        "book" => search_books(q).await,
        "game" => Rawg.search(q, kind).await,
        "all" => {
            let mut out: Vec<SearchDraft> = Vec::new();
            if crate::keys::get_key("tmdb").is_some() {
                if let Ok(mut r) = Tmdb.search(q, "movie").await {
                    out.append(&mut r);
                }
                if let Ok(mut r) = Tmdb.search(q, "tv").await {
                    out.append(&mut r);
                }
            }
            if let Ok(mut r) = AniList.search(q, "anime").await {
                out.append(&mut r);
            }
            if let Ok(mut r) = AniList.search(q, "manga").await {
                out.append(&mut r);
            }
            if let Ok(mut r) = search_books(q).await {
                out.append(&mut r);
            }
            if crate::keys::get_key("rawg").is_some() {
                if let Ok(mut r) = Rawg.search(q, "game").await {
                    out.append(&mut r);
                }
            }
            Ok(out)
        }
        other => Err(format!("Unknown media type: {other}")),
    }
}

/// Fetch full details for a known source item.
pub async fn get(source: &str, kind: &str, id: &str) -> Result<SearchDraft, String> {
    match source {
        "tmdb" => Tmdb.get(kind, id).await,
        "anilist" => AniList.get(kind, id).await,
        "googlebooks" => GoogleBooks.get(kind, id).await,
        "openlibrary" => OpenLibrary.get(kind, id).await,
        "rawg" => Rawg.get(kind, id).await,
        other => Err(format!("Unknown source: {other}")),
    }
}

/// Legacy-match search: TMDB searches can include the title's year to avoid common titles.
pub async fn search_legacy(kind: &str, q: &str, year: Option<i64>) -> Result<Vec<SearchDraft>, String> {
    match kind {
        "movie" | "tv" => crate::api::tmdb::search_year(q, kind, year).await,
        _ => search(kind, q).await,
    }
}
