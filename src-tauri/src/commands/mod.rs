use tauri::State;

use crate::api;
use crate::db::export::export_json as do_export;
use crate::db::{lists, library as libq, links, media, progress, stats as statsq, tags, timeline as timelineq, Db};
use crate::keys;
use crate::models::*;

fn with_conn<T>(db: &State<'_, Db>, f: impl FnOnce(&rusqlite::Connection) -> Result<T, String>) -> Result<T, String> {
    let conn = db
        .conn
        .lock()
        .map_err(|_| "The local database is busy. Try again.".to_string())?;
    f(&conn)
}

// ---------------------------------------------------------------------------
// Screens
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub fn home(db: State<'_, Db>) -> Result<HomeView, String> {
    with_conn(&db, |c| libq::home(c))
}

#[tauri::command]
#[specta::specta]
pub fn library(db: State<'_, Db>, f: LibraryFilter) -> Result<Vec<Card>, String> {
    with_conn(&db, |c| libq::library(c, &f))
}

#[tauri::command]
#[specta::specta]
pub async fn search(db: State<'_, Db>, q: String, kind: String) -> Result<Vec<SearchHit>, String> {
    let q = q.trim().to_string();
    if q.is_empty() {
        return Ok(vec![]);
    }
    let drafts = api::search::search(&kind, &q).await?;
    with_conn(&db, |c| media::cache_search(c, &drafts))
}

#[tauri::command]
#[specta::specta]
pub async fn add_media(db: State<'_, Db>, media_id: String) -> Result<String, String> {
    // Look up the cached row (search results are cached in `media`).
    let row = with_conn(&db, |c| {
        media::get_media(c, &media_id)?.ok_or_else(|| "That title is no longer cached. Search again.".to_string())
    })?;
    if row.source != "custom" {
        if let Some(source_id) = row.source_id.clone() {
            if let Ok(draft) = api::search::get(&row.source, &row.kind, &source_id).await {
                with_conn(&db, |c| media::upsert_draft(c, &draft))?;
            }
        }
    }
    with_conn(&db, |c| {
        media::ensure_entry(c, &media_id)?;
        Ok(media_id)
    })
}

#[tauri::command]
#[specta::specta]
pub fn add_custom(db: State<'_, Db>, draft: CustomMediaDraft) -> Result<String, String> {
    with_conn(&db, |c| media::add_custom(c, &draft))
}

#[tauri::command]
#[specta::specta]
pub fn edit_media(db: State<'_, Db>, media_id: String, edit: MediaEdit) -> Result<(), String> {
    with_conn(&db, |c| media::edit_media(c, &media_id, &edit))
}

#[tauri::command]
#[specta::specta]
pub async fn reset_media_metadata(db: State<'_, Db>, media_id: String) -> Result<(), String> {
    let row = with_conn(&db, |c| {
        media::get_media(c, &media_id)?.ok_or_else(|| "Media not found.".to_string())
    })?;
    if row.source == "custom" {
        return Err("Manually added titles have no imported data to reset.".into());
    }
    if !row.edited {
        return Err("This title has no local edits.".into());
    }
    let source_id = row
        .source_id
        .clone()
        .ok_or_else(|| "This title has no source id to refetch.".to_string())?;
    let draft = api::search::get(&row.source, &row.kind, &source_id).await?;
    with_conn(&db, |c| {
        media::upsert_draft_force(c, &draft)?;
        Ok(())
    })
}

#[tauri::command]
#[specta::specta]
pub async fn refresh_media_metadata(db: State<'_, Db>, media_id: String) -> Result<(), String> {
    let row = with_conn(&db, |c| {
        media::get_media(c, &media_id)?.ok_or_else(|| "Media not found.".to_string())
    })?;
    if row.source == "custom" {
        return Err("Manually added titles have no imported data to refresh.".into());
    }
    let source_id = row
        .source_id
        .clone()
        .ok_or_else(|| "This title has no source id to refetch.".to_string())?;
    let draft = api::search::get(&row.source, &row.kind, &source_id).await?;
    with_conn(&db, |c| {
        media::upsert_draft(c, &draft)?;
        Ok(())
    })
}

#[tauri::command]
#[specta::specta]
pub fn detail(db: State<'_, Db>, media_id: String) -> Result<Detail, String> {
    with_conn(&db, |c| libq::detail(c, &media_id))
}

#[tauri::command]
#[specta::specta]
pub fn set_entry_tags(db: State<'_, Db>, media_id: String, tags: Vec<String>) -> Result<Vec<String>, String> {
    with_conn(&db, |c| tags::set_entry_tags(c, &media_id, &tags))
}

#[tauri::command]
#[specta::specta]
pub fn log_progress(
    db: State<'_, Db>,
    session_id: String,
    value: i64,
    season: Option<i64>,
    note: Option<String>,
    at: Option<i64>,
) -> Result<(), String> {
    with_conn(&db, |c| progress::log_progress(c, &session_id, value, season, note, at))
}

#[tauri::command]
#[specta::specta]
pub fn add_note(db: State<'_, Db>, session_id: String, note: String, at: Option<i64>) -> Result<(), String> {
    with_conn(&db, |c| progress::add_note(c, &session_id, &note, at))
}

#[tauri::command]
#[specta::specta]
pub fn set_status(
    db: State<'_, Db>,
    media_id: String,
    status: String,
    at: Option<i64>,
) -> Result<(), String> {
    with_conn(&db, |c| progress::set_status(c, &media_id, &status, at))
}

#[tauri::command]
#[specta::specta]
pub fn start_rewatch(
    db: State<'_, Db>,
    media_id: String,
    at: Option<i64>,
) -> Result<String, String> {
    with_conn(&db, |c| progress::start_rewatch(c, &media_id, at))
}

#[tauri::command]
#[specta::specta]
pub fn update_event_at(db: State<'_, Db>, event_id: String, at: i64) -> Result<(), String> {
    with_conn(&db, |c| progress::update_event_at(c, &event_id, at))
}

#[tauri::command]
#[specta::specta]
pub fn save_review(
    db: State<'_, Db>,
    session_id: String,
    rating: Option<f64>,
    review: Option<String>,
    spoiler: bool,
) -> Result<(), String> {
    with_conn(&db, |c| progress::save_review(c, &session_id, rating, review, spoiler))
}

#[tauri::command]
#[specta::specta]
pub fn set_favorite(db: State<'_, Db>, media_id: String, favorite: bool) -> Result<(), String> {
    with_conn(&db, |c| progress::set_favorite(c, &media_id, favorite))
}

#[tauri::command]
#[specta::specta]
pub fn delete_entry(db: State<'_, Db>, media_id: String) -> Result<(), String> {
    with_conn(&db, |c| progress::delete_entry(c, &media_id))
}

#[tauri::command]
#[specta::specta]
pub fn diary(db: State<'_, Db>, include_progress: bool) -> Result<Vec<DiaryItem>, String> {
    with_conn(&db, |c| libq::diary(c, include_progress))
}

#[tauri::command]
#[specta::specta]
pub fn stats(db: State<'_, Db>, period: String, from: Option<i64>, to: Option<i64>) -> Result<StatsView, String> {
    with_conn(&db, |c| statsq::stats(c, &period, from, to))
}

#[tauri::command]
#[specta::specta]
pub fn timeline(db: State<'_, Db>, period: String, from: Option<i64>, to: Option<i64>) -> Result<TimelineView, String> {
    with_conn(&db, |c| timelineq::timeline(c, &period, from, to))
}

// ---------------------------------------------------------------------------
// Parenting: collections and seasons
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub fn link_child(
    db: State<'_, Db>,
    parent_id: String,
    child_id: String,
    kind: String,
    position: Option<i64>,
    chrono_position: Option<i64>,
) -> Result<(), String> {
    with_conn(&db, |c| {
        links::link_child(c, &parent_id, &child_id, &kind, position, chrono_position)
    })
}

#[tauri::command]
#[specta::specta]
pub fn unlink_child(db: State<'_, Db>, parent_id: String, child_id: String, kind: String) -> Result<(), String> {
    with_conn(&db, |c| links::unlink_child(c, &parent_id, &child_id, &kind))
}

#[tauri::command]
#[specta::specta]
pub fn reorder_collection(db: State<'_, Db>, parent_id: String, child_ids: Vec<String>) -> Result<(), String> {
    with_conn(&db, |c| links::reorder_collection(c, &parent_id, &child_ids))
}

#[tauri::command]
#[specta::specta]
pub fn add_season(
    db: State<'_, Db>,
    parent_id: String,
    season_number: Option<i64>,
    title: Option<String>,
    episodes: Option<i64>,
    year: Option<i64>,
    cover: Option<String>,
) -> Result<String, String> {
    with_conn(&db, |c| {
        links::add_season(c, &parent_id, season_number, title, episodes, year, cover)
    })
}

#[tauri::command]
#[specta::specta]
pub fn create_collection_with_child(db: State<'_, Db>, name: String, child_id: String) -> Result<String, String> {
    with_conn(&db, |c| links::create_collection_with_child(c, &name, &child_id))
}

#[tauri::command]
#[specta::specta]
pub fn create_collection_child(
    db: State<'_, Db>,
    parent_id: String,
    draft: CustomMediaDraft,
) -> Result<String, String> {
    with_conn(&db, |c| links::create_collection_child(c, &parent_id, &draft))
}

#[tauri::command]
#[specta::specta]
pub fn list_collections(db: State<'_, Db>, media_id: Option<String>) -> Result<Vec<CollectionLink>, String> {
    with_conn(&db, |c| links::list_collections(c, media_id.as_deref()))
}

// ---------------------------------------------------------------------------
// Lists & goals
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub fn lists(db: State<'_, Db>) -> Result<Vec<ListSummary>, String> {
    with_conn(&db, |c| lists::list_lists(c))
}

#[tauri::command]
#[specta::specta]
pub fn create_list(
    db: State<'_, Db>,
    name: String,
    description: Option<String>,
    ranked: bool,
    pinned: bool,
) -> Result<ListSummary, String> {
    with_conn(&db, |c| lists::create_list(c, &name, description.as_deref(), ranked, pinned))
}

#[tauri::command]
#[specta::specta]
pub fn set_list_pinned(db: State<'_, Db>, list_id: String, pinned: bool) -> Result<(), String> {
    with_conn(&db, |c| lists::set_list_pinned(c, &list_id, pinned))
}

#[tauri::command]
#[specta::specta]
pub fn delete_list(db: State<'_, Db>, list_id: String) -> Result<(), String> {
    with_conn(&db, |c| lists::delete_list(c, &list_id))
}

#[tauri::command]
#[specta::specta]
pub fn list_detail(db: State<'_, Db>, list_id: String) -> Result<ListDetail, String> {
    with_conn(&db, |c| lists::list_detail(c, &list_id))
}

#[tauri::command]
#[specta::specta]
pub fn add_to_list(db: State<'_, Db>, list_id: String, media_id: String) -> Result<(), String> {
    with_conn(&db, |c| lists::add_to_list(c, &list_id, &media_id))
}

#[tauri::command]
#[specta::specta]
pub fn reorder_list(db: State<'_, Db>, list_id: String, media_ids: Vec<String>) -> Result<(), String> {
    with_conn(&db, |c| lists::reorder_list(c, &list_id, &media_ids))
}

#[tauri::command]
#[specta::specta]
pub fn remove_from_list(db: State<'_, Db>, list_id: String, media_id: String) -> Result<(), String> {
    with_conn(&db, |c| lists::remove_from_list(c, &list_id, &media_id))
}

#[tauri::command]
#[specta::specta]
pub fn list_goals(db: State<'_, Db>, year: i64) -> Result<Vec<GoalView>, String> {
    with_conn(&db, |c| statsq::list_goals(c, year))
}

#[tauri::command]
#[specta::specta]
pub fn set_goal(db: State<'_, Db>, kind: String, year: i64, target: i64) -> Result<(), String> {
    with_conn(&db, |c| statsq::set_goal(c, &kind, year, target))
}

#[tauri::command]
#[specta::specta]
pub fn delete_goal(db: State<'_, Db>, goal_id: String) -> Result<(), String> {
    with_conn(&db, |c| statsq::delete_goal(c, &goal_id))
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub fn key_status() -> Vec<KeyStatus> {
    let backend_error = keys::backend_status().err();
    keys::PROVIDERS
        .iter()
        .map(|(id, label, note)| KeyStatus {
            provider: id.to_string(),
            label: label.to_string(),
            configured: keys::get_key(id).is_some(),
            kind: "apiKey".into(),
            note: match &backend_error {
                Some(err) => format!("{note} — keychain unavailable: {err}"),
                None => note.to_string(),
            },
        })
        .collect()
}

#[tauri::command]
#[specta::specta]
pub fn set_api_key(provider: String, value: String) -> Result<(), String> {
    if !keys::PROVIDERS.iter().any(|(id, _, _)| *id == provider) {
        return Err(format!("Unknown provider: {provider}"));
    }
    keys::set_key(&provider, &value)
}

#[tauri::command]
#[specta::specta]
pub fn clear_api_key(provider: String) -> Result<(), String> {
    if !keys::PROVIDERS.iter().any(|(id, _, _)| *id == provider) {
        return Err(format!("Unknown provider: {provider}"));
    }
    keys::delete_key(&provider)
}

#[tauri::command]
#[specta::specta]
pub fn export_json(db: State<'_, Db>) -> Result<String, String> {
    with_conn(&db, |c| do_export(c))
}

#[tauri::command]
#[specta::specta]
pub fn export_json_file(app: tauri::AppHandle, db: State<'_, Db>) -> Result<String, String> {
    let json = with_conn(&db, |c| do_export(c))?;
    crate::export_file::save_backup(&app, &json)
}
