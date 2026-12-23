//! The Input tab: schemes and players on the left, a scheme's actions or a player's keys in the middle, details on the right.

use crate::icons::Icon;
use crate::input_codes::{self, egui_key_to_button_code, modifier_buttons};
use crate::input_state::InputState;
use crate::pane::Pane;
use crate::panels::keyboard::{self, KeyLook};
use crate::panels::{placeholder, widgets};
use crate::state::EditorState;
use crate::theme;
use curio_core::{AxisCode, ButtonCode, InputCode, InputScheme};
use eframe::egui::{self, Color32, RichText, Stroke, Ui};
use std::collections::HashSet;

const LOAD_CODE: &str = r#"let schemes = InputSchemes::load(
  include_str!("../input.manifest"));

.formation(
  Formation::template_local_single(
    InputMapping::default())
  .with_schemes(&schemes))"#;

// ── Left: schemes and their players ─────────────────────────────────────────

pub fn show_schemes(ui: &mut Ui, state: &mut EditorState) {
    let focused = state.focused == Pane::Left;
    let input = &mut state.input;
    widgets::header(ui, focused, |ui| {
        widgets::title(ui, "Schemes");
        widgets::right(ui, |ui| {
            ui.add_enabled_ui(input.read_error.is_none(), |ui| {
                widgets::icon_menu(ui, Icon::Plus, "Add a scheme or player", |ui| {
                    if ui.button("New scheme").clicked() {
                        input.add_scheme();
                        ui.close_menu();
                    }
                    let has_scheme = !input.schemes.schemes.is_empty();
                    if ui
                        .add_enabled(has_scheme, egui::Button::new("New player"))
                        .clicked()
                    {
                        input.add_player();
                        ui.close_menu();
                    }
                });
            });
        });
    });
    widgets::body(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if input.read_error.is_some() {
            return;
        }
        if input.schemes.schemes.is_empty() {
            widgets::note(ui, "No schemes yet. A scheme lists the actions of one part of the game, and each player picks keys for them.", theme::TEXT_MUTED);
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| scheme_tree(ui, input));
    });
}

fn scheme_tree(ui: &mut Ui, input: &mut InputState) {
    let mut picked = None;
    let mut toggled = None;
    for (s, scheme) in input.schemes.schemes.iter().enumerate() {
        let total = scheme.actions().count();
        let open = !input.closed.contains(&scheme.name);
        let incomplete = (0..input.schemes.players.len()).any(|p| input.assigned(scheme, p) < total);
        let selected = s == input.scheme && input.player.is_none();
        let arrow = (!input.schemes.players.is_empty()).then_some(open);
        let (row, arrow_clicked) = widgets::tree_row(ui, ("scheme", s), 0, selected, arrow, |ui| {
            widgets::icon(ui, Icon::Layers, name_color(selected));
            counted(ui, &scheme.name, name_color(selected), total.to_string(), !open && incomplete);
        });
        if arrow_clicked {
            toggled = Some(scheme.name.clone());
        } else if row.clicked() {
            picked = Some((s, None));
        }
        if !open {
            continue;
        }
        for (p, player) in input.schemes.players.iter().enumerate() {
            let selected = s == input.scheme && input.player == Some(p);
            let assigned = input.assigned(scheme, p);
            let (row, _) = widgets::tree_row(ui, ("player", s, p), 1, selected, None, |ui| {
                widgets::icon(ui, Icon::User, name_color(selected));
                counted(ui, &player.name, name_color(selected), format!("{assigned}/{total}"), assigned < total);
            });
            if row.clicked() {
                picked = Some((s, Some(p)));
            }
        }
    }
    if let Some(name) = toggled {
        if !input.closed.remove(&name) {
            input.closed.insert(name);
        }
    }
    if let Some((scheme, player)) = picked {
        input.pick(scheme, player);
    }
}

fn name_color(selected: bool) -> Color32 {
    if selected {
        theme::ACCENT
    } else {
        theme::TEXT_PRIMARY
    }
}

/// A name with a count at the right end of its row, cream when it needs a look.
fn counted(ui: &mut Ui, name: &str, color: Color32, count: String, attention: bool) {
    widgets::right(ui, |ui| {
        ui.label(RichText::new(count).color(if attention { theme::CREAM } else { theme::TEXT_MUTED }));
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::row_label(ui, name, color));
    });
}

// ── Middle: actions, and the picked player's keys ───────────────────────────

pub fn show_actions(ui: &mut Ui, state: &mut EditorState) {
    let focused = state.focused == Pane::Center;
    let input = &mut state.input;
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, theme::BG_SECONDARY);
    if let Some(error) = &input.read_error {
        widgets::header(ui, focused, |ui| widgets::title(ui, "input.manifest"));
        placeholder::message(ui, &format!("input.manifest could not be read. Fix it in a text editor and it loads again here.\n\n{error}"), theme::RED);
        return;
    }
    let Some(scheme) = input.current().cloned() else {
        widgets::header(ui, focused, |_| {});
        placeholder::message(ui, "Add a scheme to start", theme::TEXT_MUTED);
        return;
    };
    capture(ui.ctx(), input, &scheme);

    let total = scheme.actions().count();
    widgets::header(ui, focused, |ui| match input.player {
        Some(p) => {
            widgets::title(ui, &format!("{} / {}", scheme.name, input.schemes.players[p].name));
            let missing = total - input.assigned(&scheme, p);
            widgets::right(ui, |ui| {
                ui.label(if missing > 0 { format!("{missing} not set") } else { "Complete".to_string() });
            });
        }
        None => {
            widgets::title(ui, &scheme.name);
            widgets::right(ui, |ui| {
                if ui.button("+ Axis").clicked() {
                    input.add_action(true);
                }
                if ui.button("+ Button").clicked() {
                    input.add_action(false);
                }
            });
        }
    });

    let down = if input.player.is_some() { pressed(ui.ctx()) } else { HashSet::new() };
    let keyboard_height = if input.player.is_some() { keyboard::HEIGHT } else { 0.0 };
    let list = egui::vec2(ui.available_width(), (ui.available_height() - keyboard_height).max(0.0));
    ui.allocate_ui(list, |ui| {
        ui.set_min_size(list);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(5.0);
                action_group(ui, input, &scheme, &scheme.buttons, "Buttons", true, &down);
                action_group(ui, input, &scheme, &scheme.axes, "Axes", false, &down);
            });
    });
    if let Some(player) = input.player {
        keys(ui, input, &scheme, player, &down);
    }
}

fn action_group(ui: &mut Ui, input: &mut InputState, scheme: &InputScheme, actions: &[String], title: &str, first: bool, down: &HashSet<ButtonCode>) {
    widgets::section(ui, None, title, first, |ui| {
        ui.label(RichText::new(actions.len().to_string()).color(theme::TEXT_MUTED));
    });
    if actions.is_empty() {
        widgets::note(ui, "None yet", theme::TEXT_MUTED);
    }
    for action in actions {
        action_row(ui, input, scheme, action, down);
    }
}

fn action_row(ui: &mut Ui, input: &mut InputState, scheme: &InputScheme, action: &str, down: &HashSet<ButtonCode>) {
    let selected = input.action.as_deref() == Some(action);
    let mut binding_clicked = false;
    let (row, _) = widgets::tree_row(ui, ("action", action), 0, selected, None, |ui| {
        let Some(player) = input.player else {
            let players = input.schemes.players.len();
            let set = (0..players)
                .filter(|p| input.key(scheme, *p, action).is_some())
                .count();
            counted(ui, action, name_color(selected), format!("{set}/{players} players"), set < players);
            return;
        };
        let code = input.key(scheme, player, action);
        let is_down = matches!(code, Some(InputCode::Button(code)) if down.contains(&code));
        let (dot, _) = ui.allocate_exact_size(egui::Vec2::splat(8.0), egui::Sense::hover());
        if is_down {
            ui.painter().circle_filled(dot.center(), 3.5, theme::ACCENT);
        } else {
            ui.painter()
                .circle_stroke(dot.center(), 3.5, Stroke::new(1.0_f32, theme::LINE));
        }
        widgets::right(ui, |ui| {
            binding_clicked = binding(ui, input, scheme, player, action, code).clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| widgets::row_label(ui, action, name_color(selected)));
        });
    });
    if !binding_clicked {
        if row.clicked() {
            input.pick_action(Some(action.to_string()));
        }
        return;
    }
    let was_capturing = selected && input.capturing;
    input.pick_action(Some(action.to_string()));
    if scheme.axes.iter().any(|x| x == action) {
        // the only axis any host reads today
        input.assign(Some(InputCode::Axis(AxisCode::Cursor)));
    } else {
        input.capturing = !was_capturing;
        input.modifiers = ui.input(|i| i.modifiers);
    }
}

fn binding(ui: &mut Ui, input: &InputState, scheme: &InputScheme, player: usize, action: &str, code: Option<InputCode>) -> egui::Response {
    let capturing = input.capturing && input.action.as_deref() == Some(action);
    let clash = !input.clashes(scheme, player, action).is_empty();
    let (text, color, fill, line) = match code {
        _ if capturing => ("Press a key".to_string(), theme::BG_PRIMARY, theme::ACCENT, theme::ACCENT),
        None => ("Not set".to_string(), theme::CREAM, Color32::TRANSPARENT, theme::CREAM),
        Some(code) if clash => (input_codes::label(code), theme::CREAM, Color32::TRANSPARENT, theme::CREAM),
        Some(code) => (input_codes::label(code), theme::ACCENT, Color32::TRANSPARENT, theme::LINE),
    };
    ui.spacing_mut().button_padding.y = 0.0;
    let button = egui::Button::new(RichText::new(text).size(12.0).color(color))
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, line))
        .min_size(egui::vec2(52.0, widgets::FIELD_HEIGHT));
    let axis = scheme.axes.iter().any(|x| x == action);
    ui.add(button)
        .on_hover_text(if axis { "Click to use the cursor" } else { "Click, then press a key. Esc cancels; click Esc below to use it." })
}

fn keys(ui: &mut Ui, input: &mut InputState, scheme: &InputScheme, player: usize, down: &HashSet<ButtonCode>) {
    let picked = input
        .action
        .as_deref()
        .and_then(|action| input.key(scheme, player, action));
    let clicked = keyboard::show(ui, |code| {
        let uses = input.schemes.uses(&scheme.name, InputCode::Button(code));
        let names: Vec<String> = uses
            .iter()
            .map(|(p, action)| format!("{} {}", input.schemes.players[*p].name, action))
            .collect();
        KeyLook {
            mine: uses.iter().any(|(p, _)| *p == player),
            others: uses.iter().any(|(p, _)| *p != player),
            picked: picked == Some(InputCode::Button(code)),
            down: down.contains(&code),
            tooltip: format!("{code:?}: {}", if names.is_empty() { "free".to_string() } else { names.join(", ") }),
        }
    });
    let Some(code) = clicked.map(InputCode::Button) else { return };
    if input.capturing {
        input.assign(Some(code));
        return;
    }
    let used_for = input
        .schemes
        .uses(&scheme.name, code)
        .into_iter()
        .find(|(p, _)| *p == player)
        .map(|(_, action)| action.to_string());
    if used_for.is_some() {
        input.pick_action(used_for);
    }
}

/// While an action waits for a key, takes the first one pressed before any widget can react to it.
fn capture(ctx: &egui::Context, input: &mut InputState, scheme: &InputScheme) {
    let waiting = input.capturing && input.player.is_some();
    if !waiting || !input.action.as_ref().is_some_and(|a| scheme.has(a)) {
        input.capturing = false;
        return;
    }
    let before = input.modifiers;
    let (key, modifiers) = ctx.input_mut(|i| {
        let key = i.events.iter().find_map(|event| match event {
            egui::Event::Key { key, physical_key, pressed: true, repeat: false, .. } => egui_key_to_button_code(physical_key.unwrap_or(*key)),
            _ => None,
        });
        i.events
            .retain(|event| !matches!(event, egui::Event::Key { .. }));
        (key, i.modifiers)
    });
    input.modifiers = modifiers;
    let modifier = modifier_buttons(modifiers)
        .into_iter()
        .zip(modifier_buttons(before))
        .find(|((_, now), (_, before))| *now && !before)
        .map(|((code, _), _)| code);
    let Some(code) = key.or(modifier) else { return };
    if code == ButtonCode::Escape {
        input.capturing = false;
    } else {
        input.assign(Some(InputCode::Button(code)));
    }
    // egui has already moved the focus on Tab and the arrows
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
}

/// The keys held right now, so a player's keys can be tried out. None while typing in a field.
fn pressed(ctx: &egui::Context) -> HashSet<ButtonCode> {
    if ctx.wants_keyboard_input() {
        return HashSet::new();
    }
    ctx.input(|i| {
        let modifiers = modifier_buttons(i.modifiers)
            .into_iter()
            .filter(|(_, down)| *down)
            .map(|(code, _)| code);
        i.keys_down
            .iter()
            .filter_map(|key| egui_key_to_button_code(*key))
            .chain(modifiers)
            .collect()
    })
}

// ── Right: details ──────────────────────────────────────────────────────────

pub fn show_inspector(ui: &mut Ui, state: &mut EditorState) {
    let focused = state.focused == Pane::Right;
    let input = &mut state.input;
    // here because this pane is drawn first
    input.sync();
    widgets::header(ui, focused, |ui| widgets::title(ui, "Inspector"));
    widgets::body(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if input.read_error.is_some() {
            return;
        }
        let Some(scheme) = input.current().cloned() else { return };
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                match (input.player, input.action.clone()) {
                    (None, None) => scheme_details(ui, input, &scheme),
                    (None, Some(action)) => action_details(ui, input, &scheme, &action),
                    (Some(player), None) => player_details(ui, input, player),
                    (Some(player), Some(action)) => key_details(ui, input, &scheme, player, &action),
                }
                if let Some(error) = &input.save_error {
                    widgets::note(ui, &format!("Not saved: {error}"), theme::RED);
                }
            });
    });
}

fn heading(ui: &mut Ui, text: &str) {
    widgets::row(ui, |ui| widgets::row_label(ui, text, theme::ACCENT));
}

fn value(ui: &mut Ui, name: &str, text: impl Into<String>, attention: bool) {
    widgets::field(ui, name, theme::TEXT_SECONDARY, |ui| {
        widgets::row_label(ui, &text.into(), if attention { theme::CREAM } else { theme::TEXT_PRIMARY });
    });
}

/// Edits a name; `rename` returns false when it is empty or taken.
fn name_field(ui: &mut Ui, input: &mut InputState, name: &str, rename: impl FnOnce(&mut InputState, &str) -> bool) {
    let id = egui::Id::new(("input_name", input.scheme, input.player, name));
    if std::mem::take(&mut input.focus_name) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let mut renamed = None;
    widgets::field(ui, "name", theme::TEXT_SECONDARY, |ui| renamed = widgets::text_field(ui, id, name));
    if let Some(new) = renamed.map(|n| n.trim().to_string()).filter(|n| n != name) {
        if rename(input, &new) {
            input.name_note = None;
            input.save();
        } else {
            input.name_note = Some(if new.is_empty() { "A name cannot be empty" } else { "That name is already used" });
        }
    }
    if let Some(note) = input.name_note {
        widgets::note(ui, note, theme::CREAM);
    }
}

fn scheme_details(ui: &mut Ui, input: &mut InputState, scheme: &InputScheme) {
    heading(ui, &scheme.name);
    name_field(ui, input, &scheme.name, |input, new| {
        let renamed = input.schemes.rename_scheme(&scheme.name, new);
        if renamed && input.closed.remove(&scheme.name) {
            input.closed.insert(new.to_string());
        }
        renamed
    });
    let total = scheme.actions().count();
    value(ui, "actions", total.to_string(), false);

    widgets::section(ui, None, "Players", false, |_| {});
    if input.schemes.players.is_empty() {
        widgets::note(ui, "None yet: add one with + above the schemes", theme::TEXT_MUTED);
    }
    for (p, player) in input.schemes.players.iter().enumerate() {
        let assigned = input.assigned(scheme, p);
        value(ui, &player.name, format!("{assigned}/{total}"), assigned < total);
    }
    widgets::section(ui, None, "In the game's lib.rs", false, |_| {});
    code(ui, LOAD_CODE);

    if remove_button(ui, input, "Remove scheme") {
        input.schemes.remove_scheme(&scheme.name);
        input.pick(input.scheme.saturating_sub(1), None);
        input.save();
    }
}

fn action_details(ui: &mut Ui, input: &mut InputState, scheme: &InputScheme, action: &str) {
    let axis = scheme.axes.iter().any(|x| x == action);
    heading(ui, action);
    name_field(ui, input, action, |input, new| {
        let renamed = input.schemes.rename_action(&scheme.name, action, new);
        if renamed {
            input.pick_action(Some(new.to_string()));
        }
        renamed
    });
    value(ui, "type", if axis { "Axis" } else { "Button" }, false);

    widgets::section(ui, None, "Players", false, |_| {});
    for (p, player) in input.schemes.players.iter().enumerate() {
        let code = input.key(scheme, p, action);
        value(ui, &player.name, code.map_or("Not set".to_string(), input_codes::label), code.is_none());
    }
    widgets::section(ui, None, "In code", false, |_| {});
    code(ui, &format!("input.scheme({:?})\n  .{}({:?})", scheme.name, if axis { "axis" } else { "is_down" }, action));

    if remove_button(ui, input, "Remove action") {
        input.schemes.remove_action(&scheme.name, action);
        input.pick_action(None);
        input.save();
    }
}

fn player_details(ui: &mut Ui, input: &mut InputState, player: usize) {
    let name = input.schemes.players[player].name.clone();
    heading(ui, &name);
    name_field(ui, input, &name, |input, new| {
        if new.is_empty() || input.schemes.players.iter().any(|x| x.name == new) {
            return false;
        }
        input.schemes.players[player].name = new.to_string();
        true
    });
    widgets::section(ui, None, "Keys set", false, |_| {});
    for scheme in &input.schemes.schemes {
        let (assigned, total) = (input.assigned(scheme, player), scheme.actions().count());
        value(ui, &scheme.name, format!("{assigned}/{total}"), assigned < total);
    }
    if remove_button(ui, input, "Remove player") {
        input.schemes.players.remove(player);
        input.pick(input.scheme, None);
        input.save();
    }
}

fn key_details(ui: &mut Ui, input: &mut InputState, scheme: &InputScheme, player: usize, action: &str) {
    let axis = scheme.axes.iter().any(|x| x == action);
    let assigned = input.key(scheme, player, action);
    heading(ui, action);
    value(ui, "type", if axis { "Axis" } else { "Button" }, false);
    let code_name = match assigned {
        Some(InputCode::Button(code)) => format!("{code:?}"),
        Some(InputCode::Axis(code)) => format!("{code:?}"),
        None => "none".to_string(),
    };
    value(ui, "code", code_name, false);
    let Some(code) = assigned else {
        let needs = if axis { "an axis" } else { "a key" };
        widgets::note(ui, &format!("{} can't use this action until it has {needs}", input.schemes.players[player].name), theme::CREAM);
        return;
    };
    let clashes = input.clashes(scheme, player, action);
    if !clashes.is_empty() {
        widgets::note(ui, &format!("Also used by {}", clashes.join(", ")), theme::CREAM);
    }
    if let InputCode::Button(code) = code {
        widgets::section(ui, None, "Live", false, |_| {});
        value(ui, "is_down", pressed(ui.ctx()).contains(&code).to_string(), false);
    }
    if text_button(ui, "Clear", theme::ACCENT) {
        input.assign(None);
    }
}

/// Text to copy into the game.
fn code(ui: &mut Ui, text: &str) {
    egui::Frame::NONE
        .outer_margin(egui::Margin::symmetric(9, 3))
        .inner_margin(egui::Margin::symmetric(7, 5))
        .fill(theme::BG_PRIMARY)
        .stroke(Stroke::new(1.0_f32, theme::BORDER))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).size(11.0).monospace()).wrap());
        });
}

fn text_button(ui: &mut Ui, text: &str, color: Color32) -> bool {
    ui.add_space(6.0);
    let mut clicked = false;
    widgets::row(ui, |ui| clicked = ui.button(RichText::new(text).color(color)).clicked());
    clicked
}

/// True on the second click: what it removes takes every player's keys with it, and there is no undo.
fn remove_button(ui: &mut Ui, input: &mut InputState, text: &str) -> bool {
    let confirming = input.confirm_remove;
    let (text, color) = if confirming { ("Click again to remove", theme::RED) } else { (text, theme::ACCENT) };
    let clicked = text_button(ui, text, color);
    if clicked {
        input.confirm_remove = !confirming;
    }
    clicked && confirming
}
