use crate::design::import_target::metas;
use crate::design::{DesignService, DesignSource, ImportReport, ImportTarget};
use crate::meta_file::write_meta;
use crate::{figma, penpot};

/// Brings the compositions of a design up to date. Blocks until done, so not for the UI thread.
/// Nothing is written before the design was read whole.
pub fn fetch(project: &str, source: &DesignSource, key: &str, progress: &dyn Fn(String)) -> Result<ImportReport, String> {
    source.check()?;
    let mut target = ImportTarget::open(project, source)?;
    match source.service() {
        DesignService::Figma => figma::import(source, key, &mut target, progress)?,
        DesignService::Penpot => penpot::import(source, key, &mut target, progress)?,
    }
    Ok(target.finish())
}

/// Turns what came from a design into ordinary files of the project.
pub fn unlink(project: &str, design: &str) -> Result<(), String> {
    for (path, mut meta) in metas(&format!("{}/assets", project.trim_end_matches('/'))) {
        if meta.link.take_if(|link| link.design == design).is_some() {
            write_meta(&path, &meta).map_err(|e| format!("{path}: {e}"))?;
        }
    }
    Ok(())
}
