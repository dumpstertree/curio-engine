//! Colours and widget styling: near-black panes, pink accents and a cream second accent.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

/// Behind the game and previews, text fields, and text drawn on the accent colour.
pub const BG_PRIMARY: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0C);
/// Behind the 3D view, light enough for dark models to stand out.
pub const BG_SCENE: Color32 = Color32::from_rgb(0x3c, 0x3c, 0x44);
/// Every pane.
pub const BG_SECONDARY: Color32 = Color32::from_rgb(0x11, 0x13, 0x16);
pub const BG_TERTIARY: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1D);

pub const BG_HOVER: Color32 = Color32::from_rgb(0x1E, 0x1C, 0x22);
pub const BG_ACTIVE: Color32 = Color32::from_rgb(0x3A, 0x2A, 0x3C);

/// Between rows and around fields.
pub const BORDER: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x30);
/// Between panes, and the depth lines in trees.
pub const LINE: Color32 = Color32::from_rgb(0x6B, 0x4C, 0x6C);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF0, 0xE6, 0xF1);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xC3, 0xB6, 0xC5);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xA2, 0x94, 0xA5);

pub const ACCENT: Color32 = Color32::from_rgb(0xF2, 0x9F, 0xF5);
pub const ACCENT_ACTIVE: Color32 = Color32::from_rgb(0xC9, 0x7D, 0xCC);
/// Section names, and anything that needs a look.
pub const CREAM: Color32 = Color32::from_rgb(0xFF, 0xF8, 0xCB);

pub const GREEN: Color32 = Color32::from_rgb(0x9D, 0xD9, 0xA6);
pub const RED: Color32 = Color32::from_rgb(0xF3, 0x9A, 0xA4);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = BG_SECONDARY;
    visuals.window_fill = BG_SECONDARY;
    visuals.extreme_bg_color = BG_PRIMARY;
    visuals.faint_bg_color = BG_HOVER;
    visuals.code_bg_color = BG_TERTIARY;

    visuals.hyperlink_color = ACCENT;
    visuals.override_text_color = Some(TEXT_PRIMARY);

    visuals.window_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.window_corner_radius = CornerRadius::same(2);
    visuals.menu_corner_radius = CornerRadius::same(2);

    // Non-interactive
    visuals.widgets.noninteractive.bg_fill = BG_SECONDARY;
    visuals.widgets.noninteractive.weak_bg_fill = BG_SECONDARY;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);

    // Default
    visuals.widgets.inactive.bg_fill = BG_TERTIARY;
    visuals.widgets.inactive.weak_bg_fill = BG_TERTIARY;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);

    // Hover
    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);

    // Pressed
    visuals.widgets.active.bg_fill = ACCENT_ACTIVE;
    visuals.widgets.active.weak_bg_fill = ACCENT_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, BG_PRIMARY);

    // Toggled/Open
    visuals.widgets.open.bg_fill = ACCENT;
    visuals.widgets.open.weak_bg_fill = ACCENT;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, BG_PRIMARY);

    // Selection
    visuals.selection = egui::style::Selection {
        bg_fill: BG_ACTIVE,
        stroke: Stroke::new(1.0_f32, ACCENT),
    };

    let radius = CornerRadius::same(2);

    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.open.corner_radius = radius;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();

    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 3.0);
    for (text_style, size) in [(TextStyle::Body, 13.0), (TextStyle::Button, 13.0), (TextStyle::Monospace, 12.0), (TextStyle::Small, 11.0), (TextStyle::Heading, 15.0)] {
        style
            .text_styles
            .insert(text_style, FontId::new(size, FontFamily::Proportional));
    }

    ctx.set_style(style);
}

/// Restyles `ui` for a strip filled with `bg`: text, icons and borderless buttons in `fg`.
pub fn tint(ui: &mut egui::Ui, bg: Color32, fg: Color32) {
    let visuals = ui.visuals_mut();
    visuals.override_text_color = Some(fg);
    // egui fades disabled widgets towards this
    visuals.widgets.noninteractive.weak_bg_fill = bg;
    let widgets = &mut visuals.widgets;
    for (widget, stroke) in [
        (&mut widgets.inactive, Stroke::NONE),
        (&mut widgets.hovered, Stroke::new(1.0_f32, fg)),
        (&mut widgets.active, Stroke::new(1.0_f32, fg)),
        (&mut widgets.open, Stroke::new(1.0_f32, fg)),
    ] {
        widget.bg_fill = Color32::TRANSPARENT;
        widget.weak_bg_fill = Color32::TRANSPARENT;
        widget.bg_stroke = stroke;
        widget.fg_stroke = Stroke::new(1.0_f32, fg);
    }
}

use eframe::egui::{FontData, FontDefinitions};

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts
        .font_data
        .insert("Geist Pixel".into(), FontData::from_static(include_bytes!("../../assets/fonts/GeistMono.ttf")).into());

    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "Geist Pixel".into());
    fonts
        .families
        .get_mut(&FontFamily::Monospace)
        .unwrap()
        .insert(0, "Geist Pixel".into());

    ctx.set_fonts(fonts);
}
