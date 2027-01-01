mod api;
mod commands;
mod db;
#[cfg(debug_assertions)]
mod demo;
mod export_file;
mod keys;
mod models;
mod sync;
#[cfg(test)]
mod tests;

use std::sync::Mutex;
use tauri::Manager;
use tauri_specta::{collect_commands, collect_events, Builder};

use db::Db;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let specta_builder = Builder::<tauri::Wry>::new()
        .events(collect_events![models::SyncMerged])
        .commands(collect_commands![
        commands::home,
        commands::library,
        commands::library_page,
        commands::search,
        commands::add_media,
        commands::add_custom,
        commands::edit_media,
        commands::reset_media_metadata,
        commands::refresh_media_metadata,
        commands::link_child,
        commands::unlink_child,
        commands::reorder_collection,
        commands::add_season,
        commands::create_collection_with_child,
        commands::create_collection_child,
        commands::list_collections,
        commands::list_personal_tags,
        commands::detail,
        commands::set_entry_tags,
        commands::log_progress,
        commands::add_note,
        commands::set_status,
        commands::start_rewatch,
        commands::update_event_at,
        commands::update_progress_event,
        commands::update_note_event,
        commands::delete_event,
        commands::save_review,
        commands::set_favorite,
        commands::delete_entry,
        commands::diary,
        commands::diary_page,
        commands::stats,
        commands::timeline,
        commands::lists,
        commands::create_list,
        commands::set_list_pinned,
        commands::delete_list,
        commands::list_detail,
        commands::add_to_list,
        commands::reorder_list,
        commands::remove_from_list,
        commands::list_goals,
        commands::set_goal,
        commands::delete_goal,
        commands::key_status,
        commands::set_api_key,
        commands::clear_api_key,
        commands::export_json,
        commands::export_json_file,
        commands::sync_info,
        commands::sync_regenerate_token,
        commands::sync_set_peer,
        commands::sync_clear_peer,
        commands::sync_now,
    ]);

    // Only desktop debug builds can write to the source tree; mobile builds run
    // from a read-only app bundle, so exporting bindings there aborts the app.
    #[cfg(all(debug_assertions, not(mobile)))]
    {
        let bindings_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/lib/bindings.ts");
        specta_builder
            .export(specta_typescript::Typescript::default(), bindings_path)
            .expect("failed to export TypeScript bindings");
    }

    let invoke_handler = specta_builder.invoke_handler();

    tauri::Builder::default()
        .invoke_handler(invoke_handler)
        .setup(move |app| {
            specta_builder.mount_events(app);
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("rciv.db");
            let conn = Db::open(&db_path)?;
            #[cfg(debug_assertions)]
            if std::env::var("RCIV_DEMO").is_ok() {
                if let Err(e) = demo::seed_demo(&conn) {
                    eprintln!("demo seed failed: {e}");
                }
            }
            app.manage(Db {
                conn: Mutex::new(conn),
            });
            #[cfg(not(target_os = "android"))]
            {
                // Make sure the desktop has a pairing token, then start the LAN sync server.
                if keys::get_key(sync::TOKEN_KEY).is_none() {
                    let token = sync::generate_token();
                    if let Err(e) = keys::set_key(sync::TOKEN_KEY, &token) {
                        eprintln!("could not store sync token: {e}");
                    }
                }
                sync::server::start(app.handle().clone());
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running rciv");
}
