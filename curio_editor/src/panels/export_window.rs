//! The Export window: what the game is called when it stands alone, and the file it became.

use crate::export::{ExportSettings, Exported, Job};
use crate::icons::Icon;
use crate::panels::widgets;
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use std::path::Path;

const WIDTH: f32 = 480.0;

pub fn show(ctx: &egui::Context, state: &mut EditorState) {
    if !state.export.window_open {
        return;
    }
    let mut close = false;
    let frame = egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO);
    egui::Window::new("Export")
        .title_bar(false)
        .resizable(false)
        .frame(frame)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .fixed_size(egui::vec2(WIDTH.min(ctx.screen_rect().width() - 24.0), 0.0))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            widgets::header(ui, true, |ui| {
                widgets::title(ui, "Export for Linux");
                widgets::right(ui, |ui| close = widgets::icon_button(ui, Icon::Cross, "Close").clicked());
            });
            ui.add_space(5.0);
            if cfg!(target_os = "linux") {
                contents(ui, state);
            } else {
                widgets::note(ui, "A game can only be exported on Linux for now.", theme::CREAM);
            }
            ui.add_space(8.0);
        });
    // an export goes on behind a closed window
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) && ctx.memory(|m| m.focused().is_none()) {
        state.export.window_open = false;
    }
}

fn contents(ui: &mut Ui, state: &mut EditorState) {
    let running = state.export.is_running();
    ui.add_enabled_ui(!running, |ui| form(ui, state));
    ui.add_space(6.0);
    if running {
        progress(ui, state);
        return;
    }
    let settings = state.export.typed();
    let problem = settings.problem(Path::new(&state.project_path));
    match &problem {
        Some(problem) => widgets::note(ui, problem, theme::CREAM),
        None => widgets::note(ui, &format!("Makes one file that plays without the editor, in {}/", Job::FOLDER), theme::TEXT_MUTED),
    }
    ui.add_space(4.0);
    widgets::row(ui, |ui| {
        let button = egui::Button::new(RichText::new("Export").color(theme::ACCENT));
        if ui
            .add_enabled(problem.is_none() && state.export.error.is_none(), button)
            .clicked()
        {
            state.start_export();
        }
    });
    if let Some(error) = &state.export.error {
        widgets::note(ui, error, theme::RED);
    }
    match &state.export.result {
        Some(Ok(exported)) => done(ui, exported),
        Some(Err(e)) => widgets::note(ui, e, theme::RED),
        None => {}
    }
}

fn form(ui: &mut Ui, state: &mut EditorState) {
    let export = &mut state.export;
    let ExportSettings { title, version, icon, width, height, .. } = &mut export.settings;
    line(ui, "title", title, "");
    line(ui, "version", version, "0.1.0");
    widgets::field(ui, "window", theme::TEXT_SECONDARY, |ui| {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::DragValue::new(width).range(64..=16384));
            ui.label(RichText::new("x").color(theme::TEXT_MUTED));
            ui.add(egui::DragValue::new(height).range(64..=16384));
        });
    });
    line(ui, "icon", icon, "assets/icon.png");
    line(ui, "leave out", &mut export.leave_out, "Folders in assets, with commas");
}

fn line(ui: &mut Ui, name: &str, value: &mut String, hint: &str) {
    widgets::field(ui, name, theme::TEXT_SECONDARY, |ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(RichText::new(hint).color(theme::TEXT_MUTED.gamma_multiply(0.7)))
                .margin(egui::Margin::symmetric(4, 1))
                .desired_width(ui.available_width() - 8.0),
        );
    });
}

fn progress(ui: &mut Ui, state: &EditorState) {
    let export = &state.export;
    let text = if export.is_cancelling() { "Stopping" } else { export.step.as_str() };
    widgets::row(ui, |ui| {
        widgets::right(ui, |ui| {
            if ui
                .add_enabled(!export.is_cancelling(), egui::Button::new("Cancel"))
                .clicked()
            {
                export.cancel();
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::row_label(ui, text, theme::ACCENT));
        });
    });
    widgets::row(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
        // only the builds can say how far they are
        let Some(fraction) = export.progress.fraction() else { return };
        ui.painter().rect_filled(rect, 0.0, theme::LINE);
        let mut filled = rect;
        filled.set_width(rect.width() * fraction);
        ui.painter().rect_filled(filled, 0.0, theme::ACCENT);
    });
    widgets::row(ui, |ui| widgets::row_label(ui, &export.progress.detail, theme::TEXT_MUTED));
}

fn done(ui: &mut Ui, exported: &Exported) {
    let name = exported
        .file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    widgets::note(ui, &format!("{name}, {:.0} MB", exported.bytes as f64 / 1_000_000.0), theme::GREEN);
    if let Some(glibc) = &exported.glibc {
        widgets::note(ui, &format!("Runs on Linux with glibc {glibc} or newer. To reach older systems, export on an older one."), theme::TEXT_MUTED);
    }
    if !exported.keyboard {
        widgets::note(ui, "Players on X11 need libxkbcommon-x11 installed. Install it here and export again to include it.", theme::CREAM);
    }
    widgets::row(ui, |ui| {
        if ui.button("Show in folder").clicked() {
            if let Some(folder) = exported.file.parent() {
                // reaped on a thread, so it does not stay behind as a zombie
                let folder = folder.to_path_buf();
                std::thread::spawn(move || {
                    std::process::Command::new("xdg-open")
                        .arg(folder)
                        .status()
                        .ok()
                });
            }
        }
    });
}
