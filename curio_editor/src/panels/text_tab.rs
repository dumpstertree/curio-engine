//! The Asset tab's text editor: for YAML files, and beside a plugin's own editor.

use crate::pane::Pane;
use crate::panels::text_view::TextView;
use crate::panels::{placeholder, widgets};
use crate::state::EditorState;
use crate::text::TextFile;
use crate::theme;
use crate::yaml::lines;
use eframe::egui::{self, text::CCursor, text::CCursorRange, text_edit::TextEditState, Event, FontId, Id, Key, Modifiers, Rect, RichText, Shape, Ui};

const FONT_SIZE: f32 = 13.0;

pub fn show(ui: &mut Ui, state: &mut EditorState, path: &str) {
    let Some(id) = top(ui, state, path, true, |_| {}) else { return };
    text(ui, state, path, true, id);
}

/// The header of a text file and what has to be settled first, for every way to edit one. `add_tabs` puts more in the header.
/// Returns the id of its text field, or None when there is nothing to edit.
pub fn top(ui: &mut Ui, state: &mut EditorState, path: &str, is_yaml: bool, add_tabs: impl FnOnce(&mut Ui)) -> Option<Id> {
    let focused = state.focused == Pane::Center;
    let asking = state.leave.is_some();
    let file = state.files.open(path, is_yaml);
    if let Some(wait) = file.check() {
        ui.ctx().request_repaint_after(wait);
    }
    if !asking && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
        file.save();
    }

    let id = Id::new(("text", path));
    header(ui, file, focused, id, add_tabs);
    if let Some(error) = &file.read_error {
        placeholder::message(ui, &format!("Could not be read: {error}"), theme::RED);
        return None;
    }
    if file.theirs.is_some() {
        changed_on_disk(ui, file, id);
    }
    Some(id)
}

/// The file's text to edit, filling the pane.
pub fn text(ui: &mut Ui, state: &mut EditorState, path: &str, is_yaml: bool, id: Id) {
    let file = state.files.open(path, is_yaml);
    let rest = ui.available_rect_before_wrap();
    let (text, status) = rest.split_top_bottom_at_y(rest.bottom() - widgets::HEADER_HEIGHT);
    let place = text_area(&mut ui.new_child(egui::UiBuilder::new().max_rect(text)), file, &mut state.text_view, id);
    status_line(&mut ui.new_child(egui::UiBuilder::new().max_rect(status)), file, &mut state.text_view, place);
}

/// `text` is the text field, which gets the keyboard back after Revert so Ctrl+Z works at once.
fn header(ui: &mut Ui, file: &mut TextFile, focused: bool, text: Id, add_tabs: impl FnOnce(&mut Ui)) {
    let unsaved = file.is_unsaved();
    let name = file.path.rsplit('/').next().unwrap_or_default().to_string();
    widgets::header(ui, focused, |ui| {
        widgets::title(ui, &name);
        if unsaved {
            ui.add_space(3.0);
            widgets::unsaved_dot(ui);
        }
        add_tabs(ui);
        widgets::right(ui, |ui| {
            ui.add_enabled_ui(unsaved, |ui| {
                if ui.button("Save").on_hover_text("Ctrl+S").clicked() {
                    file.save();
                }
                if ui
                    .button("Revert")
                    .on_hover_text("Back to the saved text. Ctrl+Z brings the changes back")
                    .clicked()
                {
                    file.revert();
                    ui.memory_mut(|m| m.request_focus(text));
                }
            });
        });
    });
}

fn changed_on_disk(ui: &mut Ui, file: &mut TextFile, text: Id) {
    ui.add_space(4.0);
    widgets::note(ui, "Something else changed this file, and there are unsaved changes here.", theme::CREAM);
    widgets::row(ui, |ui| {
        if ui
            .button("Load the file")
            .on_hover_text("Ctrl+Z brings the changes here back")
            .clicked()
        {
            file.settle(true);
            ui.memory_mut(|m| m.request_focus(text));
        }
        if ui
            .button("Keep mine")
            .on_hover_text("Saving then replaces what the file has now")
            .clicked()
        {
            file.settle(false);
            ui.memory_mut(|m| m.request_focus(text));
        }
    });
    ui.add_space(4.0);
}

/// The text with its line numbers. Returns the cursor's line and column, counted from 1, while the text has the keyboard.
fn text_area(ui: &mut Ui, file: &mut TextFile, view: &mut TextView, id: Id) -> Option<(usize, usize)> {
    let font = FontId::monospace(FONT_SIZE);
    let is_yaml = file.is_yaml;
    let (row_height, digit) = ui.fonts(|f| (f.row_height(&font), f.glyph_width(&font, '0')));
    let area = ui.available_rect_before_wrap();
    let line_count = file.text.matches('\n').count() + 1;
    let digits = line_count.to_string().len().max(3) as f32;
    let (numbers, text) = area.split_left_right_at_x(area.left() + digits * digit + 22.0);

    let mut jump = None;
    if let Some(line) = view.go_to.take() {
        set_cursor(ui, id, CCursorRange::one(CCursor::new(lines::line_start(&file.text, line))));
        ui.memory_mut(|m| m.request_focus(id));
        jump = Some(line);
    }
    if ui.memory(|m| m.has_focus(id)) {
        indent_keys(ui, file, id);
    }

    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(text));
    let output = egui::ScrollArea::both()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
            let mark = ui.painter().add(Shape::Noop);
            let mut layouter = |ui: &Ui, text: &str, _: f32| view.layout(ui, text, is_yaml, &font);
            let output = egui::TextEdit::multiline(&mut file.text)
                .id(id)
                .code_editor()
                .frame(false)
                .margin(egui::Margin::symmetric(6, 5))
                .desired_width(f32::INFINITY)
                .desired_rows((area.height() / row_height) as usize)
                .layouter(&mut layouter)
                .show(ui);
            let row = |line: usize| {
                let row = output.galley.rows.get(line.checked_sub(1)?)?;
                let top = output.galley_pos.y + row.min_y();
                Some(Rect::from_min_max(egui::pos2(text.left(), top), egui::pos2(text.right(), output.galley_pos.y + row.max_y())))
            };
            if let Some(rect) = file
                .error
                .as_ref()
                .and_then(|error| error.line)
                .and_then(row)
            {
                ui.painter()
                    .set(mark, Shape::rect_filled(rect, 0.0, theme::RED.gamma_multiply(0.22)));
            }
            if let Some(rect) = jump.and_then(row) {
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
            output
        })
        .inner;
    if output.response.changed() {
        file.changed();
    }

    let error_line = file.error.as_ref().and_then(|error| error.line);
    let painter = ui.painter().with_clip_rect(numbers);
    painter.vline(numbers.right() - 6.0, numbers.y_range(), egui::Stroke::new(1.0_f32, theme::BORDER));
    // only the rows in view: the first of them is found by its height
    let rows = &output.galley.rows;
    let first = rows.partition_point(|row| output.galley_pos.y + row.max_y() < numbers.top());
    for (i, row) in rows.iter().enumerate().skip(first) {
        let top = output.galley_pos.y + row.min_y();
        if top > numbers.bottom() {
            break;
        }
        let color = if error_line == Some(i + 1) { theme::RED } else { theme::LINE };
        painter.text(egui::pos2(numbers.right() - 14.0, top), egui::Align2::RIGHT_TOP, i + 1, font.clone(), color);
    }

    let cursor = output.cursor_range?.primary.rcursor;
    Some((cursor.row + 1, cursor.column + 1))
}

/// Tab and Enter as YAML needs them: spaces, and a new line that starts below the last one.
fn indent_keys(ui: &mut Ui, file: &mut TextFile, id: Id) {
    let Some(range) = TextEditState::load(ui.ctx(), id).and_then(|state| state.cursor.char_range()) else { return };
    let [from, to] = range.sorted();
    let mut shifted = None;
    ui.input_mut(|i| {
        i.events.retain_mut(|event| {
            let Event::Key { key, pressed: true, modifiers, .. } = event else { return true };
            match key {
                Key::Enter if modifiers.is_none() => {
                    let indent = lines::new_line_indent(&file.text, from.index);
                    // the text field takes a lone line break from the key only
                    if !indent.is_empty() {
                        *event = Event::Text(format!("\n{indent}"));
                    }
                    true
                }
                Key::Tab if modifiers.is_none() && from.index == to.index => {
                    *event = Event::Text(lines::INDENT.to_string());
                    true
                }
                Key::Tab if modifiers.is_none() || modifiers.shift_only() => {
                    shifted = Some(lines::shift_lines(&mut file.text, from.index..to.index, modifiers.shift));
                    false
                }
                _ => true,
            }
        });
    });
    if let Some(range) = shifted {
        set_cursor(ui, id, CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end)));
        file.changed();
    }
}

fn set_cursor(ui: &Ui, id: Id, range: CCursorRange) {
    let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
    state.cursor.set_char_range(Some(range));
    state.store(ui.ctx(), id);
}

/// The line under the text: what is wrong with it, and where the cursor is.
fn status_line(ui: &mut Ui, file: &TextFile, view: &mut TextView, place: Option<(usize, usize)>) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, theme::BG_SECONDARY);
    ui.painter()
        .hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0_f32, theme::LINE));
    ui.add_space(3.0);
    widgets::row(ui, |ui| {
        widgets::right(ui, |ui| {
            if let Some((line, column)) = place {
                widgets::row_label(ui, &format!("{line}:{column}"), theme::TEXT_MUTED);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some(error) = &file.save_error {
                    widgets::row_label(ui, &format!("Not saved: {error}"), theme::RED);
                    return;
                }
                let Some(error) = &file.error else {
                    widgets::row_label(ui, if file.is_yaml { "Valid YAML" } else { "" }, theme::TEXT_MUTED);
                    return;
                };
                let text = match error.line {
                    Some(line) => format!("Line {line}: {}", error.message),
                    None => error.message.clone(),
                };
                let label = egui::Label::new(RichText::new(&text).color(theme::RED))
                    .truncate()
                    .selectable(false)
                    .sense(egui::Sense::click());
                let response = ui
                    .add(label)
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.clicked() {
                    view.go_to = error.line;
                }
            });
        });
    });
}
