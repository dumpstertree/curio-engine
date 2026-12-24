//! The Export window: the platforms, what the game is called when it stands alone, and the file it became.

use crate::export::{platforms, ExportSettings, Exported, Job};
use crate::icons::Icon;
use crate::panels::widgets;
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, RichText, Ui};
use std::path::Path;

const WIDTH: f32 = 600.0;
const LIST_WIDTH: f32 = 130.0;
const HEIGHT: f32 = 325.0;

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
                widgets::title(ui, "Export");
                widgets::right(ui, |ui| close = widgets::icon_button(ui, Icon::Cross, "Close").clicked());
            });
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), egui::Sense::hover());
            let (list, detail) = rect.split_left_right_at_x(rect.left() + LIST_WIDTH);
            ui.painter()
                .vline(list.right(), rect.y_range(), egui::Stroke::new(1.0_f32, theme::LINE));
            ui.scope_builder(egui::UiBuilder::new().max_rect(list.shrink2(egui::vec2(0.0, 5.0))), |ui| platform_list(ui, state));
            ui.scope_builder(egui::UiBuilder::new().max_rect(detail.shrink2(egui::vec2(0.0, 5.0))), |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| contents(ui, state));
            });
        });
    // an export goes on behind a closed window
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) && ctx.memory(|m| m.focused().is_none()) {
        state.export.window_open = false;
    }
}

fn platform_list(ui: &mut Ui, state: &mut EditorState) {
    let shown = state.export.platform().id();
    let running = state.export.is_running();
    for platform in platforms() {
        let on = platform.id() == shown;
        let color = match platform.blocker() {
            _ if on => theme::ACCENT,
            None => theme::TEXT_PRIMARY,
            Some(_) => theme::TEXT_MUTED,
        };
        let (row, _) = widgets::tree_row(ui, platform.id(), 0, on, None, |ui| widgets::row_label(ui, platform.name(), color));
        // the rest of the window is about the one being exported until that ends
        if row.clicked() && !running && !on {
            state.export.pick(platform.id());
        }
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
    let platform = state.export.platform();
    let problem = platform
        .blocker()
        .or_else(|| state.export.typed().problem(Path::new(&state.project_path)));
    match &problem {
        Some(problem) => widgets::note(ui, problem, theme::CREAM),
        None => widgets::note(ui, &format!("{} that plays without the editor, in {}/{}/", platform.makes(), Job::FOLDER, platform.id()), theme::TEXT_MUTED),
    }
    if let Some(error) = &state.export.error {
        widgets::note(ui, error, theme::RED);
    }
    ui.add_space(4.0);
    widgets::row(ui, |ui| {
        let button = egui::Button::new(RichText::new(format!("Export for {}", platform.name())).color(theme::ACCENT));
        if ui
            .add_enabled(problem.is_none() && state.export.error.is_none(), button)
            .clicked()
        {
            state.start_export();
        }
        if let Some(Ok(exported)) = &state.export.result {
            if ui.button("Show in folder").clicked() {
                show_in_folder(&exported.file);
            }
        }
    });
    ui.add_space(4.0);
    outcome(ui, state);
}

/// How the last export went in one row, which opens to show the rest.
fn outcome(ui: &mut Ui, state: &mut EditorState) {
    let export = &mut state.export;
    let Some(result) = &export.result else { return };
    let (text, color) = match result {
        Ok(exported) => match exported.warnings.len() {
            0 => ("Exported".to_string(), theme::GREEN),
            1 => ("Exported, with 1 warning".to_string(), theme::GREEN),
            n => (format!("Exported, with {n} warnings"), theme::GREEN),
        },
        Err(_) => ("Not exported".to_string(), theme::RED),
    };
    let (row, arrow) = widgets::tree_row(ui, "outcome", 0, false, Some(export.details_open), |ui| widgets::row_label(ui, &text, color));
    if arrow || row.clicked() {
        export.details_open = !export.details_open;
    }
    if !export.details_open {
        return;
    }
    match result {
        Ok(exported) => details(ui, exported),
        Err(e) => widgets::note(ui, e, theme::RED),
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

fn details(ui: &mut Ui, exported: &Exported) {
    let name = exported
        .file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    widgets::note(ui, &format!("{name}, {:.0} MB", exported.bytes as f64 / 1_000_000.0), theme::TEXT_PRIMARY);
    for note in &exported.notes {
        widgets::note(ui, note, theme::TEXT_MUTED);
    }
    for warning in &exported.warnings {
        widgets::note(ui, warning, theme::CREAM);
    }
}

fn show_in_folder(file: &Path) {
    let Some(folder) = file.parent().map(Path::to_path_buf) else { return };
    let opener = match std::env::consts::OS {
        "windows" => "explorer",
        "macos" => "open",
        _ => "xdg-open",
    };
    // reaped on a thread, so it does not stay behind as a zombie
    std::thread::spawn(move || std::process::Command::new(opener).arg(folder).status().ok());
}
