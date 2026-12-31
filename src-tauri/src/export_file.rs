//! Save JSON backups to a user-accessible location.

fn backup_filename() -> String {
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
    format!("rciv-backup-{stamp}.json")
}

#[cfg(not(target_os = "android"))]
pub fn save_backup(app: &tauri::AppHandle, json: &str) -> Result<String, String> {
    use tauri::Manager;

    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().document_dir())
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| format!("Could not find a folder for the backup: {e}"))?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Could not create the backup folder: {e}"))?;
    let path = dir.join(backup_filename());
    std::fs::write(&path, json).map_err(|e| format!("Could not write the backup: {e}"))?;
    Ok(path.display().to_string())
}

#[cfg(target_os = "android")]
pub fn save_backup(_app: &tauri::AppHandle, json: &str) -> Result<String, String> {
    write_android(&backup_filename(), json)
}

#[cfg(target_os = "android")]
fn write_android(filename: &str, json: &str) -> Result<String, String> {
    use jni::objects::JObject;
    use jni::JavaVM;

    let ctx = ndk_context::android_context();
    // SAFETY: ndk-context owns the process JavaVM while the Android runtime is alive.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }
        .map_err(|e| format!("Android runtime unavailable: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("Android runtime unavailable: {e}"))?;
    // SAFETY: ndk-context holds the application context reference for the process lifetime.
    let context = unsafe { JObject::from_raw(ctx.context().cast()) };

    let sdk = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .and_then(|v| v.i())
        .unwrap_or(0);

    if sdk >= 29 {
        match write_via_mediastore(&mut env, &context, filename, json) {
            Ok(()) => return Ok(format!("Downloads/{filename}")),
            Err(media_err) => {
                let _ = env.exception_clear();
                let fallback = write_to_external_files(&mut env, &context, filename, json);
                return fallback
                    .map_err(|fallback_err| format!("{media_err} (fallback failed: {fallback_err})"));
            }
        }
    }

    write_to_external_files(&mut env, &context, filename, json)
}

#[cfg(target_os = "android")]
fn jni_err(what: &str, e: impl std::fmt::Display) -> String {
    format!("{what}: {e}")
}

#[cfg(target_os = "android")]
fn write_via_mediastore(
    env: &mut jni::JNIEnv,
    context: &jni::objects::JObject,
    filename: &str,
    json: &str,
) -> Result<(), String> {
    use jni::objects::{JObject, JValue};

    let resolver = env
        .call_method(
            context,
            "getContentResolver",
            "()Landroid/content/ContentResolver;",
            &[],
        )
        .and_then(|v| v.l())
        .map_err(|e| jni_err("could not access Android content resolver", e))?;

    let values = env
        .new_object("android/content/ContentValues", "()V", &[])
        .map_err(|e| jni_err("could not build file metadata", e))?;

    let put_string = |env: &mut jni::JNIEnv, key: &str, value: &str| -> Result<(), String> {
        let k = env
            .new_string(key)
            .map_err(|e| jni_err("could not encode metadata key", e))?;
        let v = env
            .new_string(value)
            .map_err(|e| jni_err("could not encode metadata value", e))?;
        env.call_method(
            &values,
            "put",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&k), JValue::Object(&v)],
        )
        .map_err(|e| jni_err("could not set file metadata", e))?;
        Ok(())
    };

    put_string(env, "_display_name", filename)?;
    put_string(env, "mime_type", "application/json")?;
    put_string(env, "relative_path", "Download/rciv")?;

    let pending_key = env
        .new_string("is_pending")
        .map_err(|e| jni_err("could not encode pending flag", e))?;
    let one = env
        .call_static_method(
            "java/lang/Integer",
            "valueOf",
            "(I)Ljava/lang/Integer;",
            &[JValue::Int(1)],
        )
        .and_then(|v| v.l())
        .map_err(|e| jni_err("could not encode pending flag", e))?;
    env.call_method(
        &values,
        "put",
        "(Ljava/lang/String;Ljava/lang/Integer;)V",
        &[JValue::Object(&pending_key), JValue::Object(&one)],
    )
    .map_err(|e| jni_err("could not mark file as pending", e))?;

    let downloads = env
        .find_class("android/provider/MediaStore$Downloads")
        .map_err(|e| jni_err("could not find Downloads provider", e))?;
    let base_uri = env
        .get_static_field(
            &downloads,
            "EXTERNAL_CONTENT_URI",
            "Landroid/net/Uri;",
        )
        .and_then(|v| v.l())
        .map_err(|e| jni_err("could not find Downloads collection", e))?;

    let uri = env
        .call_method(
            &resolver,
            "insert",
            "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
            &[JValue::Object(&base_uri), JValue::Object(&values)],
        )
        .and_then(|v| v.l())
        .map_err(|e| jni_err("could not create the backup file", e))?;
    if uri.is_null() {
        return Err("could not create the backup file: Downloads provider returned no location".into());
    }

    let stream = env
        .call_method(
            &resolver,
            "openOutputStream",
            "(Landroid/net/Uri;)Ljava/io/OutputStream;",
            &[JValue::Object(&uri)],
        )
        .and_then(|v| v.l())
        .map_err(|e| jni_err("could not open the backup file", e))?;
    if stream.is_null() {
        return Err("could not open the backup file for writing".into());
    }

    let bytes = env
        .byte_array_from_slice(json.as_bytes())
        .map_err(|e| jni_err("could not encode backup contents", e))?;
    env.call_method(
        &stream,
        "write",
        "([B)V",
        &[JValue::Object(&bytes)],
    )
    .map_err(|e| jni_err("could not write the backup file", e))?;
    env.call_method(&stream, "close", "()V", &[])
        .map_err(|e| jni_err("could not close the backup file", e))?;

    // Clear the pending flag so the file becomes visible in Downloads.
    let done_values = env
        .new_object("android/content/ContentValues", "()V", &[])
        .map_err(|e| jni_err("could not finalize the backup file", e))?;
    let zero = env
        .call_static_method(
            "java/lang/Integer",
            "valueOf",
            "(I)Ljava/lang/Integer;",
            &[JValue::Int(0)],
        )
        .and_then(|v| v.l())
        .map_err(|e| jni_err("could not finalize the backup file", e))?;
    env.call_method(
        &done_values,
        "put",
        "(Ljava/lang/String;Ljava/lang/Integer;)V",
        &[JValue::Object(&pending_key), JValue::Object(&zero)],
    )
    .map_err(|e| jni_err("could not finalize the backup file", e))?;
    let null = JObject::null();
    env.call_method(
        &resolver,
        "update",
        "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I",
        &[
            JValue::Object(&uri),
            JValue::Object(&done_values),
            JValue::Object(&null),
            JValue::Object(&null),
        ],
    )
    .map_err(|e| jni_err("could not finalize the backup file", e))?;

    Ok(())
}

#[cfg(target_os = "android")]
fn write_to_external_files(
    env: &mut jni::JNIEnv,
    context: &jni::objects::JObject,
    filename: &str,
    json: &str,
) -> Result<String, String> {
    use jni::objects::{JObject, JString, JValue};

    let null = JObject::null();
    let dir = env
        .call_method(
            context,
            "getExternalFilesDir",
            "(Ljava/lang/String;)Ljava/io/File;",
            &[JValue::Object(&null)],
        )
        .and_then(|v| v.l())
        .map_err(|e| jni_err("could not access app storage", e))?;
    if dir.is_null() {
        return Err("could not access app storage: no external files directory".into());
    }
    let path_obj = env
        .call_method(&dir, "getAbsolutePath", "()Ljava/lang/String;", &[])
        .and_then(|v| v.l())
        .map_err(|e| jni_err("could not resolve app storage", e))?;
    let path_jstr = JString::from(path_obj);
    let base: String = env
        .get_string(&path_jstr)
        .map_err(|e| jni_err("could not read app storage path", e))?
        .into();

    let dir = std::path::Path::new(&base).join("rciv-backups");
    std::fs::create_dir_all(&dir).map_err(|e| jni_err("could not create backup folder", e))?;
    let path = dir.join(filename);
    std::fs::write(&path, json).map_err(|e| jni_err("could not write backup file", e))?;
    Ok(path.display().to_string())
}
