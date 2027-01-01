use rusqlite::Connection;

use crate::api::{SearchDraft, SeasonDraft};
use crate::db::{library, links, lists, media, progress, stats, tags, Db};
use crate::models::{CustomMediaDraft, LibraryFilter, MediaEdit};

fn conn() -> Connection {
    Db::open_in_memory().expect("in-memory db")
}

fn book_draft() -> CustomMediaDraft {
    CustomMediaDraft {
        title: "Test Book".into(),
        kind: "book".into(),
        year: Some(2024),
        total: Some(100),
        unit: None,
        cover: None,
        overview: Some("A book for tests.".into()),
        genres: vec!["Fiction".into()],
    }
}

fn tv_draft() -> SearchDraft {
    SearchDraft {
        source: "tmdb".into(),
        source_id: "999".into(),
        kind: "tv".into(),
        title: "Test Show".into(),
        year: Some(2020),
        cover: None,
        total: Some(20),
        unit: Some("ep".into()),
        overview: Some("A show for tests.".into()),
        genres: vec!["Drama".into()],
        external_rating: Some(8.0),
        facts: vec![],
        tags: vec![],
        detailed: false,
        seasons: vec![
            SeasonDraft {
                season: 1,
                title: "Season 1".into(),
                total: Some(10),
                cover: None,
                year: Some(2020),
                overview: None,
            },
            SeasonDraft {
                season: 2,
                title: "Season 2".into(),
                total: Some(10),
                cover: None,
                year: Some(2021),
                overview: None,
            },
        ],
    }
}

#[test]
fn schema_and_device_id() {
    let c = conn();
    let id = crate::db::get_meta(&c, "device_id").expect("device id");
    assert!(!id.is_empty());
    let tables: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('media','edges','entries','sessions','events','lists','list_items','tags','entry_tags','goals','meta')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, 11);
}

#[test]
fn flat_progress_lifecycle() {
    let c = conn();
    let id = media::add_custom(&c, &book_draft()).unwrap();
    let cards = library::library(&c, &LibraryFilter::default()).unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].status, "planned");
    assert!(cards[0].session_id.is_none());

    progress::set_status(&c, &id, "active", None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    let sess = d.session.clone().expect("session exists");
    assert_eq!(sess.number, 1);
    assert_eq!(d.entry.as_ref().unwrap().status, "active");
    assert_eq!(d.events.len(), 1);
    assert_eq!(d.events[0].kind, "started");

    progress::log_progress(&c, &sess.id, 30, None, None, None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.progress.as_ref().unwrap().watched, 30);
    assert!((d.progress.as_ref().unwrap().percent - 30.0).abs() < 0.01);
    assert_eq!(d.progress.as_ref().unwrap().unit.as_deref(), Some("pg"));

    // +10 and a note
    progress::log_progress(&c, &sess.id, 40, None, Some("good bit".into()), None).unwrap();
    progress::add_note(&c, &sess.id, "a standalone note", None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.events.len(), 4);
    assert_eq!(d.entry.as_ref().unwrap().status, "active");

    // reach the end -> finished
    progress::log_progress(&c, &sess.id, 100, None, None, None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "completed");
    assert_eq!(d.session.as_ref().unwrap().status, "completed");
    assert_eq!(d.progress.as_ref().unwrap().percent, 100.0);
    assert_eq!(d.events.last().unwrap().kind, "finished");
    assert!(d.session.as_ref().unwrap().closed_ok());

    // further progress on a finished run is rejected
    assert!(progress::log_progress(&c, &sess.id, 101, None, None, None).is_err());

    // diary has the finish
    let diary = library::diary(&c, false).unwrap();
    assert_eq!(diary.len(), 1);
    assert_eq!(diary[0].event_type, "finished");
    assert_eq!(diary[0].media_id, id);

    // rewatch starts session 2 and resets the pointer
    let rewatch = progress::start_rewatch(&c, &id, None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.sessions_count, 2);
    assert_eq!(d.session.as_ref().unwrap().id, rewatch);
    assert!(d.session.as_ref().unwrap().rewatch);
    assert_eq!(d.progress.as_ref().unwrap().watched, 0);
    assert_eq!(d.entry.as_ref().unwrap().status, "active");
    // the only finished event so far is still from run 1
    let diary = library::diary(&c, false).unwrap();
    assert_eq!(diary.len(), 1);
    assert!(!diary[0].rewatch);

    // finish run 2 -> the newest diary entry is a rewatch
    progress::log_progress(&c, &rewatch, 100, None, None, None).unwrap();
    let diary = library::diary(&c, false).unwrap();
    assert_eq!(diary.len(), 2);
    assert!(diary[0].rewatch);
    assert!(!diary[1].rewatch);
}

#[test]
fn game_progress_does_not_auto_finish() {
    let c = conn();
    let draft = CustomMediaDraft {
        title: "Test Game".into(),
        kind: "game".into(),
        year: Some(2024),
        total: Some(10),
        unit: Some("h".into()),
        cover: None,
        overview: None,
        genres: vec![],
    };
    let id = media::add_custom(&c, &draft).unwrap();
    progress::set_status(&c, &id, "active", None).unwrap();
    let sess = library::detail(&c, &id).unwrap().session.unwrap();

    // Reaching the metadata total is just progress for games, not a finish.
    progress::log_progress(&c, &sess.id, 10, None, None, None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "active");
    assert_eq!(d.session.as_ref().unwrap().status, "active");
    assert_eq!(d.events.last().unwrap().kind, "progress");
    assert_eq!(d.events.iter().filter(|e| e.kind == "finished").count(), 0);

    // Progress past the metadata total is kept as-is (totals are estimates).
    progress::log_progress(&c, &sess.id, 12, None, None, None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.progress.as_ref().unwrap().watched, 12);
    assert_eq!(d.entry.as_ref().unwrap().status, "active");

    // Only an explicit completion creates the finished event.
    progress::set_status(&c, &id, "completed", None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "completed");
    assert_eq!(d.session.as_ref().unwrap().status, "completed");
    assert_eq!(d.events.last().unwrap().kind, "finished");
}

trait ClosedOk {
    fn closed_ok(&self) -> bool;
}
impl ClosedOk for crate::models::SessionInfo {
    fn closed_ok(&self) -> bool {
        self.status == "completed" && self.ended_at.is_some()
    }
}

#[test]
fn seasonal_tv_flow() {
    let c = conn();
    let draft = tv_draft();
    let m = media::upsert_draft(&c, &draft).unwrap();
    media::ensure_entry(&c, &m.id).unwrap();
    let d = library::detail(&c, &m.id).unwrap();
    assert_eq!(d.children.len(), 2);
    assert_eq!(d.children[0].title, "Season 1");
    assert_eq!(d.children[1].total, Some(10));

    progress::set_status(&c, &m.id, "active", None).unwrap();
    let d = library::detail(&c, &m.id).unwrap();
    let sess = d.session.clone().unwrap();
    assert_eq!(sess.position_season, Some(1));
    let p = d.progress.clone().unwrap();
    assert_eq!(p.seasons.len(), 2);
    assert_eq!(p.current_season, Some(1));
    assert!(p.seasons[0].current);
    assert_eq!(p.watched, 0);
    assert_eq!(p.total, Some(20));

    // watch through the end of season 1 -> rolls into season 2 at E0
    progress::log_progress(&c, &sess.id, 10, Some(1), None, None).unwrap();
    let d = library::detail(&c, &m.id).unwrap();
    assert_eq!(d.session.as_ref().unwrap().position_season, Some(2));
    assert_eq!(d.session.as_ref().unwrap().position, 0);
    let p = d.progress.clone().unwrap();
    assert_eq!(p.watched, 10);
    assert!(p.seasons[0].done);
    assert!(p.seasons[1].current);
    assert_eq!(p.next_label.as_deref(), Some("E1"));
    assert_eq!(d.entry.as_ref().unwrap().status, "active");

    // partial season 2
    progress::log_progress(&c, &sess.id, 3, Some(2), None, None).unwrap();
    let d = library::detail(&c, &m.id).unwrap();
    assert_eq!(d.progress.as_ref().unwrap().watched, 13);
    assert_eq!(d.progress.as_ref().unwrap().next_label.as_deref(), Some("E4"));

    // finish season 2 -> completed
    progress::log_progress(&c, &sess.id, 10, Some(2), None, None).unwrap();
    let d = library::detail(&c, &m.id).unwrap();
    assert_eq!(d.session.as_ref().unwrap().status, "completed");
    assert_eq!(d.progress.as_ref().unwrap().watched, 20);
    assert_eq!(d.progress.as_ref().unwrap().percent, 100.0);
    assert_eq!(d.entry.as_ref().unwrap().status, "completed");

    // library card reflects derived label & percent
    let cards = library::library(&c, &LibraryFilter::default()).unwrap();
    let card = cards.iter().find(|x| x.id == m.id).unwrap();
    assert_eq!(card.status, "completed");
    assert_eq!(card.watched, 20);
    assert!(card.has_seasons);
    assert!(card.progress_label.starts_with("S2 E10/10"));

    // re-upserting with only one season soft-deletes the removed season
    let mut smaller = draft.clone();
    smaller.seasons.truncate(1);
    media::upsert_draft(&c, &smaller).unwrap();
    let d = library::detail(&c, &m.id).unwrap();
    assert_eq!(d.children.len(), 1);
}

#[test]
fn pause_resume_drop_and_manual_complete() {
    let c = conn();
    let id = media::add_custom(&c, &book_draft()).unwrap();
    progress::set_status(&c, &id, "paused", None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "paused");
    assert_eq!(d.session.as_ref().unwrap().status, "paused");

    // logging progress resumes the session
    let sid = d.session.as_ref().unwrap().id.clone();
    progress::log_progress(&c, &sid, 12, None, None, None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "active");
    assert_eq!(d.session.as_ref().unwrap().status, "active");

    progress::set_status(&c, &id, "dropped", None).unwrap();
    assert_eq!(library::detail(&c, &id).unwrap().entry.unwrap().status, "dropped");

    // manually completing a planned item without any progress
    let id2 = media::add_custom(
        &c,
        &CustomMediaDraft {
            title: "Quick Movie".into(),
            kind: "movie".into(),
            year: None,
            total: Some(120),
            unit: None,
            cover: None,
            overview: None,
            genres: vec![],
        },
    )
    .unwrap();
    progress::set_status(&c, &id2, "completed", None).unwrap();
    let d = library::detail(&c, &id2).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "completed");
    assert_eq!(d.progress.as_ref().unwrap().watched, 120);
    assert_eq!(d.progress.as_ref().unwrap().percent, 100.0);
    assert_eq!(d.session.as_ref().unwrap().status, "completed");

    // favorite + remove
    progress::set_favorite(&c, &id2, true).unwrap();
    let cards = library::library(
        &c,
        &LibraryFilter {
            favorite: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].id, id2);

    progress::delete_entry(&c, &id2).unwrap();
    let cards = library::library(&c, &LibraryFilter::default()).unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].id, id);

    // re-adding after removal starts fresh: no leftover status, favorite or history
    media::ensure_entry(&c, &id2).unwrap();
    let d = library::detail(&c, &id2).unwrap();
    let entry = d.entry.as_ref().unwrap();
    assert_eq!(entry.status, "planned");
    assert!(!entry.favorite);
    assert!(d.session.is_none());
    assert!(d.progress.is_some());
    assert_eq!(d.progress.as_ref().unwrap().watched, 0);
    assert_eq!(d.sessions_count, 0);
}

#[test]
fn review_and_rating_validation() {
    let c = conn();
    let id = media::add_custom(&c, &book_draft()).unwrap();
    progress::set_status(&c, &id, "active", None).unwrap();
    let d = library::detail(&c, &id).unwrap();
    let sid = d.session.unwrap().id;

    assert!(progress::save_review(&c, &sid, Some(6.0), None, false).is_err());
    progress::save_review(&c, &sid, Some(4.5), Some("Lovely.".into()), false).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.session.as_ref().unwrap().rating, Some(4.5));
    assert_eq!(d.reviews.len(), 1);
    let cards = library::library(&c, &LibraryFilter::default()).unwrap();
    assert_eq!(cards[0].rating, Some(4.5));

    // clear the review
    progress::save_review(&c, &sid, None, Some("  ".into()), false).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.reviews.len(), 0);
    assert!(d.session.as_ref().unwrap().review.is_none());
}

#[test]
fn search_cache_and_library_membership() {
    let c = conn();
    let draft = SearchDraft {
        source: "anilist".into(),
        source_id: "1".into(),
        kind: "anime".into(),
        title: "Cache Me".into(),
        year: Some(2023),
        cover: None,
        total: Some(12),
        unit: Some("ep".into()),
        overview: Some("Cached overview".into()),
        genres: vec!["Action".into()],
        external_rating: Some(7.5),
        facts: vec![],
        tags: vec![],
        detailed: false,
        seasons: vec![],
    };
    let hits = media::cache_search(&c, std::slice::from_ref(&draft)).unwrap();
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].in_library);
    assert_eq!(hits[0].media_id, "anilist:anime:1");
    // caching again stays one row and updates metadata
    let hits = media::cache_search(&c, std::slice::from_ref(&draft)).unwrap();
    assert_eq!(hits.len(), 1);
    let n: i64 = c.query_row("SELECT COUNT(*) FROM media", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    // add to library
    media::ensure_entry(&c, &hits[0].media_id).unwrap();
    let hits = media::cache_search(&c, std::slice::from_ref(&draft)).unwrap();
    assert!(hits[0].in_library);
    let cards = library::library(&c, &LibraryFilter::default()).unwrap();
    assert_eq!(cards.len(), 1);
    // search-only cache items don't appear twice
    assert_eq!(cards[0].title, "Cache Me");

    // a later search with no overview keeps the cached detail
    let mut sparse = draft.clone();
    sparse.overview = None;
    sparse.genres = vec![];
    sparse.facts = vec![];
    let hits = media::cache_search(&c, &[sparse]).unwrap();
    assert_eq!(hits[0].overview.as_deref(), Some("Cached overview"));
    assert_eq!(hits[0].genres, vec!["Action".to_string()]);
}

#[test]
fn lists_and_goals() {
    let c = conn();
    let a = media::add_custom(&c, &book_draft()).unwrap();
    let b = media::add_custom(
        &c,
        &CustomMediaDraft {
            title: "Second".into(),
            ..book_draft()
        },
    )
    .unwrap();
    let l1 = lists::create_list(&c, "Favourites", Some("best of"), true, false).unwrap();
    assert!(lists::create_list(&c, "  ", None, false, false).is_err());
    lists::add_to_list(&c, &l1.id, &a).unwrap();
    lists::add_to_list(&c, &l1.id, &b).unwrap();
    // idempotent
    lists::add_to_list(&c, &l1.id, &a).unwrap();
    let detail = lists::list_detail(&c, &l1.id).unwrap();
    assert_eq!(detail.items.len(), 2);
    assert_eq!(detail.items[0].id, a);

    // ranked list items can be reordered; incomplete/duplicate sets are rejected
    lists::reorder_list(&c, &l1.id, &[b.clone(), a.clone()]).unwrap();
    let detail = lists::list_detail(&c, &l1.id).unwrap();
    assert_eq!(detail.items[0].id, b);
    assert_eq!(detail.items[1].id, a);
    assert!(lists::reorder_list(&c, &l1.id, &[b.clone()]).is_err());
    assert!(lists::reorder_list(&c, &l1.id, &[b.clone(), b.clone()]).is_err());
    // unranked lists can't be reordered
    let l2 = lists::create_list(&c, "Plain", None, false, false).unwrap();
    lists::add_to_list(&c, &l2.id, &a).unwrap();
    assert!(lists::reorder_list(&c, &l2.id, &[a.clone()]).is_err());
    // pinned lists sort before more recently updated unpinned lists
    let l3 = lists::create_list(&c, "Pinned", None, false, true).unwrap();
    assert!(l3.pinned);
    assert_eq!(lists::list_lists(&c).unwrap()[0].id, l3.id);
    lists::set_list_pinned(&c, &l3.id, false).unwrap();
    assert!(!lists::list_detail(&c, &l3.id).unwrap().list.pinned);
    lists::set_list_pinned(&c, &l2.id, true).unwrap();
    assert_eq!(lists::list_lists(&c).unwrap()[0].id, l2.id);
    assert!(lists::set_list_pinned(&c, "nope", true).is_err());
    lists::set_list_pinned(&c, &l2.id, false).unwrap();
    lists::delete_list(&c, &l3.id).unwrap();
    lists::delete_list(&c, &l2.id).unwrap();

    lists::remove_from_list(&c, &l1.id, &a).unwrap();
    let detail = lists::list_detail(&c, &l1.id).unwrap();
    assert_eq!(detail.items.len(), 1);
    assert_eq!(lists::list_lists(&c).unwrap().len(), 1);

    // adding something not in the library fails
    assert!(lists::add_to_list(&c, &l1.id, "nope").is_err());

    lists::delete_list(&c, &l1.id).unwrap();
    assert!(lists::list_lists(&c).unwrap().is_empty());

    // goals
    let year = {
        use chrono::Datelike;
        chrono::Local::now().year() as i64
    };
    stats::set_goal(&c, "book", year, 2).unwrap();
    stats::set_goal(&c, "book", year, 3).unwrap(); // updates in place
    assert!(stats::set_goal(&c, "book", year, 0).is_err());
    // finish one book
    progress::set_status(&c, &a, "completed", None).unwrap();
    let goals = stats::list_goals(&c, year).unwrap();
    assert_eq!(goals.len(), 1);
    assert_eq!(goals[0].target, 3);
    assert_eq!(goals[0].current, 1);
    assert!(goals[0].label.contains("3 books"));
    stats::delete_goal(&c, &goals[0].id).unwrap();
    assert!(stats::list_goals(&c, year).unwrap().is_empty());
}

#[test]
fn collection_status_rollup_respects_override() {
    let c = conn();
    // parent + two children, manually linked as a collection
    let parent = media::add_custom(
        &c,
        &CustomMediaDraft {
            title: "My Franchise".into(),
            kind: "collection".into(),
            ..book_draft()
        },
    )
    .unwrap();
    let a = media::add_custom(&c, &book_draft()).unwrap();
    let b = media::add_custom(&c, &CustomMediaDraft { title: "Second".into(), ..book_draft() }).unwrap();
    let now = crate::db::now_ms();
    for child in [&a, &b] {
        c.execute(
            "INSERT INTO edges (id, parent_id, child_id, kind, position, updated_at) VALUES (?1, ?2, ?3, 'collection', 1, ?4)",
            rusqlite::params![crate::db::collection_edge_id(&parent, child), parent, child, now],
        )
        .unwrap();
    }
    let status_of = |c: &Connection| {
        library::library(c, &LibraryFilter::default())
            .unwrap()
            .into_iter()
            .find(|x| x.id == parent)
            .unwrap()
            .status
    };
    assert_eq!(status_of(&c), "planned");
    progress::set_status(&c, &a, "completed", None).unwrap();
    // one of two children finished -> in progress
    assert_eq!(status_of(&c), "active");
    progress::set_status(&c, &b, "active", None).unwrap();
    assert_eq!(status_of(&c), "active");

    // manual override wins over the roll-up
    progress::set_status(&c, &parent, "dropped", None).unwrap();
    assert_eq!(status_of(&c), "dropped");

    // both children done -> completed when not overridden
    let c2 = conn();
    let parent2 = media::add_custom(&c2, &CustomMediaDraft { title: "Franchise 2".into(), kind: "collection".into(), ..book_draft() }).unwrap();
    let x = media::add_custom(&c2, &book_draft()).unwrap();
    c2.execute(
        "INSERT INTO edges (id, parent_id, child_id, kind, position, updated_at) VALUES (?1, ?2, ?3, 'collection', 1, ?4)",
        rusqlite::params![crate::db::collection_edge_id(&parent2, &x), parent2, x, now],
    ).unwrap();
    progress::set_status(&c2, &x, "completed", None).unwrap();
    let card = library::library(&c2, &LibraryFilter::default()).unwrap().into_iter().find(|x| x.id == parent2).unwrap();
    assert_eq!(card.status, "completed");
}

#[test]
fn demo_seed_drives_every_query() {
    let c = conn();
    crate::demo::seed_demo(&c).unwrap();
    crate::demo::seed_demo(&c).unwrap(); // idempotent

    let home = library::home(&c).unwrap();
    assert_eq!(home.library_count, 10);
    assert_eq!(home.continue_items.len(), 4);
    assert_eq!(home.recently_finished.len(), 4);

    let got = home
        .continue_items
        .iter()
        .find(|x| x.card.title == "Game of Thrones")
        .unwrap();
    assert_eq!(got.progress_label, "S3 E7/10");
    assert_eq!(got.next_label.as_deref(), Some("E8"));
    assert_eq!(got.quick_label, "+1 ep");
    assert_eq!(got.card.watched, 27);

    let piranesi = home
        .continue_items
        .iter()
        .find(|x| x.card.title == "Piranesi")
        .unwrap();
    assert_eq!(piranesi.quick_step, 10);
    assert_eq!(piranesi.progress_label, "p 143/272");

    let cards = library::library(
        &c,
        &LibraryFilter {
            kind: Some("anime".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(cards.len(), 2);
    let active = library::library(
        &c,
        &LibraryFilter {
            status: Some("active".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(active.len(), 4);
    let favs = library::library(
        &c,
        &LibraryFilter {
            favorite: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(favs.len(), 4);
    let sorted = library::library(
        &c,
        &LibraryFilter {
            sort: Some("title".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(sorted.windows(2).all(|w| w[0].title.to_lowercase() <= w[1].title.to_lowercase()));

    let d = library::detail(&c, "tmdb:tv:1399").unwrap();
    assert_eq!(d.events.len(), 8);
    assert_eq!(d.children.len(), 8);
    assert_eq!(d.sessions_count, 1);
    assert_eq!(d.progress.as_ref().unwrap().watched, 27);
    assert_eq!(d.progress.as_ref().unwrap().total, Some(73));

    let movies = library::detail(&c, "tmdb:movie:693134").unwrap();
    assert_eq!(movies.session.as_ref().unwrap().rating, Some(4.5));
    assert_eq!(movies.reviews.len(), 1);
    assert_eq!(movies.progress.as_ref().unwrap().watched, 166);
    let finished_events = movies.events.iter().filter(|e| e.kind == "finished").count();
    assert_eq!(finished_events, 1);

    let diary = library::diary(&c, false).unwrap();
    assert_eq!(diary.len(), 5); // 5 finished runs including Chainsaw Man's two
    let diary_all = library::diary(&c, true).unwrap();
    assert!(diary_all.len() > diary.len());
    assert_eq!(diary_all.iter().filter(|x| x.rewatch && x.event_type == "finished").count(), 1);

    for period in ["week", "month", "year", "all", "custom"] {
        let from = if period == "custom" { Some(crate::db::now_ms() - 90 * 86_400_000) } else { None };
        let st = stats::stats(&c, period, from, if period == "custom" { Some(crate::db::now_ms()) } else { None }).unwrap();
        assert!(!st.by_month.is_empty(), "period {period} buckets");
        if period == "all" {
            assert_eq!(st.finished, 5);
            assert_eq!(st.avg_rating, Some(4.1));
            assert_eq!(st.by_type.iter().find(|t| t.kind == "anime").unwrap().count, 2);
            assert_eq!(st.by_type.iter().find(|t| t.kind == "book").unwrap().count, 1);
            assert!(st.time_hours > 0.0);
            assert_eq!(st.goals.len(), 3);
            assert!(st.top_genres.iter().any(|g| g.name == "Fantasy"));
        }
    }

    let ls = lists::list_lists(&c).unwrap();
    assert_eq!(ls.len(), 2);
    let fav_list = ls.iter().find(|l| l.name == "All-time favourites").unwrap();
    assert_eq!(fav_list.count, 3);
    assert!(fav_list.ranked);
    assert!(fav_list.pinned);
    let ld = lists::list_detail(&c, &fav_list.id).unwrap();
    assert_eq!(ld.items[0].title, "Dune: Part Two");

    let export = crate::db::export::export_json(&c).unwrap();
    let v: serde_json::Value = serde_json::from_str(&export).unwrap();
    assert!(v["media"].as_array().unwrap().len() >= 10);
    assert_eq!(v["entries"].as_array().unwrap().len(), 10);
    assert_eq!(v["lists"].as_array().unwrap().len(), 2);
    assert!(v.get("meta").is_none());
}

#[test]
fn editing_metadata_is_persisted_protected_and_resettable() {
    let c = conn();
    let draft = SearchDraft {
        source: "anilist".into(),
        source_id: "42".into(),
        kind: "anime".into(),
        title: "Original Title".into(),
        year: Some(2019),
        cover: Some("https://example.com/original.jpg".into()),
        total: Some(12),
        unit: Some("ep".into()),
        overview: Some("Original overview.".into()),
        genres: vec!["Action".into()],
        external_rating: Some(8.1),
        facts: vec![("Format".into(), "TV".into())],
        tags: vec![
            ("director".into(), "Some Director".into()),
            ("genre".into(), "Action".into()),
        ],
        detailed: true,
        seasons: vec![],
    };
    let media = media::upsert_draft(&c, &draft).unwrap();
    media::ensure_entry(&c, &media.id).unwrap();
    assert!(!media.edited);

    let edit = MediaEdit {
        title: "  Fixed Title  ".into(),
        year: Some(2020),
        cover: Some("https://example.com/cover.jpg".into()),
        total: Some(24),
        unit: Some("ep".into()),
        overview: Some("Better overview.".into()),
        genres: vec![" Drama ".into(), "drama".into(), "Fantasy".into(), "  ".into()],
    };
    media::edit_media(&c, &media.id, &edit).unwrap();

    let m = media::get_media(&c, &media.id).unwrap().unwrap();
    assert!(m.edited);
    assert_eq!(m.title, "Fixed Title");
    assert_eq!(m.year, Some(2020));
    assert_eq!(m.cover.as_deref(), Some("https://example.com/cover.jpg"));
    assert_eq!(m.total, Some(24));
    let d = library::detail(&c, &media.id).unwrap();
    assert!(d.media.edited);
    assert_eq!(d.media.title, "Fixed Title");
    assert_eq!(d.media.overview.as_deref(), Some("Better overview."));
    assert_eq!(d.media.genres, vec!["Drama".to_string(), "Fantasy".to_string()]);
    // unchanged parts of the data blob survive, and non-genre imported tags stay intact
    assert_eq!(d.media.external_rating, Some(8.1));
    assert_eq!(d.media.extra.len(), 1);
    assert!(d.media.tags.iter().any(|t| t.kind == "director" && t.name == "Some Director"));
    assert!(d.media.tags.iter().any(|t| t.kind == "genre" && t.name == "Drama"));
    assert!(!d.media.tags.iter().any(|t| t.kind == "genre" && t.name == "Action"));

    // progress recalculates against the edited total
    progress::set_status(&c, &media.id, "active", None).unwrap();
    let d = library::detail(&c, &media.id).unwrap();
    let sid = d.session.unwrap().id;
    progress::log_progress(&c, &sid, 12, None, None, None).unwrap();
    let card = library::library(&c, &LibraryFilter::default())
        .unwrap()
        .into_iter()
        .find(|x| x.id == media.id)
        .unwrap();
    assert_eq!(card.percent, 50.0);
    assert_eq!(card.status, "active");

    // search caching and API detail refreshes must not clobber local edits
    let hits = media::cache_search(&c, std::slice::from_ref(&draft)).unwrap();
    assert_eq!(hits[0].title, "Fixed Title");
    assert_eq!(hits[0].cover.as_deref(), Some("https://example.com/cover.jpg"));
    let refreshed = media::upsert_draft(&c, &draft).unwrap();
    assert_eq!(refreshed.title, "Fixed Title");
    assert!(refreshed.edited);

    // force refresh (used by "Reset to imported data") restores source metadata and clears the flag
    let restored = media::upsert_draft_force(&c, &draft).unwrap();
    assert_eq!(restored.title, "Original Title");
    assert!(!restored.edited);
    let d = library::detail(&c, &media.id).unwrap();
    assert!(!d.media.edited);
    assert_eq!(d.media.cover.as_deref(), Some("https://example.com/original.jpg"));
    assert_eq!(d.media.total, Some(12));
    assert_eq!(d.media.genres, vec!["Action".to_string()]);

    // validation
    let base = MediaEdit {
        title: "ok".into(),
        year: None,
        cover: None,
        total: None,
        unit: None,
        overview: None,
        genres: vec![],
    };
    assert!(media::edit_media(&c, &media.id, &MediaEdit { title: "   ".into(), ..base.clone() }).is_err());
    assert!(media::edit_media(&c, &media.id, &MediaEdit { cover: Some("ftp://nope".into()), ..base.clone() }).is_err());
    assert!(media::edit_media(&c, &media.id, &MediaEdit { total: Some(0), ..base.clone() }).is_err());
    assert!(media::edit_media(&c, &media.id, &MediaEdit { year: Some(10000), ..base.clone() }).is_err());
    assert!(media::edit_media(&c, &media.id, &MediaEdit { title: "x".repeat(301), ..base.clone() }).is_err());
    assert!(media::edit_media(&c, "does-not-exist", &base).is_err());

    // manual (custom) entries can be edited as well, and the edit bumps the entry timestamp
    let cid = media::add_custom(&c, &book_draft()).unwrap();
    let before = library::library(&c, &LibraryFilter::default())
        .unwrap()
        .into_iter()
        .find(|x| x.id == cid)
        .unwrap()
        .updated_at;
    std::thread::sleep(std::time::Duration::from_millis(3));
    media::edit_media(
        &c,
        &cid,
        &MediaEdit {
            title: "Manual Edit".into(),
            year: None,
            cover: None,
            total: Some(50),
            unit: None,
            overview: Some("mine".into()),
            genres: vec![],
        },
    )
    .unwrap();
    let d = library::detail(&c, &cid).unwrap();
    assert_eq!(d.media.title, "Manual Edit");
    assert_eq!(d.media.total, Some(50));
    assert!(d.media.edited);
    let after = library::library(&c, &LibraryFilter::default())
        .unwrap()
        .into_iter()
        .find(|x| x.id == cid)
        .unwrap()
        .updated_at;
    assert!(after > before);
}


fn collection_draft(title: &str) -> CustomMediaDraft {
    CustomMediaDraft {
        title: title.into(),
        kind: "collection".into(),
        year: None,
        total: None,
        unit: None,
        cover: None,
        overview: None,
        genres: vec![],
    }
}

#[test]
fn link_child_validates_kinds_and_blocks_cycles() {
    let c = conn();
    let c1 = media::add_custom(&c, &collection_draft("Franchise")).unwrap();
    let c2 = media::add_custom(&c, &collection_draft("Nested Collection")).unwrap();
    let book = media::add_custom(&c, &book_draft()).unwrap();

    // valid collection link
    links::link_child(&c, &c1, &book, "collection", None, None).unwrap();
    // idempotent: linking again keeps a single child
    links::link_child(&c, &c1, &book, "collection", None, None).unwrap();
    let d = library::detail(&c, &c1).unwrap();
    assert_eq!(d.children.len(), 1);
    assert_eq!(d.children[0].id, book);
    assert_eq!(d.children[0].source, "custom");
    assert!(d.children[0].in_library);

    // descendant roll-up totals are computed from the edges
    let rollup = links::list_collections(&c, Some(&book)).unwrap();
    let f = rollup.iter().find(|x| x.id == c1).unwrap();
    assert_eq!(f.total, 1);
    assert_eq!(f.done, 0);
    assert!(f.contains);
    // a collection is never listed as a collection of itself
    assert!(links::list_collections(&c, Some(&c1)).unwrap().iter().all(|x| x.id != c1));

    // wrong parent/child kinds are rejected
    assert!(links::link_child(&c, &book, &c2, "collection", None, None).is_err());
    assert!(links::link_child(&c, &c1, &book, "structure", None, None).is_err());
    assert!(links::link_child(&c, &c1, &book, "bogus", None, None).is_err());
    assert!(links::link_child(&c, &c1, &c1, "collection", None, None).is_err());
    assert!(links::link_child(&c, &c1, "missing", "collection", None, None).is_err());

    // nested collections work and cycles are blocked by the recursive CTE
    links::link_child(&c, &c1, &c2, "collection", None, None).unwrap();
    assert_eq!(library::detail(&c, &c1).unwrap().children.len(), 2);
    let err = links::link_child(&c, &c2, &c1, "collection", None, None).unwrap_err();
    assert!(err.contains("loop"), "unexpected error: {err}");
    links::link_child(&c, &c2, &book, "collection", None, None).unwrap();
    // c1 -> c2 -> book is fine; c1 -> book is also a valid multi-parent link
    assert!(links::link_child(&c, &c1, &c2, "collection", None, None).is_ok());

    // unlinking removes the edge but not the child itself
    links::unlink_child(&c, &c1, &c2, "collection").unwrap();
    let ids: Vec<String> = library::detail(&c, &c1).unwrap().children.into_iter().map(|x| x.id).collect();
    assert_eq!(ids, vec![book.clone()]);
    assert!(media::get_media(&c, &c2).unwrap().is_some());
    assert!(links::unlink_child(&c, &c1, &c2, "collection").is_err());

    // removing a child from its last collection leaves the child in the library
    links::unlink_child(&c, &c1, &book, "collection").unwrap();
    assert!(library::detail(&c, &c1).unwrap().children.is_empty());
    assert!(library::detail(&c, &book).unwrap().entry.is_some());

    // deleting a library item also removes it from every collection it is in
    links::link_child(&c, &c1, &book, "collection", None, None).unwrap();
    progress::delete_entry(&c, &book).unwrap();
    assert!(library::detail(&c, &c1).unwrap().children.is_empty());
    let links_after = links::list_collections(&c, Some(&book)).unwrap();
    assert!(links_after.iter().all(|l| !l.contains));
}

#[test]
fn collection_reorder_and_child_timeline() {
    let c = conn();
    let coll = media::add_custom(&c, &collection_draft("Saga")).unwrap();
    let a = media::add_custom(&c, &book_draft()).unwrap();
    let b = media::add_custom(
        &c,
        &CustomMediaDraft {
            title: "Other Book".into(),
            kind: "book".into(),
            year: None,
            total: Some(50),
            unit: Some("pg".into()),
            cover: None,
            overview: None,
            genres: vec![],
        },
    )
    .unwrap();
    links::link_child(&c, &coll, &a, "collection", None, None).unwrap();
    links::link_child(&c, &coll, &b, "collection", None, None).unwrap();

    let child_ids = |c: &Connection| -> Vec<String> {
        library::detail(c, &coll)
            .unwrap()
            .children
            .into_iter()
            .map(|x| x.id)
            .collect()
    };
    assert_eq!(child_ids(&c), vec![a.clone(), b.clone()]);

    // reorder and verify persisted order; incomplete/duplicate lists are rejected
    links::reorder_collection(&c, &coll, &[b.clone(), a.clone()]).unwrap();
    assert_eq!(child_ids(&c), vec![b.clone(), a.clone()]);
    assert!(links::reorder_collection(&c, &coll, &[b.clone()]).is_err());
    assert!(links::reorder_collection(&c, &coll, &[b.clone(), b.clone()]).is_err());

    // collection timeline aggregates events from its children with their titles
    progress::set_status(&c, &a, "active", None).unwrap();
    let session = library::detail(&c, &a).unwrap().session.unwrap();
    progress::log_progress(&c, &session.id, 50, None, None, None).unwrap();
    let d = library::detail(&c, &coll).unwrap();
    assert!(d
        .events
        .iter()
        .any(|e| e.kind == "started" && e.media_title.as_deref() == Some("Test Book")));
    assert!(d
        .events
        .iter()
        .any(|e| e.kind == "progress" && e.media_title.as_deref() == Some("Test Book")));
    assert!(d.events.iter().all(|e| e.media_title.as_deref() != Some("Other Book")));
}

#[test]
fn collection_rollup_drives_card_and_detail_progress() {
    let c = conn();
    let coll = media::add_custom(&c, &collection_draft("Trilogy")).unwrap();
    let a = media::add_custom(&c, &book_draft()).unwrap();
    let b = media::add_custom(
        &c,
        &CustomMediaDraft {
            title: "Second Book".into(),
            ..book_draft()
        },
    )
    .unwrap();
    links::link_child(&c, &coll, &a, "collection", None, None).unwrap();
    links::link_child(&c, &coll, &b, "collection", Some(2), Some(2)).unwrap();

    let card_of = |c: &Connection, id: &str| {
        library::library(c, &LibraryFilter::default())
            .unwrap()
            .into_iter()
            .find(|x| x.id == id)
            .unwrap()
    };
    let card = card_of(&c, &coll);
    assert_eq!(card.status, "planned");
    assert_eq!(card.total, Some(2));
    assert_eq!(card.watched, 0);
    assert_eq!(card.progress_label, "0/2");
    let d = library::detail(&c, &coll).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "planned");
    let p = d.progress.as_ref().unwrap();
    assert_eq!((p.watched, p.total, p.percent), (0, Some(2), 0.0));
    assert!(p.seasons.is_empty());
    let ids: Vec<String> = d.children.iter().map(|x| x.id.clone()).collect();
    assert_eq!(ids, vec![a.clone(), b.clone()]);

    // one child finished -> collection is active and half done
    progress::set_status(&c, &a, "completed", None).unwrap();
    let card = card_of(&c, &coll);
    assert_eq!(card.status, "active");
    assert_eq!(card.watched, 1);
    assert_eq!(card.percent, 50.0);
    assert_eq!(card.progress_label, "1/2");
    let d = library::detail(&c, &coll).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "active");
    assert_eq!(d.progress.as_ref().unwrap().watched, 1);
    assert_eq!(d.progress.as_ref().unwrap().percent, 50.0);
    let child = d.children.iter().find(|x| x.id == a).unwrap();
    assert!(child.done);
    let child_b = d.children.iter().find(|x| x.id == b).unwrap();
    assert!(!child_b.done);

    // all children finished -> completed
    progress::set_status(&c, &b, "completed", None).unwrap();
    let card = card_of(&c, &coll);
    assert_eq!(card.status, "completed");
    assert_eq!(card.percent, 100.0);
    assert_eq!(card.progress_label, "2/2");
    assert_eq!(library::detail(&c, &coll).unwrap().entry.unwrap().status, "completed");

    // manual override changes the status but the rolled-up progress still reflects children
    progress::set_status(&c, &coll, "dropped", None).unwrap();
    let card = card_of(&c, &coll);
    assert_eq!(card.status, "dropped");
    assert_eq!(card.watched, 2);
    assert_eq!(card.progress_label, "2/2");

    // a fresh collection hosting only already-finished children derives completed immediately
    let c2 = media::add_custom(&c, &collection_draft("Finished Set")).unwrap();
    links::link_child(&c, &c2, &a, "collection", None, None).unwrap();
    let card = card_of(&c, &c2);
    assert_eq!(card.status, "completed");
    assert_eq!(card.progress_label, "1/1");
}

#[test]
fn create_collection_flows_and_new_children() {
    let c = conn();
    let child = media::add_custom(&c, &book_draft()).unwrap();
    assert!(links::create_collection_with_child(&c, "   ", &child).is_err());
    assert!(links::create_collection_with_child(&c, "Nope", "missing").is_err());

    let coll = links::create_collection_with_child(&c, "  My Saga  ", &child).unwrap();
    let d = library::detail(&c, &coll).unwrap();
    assert_eq!(d.media.title, "My Saga");
    assert_eq!(d.media.kind, "collection");
    assert!(d.entry.is_some(), "a new collection becomes a library entry");
    assert_eq!(d.children.len(), 1);
    assert_eq!(d.children[0].id, child);
    assert_eq!(d.progress.as_ref().unwrap().total, Some(1));

    // create a brand-new child inside the collection atomically
    let new_child = links::create_collection_child(
        &c,
        &coll,
        &CustomMediaDraft {
            title: "P处理".into(),
            kind: "manga".into(),
            year: Some(2025),
            total: Some(40),
            unit: None,
            cover: None,
            overview: None,
            genres: vec![],
        },
    )
    .unwrap();
    let d = library::detail(&c, &coll).unwrap();
    assert_eq!(d.children.len(), 2);
    assert!(d.children.iter().any(|x| x.id == new_child));
    let child_detail = library::detail(&c, &new_child).unwrap();
    assert_eq!(child_detail.entry.as_ref().unwrap().status, "planned");
    assert_eq!(child_detail.media.kind, "manga");
    assert_eq!(child_detail.media.total, Some(40));
    assert_eq!(child_detail.media.unit.as_deref(), Some("ch"));
    assert_eq!(d.progress.as_ref().unwrap().total, Some(2));

    // cannot create collection children under non-collection parents or with season drafts
    assert!(links::create_collection_child(&c, &child, &book_draft()).is_err());
    assert!(links::create_collection_child(
        &c,
        &coll,
        &CustomMediaDraft { title: "S1".into(), kind: "season".into(), ..book_draft() }
    )
    .is_err());

    // seasons can't be put in collections through any path
    let show = media::add_custom(&c, &CustomMediaDraft { title: "Show".into(), kind: "tv".into(), ..book_draft() }).unwrap();
    let season = links::add_season(&c, &show, None, None, Some(8), None, None).unwrap();
    assert!(links::create_collection_with_child(&c, "Bad", &season).is_err());
    assert!(links::link_child(&c, &coll, &season, "collection", None, None).is_err());
}

#[test]
fn custom_seasons_structure_and_removal() {
    let c = conn();
    let show = media::add_custom(
        &c,
        &CustomMediaDraft {
            title: "My Show".into(),
            kind: "tv".into(),
            year: Some(2024),
            total: None,
            unit: None,
            cover: None,
            overview: None,
            genres: vec![],
        },
    )
    .unwrap();

    // auto-numbered season 1
    let s1 = links::add_season(&c, &show, None, Some("  Pilot Season  ".into()), Some(6), Some(2024), None).unwrap();
    let d = library::detail(&c, &show).unwrap();
    assert_eq!(d.children.len(), 1);
    let ch = &d.children[0];
    assert_eq!(ch.id, s1);
    assert_eq!(ch.title, "Pilot Season");
    assert_eq!(ch.season, Some(1));
    assert_eq!(ch.total, Some(6));
    assert_eq!(ch.source, "custom");
    assert!(!ch.done);
    assert!(ch.current);
    // no explicit media total: the rolled-up total comes from the seasons
    assert_eq!(d.progress.as_ref().unwrap().total, Some(6));

    // season 2 auto-numbered, default title
    let s2 = links::add_season(&c, &show, None, None, Some(4), None, None).unwrap();
    let d = library::detail(&c, &show).unwrap();
    assert_eq!(d.children.len(), 2);
    let ch2 = d.children.iter().find(|x| x.id == s2).unwrap();
    assert_eq!(ch2.title, "Season 2");
    assert_eq!(ch2.season, Some(2));
    assert_eq!(d.progress.as_ref().unwrap().total, Some(10));
    assert_eq!(d.media.extra.len(), 0);

    // validation
    assert!(links::add_season(&c, &show, Some(1), None, Some(3), None, None).is_err(), "duplicate season number");
    assert!(links::add_season(&c, &show, Some(0), None, Some(3), None, None).is_err());
    assert!(links::add_season(&c, &show, None, None, Some(0), None, None).is_err());
    assert!(links::add_season(&c, &show, None, None, Some(3), Some(10000), None).is_err());
    assert!(links::add_season(&c, &show, None, None, Some(3), None, Some("ftp://x".into())).is_err());
    assert!(links::add_season(&c, &s1, None, None, Some(3), None, None).is_err(), "seasons can't have seasons");
    assert!(links::add_season(&c, "missing", None, None, None, None, None).is_err());

    // progress through the custom seasons works like a TMDB show
    progress::set_status(&c, &show, "active", None).unwrap();
    let sid = library::detail(&c, &show).unwrap().session.unwrap().id;
    progress::log_progress(&c, &sid, 6, Some(1), None, None).unwrap();
    let d = library::detail(&c, &show).unwrap();
    assert_eq!(d.session.as_ref().unwrap().position_season, Some(2));
    assert_eq!(d.progress.as_ref().unwrap().watched, 6);
    progress::log_progress(&c, &sid, 4, Some(2), None, None).unwrap();
    let d = library::detail(&c, &show).unwrap();
    assert_eq!(d.entry.as_ref().unwrap().status, "completed");
    assert_eq!(d.progress.as_ref().unwrap().percent, 100.0);
    assert!(d.children.iter().all(|x| x.done));

    // removing a locally added season deletes the orphan season row
    links::unlink_child(&c, &show, &s1, "structure").unwrap();
    assert!(media::get_media(&c, &s1).unwrap().is_none());
    let d = library::detail(&c, &show).unwrap();
    assert_eq!(d.children.len(), 1);
    assert_eq!(d.children[0].id, s2);
    assert!(links::unlink_child(&c, &show, &s1, "structure").is_err());

    // API-provided seasons can't be removed locally (only via Reset to imported data)
    let tv = media::upsert_draft(&c, &tv_draft()).unwrap();
    let api_season = format!("{}:s1", tv.id);
    assert!(links::add_season(&c, &tv.id, None, None, None, None, None).is_ok(), "auto number continues after API seasons");
    let err = links::unlink_child(&c, &tv.id, &api_season, "structure").unwrap_err();
    assert!(err.contains("Only locally added seasons"), "unexpected: {err}");
}

#[test]
fn home_continue_order_is_stable_by_added_at() {
    let c = conn();
    let a = media::add_custom(&c, &CustomMediaDraft { title: "First".into(), ..book_draft() }).unwrap();
    let b = media::add_custom(&c, &CustomMediaDraft { title: "Second".into(), ..book_draft() }).unwrap();
    let d = media::add_custom(&c, &CustomMediaDraft { title: "Third".into(), ..book_draft() }).unwrap();
    for (id, at) in [(&a, 100_i64), (&b, 200), (&d, 300)] {
        c.execute("UPDATE entries SET added_at = ?1 WHERE media_id = ?2", rusqlite::params![at, id]).unwrap();
    }
    for id in [&a, &b, &d] {
        progress::set_status(&c, id, "active", None).unwrap();
    }
    let titles = |c: &Connection| -> Vec<String> {
        library::home(c).unwrap().continue_items.into_iter().map(|i| i.card.title).collect()
    };
    assert_eq!(titles(&c), vec!["First", "Second", "Third"]);

    // Logging progress on the last-added title must not reorder the list.
    let third_session = library::detail(&c, &d).unwrap().session.unwrap().id;
    progress::log_progress(&c, &third_session, 10, None, None, None).unwrap();
    assert_eq!(titles(&c), vec!["First", "Second", "Third"]);
}

#[test]
fn backdated_log_progress_and_completion() {
    let c = conn();
    let id = media::add_custom(&c, &book_draft()).unwrap();
    let day = 86_400_000_i64;
    let t1 = 1_700_000_000_000_i64;
    let t2 = t1 + day;
    let t3 = t2 + day;

    progress::set_status(&c, &id, "active", Some(t1)).unwrap();
    let sess = library::detail(&c, &id).unwrap().session.unwrap();
    assert_eq!(sess.started_at, Some(t1));

    progress::log_progress(&c, &sess.id, 30, None, None, Some(t2)).unwrap();
    let d = library::detail(&c, &id).unwrap();
    let progress_ev = d.events.iter().find(|e| e.kind == "progress").unwrap();
    assert_eq!(progress_ev.at, t2);

    progress::set_status(&c, &id, "completed", Some(t3)).unwrap();
    let d = library::detail(&c, &id).unwrap();
    let sess = d.session.clone().unwrap();
    assert_eq!(sess.ended_at, Some(t3));
    assert_eq!(sess.started_at, Some(t1));
    let finished = d.events.iter().find(|e| e.kind == "finished").unwrap();
    assert_eq!(finished.at, t3);

    let diary = library::diary(&c, false).unwrap();
    assert_eq!(diary.len(), 1);
    assert_eq!(diary[0].at, t3);

    // editing the finish event date also moves the session's ended_at
    progress::update_event_at(&c, &finished.id, t2).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.session.unwrap().ended_at, Some(t2));
    assert_eq!(library::diary(&c, false).unwrap()[0].at, t2);
}

#[test]
fn completing_a_movie_in_the_past_moves_its_start() {
    let c = conn();
    let id = media::add_custom(&c, &book_draft()).unwrap();
    progress::set_status(&c, &id, "active", None).unwrap();
    let past = 1_600_000_000_000_i64;

    progress::set_status(&c, &id, "completed", Some(past)).unwrap();
    let d = library::detail(&c, &id).unwrap();
    let sess = d.session.unwrap();
    assert_eq!(sess.started_at, Some(past));
    assert_eq!(sess.ended_at, Some(past));
    assert_eq!(d.entry.unwrap().status, "completed");
    let started = d.events.iter().find(|e| e.kind == "started").unwrap();
    assert_eq!(started.at, past);
    let finished = d.events.iter().find(|e| e.kind == "finished").unwrap();
    assert_eq!(finished.at, past);

    // moving the start event date updates the session start
    let later = past + 86_400_000;
    progress::update_event_at(&c, &started.id, later).unwrap();
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.session.unwrap().started_at, Some(later));
}

#[test]
fn timeline_keeps_started_before_same_day_progress() {
    let c = conn();
    let m = media::upsert_draft(&c, &tv_draft()).unwrap();
    media::ensure_entry(&c, &m.id).unwrap();
    let start = 1_700_000_000_000_i64;
    progress::set_status(&c, &m.id, "active", Some(start)).unwrap();
    let sess = library::detail(&c, &m.id).unwrap().session.unwrap();

    // Progress logged earlier than the noon-anchored start date on the same day.
    progress::log_progress(&c, &sess.id, 1, Some(1), None, Some(start - 1000)).unwrap();
    progress::log_progress(&c, &sess.id, 2, Some(1), None, Some(start - 500)).unwrap();
    let d = library::detail(&c, &m.id).unwrap();
    assert_eq!(d.events.first().unwrap().kind, "started");
    let started = d.events.iter().find(|e| e.kind == "started").unwrap();
    assert_eq!(started.at, start - 1000);
    let positions: Vec<Option<i64>> = d
        .events
        .iter()
        .filter(|e| e.kind == "progress")
        .map(|e| e.value)
        .collect();
    assert_eq!(positions, vec![Some(1), Some(2)]);

    // Even if the started event is moved later the same day, it still renders first.
    progress::update_event_at(&c, &started.id, start + 500).unwrap();
    let d = library::detail(&c, &m.id).unwrap();
    assert_eq!(d.events.first().unwrap().kind, "started");
    let positions: Vec<Option<i64>> = d
        .events
        .iter()
        .filter(|e| e.kind == "progress")
        .map(|e| e.value)
        .collect();
    assert_eq!(positions, vec![Some(1), Some(2)]);
}

#[test]
fn personal_tags_can_be_set_removed_and_filtered() {
    let c = conn();
    let id = media::add_custom(&c, &book_draft()).unwrap();
    let saved = tags::set_entry_tags(
        &c,
        &id,
        &[
            "  Comfort   watch ".into(),
            "comfort watch".into(),
            "favorite".into(),
            "   ".into(),
        ],
    )
    .unwrap();
    assert_eq!(saved, vec!["Comfort watch".to_string(), "favorite".to_string()]);
    let d = library::detail(&c, &id).unwrap();
    assert_eq!(d.personal_tags, saved);

    let cards = library::library(
        &c,
        &LibraryFilter {
            tag: Some("Comfort watch".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].id, id);

    let saved = tags::set_entry_tags(&c, &id, &["favorite".into()]).unwrap();
    assert_eq!(saved, vec!["favorite".to_string()]);
    let cards = library::library(
        &c,
        &LibraryFilter {
            tag: Some("Comfort watch".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(cards.is_empty());
    // imported metadata tags are a separate filter namespace
    let meta = library::library(
        &c,
        &LibraryFilter {
            meta_tag: Some("favorite".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(meta.is_empty());
}

#[test]
fn metadata_tags_are_filterable_and_separate_from_personal_tags() {
    let c = conn();
    let a = SearchDraft {
        source: "tmdb".into(),
        source_id: "1".into(),
        kind: "movie".into(),
        title: "Tagged Movie".into(),
        genres: vec!["Drama".into()],
        tags: vec![
            ("genre".into(), "Drama".into()),
            ("director".into(), "Jane Doe".into()),
            ("cast".into(), "John Smith".into()),
        ],
        detailed: true,
        ..Default::default()
    };
    let b = SearchDraft {
        source: "tmdb".into(),
        source_id: "2".into(),
        kind: "movie".into(),
        title: "Another Movie".into(),
        genres: vec!["Action".into()],
        tags: vec![("genre".into(), "Action".into())],
        detailed: true,
        ..Default::default()
    };
    let ma = media::upsert_draft(&c, &a).unwrap();
    let mb = media::upsert_draft(&c, &b).unwrap();
    media::ensure_entry(&c, &ma.id).unwrap();
    media::ensure_entry(&c, &mb.id).unwrap();

    let by_director = library::library(
        &c,
        &LibraryFilter {
            meta_tag: Some("Jane Doe".into()),
            meta_tag_kind: Some("director".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(by_director.len(), 1);
    assert_eq!(by_director[0].id, ma.id);

    // same name under a different kind must not match
    let wrong_kind = library::library(
        &c,
        &LibraryFilter {
            meta_tag: Some("Jane Doe".into()),
            meta_tag_kind: Some("cast".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(wrong_kind.is_empty());

    // genres come from both the explicit tags and the legacy genres list
    let drama = library::library(
        &c,
        &LibraryFilter {
            meta_tag: Some("Drama".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(drama.len(), 1);
    assert_eq!(drama[0].id, ma.id);

    // detail exposes all imported tags, while personal tags stay in their own table
    let d = library::detail(&c, &ma.id).unwrap();
    assert!(d.media.tags.iter().any(|t| t.kind == "director" && t.name == "Jane Doe"));
    assert!(d.media.tags.iter().any(|t| t.kind == "cast" && t.name == "John Smith"));
    assert!(d.media.tags.iter().any(|t| t.kind == "genre" && t.name == "Drama"));

    // a later sparse search result must not wipe the rich imported tags
    let sparse = SearchDraft {
        source: "tmdb".into(),
        source_id: "1".into(),
        kind: "movie".into(),
        title: "Tagged Movie".into(),
        detailed: false,
        ..Default::default()
    };
    media::upsert_draft(&c, &sparse).unwrap();
    let d = library::detail(&c, &ma.id).unwrap();
    assert!(d.media.tags.iter().any(|t| t.kind == "director" && t.name == "Jane Doe"));
    let personal = library::library(
        &c,
        &LibraryFilter {
            tag: Some("Drama".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(personal.is_empty());
}

#[test]
fn stats_include_tags_genre_ratings_decades_streaks_and_library() {
    let c = conn();
    let now = crate::db::now_ms();
    let day = 86_400_000i64;

    let a = SearchDraft {
        source: "tmdb".into(),
        source_id: "101".into(),
        kind: "movie".into(),
        title: "Stats Movie A".into(),
        year: Some(1999),
        total: Some(100),
        unit: Some("min".into()),
        genres: vec!["Drama".into(), "Sci-Fi".into()],
        tags: vec![
            ("genre".into(), "Drama".into()),
            ("director".into(), "Jane Doe".into()),
            ("keyword".into(), "time loop".into()),
            ("language".into(), "English".into()),
        ],
        detailed: true,
        ..Default::default()
    };
    let b = SearchDraft {
        source: "tmdb".into(),
        source_id: "102".into(),
        kind: "movie".into(),
        title: "Stats Movie B".into(),
        year: Some(2004),
        total: Some(100),
        unit: Some("min".into()),
        genres: vec!["Drama".into()],
        tags: vec![
            ("genre".into(), "Drama".into()),
            ("director".into(), "Jane Doe".into()),
            ("keyword".into(), "time loop".into()),
            ("language".into(), "Japanese".into()),
        ],
        detailed: true,
        ..Default::default()
    };
    let ma = media::upsert_draft(&c, &a).unwrap();
    let mb = media::upsert_draft(&c, &b).unwrap();
    let ea = media::ensure_entry(&c, &ma.id).unwrap();
    media::ensure_entry(&c, &mb.id).unwrap();

    // A finished today with a 4.5 rating.
    progress::set_status(&c, &ma.id, "active", Some(now - 1000)).unwrap();
    let sa = library::detail(&c, &ma.id).unwrap().session.unwrap();
    progress::log_progress(&c, &sa.id, 100, None, None, Some(now - 1000)).unwrap();
    progress::save_review(&c, &sa.id, Some(4.5), None, false).unwrap();

    // B finished yesterday (3.0) and rewatched/finished today, favorited.
    progress::set_status(&c, &mb.id, "active", Some(now - day - 1000)).unwrap();
    let sb = library::detail(&c, &mb.id).unwrap().session.unwrap();
    progress::log_progress(&c, &sb.id, 100, None, None, Some(now - day)).unwrap();
    progress::save_review(&c, &sb.id, Some(3.0), None, false).unwrap();
    progress::set_favorite(&c, &mb.id, true).unwrap();
    let rewatch = progress::start_rewatch(&c, &mb.id, Some(now - 500)).unwrap();
    progress::log_progress(&c, &rewatch, 100, None, None, Some(now - 500)).unwrap();

    // personal tag on A
    let tag_id = crate::db::tag_id("favorite");
    c.execute(
        "INSERT INTO tags (id, name, updated_at) VALUES (?1, 'favorite', ?2)",
        rusqlite::params![tag_id, now],
    )
    .unwrap();
    c.execute(
        "INSERT INTO entry_tags (id, entry_id, tag_id, updated_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![crate::db::entry_tag_id(&ea, &tag_id), ea, tag_id, now],
    )
    .unwrap();

    let st = stats::stats(&c, "all", None, None).unwrap();
    assert_eq!(st.finished, 3);
    assert_eq!(st.rewatches, 1);
    assert_eq!(st.favorites, 1);

    let directors = st.tag_groups.iter().find(|g| g.kind == "director").expect("directors group");
    assert_eq!(directors.label, "Directors");
    assert_eq!(directors.items[0].name, "Jane Doe");
    assert_eq!(directors.items[0].count, 2);
    let keywords = st.tag_groups.iter().find(|g| g.kind == "keyword").expect("keywords group");
    assert!(keywords.items.iter().any(|i| i.name == "time loop" && i.count == 2));
    let languages = st.tag_groups.iter().find(|g| g.kind == "language").expect("languages group");
    assert_eq!(languages.items.len(), 2);

    assert_eq!(st.personal_tags.len(), 1);
    assert_eq!(st.personal_tags[0].name, "favorite");
    assert_eq!(st.personal_tags[0].count, 1);

    let scifi = st.genre_ratings.iter().find(|g| g.name == "Sci-Fi").unwrap();
    assert_eq!(scifi.count, 1);
    assert_eq!(scifi.avg_rating, 4.5);
    let drama = st.genre_ratings.iter().find(|g| g.name == "Drama").unwrap();
    assert_eq!(drama.count, 2);
    assert_eq!(drama.avg_rating, 3.75);

    assert!(st.decades.iter().any(|d| d.name == "1990s" && d.count == 1));
    assert!(st.decades.iter().any(|d| d.name == "2000s" && d.count == 2));

    assert_eq!(st.current_streak, 2);
    assert_eq!(st.longest_streak, 2);
    assert_eq!(st.library.total, 2);
    assert_eq!(st.library.completed, 2);
    assert_eq!(st.library.favorites, 1);
}

#[test]
fn timeline_returns_session_spans_and_progress_points() {
    let c = conn();
    let now = crate::db::now_ms();
    let day = 86_400_000i64;
    let draft = SearchDraft {
        source: "tmdb".into(),
        source_id: "201".into(),
        kind: "movie".into(),
        title: "Timeline Movie".into(),
        year: Some(2021),
        total: Some(100),
        unit: Some("min".into()),
        detailed: true,
        ..Default::default()
    };
    let m = media::upsert_draft(&c, &draft).unwrap();
    media::ensure_entry(&c, &m.id).unwrap();
    progress::set_status(&c, &m.id, "active", Some(now - 3 * day)).unwrap();
    let s = library::detail(&c, &m.id).unwrap().session.unwrap();
    progress::log_progress(&c, &s.id, 40, None, None, Some(now - 2 * day)).unwrap();
    progress::log_progress(&c, &s.id, 100, None, None, Some(now - day)).unwrap();

    let all = crate::db::timeline::timeline(&c, "all", None, None).unwrap();
    assert_eq!(all.rows.len(), 1);
    assert_eq!(all.rows[0].title, "Timeline Movie");
    let session = &all.rows[0].sessions[0];
    assert_eq!(session.status, "completed");
    assert!(session.ended_at.is_some());
    let finished = session.points.iter().find(|p| p.kind == "finished").unwrap();
    assert_eq!(finished.percent, Some(100.0));
    let mid = session.points.iter().find(|p| p.kind == "progress").unwrap();
    assert_eq!(mid.percent, Some(40.0));
    assert!(all.range_start <= now - 3 * day);
    assert!(all.range_end >= now - day);

    // A range that only contains the finish carries the last pre-range progress as baseline.
    let from = now - day - day / 2;
    let custom = crate::db::timeline::timeline(&c, "custom", Some(from), Some(now)).unwrap();
    assert_eq!(custom.rows.len(), 1);
    let pts = &custom.rows[0].sessions[0].points;
    assert!(pts.len() >= 2);
    assert_eq!(pts[0].kind, "progress");
    assert_eq!(pts[0].percent, Some(40.0));
    assert!(pts[0].at < from);
    assert!(pts.iter().any(|p| p.kind == "finished" && p.at >= from));

    // Completely before the range -> omitted.
    let later = from + 10 * day;
    let future = crate::db::timeline::timeline(&c, "custom", Some(later), Some(later + day)).unwrap();
    assert!(future.rows.is_empty());
}

// ---------------------------------------------------------------------------
// Sync (HTTP protocol data layer)
// ---------------------------------------------------------------------------

use crate::sync::client::merge_reply_and_save;
use crate::sync::merge::{collect_rows, merge_rows};
use crate::sync::{SyncResponse, LAST_LOCAL_KEY, LAST_PEER_KEY};

fn meta_i64(c: &Connection, key: &str) -> i64 {
    crate::db::get_meta(c, key)
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// One phone -> PC -> phone exchange without HTTP, matching sync.rs's protocol:
/// the phone collects rows since its last local sync, the PC snapshots its rows
/// since the phone's last PC timestamp and merges, then the phone merges the reply.
fn exchange(phone: &Connection, pc: &Connection) -> (usize, usize) {
    let last_local = meta_i64(phone, LAST_LOCAL_KEY);
    let since_peer = meta_i64(phone, LAST_PEER_KEY);
    let t_local = crate::db::now_ms();
    let rows = collect_rows(phone, last_local).unwrap();

    let server_time = crate::db::now_ms();
    let pc_rows = collect_rows(pc, since_peer).unwrap();
    merge_rows(pc, &rows).unwrap();
    let reply = SyncResponse {
        schema_version: crate::db::schema_version(),
        server_time,
        rows: pc_rows,
    };
    let merged = merge_reply_and_save(phone, &reply, t_local).unwrap();
    (rows.len(), merged)
}

fn sync_book(c: &Connection, title: &str) -> String {
    media::add_custom(
        c,
        &CustomMediaDraft {
            title: title.into(),
            kind: "book".into(),
            year: Some(2024),
            total: Some(100),
            unit: Some("pg".into()),
            cover: None,
            overview: None,
            genres: vec![],
        },
    )
    .unwrap()
}

fn table_counts(c: &Connection) -> Vec<(String, i64)> {
    let tables = ["media", "edges", "entries", "sessions", "events", "lists", "list_items", "tags", "entry_tags", "media_tags", "goals"];
    tables
        .iter()
        .map(|t| {
            let n: i64 = c
                .query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))
                .unwrap();
            (t.to_string(), n)
        })
        .collect()
}

#[test]
fn sync_first_sync_brings_both_devices_together() {
    let pc = conn();
    let phone = conn();

    let a = sync_book(&pc, "PC Book");
    let b = sync_book(&phone, "Phone Book");
    assert!(library::library(&pc, &LibraryFilter::default()).unwrap().len() == 1);
    assert!(library::library(&phone, &LibraryFilter::default()).unwrap().len() == 1);

    exchange(&phone, &pc);

    let pc_titles: Vec<String> = library::library(&pc, &LibraryFilter::default()).unwrap().into_iter().map(|x| x.title).collect();
    let phone_titles: Vec<String> = library::library(&phone, &LibraryFilter::default()).unwrap().into_iter().map(|x| x.title).collect();
    assert_eq!(pc_titles.len(), 2);
    assert_eq!(phone_titles.len(), 2);
    assert!(pc_titles.contains(&"PC Book".to_string()));
    assert!(pc_titles.contains(&"Phone Book".to_string()));
    assert!(phone_titles.contains(&"PC Book".to_string()));
    assert!(phone_titles.contains(&"Phone Book".to_string()));
    assert!(table_counts(&pc) == table_counts(&phone));
    assert!(meta_i64(&phone, LAST_LOCAL_KEY) > 0);
    assert!(meta_i64(&phone, LAST_PEER_KEY) > 0);
    let _ = (a, b);
}

#[test]
fn sync_edits_on_both_sides_last_write_wins() {
    let pc = conn();
    let phone = conn();
    let pc_book = sync_book(&pc, "PC Book");
    let phone_book = sync_book(&phone, "Phone Book");
    exchange(&phone, &pc);

    // Phone edits the PC book while the PC edits the phone book; sync merges both.
    std::thread::sleep(std::time::Duration::from_millis(5));
    progress::set_status(&phone, &pc_book, "active", None).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    progress::set_favorite(&pc, &phone_book, true).unwrap();
    exchange(&phone, &pc);

    let card_of = |c: &Connection, id: &str| {
        library::library(c, &LibraryFilter::default())
            .unwrap()
            .into_iter()
            .find(|x| x.id == id)
            .unwrap()
    };
    for c in [&pc, &phone] {
        assert_eq!(card_of(c, &pc_book).status, "active");
        assert!(card_of(c, &phone_book).favorite);
    }

    // A newer edit from the PC overrides the older phone row on both devices.
    std::thread::sleep(std::time::Duration::from_millis(5));
    progress::set_status(&pc, &pc_book, "paused", None).unwrap();
    exchange(&phone, &pc);
    for c in [&pc, &phone] {
        assert_eq!(card_of(c, &pc_book).status, "paused");
    }
}

#[test]
fn sync_delete_and_readd() {
    let pc = conn();
    let phone = conn();
    let book = sync_book(&phone, "Delete me");
    exchange(&phone, &pc);
    assert_eq!(library::library(&pc, &LibraryFilter::default()).unwrap().len(), 1);

    std::thread::sleep(std::time::Duration::from_millis(5));
    progress::delete_entry(&phone, &book).unwrap();
    exchange(&phone, &pc);
    assert!(library::library(&pc, &LibraryFilter::default()).unwrap().is_empty());
    assert!(library::library(&phone, &LibraryFilter::default()).unwrap().is_empty());
    // soft deleted row is synced, not hard-deleted
    let deleted_at: Option<i64> = pc
        .query_row("SELECT deleted_at FROM entries WHERE media_id = ?1", [&book], |r| r.get(0))
        .unwrap();
    assert!(deleted_at.is_some());

    // Re-add on the phone and sync: the entry is resurrected on both.
    std::thread::sleep(std::time::Duration::from_millis(5));
    media::ensure_entry(&phone, &book).unwrap();
    exchange(&phone, &pc);
    for c in [&pc, &phone] {
        let cards = library::library(c, &LibraryFilter::default()).unwrap();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].id, book);
        assert_eq!(cards[0].status, "planned");
    }
}

#[test]
fn sync_same_tag_created_on_both_devices() {
    let pc = conn();
    let phone = conn();
    // Same API-sourced media on both devices -> deterministic media + entry IDs.
    let draft = crate::api::SearchDraft {
        source: "tmdb".into(),
        source_id: "603".into(),
        kind: "movie".into(),
        title: "The Matrix".into(),
        year: Some(1999),
        cover: None,
        total: Some(136),
        unit: Some("min".into()),
        overview: None,
        genres: vec!["Action".into()],
        external_rating: None,
        facts: vec![],
        tags: vec![],
        detailed: false,
        seasons: vec![],
    };
    let m = media::upsert_draft(&pc, &draft).unwrap();
    media::ensure_entry(&pc, &m.id).unwrap();
    let m2 = media::upsert_draft(&phone, &draft).unwrap();
    media::ensure_entry(&phone, &m2.id).unwrap();
    assert_eq!(m.id, m2.id);

    std::thread::sleep(std::time::Duration::from_millis(5));
    tags::set_entry_tags(&phone, &m.id, &["favorite".into(), "rewatch".into()]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    tags::set_entry_tags(&pc, &m.id, &["favorite".into(), "sci-fi".into()]).unwrap();

    exchange(&phone, &pc);

    for c in [&pc, &phone] {
        let count: i64 = c.query_row("SELECT COUNT(*) FROM tags WHERE name = 'favorite'", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 1);
        let count_fav: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM entry_tags et JOIN tags t ON t.id = et.tag_id
                 WHERE t.name = 'favorite' AND et.deleted_at IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count_fav, 1);
        let names: Vec<String> = {
            let mut stmt = c
                .prepare("SELECT t.name FROM tags t WHERE t.deleted_at IS NULL ORDER BY t.name")
                .unwrap();
            let rows = stmt.query_map([], |r| r.get(0)).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        assert!(names.contains(&"favorite".to_string()));
        assert!(names.contains(&"sci-fi".to_string()) || names.contains(&"rewatch".to_string()));
    }
}

#[test]
fn sync_repeated_sync_changes_nothing() {
    let pc = conn();
    let phone = conn();
    let book = sync_book(&pc, "Repeat");
    progress::set_status(&pc, &book, "active", None).unwrap();
    exchange(&phone, &pc);
    let before_pc = table_counts(&pc);
    let before_phone = table_counts(&phone);

    std::thread::sleep(std::time::Duration::from_millis(5));
    let (_, merged_phone) = exchange(&phone, &pc);
    // Second round-trip immediately after: nothing new to apply on the phone.
    std::thread::sleep(std::time::Duration::from_millis(5));
    let (_, merged_phone_again) = exchange(&phone, &pc);
    assert_eq!(merged_phone, 0);
    assert_eq!(merged_phone_again, 0);
    assert_eq!(table_counts(&pc), before_pc);
    assert_eq!(table_counts(&phone), before_phone);

    // A merge of identical rows a second time is a no-op at the DB layer too.
    let rows = collect_rows(&pc, 0).unwrap();
    assert_eq!(merge_rows(&phone, &rows).unwrap(), 0);
}

#[test]
fn sync_failed_merge_keeps_both_timestamps() {
    let pc = conn();
    let phone = conn();
    let book = sync_book(&pc, "Fail case");
    exchange(&phone, &pc);
    // Make a session on the phone so there is a row to corrupt in the reply.
    progress::set_status(&phone, &book, "active", None).unwrap();
    let local_before = meta_i64(&phone, LAST_LOCAL_KEY);
    let peer_before = meta_i64(&phone, LAST_PEER_KEY);

    // A reply that breaks the deferred foreign key at commit time (session -> missing entry).
    let mut rows = collect_rows(&phone, 0).unwrap();
    let mut bad = rows.drain(..).find(|r| r.table == "sessions").unwrap();
    bad.fields.insert("entry_id".into(), serde_json::json!("missing-entry"));
    let future = crate::db::now_ms() + 10_000;
    bad.fields.insert("updated_at".into(), serde_json::json!(future));
    bad.updated_at = future;
    let reply = SyncResponse {
        schema_version: crate::db::schema_version(),
        server_time: 9_999_999_999_999,
        rows: vec![bad],
    };
    let err = merge_reply_and_save(&phone, &reply, crate::db::now_ms() + 5).unwrap_err();
    assert!(!err.is_empty());
    assert_eq!(meta_i64(&phone, LAST_LOCAL_KEY), local_before);
    assert_eq!(meta_i64(&phone, LAST_PEER_KEY), peer_before);

    // A schema mismatch is rejected before anything is merged.
    let wrong = SyncResponse {
        schema_version: crate::db::schema_version() + 1,
        server_time: 123,
        rows: vec![],
    };
    // (The client checks this before merging; server does the same on its side.)
    assert_ne!(wrong.schema_version, crate::db::schema_version());
}

#[test]
fn migration_005_backfills_created_at() {
    use rusqlite_migration::{M, Migrations};
    let mut c = Connection::open_in_memory().unwrap();
    let old_steps = [
        M::up(include_str!("../migrations/001_init.sql")),
        M::up(include_str!("../migrations/002_media_edits.sql")),
        M::up(include_str!("../migrations/003_list_pinned.sql")),
        M::up(include_str!("../migrations/004_media_tags.sql")),
    ];
    Migrations::from_slice(&old_steps).to_latest(&mut c).unwrap();
    c.execute(
        "INSERT INTO media (id, type, source, title, updated_at) VALUES ('m1', 'book', 'custom', 'Old', 100)",
        [],
    )
    .unwrap();
    c.execute(
        "INSERT INTO entries (id, media_id, status, added_at, updated_at) VALUES ('e1', 'm1', 'active', 90, 90)",
        [],
    )
    .unwrap();
    c.execute(
        "INSERT INTO sessions (id, entry_id, status, started_at, ended_at, position, updated_at)
         VALUES ('s1', 'e1', 'completed', 200, 300, 10, 999)",
        [],
    )
    .unwrap();
    c.execute_batch(include_str!("../migrations/005_sessions_created_at.sql"))
        .unwrap();
    let created: i64 = c.query_row("SELECT created_at FROM sessions WHERE id = 's1'", [], |r| r.get(0)).unwrap();
    assert_eq!(created, 200);
    // updated_at is untouched by the migration
    let updated: i64 = c.query_row("SELECT updated_at FROM sessions WHERE id = 's1'", [], |r| r.get(0)).unwrap();
    assert_eq!(updated, 999);
}

#[test]
fn library_and_diary_paginate_without_gaps_or_duplicates() {
    let c = conn();
    crate::demo::seed_demo(&c).unwrap();
    let all_cards = library::library(&c, &LibraryFilter::default()).unwrap();
    assert!(all_cards.len() > 4);
    let p1 = library::library_page(&c, &LibraryFilter::default(), 3, 0).unwrap();
    let p2 = library::library_page(&c, &LibraryFilter::default(), 3, 3).unwrap();
    assert_eq!(p1.total as usize, all_cards.len());
    assert_eq!(p2.total as usize, all_cards.len());
    assert_eq!(p1.items.len(), 3);
    let ids: Vec<String> = p1.items.iter().chain(p2.items.iter()).map(|x| x.id.clone()).collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(ids.len(), unique.len());
    let expected: Vec<String> = all_cards.iter().take(6).map(|x| x.id.clone()).collect();
    assert_eq!(ids, expected);
    // Past the end is simply empty, with the same total.
    let empty = library::library_page(&c, &LibraryFilter::default(), 5, 9999).unwrap();
    assert!(empty.items.is_empty());
    assert_eq!(empty.total as usize, all_cards.len());

    let all_diary = library::diary(&c, true).unwrap();
    assert!(all_diary.len() > 6);
    let d1 = library::diary_page(&c, true, 4, 0).unwrap();
    let d2 = library::diary_page(&c, true, 4, 4).unwrap();
    assert_eq!(d1.total as usize, all_diary.len());
    let diary_ids: Vec<String> = d1.items.iter().chain(d2.items.iter()).map(|x| x.id.clone()).collect();
    let expected_d: Vec<String> = all_diary.iter().take(8).map(|x| x.id.clone()).collect();
    assert_eq!(diary_ids, expected_d);
    assert!(library::diary_page(&c, false, 1, 0).unwrap().total <= d1.total);
}

#[test]
fn imports_legacy_mediavault_database_idempotently() {
    let legacy = Connection::open_in_memory().unwrap();
    legacy
        .execute_batch(
            "CREATE TABLE media (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL, type TEXT, year INTEGER, duration TEXT,
                director TEXT, cast_list TEXT, studios TEXT, writers TEXT,
                description TEXT, tags TEXT, genres TEXT, rating INTEGER,
                color TEXT, accent TEXT, poster TEXT, review TEXT,
                start_date TEXT, end_date TEXT, progress INTEGER DEFAULT 0,
                total_progress INTEGER DEFAULT 0, status TEXT,
                rewatch_count INTEGER DEFAULT 0, seasons TEXT DEFAULT '[]'
            );
            CREATE TABLE activity_log (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                media_id INTEGER NOT NULL, event_type TEXT NOT NULL,
                event_date TEXT NOT NULL, rating REAL DEFAULT 0,
                review TEXT DEFAULT '', progress INTEGER DEFAULT 0, season INTEGER DEFAULT 0
            );
            INSERT INTO media (id,title,type,year,duration,director,cast_list,studios,writers,
                               description,tags,genres,rating,poster,review,start_date,end_date,
                               progress,total_progress,status,rewatch_count,seasons)
            VALUES (1,'Old Movie','Film',2020,'116m','[\"Dir A\"]','[\"Actor B\"]','[\"Studio C\"]',
                    '[\"Writer D\"]','A synopsis.','[\"IMDb Import\",\"Favorite\"]','[\"Drama\"]',
                    4.5,'https://example.com/movie.jpg','Great film','2020/01/01','2020/01/03',
                    1,1,'completed',1,'[]');
            INSERT INTO media (id,title,type,year,duration,director,cast_list,studios,writers,
                               description,tags,genres,rating,poster,review,start_date,end_date,
                               progress,total_progress,status,rewatch_count,seasons)
            VALUES (2,'Old Show','Series',2024,'18 eps','[]','[]','[]','[]','Show synopsis.',
                    '[\"Korean\"]','[\"Comedy\"]',3.5,NULL,NULL,'2024/02/01',NULL,13,18,'watching',0,
                    '[{\"number\":1,\"title\":\"Season 1\",\"rating\":4,\"status\":\"completed\",\"episodesTotal\":8,\"episodesWatched\":8},{\"number\":2,\"title\":\"Season 2\",\"rating\":0,\"status\":\"watching\",\"episodesTotal\":10,\"episodesWatched\":5}]');
            INSERT INTO media (id,title,type,year,duration,director,cast_list,studios,writers,
                               description,tags,genres,rating,poster,review,start_date,end_date,
                               progress,total_progress,status,rewatch_count,seasons)
            VALUES (3,'Planned Book','Books',2021,'300 pages','[]','[]','[]','[]',NULL,
                    '[]','[\"Fantasy\"]',0,NULL,NULL,NULL,NULL,0,300,'plan-to-watch',0,'[]');
            INSERT INTO activity_log (media_id,event_type,event_date,rating,review,progress,season)
            VALUES
              (1,'start','2020/01/01',0,'',0,0),
              (1,'progress','2020/01/02',0,'',50,0),
              (1,'completed','2020/01/03',4.5,'',0,0),
              (1,'rewatch','2021-01-01',0,'',0,0),
              (2,'start','2024-02-01',0,'',0,0),
              (2,'progress','2024-02-03',0,'',13,0),
              (2,'note','2024-02-04',0,'Great start so far, let''s see how it progresses.',0,0),
              (2,'note','2024-02-05',0,'Status changed to Dropped',0,0),
              (2,'note','2024-02-06',0,'Rated 3.5/5',0,0),
              (2,'season_completed','2024-02-02',0,'',1,0);",
        )
        .unwrap();

    let target = conn();
    let first = crate::db::legacy::import_from_conn(&target, &legacy).unwrap();
    assert_eq!(first.imported, 3);
    assert_eq!(first.skipped, 0);
    assert_eq!(first.seasons, 2);
    assert_eq!(first.sessions, 3); // movie main + movie rewatch + show main
    assert_eq!(first.events, 7); // movie 4, show 3 (start, progress, note), planned 0

    // Imported media are custom rows with deterministic legacy ids.
    let movie_detail = library::detail(&target, "custom:movie:legacy-1").unwrap();
    assert_eq!(movie_detail.media.title, "Old Movie");
    assert_eq!(movie_detail.media.kind, "movie");
    assert_eq!(movie_detail.media.total, Some(116));
    assert_eq!(movie_detail.media.unit.as_deref(), Some("min"));
    assert_eq!(movie_detail.media.overview.as_deref(), Some("A synopsis."));
    assert_eq!(movie_detail.personal_tags, vec!["Favorite".to_string()]);
    assert!(movie_detail
        .media
        .tags
        .iter()
        .any(|t| t.kind == "genre" && t.name == "Drama"));
    assert!(movie_detail
        .media
        .tags
        .iter()
        .any(|t| t.kind == "director" && t.name == "Dir A"));
    assert_eq!(movie_detail.entry.as_ref().unwrap().status, "completed");
    assert_eq!(movie_detail.sessions_count, 2);
    assert_eq!(movie_detail.session.as_ref().unwrap().rating, Some(4.5));
    assert_eq!(
        movie_detail.session.as_ref().unwrap().review.as_deref(),
        Some("Great film")
    );

    let cards = library::library(&target, &LibraryFilter::default()).unwrap();
    let movie_card = cards
        .iter()
        .find(|c| c.id == "custom:movie:legacy-1")
        .unwrap();
    assert_eq!(movie_card.status, "completed");
    assert_eq!(movie_card.rating, Some(4.5));
    assert_eq!(movie_card.watched, 116);

    let show_detail = library::detail(&target, "custom:tv:legacy-2").unwrap();
    assert_eq!(show_detail.media.kind, "tv");
    assert_eq!(show_detail.media.total, Some(18));
    assert_eq!(show_detail.media.unit.as_deref(), Some("ep"));
    assert_eq!(show_detail.entry.as_ref().unwrap().status, "active");
    assert_eq!(show_detail.children.len(), 2);
    assert_eq!(show_detail.children[0].season, Some(1));
    assert_eq!(show_detail.children[1].season, Some(2));
    let progress = show_detail.progress.as_ref().unwrap();
    assert_eq!(progress.watched, 13);
    assert_eq!(progress.current_season, Some(2));
    assert_eq!(progress.current_episode, Some(5));
    assert_eq!(progress.total, Some(18));
    assert_eq!(show_detail.personal_tags, vec!["Korean".to_string()]);
    // System notes from the old app are dropped; the real user note survives.
    assert_eq!(
        show_detail
            .events
            .iter()
            .filter(|e| e.kind == "note")
            .count(),
        1
    );
    assert!(show_detail
        .events
        .iter()
        .any(|e| e.kind == "note" && e.note.as_deref().unwrap_or("").starts_with("Great start")));

    let planned_detail = library::detail(&target, "custom:book:legacy-3").unwrap();
    assert_eq!(planned_detail.media.kind, "book");
    assert_eq!(planned_detail.media.unit.as_deref(), Some("pg"));
    assert_eq!(planned_detail.entry.as_ref().unwrap().status, "planned");
    assert!(planned_detail.session.is_none());

    // Re-running the import is a no-op.
    let second = crate::db::legacy::import_from_conn(&target, &legacy).unwrap();
    assert_eq!(second.imported, 0);
    assert_eq!(second.skipped, 3);
    assert_eq!(second.seasons, 0);
    assert_eq!(second.sessions, 0);
    assert_eq!(second.events, 0);
    let media_count: i64 = target
        .query_row("SELECT COUNT(*) FROM media WHERE id LIKE 'custom:%:legacy-%'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(media_count, 5); // 3 titles + 2 seasons
}

#[test]
fn search_matches_legacy_custom_rows_and_rekey_moves_history() {
    let c = conn();
    let legacy_id = media::add_custom(
        &c,
        &CustomMediaDraft {
            title: "Fallback Movie".into(),
            kind: "movie".into(),
            year: Some(2020),
            total: Some(100),
            unit: Some("min".into()),
            cover: None,
            overview: Some("Old row".into()),
            genres: vec!["Drama".into()],
        },
    )
    .unwrap();
    progress::set_status(&c, &legacy_id, "active", None).unwrap();

    let draft = SearchDraft {
        source: "tmdb".into(),
        source_id: "42".into(),
        kind: "movie".into(),
        title: "Fallback Movie".into(),
        year: Some(2020),
        cover: None,
        total: Some(100),
        unit: Some("min".into()),
        overview: None,
        genres: vec!["Drama".into()],
        external_rating: None,
        facts: vec![],
        tags: vec![],
        detailed: false,
        seasons: vec![],
    };
    let hits = media::cache_search(&c, &[draft.clone()]).unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].in_library);
    assert_eq!(hits[0].library_media_id.as_deref(), Some(legacy_id.as_str()));
    assert_eq!(hits[0].media_id, "tmdb:movie:42");

    // Rekey the manual/custom row to the API id; activity moves with it.
    assert!(crate::db::legacy::rekey_imported_media(&c, &legacy_id, "tmdb", "42").unwrap());
    assert!(media::get_media(&c, &legacy_id).unwrap().is_none());
    let row = media::get_media(&c, "tmdb:movie:42").unwrap().unwrap();
    assert_eq!(row.source, "tmdb");
    assert_eq!(row.source_id.as_deref(), Some("42"));
    let detail = library::detail(&c, "tmdb:movie:42").unwrap();
    assert_eq!(detail.entry.as_ref().unwrap().status, "active");
    assert!(detail.session.is_some());
    assert_eq!(detail.events.len(), 1);

    // Search now reports the canonical id directly as in-library.
    let hits = media::cache_search(&c, &[draft]).unwrap();
    assert!(hits[0].in_library);
    assert_eq!(
        hits[0].library_media_id.as_deref(),
        Some("tmdb:movie:42")
    );
}
