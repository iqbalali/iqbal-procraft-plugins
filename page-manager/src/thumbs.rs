//! A page's thumbnail, as the panel shows it: the picture the app's own gallery shows, a PNG the
//! package carries (`QuickLook/Thumbnail.png`, at most 1024 pixels on its side). A plugin can't
//! read the gallery's store, but it can have the page's package written into its own folder
//! (`document.export`), unpacked (`files.unzip` — a package is a zip), the PNG read out of it, and
//! everything cleared away. The PNGs are kept in the plugin's folder, named after the page and the
//! revision they were made of, so one that changed is made again and one that didn't never is.

use procraft_plugin::serde_json::{Value, json};
use procraft_plugin::{Error, call, document, files};
use std::collections::HashSet;

/// What the cache is named after: the page and the revision it was made of.
pub fn cache_name(id: &str, revision: &str) -> String {
    format!("thumb-{id}-{revision}.png")
}

/// The package exported on the way, and the folder it is unpacked into. Named after the page, so
/// one left behind by a stop is written over by the next try.
fn package(id: &str) -> String {
    format!("tmp-{id}.procraft")
}

fn unpacked(id: &str) -> String {
    format!("tmp-{id}")
}

/// The thumbnails the cache holds now, by their names.
pub fn have() -> HashSet<String> {
    files::list(None)
        .map(|listed| {
            listed.into_iter().map(|e| e.name).filter(|n| n.starts_with("thumb-") && n.ends_with(".png")).collect()
        })
        .unwrap_or_default()
}

/// The cache's names of page `id` but for `revision` gone: one that changed is made again, and its
/// old picture isn't kept for nothing.
fn clean(id: &str, revision: &str) {
    let keep = cache_name(id, revision);
    for name in have() {
        if name != keep && name.strip_prefix("thumb-").is_some_and(|rest| rest.starts_with(id)) {
            let _ = files::delete(&name);
        }
    }
}

/// Page `id`'s thumbnail (as it held at `revision`), from the cache or made: the PNG's bytes.
/// `busy` passes through: the page is being written, try again before long.
pub fn of(id: &str, revision: &str) -> Result<Vec<u8>, Error> {
    let name = cache_name(id, revision);
    if let Ok(cached) = files::read(&name) {
        return Ok(cached);
    }
    let png = made(id)?;
    let _ = files::write(&name, &png);
    clean(id, revision);
    Ok(png)
}

/// Page `id`'s thumbnail made: its package written into the plugin's own folder, unpacked, its
/// preview PNG read, the package and the unpacking cleared away.
fn made(id: &str) -> Result<Vec<u8>, Error> {
    let (package, unpacked) = (package(id), unpacked(id));
    let clear = || {
        let _ = files::delete(&package);
        let _ = files::delete(&unpacked);
    };
    clear();
    if let Err(e) = document::export(Some(id), &files::Place::Own(package.clone())) {
        clear();
        return Err(e);
    }
    let names = unpack_page(&package, &unpacked);
    let read = names
        .iter()
        .find(|n| n.as_str() == "QuickLook/Thumbnail.png")
        .or_else(|| names.iter().find(|n| n.ends_with("Thumbnail.png")))
        .and_then(|name| files::read(&format!("{unpacked}/{name}")).ok());
    clear();
    read.ok_or_else(|| Error { code: "failed".to_owned(), message: "the package held no preview".to_owned() })
}

/// The zip at `package` unpacked into `unpacked`: the names of what came out.
fn unpack_page(package: &str, unpacked: &str) -> Vec<String> {
    match call("files.unzip", &json!({ "path": package, "to": unpacked })) {
        Ok(reply) => reply
            .get("files")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}
