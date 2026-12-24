use crate::icons::{self, Icon};
use crate::panels::widgets;
use crate::state::{CompileStatus, EditorMode, EditorState, TopTab};
use crate::theme;
use curio_core::ObjectState;
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, TextStyle, Ui, UiBuilder};

pub const HEIGHT: f32 = 26.0;

fn count_objects(objects: &[ObjectState]) -> usize {
    objects.iter().map(|o| 1 + count_objects(&o.children)).sum()
}

pub fn show(ui: &mut Ui, state: &EditorState) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), Sense::hover());
    let mut ui = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let ui = &mut ui;
    ui.set_clip_rect(rect);
    theme::tint(ui, theme::BG_SECONDARY, theme::ACCENT);

    let building = match state.build_progress().0.fraction() {
        Some(fraction) => format!("Building {:.0}%", fraction * 100.0),
        None => "Building".to_string(),
    };
    let (icon, text, fill) = match (state.compile_status, state.mode) {
        (_, EditorMode::Stopped) if state.export.is_running() => (Icon::Reload, "Exporting", theme::CREAM),
        (CompileStatus::Compiling, _) => (Icon::Reload, building.as_str(), theme::CREAM),
        (CompileStatus::Error, _) => (Icon::Warning, "Build failed", theme::RED),
        (_, EditorMode::Playing) => (Icon::Play, "Playing", theme::ACCENT),
        (_, EditorMode::Paused) => (Icon::Pause, "Paused", theme::ACCENT),
        (_, EditorMode::Stopped) => (Icon::Stop, "Stopped", theme::ACCENT),
    };
    mode_block(ui, icon, text, fill);

    if let Some((text, color)) = state.current_notice() {
        widgets::row_label(ui, text, color);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
        project_name(ui, state);
        return;
    }
    match state.active_tab {
        TopTab::Asset => {
            if let Some(path) = &state.asset.selected_path {
                let root = format!("{}/", state.project_path.trim_end_matches('/'));
                widgets::row_label(ui, path.strip_prefix(&root).unwrap_or(path), theme::ACCENT);
            }
        }
        TopTab::Input => {
            let scheme = state.input.current().map(|s| s.name.as_str());
            let player = state
                .input
                .player
                .map(|p| state.input.schemes.players[p].name.as_str());
            let picked: Vec<&str> = scheme.into_iter().chain(player).collect();
            widgets::row_label(ui, &picked.join(" / "), theme::ACCENT);
        }
        TopTab::Play => play_facts(ui, state),
    }
    project_name(ui, state);
}

fn project_name(ui: &mut Ui, state: &EditorState) {
    widgets::right(ui, |ui| {
        ui.add_space(4.0);
        widgets::row_label(ui, &state.project.lock().name, theme::TEXT_MUTED);
    });
}

fn mode_block(ui: &mut Ui, icon: Icon, text: &str, fill: Color32) {
    let galley = egui::WidgetText::from(RichText::new(text)).into_galley(ui, None, f32::INFINITY, TextStyle::Button);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(galley.size().x + 40.0, HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, fill);
    let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 17.0, rect.center().y), egui::Vec2::splat(13.0));
    icons::paint(ui.painter(), icon_rect, icon, theme::BG_PRIMARY);
    ui.painter()
        .galley_with_override_text_color(egui::pos2(rect.left() + 29.0, rect.center().y - galley.size().y / 2.0), galley, theme::BG_PRIMARY);
}

fn play_facts(ui: &mut Ui, state: &EditorState) {
    let mut first = true;
    let mut gap = |ui: &mut Ui| {
        if !first {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(5.0, 12.0), Sense::hover());
            ui.painter()
                .vline(rect.center().x, rect.y_range(), Stroke::new(1.0_f32, theme::LINE));
        }
        first = false;
    };

    if state.mode == EditorMode::Playing && state.stats.fps > 0.0 {
        let mut facts = vec![(format!("{:.0}", state.stats.fps), "fps"), (format!("{:.1}", state.stats.cpu_ms), "ms cpu")];
        if let Some(gpu_ms) = state.stats.gpu_ms {
            facts.push((format!("{gpu_ms:.1}"), "ms gpu"));
        }
        facts.push((state.stats.draws.to_string(), "draws"));
        for (value, unit) in facts {
            gap(ui);
            ui.label(value);
            ui.label(RichText::new(unit).color(theme::TEXT_MUTED));
        }
    }

    if let Some(tab_groups) = &state.tab_group_state {
        let objects: usize = tab_groups
            .id_for_tabs
            .values()
            .flatten()
            .map(|tab| count_objects(&tab.objects))
            .sum();
        for (icon, count, noun) in [(Icon::Cube, objects, "objects"), (Icon::User, tab_groups.id_for_tabs.len(), "instances")] {
            gap(ui);
            ui.scope(|ui| {
                widgets::icon(ui, icon, theme::ACCENT);
                ui.label(count.to_string());
            })
            .response
            .on_hover_text(format!("{count} {noun}"));
        }
    }
}
