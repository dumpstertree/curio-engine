use crate::git::{GitBranch, GitJob, GitTone};
use crate::icons::{self, Icon};
use crate::panels::widgets;
use crate::state::EditorState;
use crate::theme;
use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Ui};

const WIDTH: f32 = 310.0;
const LIST_HEIGHT: f32 = 240.0;

/// The current branch at the right end of the top bar, with what waits to be pulled. Clicking it opens the menu.
pub fn show(ui: &mut Ui, state: &mut EditorState) {
    if !state.git.has_repo() {
        return;
    }
    let status = state.git.status.clone().unwrap_or_default();
    let refused = state
        .git
        .message
        .as_ref()
        .is_some_and(|m| m.tone != GitTone::Info);
    let color = if refused { theme::CREAM } else { theme::ACCENT };
    let icon = match state.git.job() {
        Some(GitJob::Refresh) | None if refused => Icon::Warning,
        Some(GitJob::Refresh) | None => Icon::Branch,
        Some(_) => Icon::Reload,
    };

    let font = egui::TextStyle::Button.resolve(ui.style());
    let text = |ui: &Ui, text: String, color| ui.painter().layout_no_wrap(text, font.clone(), color);
    let name = text(ui, shortened(&status.branch, 28), color);
    let counts: Vec<_> = [(Icon::ArrowDown, status.behind), (Icon::ArrowUp, status.ahead)]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(icon, n)| (icon, text(ui, n.to_string(), theme::CREAM)))
        .collect();
    let width = 24.0 + name.size().x + counts.iter().map(|(_, n)| 18.0 + n.size().x).sum::<f32>() + 26.0;

    let button = egui::Button::new("").min_size(egui::vec2(width, 24.0));
    // egui does not say whether the menu is open, so its contents do
    let mut open = false;
    let menu = egui::menu::menu_custom_button(ui, button, |ui| {
        open = true;
        // a menu lays its contents out justified, which would stretch wrapped text
        ui.vertical(|ui| contents(ui, state));
    });
    let rect = menu.response.rect;
    let mut x = rect.left() + 7.0;
    let square = |x: f32, side: f32| Rect::from_center_size(egui::pos2(x + side / 2.0, rect.center().y), egui::Vec2::splat(side));
    icons::paint(ui.painter(), square(x, 14.0), icon, color);
    x += 20.0;
    let mut write = |x: &mut f32, galley: std::sync::Arc<egui::Galley>| {
        let size = galley.size();
        ui.painter()
            .galley(egui::pos2(*x, rect.center().y - size.y / 2.0), galley, color);
        *x += size.x;
    };
    write(&mut x, name);
    for (icon, count) in counts {
        icons::paint(ui.painter(), square(x + 5.0, 11.0), icon, theme::CREAM);
        x += 18.0;
        write(&mut x, count);
    }
    icons::paint(ui.painter(), square(rect.right() - 16.0, 9.0), Icon::ChevronDown, color);

    if open && !state.git.menu_open {
        state.git.start(GitJob::Refresh);
    }
    state.git.menu_open = open;
    if !open {
        menu.response
            .on_hover_text(format!("Git branch: {}", status.branch));
    }
}

fn contents(ui: &mut Ui, state: &mut EditorState) {
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing.y = 0.0;
    let status = state.git.status.clone().unwrap_or_default();
    // a look at the repository is over in a moment: greying everything out for it would flicker
    let busy = state.git.job().is_some_and(|job| *job != GitJob::Refresh);
    let stopped = state.can_change_files();

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let size = egui::vec2((WIDTH - 4.0) / 2.0, 24.0);
        if wide_button(ui, Icon::Reload, "Fetch", size, !busy, false) {
            state.git.start(GitJob::Fetch);
        }
        let label = if status.behind > 0 { format!("Pull {}", status.behind) } else { "Pull".to_string() };
        let ready = !busy && stopped && status.upstream.is_some();
        if wide_button(ui, Icon::Pull, &label, size, ready, status.behind > 0 && status.ahead == 0) {
            state.git.start(GitJob::Pull);
        }
    });
    ui.add_space(5.0);

    let (text, color) = summary(state);
    note(ui, &text, color);
    if let Some(message) = state.git.message.as_ref().filter(|_| !busy) {
        for file in message.files.iter().take(6) {
            note(ui, file, theme::TEXT_PRIMARY);
        }
        if message.files.len() > 6 {
            note(ui, &format!("and {} more", message.files.len() - 6), theme::TEXT_MUTED);
        }
    }
    if !stopped {
        note(ui, "Stop the game to pull or switch branch.", theme::CREAM);
    }
    ui.add_space(5.0);
    widgets::rule(ui);

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        widgets::icon(ui, Icon::Search, theme::TEXT_MUTED);
        ui.add(
            egui::TextEdit::singleline(&mut state.git.filter)
                .frame(false)
                .hint_text(RichText::new(format!("Filter {} branches", status.branches.len())).color(theme::TEXT_MUTED))
                .desired_width(ui.available_width()),
        );
    });
    ui.add_space(4.0);
    let filter = state.git.filter.trim().to_lowercase();
    let is_current = |b: &GitBranch| !status.detached && b.remote.is_none() && b.name == status.branch;
    let mut shown: Vec<&GitBranch> = status
        .branches
        .iter()
        .filter(|b| b.name.to_lowercase().contains(&filter))
        .collect();
    shown.sort_by_key(|b| !is_current(b));
    let mut picked = None;
    egui::ScrollArea::vertical()
        .max_height(LIST_HEIGHT)
        // egui would keep the list to the height the menu had before a message made it taller
        .min_scrolled_height((shown.len() as f32 * widgets::ROW_HEIGHT).min(LIST_HEIGHT))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for branch in shown {
                let current = is_current(branch);
                if branch_row(ui, branch, current, !busy && stopped) && !current {
                    picked = Some(branch.clone());
                }
            }
        });
    if let Some(branch) = picked {
        state.git.start(GitJob::Switch(branch));
    }
}

/// The line under the buttons: what is going on, else how the last job ended, else where the branch stands.
fn summary(state: &EditorState) -> (String, Color32) {
    let git = &state.git;
    match git.job() {
        Some(GitJob::Fetch) => return ("Fetching...".to_string(), theme::TEXT_MUTED),
        Some(GitJob::Pull) => return ("Pulling...".to_string(), theme::TEXT_MUTED),
        Some(GitJob::Switch(branch)) => return (format!("Switching to {}...", branch.name), theme::TEXT_MUTED),
        Some(GitJob::Refresh) | None => {}
    }
    if let Some(message) = &git.message {
        let color = match message.tone {
            GitTone::Info => theme::TEXT_MUTED,
            GitTone::Attention => theme::CREAM,
            GitTone::Error => theme::RED,
        };
        return (message.text.clone(), color);
    }
    let Some(status) = &git.status else { return ("Looking at the repository...".to_string(), theme::TEXT_MUTED) };
    let fetched = match git.fetched_at.map(|at| at.elapsed().as_secs() / 60) {
        None => String::new(),
        Some(0) => " Fetched just now.".to_string(),
        Some(1) => " Fetched a minute ago.".to_string(),
        Some(minutes) => format!(" Fetched {minutes} minutes ago."),
    };
    let text = match (status.upstream.is_some(), status.behind) {
        _ if status.detached => "No branch is checked out.".to_string(),
        (false, _) => "This branch is only on this machine.".to_string(),
        (true, 0) => format!("Up to date.{fetched}"),
        (true, 1) => format!("1 new commit.{fetched}"),
        (true, n) => format!("{n} new commits.{fetched}"),
    };
    (text, theme::TEXT_MUTED)
}

fn note(ui: &mut Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).color(color).size(12.0)).wrap());
}

fn wide_button(ui: &mut Ui, icon: Icon, label: &str, size: egui::Vec2, enabled: bool, filled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let color = match (enabled, filled) {
        (false, _) => theme::ACCENT.gamma_multiply(0.4),
        (true, true) => theme::BG_PRIMARY,
        (true, false) => theme::ACCENT,
    };
    if enabled && filled {
        ui.painter().rect_filled(rect, 2.0, theme::ACCENT);
    }
    let line = if response.hovered() && enabled { theme::ACCENT } else { theme::BORDER };
    ui.painter()
        .rect_stroke(rect, 2.0, Stroke::new(1.0_f32, line), egui::StrokeKind::Inside);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), egui::TextStyle::Button.resolve(ui.style()), color);
    let left = rect.center().x - (galley.size().x + 20.0) / 2.0;
    icons::paint(ui.painter(), Rect::from_center_size(egui::pos2(left + 7.0, rect.center().y), egui::Vec2::splat(14.0)), icon, color);
    ui.painter()
        .galley(egui::pos2(left + 20.0, rect.center().y - galley.size().y / 2.0), galley, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    response.clicked()
}

fn branch_row(ui: &mut Ui, branch: &GitBranch, current: bool, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), widgets::ROW_HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    if current {
        ui.painter().rect_filled(rect, 0.0, theme::BG_ACTIVE);
    } else if response.hovered() && enabled {
        ui.painter().rect_filled(rect, 0.0, theme::BG_HOVER);
    }
    let color = match (current, enabled) {
        (true, _) => theme::ACCENT,
        (false, true) => theme::TEXT_PRIMARY,
        (false, false) => theme::TEXT_MUTED,
    };
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(4.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    widgets::icon(&mut row, Icon::Branch, color);
    widgets::right(&mut row, |ui| {
        let note = if current {
            "current".to_string()
        } else if let Some(remote) = &branch.remote {
            format!("on {remote}")
        } else {
            branch.age.replace(" ago", "")
        };
        ui.label(RichText::new(note).color(theme::TEXT_MUTED).size(12.0));
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::row_label(ui, &branch.name, color));
    });
    response
        .on_hover_text(format!("{}, last changed {}", branch.name, branch.age))
        .clicked()
}

fn shortened(name: &str, limit: usize) -> String {
    if name.chars().count() <= limit {
        return name.to_string();
    }
    let start: String = name.chars().take(limit - 3).collect();
    format!("{start}...")
}
