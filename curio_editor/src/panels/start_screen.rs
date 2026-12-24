use crate::icons::Icon;
use crate::leave::Leave;
use crate::new_project::{expand_home, NewProject};
use crate::panels::{center_panel, top_bar, widgets};
use crate::recent_projects::RecentProjects;
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, RichText, Stroke, Ui};
use std::path::PathBuf;

const WIDTH: f32 = 620.0;
const HEIGHT: f32 = 420.0;
const NEW_HEIGHT: f32 = 270.0;

/// What a click on the start screen asks for, done once nothing borrows its state.
enum Action {
    Open(PathBuf),
    Create(NewProject),
    Forget(String),
    ShowNew,
    ShowOpen,
    Close,
}

pub fn show(ctx: &egui::Context, state: &mut EditorState) {
    if state.start.is_browsing() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    let mut action = None;
    if let Some(path) = state.start.poll_dialog() {
        match &mut state.start.new_project {
            Some(new) => new.location = path,
            None => action = Some(Action::Open(PathBuf::from(path))),
        }
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme::BG_PRIMARY))
        .show(ctx, |ui| {
            let screen = ui.max_rect();
            center_panel::backdrop(ui, state, screen);
            let height = if state.start.new_project.is_some() { NEW_HEIGHT } else { HEIGHT };
            let size = egui::vec2(WIDTH, height).min(screen.size() - egui::vec2(24.0, 24.0));
            let rect = egui::Rect::from_center_size(screen.center(), size);
            ui.painter()
                .rect(rect, 2.0, theme::BG_SECONDARY, Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Outside);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            ui.set_clip_rect(rect);
            ui.spacing_mut().item_spacing.y = 0.0;
            let clicked = if state.start.new_project.is_some() { new_form(&mut ui, state) } else { open_form(&mut ui, state) };
            action = action.take().or(clicked);
        });

    match action {
        Some(Action::Open(path)) => state.leave(ctx, Leave::Open(path)),
        Some(Action::Create(new)) => match new.create() {
            Ok(folder) => state.leave(ctx, Leave::Open(folder)),
            Err(e) => state.start.error = Some(e),
        },
        Some(Action::Forget(folder)) => state.start.recent.remove(&folder),
        Some(Action::ShowNew) => state.start.show_new(),
        Some(Action::ShowOpen) => state.start.show_open(),
        Some(Action::Close) => state.start.shown = false,
        None => {}
    }
}

/// The File menu's project entries.
pub fn menu(ui: &mut Ui, state: &mut EditorState) {
    if ui.button("New project").clicked() {
        state.start.show_new();
        ui.close_menu();
    }
    if ui.button("Open project").clicked() {
        state.start.show_open();
        ui.close_menu();
    }
    let others: Vec<(String, String)> = state
        .start
        .recent
        .projects
        .iter()
        .filter(|(_, folder)| *folder != state.project_path && RecentProjects::exists(folder))
        .cloned()
        .collect();
    ui.add_enabled_ui(!others.is_empty(), |ui| {
        ui.menu_button("Open recent", |ui| {
            for (name, folder) in others {
                if ui.button(name).on_hover_text(&folder).clicked() {
                    state.leave(ui.ctx(), Leave::Open(PathBuf::from(folder)));
                    ui.close_menu();
                }
            }
        });
    });
    if !state.plugins.folders.is_empty()
        && ui
            .add_enabled(!state.plugins.is_building(), egui::Button::new("Reload plugins"))
            .on_hover_text("Builds the project's editor plugins again")
            .clicked()
    {
        state.plugins.reload();
        ui.close_menu();
    }
    if ui
        .add_enabled(state.has_project(), egui::Button::new("Export game"))
        .on_hover_text("Makes one file of the game that plays without the editor")
        .clicked()
    {
        let project = state.project.lock().clone();
        state.start.shown = false;
        state.export.open(&project);
        ui.close_menu();
    }
    if ui
        .add_enabled(state.has_project(), egui::Button::new("Close project"))
        .clicked()
    {
        state.leave(ui.ctx(), Leave::Close);
        ui.close_menu();
    }
}

fn heading(ui: &mut Ui, state: &EditorState, text: &str) -> Option<Action> {
    let mut action = None;
    widgets::header(ui, true, |ui| {
        widgets::title(ui, text);
        widgets::right(ui, |ui| {
            if state.has_project() && widgets::icon_button(ui, Icon::Cross, "Back to the open project").clicked() {
                action = Some(Action::Close);
            }
        });
    });
    ui.add_space(8.0);
    action
}

fn open_form(ui: &mut Ui, state: &mut EditorState) -> Option<Action> {
    let mut action = heading(ui, state, "Open a project");
    let start = &mut state.start;
    let focus = std::mem::take(&mut start.focus);
    let browsing = start.is_browsing();
    let mut browse = false;
    widgets::row(ui, |ui| {
        widgets::right(ui, |ui| {
            let typed = !start.path.trim().is_empty();
            let mut open = ui.add_enabled(typed, egui::Button::new("Open")).clicked();
            browse = ui
                .add_enabled_ui(!browsing, |ui| widgets::small_icon_button(ui, Icon::Folder, "Browse for a .proj file or a game's Cargo.toml").clicked())
                .inner;
            let field = ui.add(
                egui::TextEdit::singleline(&mut start.path)
                    .hint_text(RichText::new("Folder or .proj file").color(theme::TEXT_MUTED.gamma_multiply(0.7)))
                    .desired_width(ui.available_width() - 8.0),
            );
            if focus {
                field.request_focus();
            }
            open |= typed && field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if open {
                action = Some(Action::Open(expand_home(start.path.trim())));
            }
        });
    });
    if browse {
        start.browse();
    }
    if let Some(error) = &start.error {
        widgets::note(ui, error, theme::RED);
    }

    widgets::section(ui, None, "Recent", false, |_| {});
    // room for the button under the list
    let list = egui::vec2(ui.available_width(), (ui.available_height() - 38.0).max(40.0));
    ui.allocate_ui(list, |ui| {
        ui.set_min_size(list);
        if start.recent.projects.is_empty() {
            widgets::note(ui, "Projects you open are listed here", theme::TEXT_MUTED);
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (name, folder) in &start.recent.projects {
                    action = action
                        .take()
                        .or(recent_row(ui, name, folder, *folder == state.project_path));
                }
            });
    });
    widgets::rule(ui);
    ui.add_space(7.0);
    widgets::row(ui, |ui| {
        if ui.button("+ New project").clicked() {
            action = Some(Action::ShowNew);
        }
    });
    action
}

fn recent_row(ui: &mut Ui, name: &str, folder: &str, is_open: bool) -> Option<Action> {
    let exists = RecentProjects::exists(folder);
    let (row, _) = widgets::tree_row(ui, ("recent", folder), 0, is_open, None, |ui| {
        let color = match (is_open, exists) {
            (true, _) => theme::ACCENT,
            (_, true) => theme::TEXT_PRIMARY,
            (_, false) => theme::TEXT_MUTED,
        };
        widgets::icon(ui, Icon::Cube, color);
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width() * 0.36, widgets::ROW_HEIGHT), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(ui.available_width());
            widgets::row_label(ui, name, color);
        });
        let home = std::env::home_dir().map(|x| x.to_string_lossy().to_string());
        let short = match home.and_then(|home| folder.strip_prefix(&home)) {
            Some(rest) if rest.starts_with('/') => format!("~{rest}"),
            _ => folder.to_string(),
        };
        let place = if exists { short } else { format!("missing: {short}") };
        widgets::row_label(ui, &place, theme::TEXT_MUTED);
    });
    let row = row.on_hover_text(folder);
    let mut action = None;
    if row.contains_pointer() {
        widgets::row_actions(ui, row.rect, is_open, 1, |ui| {
            if widgets::small_icon_button(ui, Icon::Cross, "Remove from this list").clicked() {
                action = Some(Action::Forget(folder.to_string()));
            }
        });
    }
    if action.is_none() && row.clicked() && exists {
        action = Some(if is_open { Action::Close } else { Action::Open(PathBuf::from(folder)) });
    }
    action
}

fn new_form(ui: &mut Ui, state: &mut EditorState) -> Option<Action> {
    let mut action = heading(ui, state, "New project");
    let start = &mut state.start;
    let focus = std::mem::take(&mut start.focus);
    let browsing = start.is_browsing();
    let mut browse = false;
    let mut submitted = false;
    let new = start.new_project.as_mut()?;
    widgets::field(ui, "name", theme::TEXT_SECONDARY, |ui| {
        let field = ui.add(egui::TextEdit::singleline(&mut new.name).desired_width(ui.available_width() - 8.0));
        if focus {
            field.request_focus();
        }
        submitted |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    });
    ui.add_space(3.0);
    widgets::field(ui, "location", theme::TEXT_SECONDARY, |ui| {
        browse = ui
            .add_enabled_ui(!browsing, |ui| widgets::small_icon_button(ui, Icon::Folder, "Browse for a folder to put it in").clicked())
            .inner;
        ui.add(egui::TextEdit::singleline(&mut new.location).desired_width(ui.available_width() - 8.0));
    });
    ui.add_space(6.0);

    let problem = new.problem();
    match &problem {
        // nothing is wrong yet before anything is typed
        Some(_) if new.name.is_empty() => widgets::note(ui, "A folder with this name is made in the location.", theme::TEXT_MUTED),
        Some(problem) => widgets::note(ui, problem, theme::CREAM),
        None => widgets::note(ui, &format!("Creates {}", new.folder().display()), theme::TEXT_MUTED),
    }
    widgets::note(ui, "It starts as a small scene you can walk around with WASD, ready to play. The first build takes a few minutes.", theme::TEXT_MUTED);
    ui.add_space(8.0);
    widgets::row(ui, |ui| {
        let create = egui::Button::new(RichText::new("Create").color(theme::ACCENT));
        submitted |= ui.add_enabled(problem.is_none(), create).clicked();
        if ui.button("Cancel").clicked() {
            action = Some(Action::ShowOpen);
        }
    });
    if submitted && problem.is_none() {
        action = Some(Action::Create(new.clone()));
    }
    if browse {
        start.browse();
    }
    if let Some(error) = &start.error {
        ui.add_space(6.0);
        widgets::note(ui, error, theme::RED);
    }
    action
}

/// The strip above the start screen: only the menu, since the tabs belong to a project.
pub fn title_bar(ui: &mut Ui, state: &mut EditorState) {
    top_bar::strip(ui, |ui| {
        top_bar::file_menu(ui, state);
        ui.label("Curio Editor");
    });
}
