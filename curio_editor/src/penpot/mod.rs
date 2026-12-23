//! Penpot RPC API -> Curio composition import, beside the Figma one (`crate::figma`).
//! Shapes are parsed into the same `FigmaNode` tree, so `figma::convert` writes the comps and
//! both importers produce the same ui_overlay output. Run by `crate::design::fetch`.

pub mod http;
pub mod outline;
pub mod parent_box;
pub mod parse;
pub mod parse_ctx;

use crate::design::{DesignSource, ImportTarget};
use crate::figma::{slugify, write_compositions};
use crate::penpot::parse::{field, parse_page, str_of};
use crate::penpot::parse_ctx::ParseCtx;

use serde_json::Value;

use std::collections::HashMap;

const DEFAULT_HOST: &str = "https://design.penpot.app";

/// Reads the design and writes its boards as compositions. Called by `design::fetch`.
pub fn import(source: &DesignSource, key: &str, target: &mut ImportTarget, progress: &dyn Fn(String)) -> Result<(), String> {
    let file_id = source
        .file_id()
        .ok_or("this is not the address of a Penpot file")?;
    let host = source.host();
    progress("Reading the design".to_string());
    // Without the `fdata/*` client features the backend inlines pointer and objects maps itself.
    let path = target.temp_file("file.json");
    http::get(&format!("{host}/api/rpc/command/get-file?id={file_id}"), key, "application/json", &path)?;
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let doc: Value = serde_json::from_slice(&bytes).map_err(|e| format!("Penpot's answer could not be read: {e}"))?;

    target.report.name = str_of(&doc, "name").unwrap_or_default();
    let data = field(&doc, "data").ok_or("Penpot's answer has no design in it")?;
    let index = field(data, "pages-index").ok_or("Penpot's answer has no pages in it")?;

    // Page order comes from `pages`; the link may narrow it to one page.
    let mut page_ids: Vec<String> = match field(data, "pages") {
        Some(Value::Array(ids)) => ids
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect(),
        _ => index
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default(),
    };
    if let Some(pinned) = source.part().filter(|_| source.part_only) {
        if index.get(&pinned).is_none() {
            return Err("The page in the address is not in the design any more".to_string());
        }
        page_ids = vec![pinned];
    }

    let no_objects = Value::Null;
    let mut ctx = ParseCtx {
        objects: &no_objects,
        components: field(data, "components"),
        file_id: &file_id,
        images: Vec::new(),
        warnings: Vec::new(),
        vector_boxes: Vec::new(),
        stroked: Vec::new(),
    };
    let mut roots = Vec::new();
    for id in &page_ids {
        let Some(objects) = index.get(id).and_then(|page| field(page, "objects")) else { continue };
        ctx.objects = objects;
        roots.extend(parse_page(&mut ctx));
    }
    if roots.is_empty() {
        return Err("The design has no boards to take".to_string());
    }
    // a composition starts at its own corner, wherever its board lies on the page
    for root in &mut roots {
        (root.tx, root.ty) = (0.0, 0.0);
    }
    let ParseCtx { images, warnings, vector_boxes, stroked, .. } = ctx;
    warnings.into_iter().for_each(|x| target.warn(x));
    if !vector_boxes.is_empty() {
        target.warn(format!("{} vector shape(s) imported as their bounding boxes, not their outlines: {}", vector_boxes.len(), name_list(&vector_boxes)));
    }
    if !stroked.is_empty() {
        target.warn(format!("{} vector shape(s) have strokes, which are not imported (only fills): {}", stroked.len(), name_list(&stroked)));
    }

    let textures = write_images(key, &host, target, &images, progress);
    progress("Writing compositions".to_string());
    write_compositions(roots, &textures, target);
    Ok(())
}

// up to 8 distinct names, sorted, for a summary warning
fn name_list(names: &[String]) -> String {
    let mut names = names.to_vec();
    names.sort();
    names.dedup();
    let shown = names.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
    let more = if names.len() > 8 { ", ..." } else { "" };
    format!("{shown}{more}")
}

/// Downloads each referenced media object once as a texture, named after the first shape using it.
/// These are the uploaded source images, not renders of the shapes. Returns shape id -> texture uid.
fn write_images(key: &str, host: &str, target: &mut ImportTarget, images: &[(String, String, String, String)], progress: &dyn Fn(String)) -> HashMap<String, i16> {
    // media id -> its uid, None once it failed, so a shared image is fetched and reported once
    let mut media: HashMap<&str, Option<i16>> = HashMap::new();
    for (i, (_, name, id, _)) in images.iter().enumerate() {
        if media.contains_key(id.as_str()) {
            continue;
        }
        progress(format!("Image {} of {}", i + 1, images.len()));
        // a media object never changes: a new picture is a new one
        let texture = target.known_texture(id).map(Ok).unwrap_or_else(|| {
            // it becomes part of an address the key is sent to
            if !is_uuid(id) {
                return Err("its id is not one Penpot gives".to_string());
            }
            let path = target.temp_file("image");
            http::get(&format!("{host}/assets/by-file-media-id/{id}"), key, "*/*", &path)?;
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            target.texture(id, &slugify(name), &bytes)
        });
        if let Err(e) = &texture {
            target.warn(format!("image '{name}': {e}"));
        }
        media.insert(id, texture.ok());
    }
    images
        .iter()
        .filter_map(|(shape, _, id, _)| Some((shape.clone(), (*media.get(id.as_str())?)?)))
        .collect()
}

/// `https://host/#/workspace?...` -> `https://host`; no scheme means the hosted design.penpot.app.
pub fn extract_host(url: &str) -> String {
    let Some(scheme_end) = url.find("://") else { return DEFAULT_HOST.to_string() };
    let rest = &url[scheme_end + 3..];
    let host_len = rest.find(['/', '#', '?']).unwrap_or(rest.len());
    if host_len == 0 {
        return DEFAULT_HOST.to_string();
    }
    url[..scheme_end + 3 + host_len].to_string()
}

/// The file uuid: `file-id=` (current query routes), else the last uuid after `workspace/`
/// (older `#/workspace/<project>/<file>` routes), else the input itself when it is a bare uuid.
pub fn extract_file_id(url: &str) -> Option<String> {
    if let Some(id) = query_param(url, "file-id") {
        return Some(id);
    }
    if let Some(at) = url.find("workspace/") {
        let path = url[at + 10..].split(['?', '#']).next().unwrap_or("");
        if let Some(id) = path.split('/').rfind(|part| is_uuid(part)) {
            return Some(id.to_string());
        }
    }
    let bare = url.trim();
    if is_uuid(bare) {
        return Some(bare.to_string());
    }
    None
}

/// Value of `key=` anywhere in the URL (Penpot puts its route params after the `#`), if a uuid.
pub fn query_param(url: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let mut search = url;
    while let Some(at) = search.find(&needle) {
        let before = search[..at].chars().last();
        let tail = &search[at + needle.len()..];
        if before.is_none() || before == Some('?') || before == Some('&') {
            let value = tail.split(['&', '#', '/']).next().unwrap_or("");
            if is_uuid(value) {
                return Some(value.to_string());
            }
        }
        search = tail;
    }
    None
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.chars()
            .enumerate()
            .all(|(i, c)| if i == 8 || i == 13 || i == 18 || i == 23 { c == '-' } else { c.is_ascii_hexdigit() })
}
