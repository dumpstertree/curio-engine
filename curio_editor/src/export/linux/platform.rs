use crate::export::linux::runtime::runtime;
use crate::export::linux::{write_app_image, AppDir};
use crate::export::{Exported, GameFiles, Platform};
use std::path::Path;

pub struct Linux;

impl Platform for Linux {
    fn id(&self) -> &'static str {
        "linux"
    }

    fn name(&self) -> &'static str {
        "Linux"
    }

    fn makes(&self) -> &'static str {
        "One AppImage"
    }

    fn blocker(&self) -> Option<String> {
        (!cfg!(target_os = "linux")).then(|| "Games for Linux can only be exported on Linux".to_string())
    }

    fn pack(&self, game: &GameFiles, work: &Path, out: &Path, step: &dyn Fn(&str) -> Result<(), String>) -> Result<Exported, String> {
        step("Collecting files")?;
        let app = AppDir::create(&work.join("AppDir"), game)?;
        step("Checking that it starts")?;
        game.check(&app.game, work)?;

        let runtime = runtime(work, step)?;
        step("Packing")?;
        // written elsewhere and then moved over the last export, which may be running
        let packed = work.join("packed");
        write_app_image(&app.folder, &runtime, &packed)?;
        step("Packing")?;
        let file = out.join(format!("{}.AppImage", game.file_name()));
        std::fs::rename(&packed, &file).map_err(|e| format!("{}: {e}", file.display()))?;

        let mut exported = Exported {
            bytes: std::fs::metadata(&file).map_or(0, |x| x.len()),
            file,
            ..Exported::default()
        };
        if let Some(glibc) = &app.needed.glibc {
            exported
                .notes
                .push(format!("Runs on Linux with glibc {glibc} or newer. To reach older systems, export on an older one."));
        }
        if !app.needed.keyboard {
            exported
                .warnings
                .push("Players on X11 need libxkbcommon-x11 installed. Install it here and export again to include it.".to_string());
        }
        Ok(exported)
    }
}
