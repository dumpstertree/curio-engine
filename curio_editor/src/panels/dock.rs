use crate::build::cargo_reader::strip_ansi;
use crate::dock_tab::DockTab;
use crate::icons::{self, Icon};
use crate::log_level::LogLevel;
use crate::log_line::LogLine;
use crate::pane::Pane;
use crate::panels::{profiler, widgets};
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, text::LayoutJob, FontId, RichText, TextFormat, Ui};

/// The console and profiler under the game. Clicking the open tab again leaves only this header.
pub fn show(ui: &mut Ui, state: &mut EditorState) {
    widgets::header(ui, state.focused == Pane::Dock, |ui| {
        let unread = if state.unread_logs > 0 { format!("Console ({} new)", state.unread_logs) } else { "Console".to_string() };
        if widgets::icon_toggle(ui, Icon::Terminal, &unread, state.dock == Some(DockTab::Console)).clicked() {
            state.toggle_dock(DockTab::Console);
        }
        if widgets::icon_toggle(ui, Icon::Bars, "Profiler", state.dock == Some(DockTab::Profiler)).clicked() {
            state.toggle_dock(DockTab::Profiler);
        }
        match state.dock {
            Some(DockTab::Console) => {
                widgets::title(ui, "Console");
                widgets::right(ui, |ui| {
                    if widgets::icon_button(ui, Icon::Bin, "Clear the console").clicked() {
                        state.clear_logs();
                    }
                });
            }
            Some(DockTab::Profiler) => {
                widgets::title(ui, "Profiler");
                widgets::right(ui, |ui| profiler::header_buttons(ui, state));
            }
            None if state.unread_logs > 0 => {
                ui.label(RichText::new(format!("{} new", state.unread_logs.min(500))).small());
            }
            None => {}
        }
    });

    match state.dock {
        Some(DockTab::Console) => widgets::body(ui, |ui| console(ui, state)),
        Some(DockTab::Profiler) => widgets::body(ui, |ui| profiler::show(ui, state)),
        None => {}
    }
}

fn console(ui: &mut Ui, state: &mut EditorState) {
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            if state.logs.is_empty() {
                widgets::note(ui, "No output yet", theme::TEXT_MUTED);
            }
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(9, 0))
                .show(ui, |ui| {
                    for (i, line) in state.logs.iter_mut().enumerate() {
                        entry(ui, i, line);
                    }
                });
        });
}

/// One message: its first line, and the rest under it once opened.
fn entry(ui: &mut Ui, index: usize, line: &mut LogLine) {
    const ARROW: f32 = 14.0;
    let color = match line.level {
        LogLevel::Error => theme::RED,
        LogLevel::Warn => theme::CREAM,
        LogLevel::Info => theme::TEXT_PRIMARY,
    };
    let format = |color| TextFormat::simple(FontId::monospace(12.0), color);
    let mut job = LayoutJob::default();
    job.append(&line.time, 0.0, format(theme::TEXT_MUTED));
    job.append(&strip_ansi(line.headline()), 8.0, format(color));
    let Some(rest) = line.rest() else {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(ARROW);
            ui.add(egui::Label::new(job).wrap());
        });
        return;
    };

    // the place is part of what is hidden, and the first thing to look for
    if let Some(place) = line.place().filter(|_| !line.open) {
        job.append(place, 8.0, format(theme::TEXT_MUTED));
    }
    let row = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(ARROW);
            ui.add(egui::Label::new(job).wrap().selectable(false));
        })
        .response;
    let row = ui.interact(row.rect, ui.id().with(("entry", index)), egui::Sense::click());
    let arrow = egui::Rect::from_center_size(egui::pos2(row.rect.left() + 5.0, row.rect.top() + 8.0), egui::Vec2::splat(9.0));
    let arrow_color = if row.hovered() { theme::ACCENT } else { theme::TEXT_SECONDARY };
    icons::paint(ui.painter(), arrow, if line.open { Icon::ChevronDown } else { Icon::ChevronRight }, arrow_color);
    if line.open {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(ARROW * 2.0);
            let text = RichText::new(strip_ansi(rest))
                .font(FontId::monospace(12.0))
                .color(theme::TEXT_SECONDARY);
            ui.add(egui::Label::new(text).wrap());
        });
    }
    if row.clicked() {
        line.open = !line.open;
    }
}
