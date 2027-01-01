use serde::{Deserialize, Serialize};
use specta::Type;

/// A library item as rendered in the grid / list on Home and Library.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// media id
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub unit: Option<String>,
    pub total: Option<i64>,
    pub status: String,
    pub favorite: bool,
    pub position: i64,
    pub position_season: Option<i64>,
    /// cumulative units consumed across seasons
    pub watched: i64,
    pub percent: f64,
    /// e.g. "S3 E7/10" or "p 143/272"
    pub progress_label: String,
    pub rating: Option<f64>,
    pub session_id: Option<String>,
    pub added_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
    pub has_seasons: bool,
    pub source: String,
}

/// One page of library cards plus the total number of matches.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPage {
    pub items: Vec<Card>,
    pub total: i64,
}

/// One page of diary entries plus the total number of matches.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiaryPage {
    pub items: Vec<DiaryItem>,
    pub total: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFilter {
    pub kind: Option<String>,
    pub status: Option<String>,
    pub favorite: Option<bool>,
    pub q: Option<String>,
    /// title | added | rating | year | progress | finished
    pub sort: Option<String>,
    pub list: Option<String>,
    /// only cards inside this collection (and nested collections)
    pub collection_id: Option<String>,
    /// personal tag filter
    pub tag: Option<String>,
    /// imported metadata tag filter (kept separate from personal tags)
    pub meta_tag: Option<String>,
    pub meta_tag_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub media_id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub source: String,
    pub source_id: String,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub overview: Option<String>,
    pub genres: Vec<String>,
    pub external_rating: Option<f64>,
    pub in_library: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ContinueItem {
    pub card: Card,
    pub session_id: String,
    /// e.g. "S3 E7/10" or "p 143/272"
    pub progress_label: String,
    /// "progress" to add quick_step, "finish" to mark it completed
    pub quick_action: String,
    pub quick_step: i64,
    pub quick_label: String,
    pub next_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecentFinish {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub rating: Option<f64>,
    pub finished_at: Option<i64>,
    pub rewatch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HomeView {
    pub continue_items: Vec<ContinueItem>,
    pub recently_finished: Vec<RecentFinish>,
    pub library_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub overview: Option<String>,
    pub genres: Vec<String>,
    pub source: String,
    pub source_id: Option<String>,
    pub external_rating: Option<f64>,
    pub extra: Vec<Fact>,
    /// Imported metadata tags (genres, people, studios, ...), separate from personal tags.
    pub tags: Vec<MediaTag>,
    /// true when the user has edited the metadata locally
    pub edited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MediaTag {
    pub kind: String,
    pub name: String,
}

/// Local edits to a media row, coming from the detail view's edit dialog.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MediaEdit {
    pub title: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub overview: Option<String>,
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EntryInfo {
    pub id: String,
    pub status: String,
    pub raw_status: String,
    pub status_override: bool,
    pub favorite: bool,
    pub added_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SeasonProgress {
    pub season: i64,
    pub media_id: String,
    pub title: String,
    pub total: Option<i64>,
    pub watched: i64,
    pub done: bool,
    pub cover: Option<String>,
    pub year: Option<i64>,
    /// pointer is inside this season
    pub current: bool,
    pub position: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProgressInfo {
    pub watched: i64,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub percent: f64,
    pub current_season: Option<i64>,
    pub current_episode: Option<i64>,
    pub next_label: Option<String>,
    pub seasons: Vec<SeasonProgress>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub status: String,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub position: i64,
    pub position_season: Option<i64>,
    pub rating: Option<f64>,
    pub review: Option<String>,
    pub spoiler: bool,
    pub reviewed_at: Option<i64>,
    pub number: i64,
    pub rewatch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EventInfo {
    pub id: String,
    pub session_id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub value: Option<i64>,
    pub season: Option<i64>,
    pub unit: Option<String>,
    pub note: Option<String>,
    pub at: i64,
    /// For collection timelines: the child title the event belongs to.
    pub media_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ReviewInfo {
    pub session_id: String,
    pub number: i64,
    pub rating: Option<f64>,
    pub review: Option<String>,
    pub spoiler: bool,
    pub reviewed_at: Option<i64>,
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChildItem {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub total: Option<i64>,
    pub watched: i64,
    pub done: bool,
    pub current: bool,
    pub position: i64,
    pub season: Option<i64>,
    pub in_library: bool,
    /// custom | tmdb | anilist | ... — custom seasons can be removed locally
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub media: MediaInfo,
    pub entry: Option<EntryInfo>,
    pub progress: Option<ProgressInfo>,
    pub session: Option<SessionInfo>,
    pub sessions_count: i64,
    pub events: Vec<EventInfo>,
    pub children: Vec<ChildItem>,
    pub reviews: Vec<ReviewInfo>,
    pub personal_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiaryItem {
    pub id: String,
    pub media_id: String,
    pub session_id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub year: Option<i64>,
    pub cover: Option<String>,
    pub rating: Option<f64>,
    pub review: Option<String>,
    pub spoiler: bool,
    pub rewatch: bool,
    pub at: i64,
    #[serde(rename = "eventType")]
    pub event_type: String,
    pub note: Option<String>,
    pub value: Option<i64>,
    pub season: Option<i64>,
    pub unit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TypeCount {
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MonthStat {
    pub key: String,
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DayActivity {
    /// Local calendar day in YYYY-MM-DD form.
    pub date: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TitleStat {
    pub media_id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub count: i64,
    pub rating: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PeriodComparison {
    pub range_label: String,
    pub finished: i64,
    pub avg_rating: Option<f64>,
    pub time_hours: f64,
    pub pages: i64,
    pub episodes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RatingBucket {
    pub stars: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GoalView {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub year: i64,
    pub target: i64,
    pub current: i64,
    pub percent: f64,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GenreCount {
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TagGroup {
    pub kind: String,
    pub label: String,
    pub items: Vec<GenreCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GenreRating {
    pub name: String,
    pub count: i64,
    pub avg_rating: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub total: i64,
    pub completed: i64,
    pub active: i64,
    pub planned: i64,
    pub paused: i64,
    pub dropped: i64,
    pub favorites: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StatsView {
    pub period: String,
    pub finished: i64,
    pub avg_rating: Option<f64>,
    pub time_hours: f64,
    pub pages: i64,
    pub episodes: i64,
    pub by_type: Vec<TypeCount>,
    pub by_month: Vec<MonthStat>,
    /// day | week | month — what the bar buckets represent
    pub bucket: String,
    pub rating_distribution: Vec<RatingBucket>,
    pub top_genres: Vec<GenreCount>,
    /// Imported metadata tags grouped by kind (directors, authors, themes, languages, …)
    pub tag_groups: Vec<TagGroup>,
    /// Personal tags attached to finished entries in range
    pub personal_tags: Vec<GenreCount>,
    /// Average rating per genre (only rated finished items)
    pub genre_ratings: Vec<GenreRating>,
    /// Finished items by release decade, oldest first
    pub decades: Vec<GenreCount>,
    /// Daily finish counts for the selected range (capped to the last year)
    pub activity: Vec<DayActivity>,
    /// Highest-rated finished titles in range, best first
    pub top_rated: Vec<TitleStat>,
    /// Titles finished more than once in range, most repeats first
    pub most_rewatched: Vec<TitleStat>,
    /// Same-length period immediately before the selected range
    pub previous: Option<PeriodComparison>,
    /// Rewatches finished in range
    pub rewatches: i64,
    /// Favorited items finished in range
    pub favorites: i64,
    /// Consecutive days with a finish, ending today/yesterday
    pub current_streak: i64,
    /// Longest run of consecutive days with a finish, all time
    pub longest_streak: i64,
    /// Library-wide status snapshot
    pub library: LibraryStats,
    pub goals: Vec<GoalView>,
    pub range_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePoint {
    pub at: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub value: Option<i64>,
    pub season: Option<i64>,
    pub unit: Option<String>,
    pub note: Option<String>,
    /// Estimated progress 0–100 after this event, when the title total is known.
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TimelineSession {
    pub id: String,
    pub number: i64,
    pub rewatch: bool,
    pub status: String,
    pub started_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub rating: Option<f64>,
    pub points: Vec<TimelinePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TimelineRow {
    pub media_id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub cover: Option<String>,
    pub year: Option<i64>,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub sessions: Vec<TimelineSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TimelineView {
    pub period: String,
    pub range_start: i64,
    pub range_end: i64,
    pub range_label: String,
    pub rows: Vec<TimelineRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ListSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub ranked: bool,
    pub pinned: bool,
    pub smart_filter: Option<String>,
    pub count: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ListDetail {
    pub list: ListSummary,
    pub items: Vec<Card>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    pub provider: String,
    pub label: String,
    pub configured: bool,
    #[serde(rename = "type")]
    pub kind: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CustomMediaDraft {
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub year: Option<i64>,
    pub total: Option<i64>,
    pub unit: Option<String>,
    pub cover: Option<String>,
    pub overview: Option<String>,
    pub genres: Vec<String>,
}

/// A collection the current media can be filed into (or already is).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CollectionLink {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// number of child entries with a status
    pub total: i64,
    pub done: i64,
    /// true when this media is currently a child of the collection
    pub contains: bool,
}

/// Emitted after rows from another device have been merged into the local database.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct SyncMerged {
    pub merged: i64,
    pub at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SyncInfo {
    /// "desktop" (runs the server) or "android" (syncs from the PC)
    pub role: String,
    pub schema_version: i64,
    /// LAN address the phone should use (desktop only)
    pub ip: Option<String>,
    pub port: u16,
    /// Pairing token shown on the desktop; never returned on phones
    pub token: Option<String>,
    pub peer_host: Option<String>,
    pub peer_port: Option<u16>,
    pub peer_configured: bool,
    pub last_local_at: Option<i64>,
    pub last_peer_at: Option<i64>,
    /// Phone that last reached the PC's sync server (desktop only)
    pub last_device: Option<SyncDeviceInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SyncDeviceInfo {
    pub device_id: String,
    pub name: String,
    pub last_seen_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SyncOutcome {
    pub sent: i64,
    pub merged: i64,
    pub last_local_at: i64,
    pub last_peer_at: i64,
}
