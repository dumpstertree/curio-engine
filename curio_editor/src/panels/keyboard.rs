use crate::input_codes;
use crate::input_schemes::InputCode;
use crate::theme;
use curio_core::ButtonCode;
use eframe::egui::{self, Color32, Rect, Sense, Stroke, Ui};

const KEY: f32 = 23.0;
const GAP: f32 = 3.0;
const MARGIN: f32 = 9.0;
pub const HEIGHT: f32 = ROWS.len() as f32 * (KEY + GAP) - GAP + MARGIN * 2.0;

// each key and its share of the row's width
const ROWS: &[&[(ButtonCode, f32)]] = {
    use ButtonCode::*;
    &[
        &[
            (Escape, 1.0),
            (Backquote, 1.0),
            (Digit1, 1.0),
            (Digit2, 1.0),
            (Digit3, 1.0),
            (Digit4, 1.0),
            (Digit5, 1.0),
            (Digit6, 1.0),
            (Digit7, 1.0),
            (Digit8, 1.0),
            (Digit9, 1.0),
            (Digit0, 1.0),
            (Minus, 1.0),
            (Equal, 1.0),
            (Backspace, 1.6),
        ],
        &[
            (Tab, 1.5),
            (KeyQ, 1.0),
            (KeyW, 1.0),
            (KeyE, 1.0),
            (KeyR, 1.0),
            (KeyT, 1.0),
            (KeyY, 1.0),
            (KeyU, 1.0),
            (KeyI, 1.0),
            (KeyO, 1.0),
            (KeyP, 1.0),
            (BracketLeft, 1.0),
            (BracketRight, 1.0),
            (Backslash, 1.1),
        ],
        &[(CapsLock, 1.8), (KeyA, 1.0), (KeyS, 1.0), (KeyD, 1.0), (KeyF, 1.0), (KeyG, 1.0), (KeyH, 1.0), (KeyJ, 1.0), (KeyK, 1.0), (KeyL, 1.0), (Semicolon, 1.0), (Quote, 1.0), (Enter, 1.8)],
        &[(ShiftLeft, 2.2), (KeyZ, 1.0), (KeyX, 1.0), (KeyC, 1.0), (KeyV, 1.0), (KeyB, 1.0), (KeyN, 1.0), (KeyM, 1.0), (Comma, 1.0), (Period, 1.0), (Slash, 1.0), (ShiftRight, 2.2)],
        &[(ControlLeft, 1.6), (AltLeft, 1.4), (Space, 4.6), (ArrowLeft, 1.4), (ArrowDown, 1.4), (ArrowUp, 1.4), (ArrowRight, 1.4), (MousePrimary, 2.4), (MouseSecondary, 2.4)],
    ]
};

/// How one key is drawn.
#[derive(Default)]
pub struct KeyLook {
    /// This player uses it.
    pub mine: bool,
    /// Someone else does.
    pub others: bool,
    /// It is the picked action's key.
    pub picked: bool,
    pub down: bool,
    pub tooltip: String,
}

/// Draws the keyboard and two mouse buttons; returns the one clicked.
pub fn show(ui: &mut Ui, look: impl Fn(ButtonCode) -> KeyLook) -> Option<ButtonCode> {
    let (area, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), Sense::hover());
    ui.painter()
        .hline(area.x_range(), area.top() + 0.5, Stroke::new(1.0_f32, theme::LINE));
    let area = area.shrink(MARGIN);
    let mut clicked = None;
    for (row, keys) in ROWS.iter().enumerate() {
        let shares: f32 = keys.iter().map(|k| k.1).sum();
        let unit = (area.width() - GAP * (keys.len() - 1) as f32) / shares;
        let mut x = area.left();
        for &(code, share) in *keys {
            let rect = Rect::from_min_size(egui::pos2(x, area.top() + row as f32 * (KEY + GAP)), egui::vec2(unit * share, KEY));
            x = rect.right() + GAP;
            let look = look(code);
            let response = ui.interact(rect, ui.id().with(code), Sense::click());

            let (fill, text) = match () {
                _ if look.down => (theme::ACCENT, theme::BG_PRIMARY),
                _ if look.mine => (theme::BG_ACTIVE, theme::ACCENT),
                _ => (Color32::TRANSPARENT, theme::TEXT_MUTED),
            };
            let line = if look.picked || response.hovered() {
                theme::ACCENT
            } else if look.mine {
                theme::LINE
            } else {
                theme::BORDER
            };
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 2.0, fill);
            if look.others && !look.mine {
                let r = rect.shrink(0.5);
                let outline = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                painter.extend(egui::Shape::dashed_line(&outline, Stroke::new(1.0_f32, theme::TEXT_MUTED), 3.0, 3.0));
            } else {
                painter.rect_stroke(rect, 2.0, Stroke::new(1.0_f32, line), egui::StrokeKind::Inside);
            }
            let (label, size) = fitted_label(code, rect.width() - 3.0);
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(size), text);
            if response.on_hover_text(look.tooltip).clicked() {
                clicked = Some(code);
            }
        }
    }
    clicked
}

/// The key's label and the text size it fits `width` at, for windows too narrow for the usual size.
fn fitted_label(code: ButtonCode, width: f32) -> (String, f32) {
    // the font is monospaced: every character is this share of the text size wide
    const ADVANCE: f32 = 0.6;
    let fit = |label: &str| width / (label.chars().count() as f32 * ADVANCE);
    let mut label = input_codes::label(InputCode::Button(code));
    if fit(&label) < 9.0 {
        match code {
            ButtonCode::MousePrimary => label = "LMB".to_string(),
            ButtonCode::MouseSecondary => label = "RMB".to_string(),
            _ => {}
        }
    }
    let size = fit(&label).clamp(6.0, 11.0);
    (label, size)
}
