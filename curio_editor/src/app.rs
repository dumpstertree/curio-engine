use crate::leave::Leave;
use crate::pane::Pane;
use crate::panels::{asset_tab, center_panel, design_window, dock, export_window, input_tab, inspector, left_panel, plugins_dialog, plugins_window, start_screen, status_bar, top_bar, unsaved_dialog, widgets};
use crate::state::{CompileStatus, EditorMode, EditorState, TopTab};
use crate::theme;
use curio_core::Project;
use eframe::egui::{self, Frame};
use std::path::PathBuf;

pub struct CurioEditorApp {
    state: EditorState,
    // the window title last set
    title: String,
}

impl CurioEditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, project: Option<PathBuf>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx);
        let mut state = EditorState::new(Project::default(), cc.wgpu_render_state.clone());
        state.ensure_runner_started();
        if let Some(path) = project {
            state.open_path(&path);
        }

        Self { state, title: String::new() }
    }
}

impl eframe::App for CurioEditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let state = &mut self.state;
        state.tick();
        state.tick_git(ctx);
        state.tick_designs(ctx);
        state.tick_plugins(ctx);
        state.plugin_views.end_frame();
        state.tick_export(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !state.files.unsaved().is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            state.leave = Some(Leave::Quit);
        }
        unsaved_dialog::show(ctx, state);
        plugins_dialog::show(ctx, state);
        if !state.start.shown {
            export_window::show(ctx, state);
            plugins_window::show(ctx, state);
        }

        // egui only repaints on input, so keep it going while something moves by itself
        let live = state.mode != EditorMode::Stopped || state.compile_status == CompileStatus::Compiling;
        if live {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }

        let title = if state.has_project() { format!("{} - Curio Editor", state.project.lock().name) } else { "Curio Editor".to_string() };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        if state.start.shown {
            egui::TopBottomPanel::top("start_bar")
                .frame(Frame::NONE.fill(theme::BG_SECONDARY))
                .exact_height(top_bar::HEIGHT)
                .show(ctx, |ui| start_screen::title_bar(ui, state));
            start_screen::show(ctx, state);
            return;
        }

        // inspectors are drawn before anything that changes what they show, so text typed in one is
        // kept by the same click that moves on; a click on a tab counts from the next frame
        let tab = state.active_tab;
        let bar = Frame::NONE.fill(theme::BG_SECONDARY);
        egui::TopBottomPanel::top("top_bar")
            .frame(bar)
            .exact_height(top_bar::HEIGHT)
            .show(ctx, |ui| top_bar::show(ui, state));
        egui::TopBottomPanel::bottom("status_bar")
            .frame(bar)
            .exact_height(status_bar::HEIGHT)
            .show(ctx, |ui| status_bar::show(ui, state));

        if tab != state.active_tab {
            ctx.request_repaint();
        }
        if tab != TopTab::Input {
            state.input.capturing = false;
        }
        match tab {
            TopTab::Play => {
                side_pane(ctx, state, Pane::Left, left_panel::show);
                side_pane(ctx, state, Pane::Right, inspector::show);
                dock_pane(ctx, state);
                center_pane(ctx, state, center_panel::show);
            }
            TopTab::Asset => {
                side_pane(ctx, state, Pane::Right, asset_tab::show_inspector_for_selected);
                side_pane(ctx, state, Pane::Left, asset_tab::show_tree);
                center_pane(ctx, state, asset_tab::show_viewport);
                design_window::show(ctx, state);
            }
            TopTab::Input => {
                side_pane(ctx, state, Pane::Right, input_tab::show_inspector);
                side_pane(ctx, state, Pane::Left, input_tab::show_schemes);
                center_pane(ctx, state, input_tab::show_actions);
            }
        }
    }
}

/// The left or right pane. Its width is capped to a share of the window, so a narrow one still leaves room for the middle.
fn side_pane(ctx: &egui::Context, state: &mut EditorState, pane: Pane, show: impl FnOnce(&mut egui::Ui, &mut EditorState)) {
    let window = ctx.screen_rect().width();
    // egui remembers a width per id: with its own, a narrow window does not shrink the panes for good
    let narrow = window < 900.0;
    let (panel, default_width, share) = if pane == Pane::Left {
        (egui::SidePanel::left(egui::Id::new(("left_pane", narrow))), 240.0, 0.26)
    } else {
        (egui::SidePanel::right(egui::Id::new(("right_pane", narrow))), 290.0, 0.3)
    };
    let max = (window * if narrow { share } else { 0.4 }).max(120.0);
    let response = panel
        .frame(Frame::NONE.fill(theme::BG_SECONDARY))
        .default_width(default_width)
        .width_range(120.0..=max)
        .resizable(true)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            show(ui, state);
        })
        .response;
    focus_on_press(ctx, state, pane, response.rect);
}

fn center_pane(ctx: &egui::Context, state: &mut EditorState, show: impl FnOnce(&mut egui::Ui, &mut EditorState)) {
    let response = egui::CentralPanel::default()
        .frame(Frame::NONE.fill(theme::BG_PRIMARY))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            show(ui, state);
        })
        .response;
    focus_on_press(ctx, state, Pane::Center, response.rect);
}

fn dock_pane(ctx: &egui::Context, state: &mut EditorState) {
    // separate ids, so closing the dock does not overwrite the height it was dragged to
    let window = ctx.screen_rect().height();
    let panel = if state.dock.is_some() {
        egui::TopBottomPanel::bottom("dock")
            .resizable(true)
            .default_height((window * 0.34).min(280.0))
            .height_range(widgets::HEADER_HEIGHT * 3.0..=window * 0.5)
    } else {
        egui::TopBottomPanel::bottom("dock_closed").exact_height(widgets::HEADER_HEIGHT)
    };
    let response = panel
        .frame(Frame::NONE.fill(theme::BG_SECONDARY))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            dock::show(ui, state);
        })
        .response;
    focus_on_press(ctx, state, Pane::Dock, response.rect);
}

/// Gives `pane` the accent header when a press lands in it, unless a menu or dialog above it took the press.
fn focus_on_press(ctx: &egui::Context, state: &mut EditorState, pane: Pane, rect: egui::Rect) {
    let pressed = ctx.input(|i| {
        i.pointer
            .any_pressed()
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    let Some(pos) = pressed.filter(|p| rect.contains(*p)) else { return };
    if ctx
        .layer_id_at(pos)
        .is_none_or(|layer| layer.order == egui::Order::Background)
    {
        state.focused = pane;
    }
}
