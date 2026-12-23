use crate::asset_files::{resolve_conflict, texture_png};
use crate::design::{AssetLink, DesignSource, ImportReport};
use crate::meta_file::{MetaFile, get_or_create_meta, read_meta, write_meta};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const IMAGE: &str = "image:";

/// The project's side of a fetch: finds the file each part of a design was written to before, wherever it is by now,
/// and writes it again there.
pub struct ImportTarget {
    design: String,
    folder: String,
    // node -> file
    linked: HashMap<String, String>,
    seen: HashSet<String>,
    ids: HashSet<i16>,
    // downloads, away from the project: removed at the end
    temp: PathBuf,
    pub report: ImportReport,
}

impl ImportTarget {
    pub fn open(project: &str, source: &DesignSource) -> Result<ImportTarget, String> {
        let project = project.trim_end_matches('/');
        let mut target = ImportTarget {
            design: source.key(),
            folder: format!("{project}/{}", source.folder),
            linked: HashMap::new(),
            seen: HashSet::new(),
            ids: HashSet::new(),
            temp: temp_folder()?,
            report: ImportReport::default(),
        };
        for (path, meta) in metas(&format!("{project}/assets")) {
            target.ids.insert(meta.id);
            if let Some(link) = meta.link.filter(|link| link.design == target.design) {
                target.linked.insert(link.node, path);
            }
        }
        Ok(target)
    }

    /// A file for a download, which `ImportTarget` removes.
    pub fn temp_file(&self, name: &str) -> String {
        self.temp.join(name).to_string_lossy().to_string()
    }

    pub fn warn(&mut self, warning: String) {
        self.report.warnings.push(warning);
    }

    /// `name` is only for a composition that is new: an existing one keeps its file.
    pub fn composition(&mut self, node: &str, name: &str, text: &str) {
        let is_new = !self.linked.contains_key(node);
        match self.write(node, "", &format!("{name}.comp"), text.as_bytes()) {
            Ok((_, _)) if is_new => self.report.added += 1,
            Ok((_, true)) => self.report.updated += 1,
            Ok((_, false)) => self.report.unchanged += 1,
            Err(e) => self.warn(format!("'{name}' could not be written: {e}")),
        }
    }

    /// Returns the texture's asset id.
    pub fn texture(&mut self, image: &str, name: &str, bytes: &[u8]) -> Result<i16, String> {
        let png = texture_png(bytes)?;
        self.write(&format!("{IMAGE}{image}"), "/images", &format!("{name}.png"), &png)
            .map(|(id, _)| id)
    }

    /// The id of an image's texture from an earlier fetch. The image counts as still in the design from here on.
    pub fn known_texture(&mut self, image: &str) -> Option<i16> {
        let node = format!("{IMAGE}{image}");
        let id = read_meta(self.linked.get(&node)?)?.id;
        self.seen.insert(node);
        Some(id)
    }

    /// Returns the asset id, and whether the file changed.
    fn write(&mut self, node: &str, subfolder: &str, file: &str, bytes: &[u8]) -> Result<(i16, bool), String> {
        self.seen.insert(node.to_string());
        if let Some(path) = self.linked.get(node) {
            let changed = std::fs::read(path).map_or(true, |old| old != bytes);
            if changed {
                std::fs::write(path, bytes).map_err(|e| e.to_string())?;
            }
            return Ok((get_or_create_meta(path).id, changed));
        }
        let folder = format!("{}{subfolder}", self.folder);
        std::fs::create_dir_all(&folder).map_err(|e| format!("{folder}: {e}"))?;
        let path = resolve_conflict(&folder, file);
        std::fs::write(&path, bytes).map_err(|e| format!("{path}: {e}"))?;
        let id = self.new_id()?;
        let link = AssetLink {
            design: self.design.clone(),
            node: node.to_string(),
            gone: false,
        };
        write_meta(&path, &MetaFile { id, included: true, link: Some(link) })?;
        self.linked.insert(node.to_string(), path);
        Ok((id, true))
    }

    /// An asset id nothing in the project has: a game with the same id twice does not build.
    fn new_id(&mut self) -> Result<i16, String> {
        let start = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |x| x.subsec_nanos() % 32767);
        let id = (0..32767)
            .map(|i| ((start + i) % 32767 + 1) as i16)
            .find(|id| !self.ids.contains(id))
            .ok_or("the project has no asset ids left")?;
        self.ids.insert(id);
        Ok(id)
    }

    /// Call when all of the design was read: marks what was not in it any more.
    pub fn finish(mut self) -> ImportReport {
        for (node, path) in &self.linked {
            let gone = !self.seen.contains(node);
            let Some(mut meta) = read_meta(path) else { continue };
            let Some(link) = meta.link.as_mut() else { continue };
            if link.gone != gone {
                link.gone = gone;
                if let Err(e) = write_meta(path, &meta) {
                    self.report.warnings.push(format!("{path}: {e}"));
                }
            }
            if gone && !node.starts_with(IMAGE) {
                let name = path.rsplit('/').next().unwrap_or(path);
                self.report.gone.push(name.to_string());
            }
        }
        self.report.gone.sort();
        std::mem::take(&mut self.report)
    }
}

impl Drop for ImportTarget {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temp);
    }
}

/// Every asset below `folder` that has a meta, sorted so that of two with the same link the last by name always wins.
pub(super) fn metas(folder: &str) -> Vec<(String, MetaFile)> {
    let mut found = vec![];
    let mut folders = vec![folder.to_string()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().is_ok_and(|x| x.is_dir()) {
                folders.push(path);
            } else if let Some(asset) = path.strip_suffix(".meta").filter(|x| Path::new(x).exists()) {
                found.extend(read_meta(asset).map(|meta| (asset.to_string(), meta)));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// Only for this user, as designs may be private.
fn temp_folder() -> Result<PathBuf, String> {
    // the clock alone gives two fetches that start together the same name
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |x| x.as_nanos());
    let folder = std::env::temp_dir().join(format!("curio-designs-{}-{nanos}-{count}", std::process::id()));
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(&folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?;
    Ok(folder)
}
