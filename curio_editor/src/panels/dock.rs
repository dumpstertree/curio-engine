use crate::dock_tab::DockTab;
use crate::icons::Icon;
use crate::pane::Pane;
use crate::panels::{profiler, widgets};
use crate::state::{EditorState, LogLevel};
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

fn console(ui: &mut Ui, state: &EditorState) {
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
                    for line in &state.logs {
                        let color = match line.level {
                            LogLevel::Error => theme::RED,
                            LogLevel::Warn => theme::CREAM,
                            LogLevel::Info => theme::TEXT_PRIMARY,
                        };
                        let format = |color| TextFormat::simple(FontId::monospace(12.0), color);
                        let mut job = LayoutJob::default();
                        job.append(&line.time, 0.0, format(theme::TEXT_MUTED));
                        job.append(&strip_ansi(&line.message), 8.0, format(color));
                        ui.add(egui::Label::new(job).wrap());
                    }
                });
        });
}

/// Drops the colour codes (`ESC[...m`) the `colored` crate writes.
fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.by_ref().find(|c| *c == 'm');
        } else {
            out.push(c);
        }
    }
    out
}
