//! Opening a result file on Android with `ACTION_VIEW`: a `file://` address is refused for apps of this API level and a `FileProvider` needs a manifest component, so the file is found in the `MediaStore` and opened through its `content://` address.

use std::path::Path;

use jni::{
    Env, jni_sig, jni_str,
    objects::{JObject, JValue},
    signature::RuntimeMethodSignature,
};
use zelazo::android::{AndroidContext, BridgeError, BridgeResult};

const ANY_MIME: &str = "*/*";
const DIRECTORY_MIME: &str = "vnd.android.document/directory";
const ACTION_VIEW: &str = "android.intent.action.VIEW";
const FLAG_ACTIVITY_NEW_TASK: i32 = 0x1000_0000;
const FLAG_GRANT_READ_URI_PERMISSION: i32 = 1;
const COLUMN_ID: &str = "_id";
const COLUMN_DATA: &str = "_data";
const FILES_VOLUME: &str = "external";

const MIME_TYPES: &[(&[&str], &str)] = &[
    (&["jpg", "jpeg"], "image/jpeg"),
    (&["png"], "image/png"),
    (&["gif"], "image/gif"),
    (&["webp"], "image/webp"),
    (&["bmp"], "image/bmp"),
    (&["heic", "heif"], "image/heic"),
    (&["mp3"], "audio/mpeg"),
    (&["flac"], "audio/flac"),
    (&["ogg"], "audio/ogg"),
    (&["m4a"], "audio/mp4"),
    (&["wav"], "audio/wav"),
    (&["mp4"], "video/mp4"),
    (&["mkv"], "video/x-matroska"),
    (&["avi"], "video/avi"),
    (&["mov"], "video/quicktime"),
    (&["pdf"], "application/pdf"),
    (&["zip"], "application/zip"),
    (&["txt"], "text/plain"),
];

#[derive(Clone, Copy, Debug)]
enum Collection {
    Images,
    Video,
    Audio,
    Files,
}

const COLLECTIONS: [Collection; 4] = [
    Collection::Images,
    Collection::Video,
    Collection::Audio,
    Collection::Files,
];

impl Collection {
    const fn class(self) -> &'static jni::strings::JNIStr {
        match self {
            Self::Images => jni_str!("android/provider/MediaStore$Images$Media"),
            Self::Video => jni_str!("android/provider/MediaStore$Video$Media"),
            Self::Audio => jni_str!("android/provider/MediaStore$Audio$Media"),
            Self::Files => jni_str!("android/provider/MediaStore$Files"),
        }
    }
}

pub fn mime_type(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    extension
        .and_then(|extension| {
            MIME_TYPES
                .iter()
                .find(|(extensions, _)| extensions.contains(&extension.as_str()))
        })
        .map_or(ANY_MIME, |(_, mime)| mime)
}

/// Opens `path` in the app that handles its type; `Ok(false)` when the `MediaStore` does not know the file.
pub fn view_file(path: &str) -> BridgeResult<bool> {
    let mime = mime_type(Path::new(path));
    log::info!("open file: {path} (mime {mime})");
    let context = AndroidContext::current()?;
    context.attach(|env, activity| {
        let Some(uri) = find_media_uri(env, activity, path)? else {
            log::warn!("open file: {path} is not in the MediaStore");
            return Ok(false);
        };
        start_view(env, activity, &uri, mime)?;
        log::info!("open file: started the viewer of {path}");
        Ok(true)
    })
}

/// Opens a `DocumentsUI` folder address in the file manager; without the directory type any app that takes `content://` (Messages) answers.
pub fn view_directory(document_uri: &str) -> BridgeResult<()> {
    let context = AndroidContext::current()?;
    context.attach(|env, activity| {
        let text = env.new_string(document_uri)?;
        let uri: JObject = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!((uri: java.lang.String) -> android.net.Uri),
                &[JValue::Object(&text)],
            )?
            .l()?;
        start_view(env, activity, &uri, DIRECTORY_MIME)
    })
}

fn find_media_uri<'env>(
    env: &mut Env<'env>,
    activity: &JObject<'_>,
    path: &str,
) -> BridgeResult<Option<JObject<'env>>> {
    let resolver: JObject = env
        .call_method(
            activity,
            jni_str!("getContentResolver"),
            jni_sig!(() -> android.content.ContentResolver),
            &[],
        )?
        .l()?;
    for collection in COLLECTIONS {
        match query_collection(env, &resolver, collection, path) {
            Ok(Some(uri)) => {
                log::info!("open file: found in {collection:?}");
                return Ok(Some(uri));
            }
            Ok(None) => log::info!("open file: not in {collection:?}"),
            Err(error) => {
                env.exception_clear();
                log::warn!("open file: query of {collection:?} failed: {error}");
            }
        }
    }
    Ok(None)
}

fn collection_uri<'env>(env: &mut Env<'env>, collection: Collection) -> BridgeResult<JObject<'env>> {
    let uri = match collection {
        Collection::Files => {
            let volume = env.new_string(FILES_VOLUME)?;
            env.call_static_method(
                collection.class(),
                jni_str!("getContentUri"),
                jni_sig!((volume: java.lang.String) -> android.net.Uri),
                &[JValue::Object(&volume)],
            )?
            .l()?
        }
        _ => env
            .get_static_field(
                collection.class(),
                jni_str!("EXTERNAL_CONTENT_URI"),
                jni_sig!(android.net.Uri),
            )?
            .l()?,
    };
    Ok(uri)
}

fn query_collection<'env>(
    env: &mut Env<'env>,
    resolver: &JObject<'_>,
    collection: Collection,
    path: &str,
) -> BridgeResult<Option<JObject<'env>>> {
    let base = collection_uri(env, collection)?;
    let string_class = env.find_class(jni_str!("java/lang/String"))?;
    let projection = env.new_object_array(1, &string_class, JObject::null())?;
    let column = env.new_string(COLUMN_ID)?;
    projection.set_element(env, 0, &column)?;
    let selection = env.new_string(format!("{COLUMN_DATA}=?"))?;
    let arguments = env.new_object_array(1, &string_class, JObject::null())?;
    let path_argument = env.new_string(path)?;
    arguments.set_element(env, 0, &path_argument)?;
    let signature = RuntimeMethodSignature::from_str(
        "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
    )
    .expect("valid JNI signature");
    let cursor: JObject = env
        .call_method(
            resolver,
            jni_str!("query"),
            signature.method_signature(),
            &[
                JValue::Object(&base),
                JValue::Object(projection.as_ref()),
                JValue::Object(&selection),
                JValue::Object(arguments.as_ref()),
                JValue::Object(&JObject::null()),
            ],
        )?
        .l()?;
    if cursor.is_null() {
        return Ok(None);
    }
    let found = read_first_id(env, &cursor);
    env.call_method(&cursor, jni_str!("close"), jni_sig!(() -> void), &[])?;
    let Some(id) = found? else {
        return Ok(None);
    };
    let id = env.new_string(id.to_string())?;
    let uri: JObject = env
        .call_static_method(
            jni_str!("android/net/Uri"),
            jni_str!("withAppendedPath"),
            jni_sig!((base: android.net.Uri, segment: java.lang.String) -> android.net.Uri),
            &[JValue::Object(&base), JValue::Object(&id)],
        )?
        .l()?;
    Ok(Some(uri))
}

fn read_first_id(env: &mut Env<'_>, cursor: &JObject<'_>) -> BridgeResult<Option<i64>> {
    let has_row = env
        .call_method(cursor, jni_str!("moveToFirst"), jni_sig!(() -> boolean), &[])?
        .z()?;
    if !has_row {
        return Ok(None);
    }
    let id = env
        .call_method(
            cursor,
            jni_str!("getLong"),
            jni_sig!((column: int) -> long),
            &[JValue::Int(0)],
        )?
        .j()?;
    Ok(Some(id))
}

fn start_view(env: &mut Env<'_>, activity: &JObject<'_>, uri: &JObject<'_>, mime: &str) -> BridgeResult<()> {
    let action = env.new_string(ACTION_VIEW)?;
    let intent = env.new_object(
        jni_str!("android/content/Intent"),
        jni_sig!((action: java.lang.String) -> void),
        &[JValue::Object(&action)],
    )?;
    let mime = env.new_string(mime)?;
    env.call_method(
        &intent,
        jni_str!("setDataAndType"),
        jni_sig!((data: android.net.Uri, mime: java.lang.String) -> android.content.Intent),
        &[JValue::Object(uri), JValue::Object(&mime)],
    )?;
    env.call_method(
        &intent,
        jni_str!("addFlags"),
        jni_sig!((flags: int) -> android.content.Intent),
        &[JValue::Int(FLAG_ACTIVITY_NEW_TASK | FLAG_GRANT_READ_URI_PERMISSION)],
    )?;
    env.call_method(
        activity,
        jni_str!("startActivity"),
        jni_sig!((intent: android.content.Intent) -> void),
        &[JValue::Object(&intent)],
    )
    .map(drop)
    .map_err(BridgeError::from)
}
