//! The Plugins window: every plugin there is, to switch on and off.

use crate::icons::Icon;
use crate::panels::widgets;
use crate::plugins::{PluginEntry, PluginState};
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, Ui};

const WIDTH: f32 = 520.0;
const HEIGHT: f32 = 300.0;

pub fn show(ctx: &egui::Context, state: &mut EditorState) {
    if !state.plugins.window_open {
        return;
    }
    let (mut close, mut reload, mut switch) = (false, false, None);
    let frame = egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO);
    egui::Window::new("Plugins")
        .title_bar(false)
        .resizable(false)
        .frame(frame)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .fixed_size(egui::vec2(WIDTH.min(ctx.screen_rect().width() - 24.0), 0.0))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            widgets::header(ui, true, |ui| {
                widgets::title(ui, "Plugins");
                widgets::right(ui, |ui| {
                    close = widgets::icon_button(ui, Icon::Cross, "Close").clicked();
                    reload = ui
                        .add_enabled_ui(!state.plugins.is_building(), |ui| widgets::icon_button(ui, Icon::Reload, "Build all plugins again").clicked())
                        .inner;
                });
            });
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), egui::Sense::hover());
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| switch = list(ui, state));
            });
        });
    if let Some((index, on)) = switch {
        state.plugins.set_on(index, on);
    }
    if reload {
        state.plugins.reload();
    }
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) && ctx.memory(|m| m.focused().is_none()) {
        state.plugins.window_open = false;
    }
}

/// Returns the plugin that was switched, and whether it is to be on.
fn list(ui: &mut Ui, state: &EditorState) -> Option<(usize, bool)> {
    ui.add_space(5.0);
    let mut switch = None;
    let allowed = !state.plugins.needs_permission();
    for (of_project, title, none) in [(false, "Engine", "The engine this editor was built from has none"), (true, "This project", "It has none. A project lists its own in its .proj file, under editor_plugins")] {
        widgets::section(ui, None, title, !of_project, |_| {});
        if let Some(error) = state.plugins.list_error.as_ref().filter(|_| of_project) {
            widgets::note(ui, error, theme::RED);
        }
        let plugins = state.plugins.plugins.iter().enumerate();
        let mut any = false;
        for (index, plugin) in plugins.filter(|(_, x)| x.of_project == of_project) {
            any = true;
            if row(ui, plugin, allowed) {
                switch = Some((index, !plugin.is_on()));
            }
        }
        if !any {
            widgets::note(ui, none, theme::TEXT_MUTED);
        }
    }
    switch
}

/// True when it was clicked.
fn row(ui: &mut Ui, plugin: &PluginEntry, allowed: bool) -> bool {
    let (state, color) = match &plugin.state {
        PluginState::Off => ("off", theme::TEXT_MUTED),
        PluginState::Waiting if plugin.of_project && !allowed => ("not allowed yet", theme::CREAM),
        PluginState::Waiting => ("waiting", theme::TEXT_MUTED),
        PluginState::Building => ("building", theme::CREAM),
        PluginState::Loaded => ("on", theme::GREEN),
        PluginState::Failed(_) => ("failed", theme::RED),
    };
    let mut clicked = false;
    let (row, _) = widgets::tree_row(ui, plugin.key(), 0, false, None, |ui| {
        let mut on = plugin.is_on();
        clicked = ui.checkbox(&mut on, "").changed();
        widgets::right(ui, |ui| {
            widgets::row_label(ui, state, color);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                widgets::row_label(ui, &plugin.title, if on { theme::TEXT_PRIMARY } else { theme::TEXT_MUTED });
            });
        });
    });
    if !plugin.description.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(38.0);
            widgets::note(ui, &plugin.description, theme::TEXT_MUTED);
        });
    }
    if let PluginState::Failed(error) = &plugin.state {
        widgets::note(ui, error, theme::RED);
    }
    clicked || row.clicked()
}
