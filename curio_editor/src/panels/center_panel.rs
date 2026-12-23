use crate::crystal_ball;
use crate::icons::{self, Icon};
use crate::pane::Pane;
use crate::panels::{left_panel, widgets};
use crate::state::{CompileStatus, EditorMode, EditorState};
use crate::theme;
use curio_core::{AxisCode, ButtonCode};
use eframe::egui::{self, Color32, Sense, Stroke, Ui};

const RESOLUTIONS: &[(u32, u32)] = &[(1280, 720), (1920, 1080), (2560, 1440)];

pub fn show(ui: &mut Ui, state: &mut EditorState) {
    ui.spacing_mut().item_spacing.y = 0.0;
    widgets::header(ui, state.focused == Pane::Center, |ui| controls(ui, state));

    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 0.0, theme::BG_PRIMARY);
    if state.mode == EditorMode::Stopped {
        idle(ui, state, rect);
    } else {
        game_texture(ui, state);
    }
}

fn controls(ui: &mut Ui, state: &mut EditorState) {
    let stopped = state.mode == EditorMode::Stopped;
    let building = state.compile_status == CompileStatus::Compiling;
    ui.add_enabled_ui(stopped && !building && !state.git.is_changing_files(), |ui| {
        if widgets::icon_button(ui, Icon::Play, "Build and play").clicked() {
            state.play();
        }
    });
    ui.add_enabled_ui(!stopped, |ui| {
        let (icon, tooltip) = if state.mode == EditorMode::Paused { (Icon::Resume, "Resume") } else { (Icon::Pause, "Pause") };
        if widgets::icon_button(ui, icon, tooltip).clicked() {
            state.pause();
        }
    });
    ui.add_enabled_ui(!stopped || building, |ui| {
        if widgets::icon_button(ui, Icon::Stop, if building { "Cancel the build" } else { "Stop" }).clicked() {
            state.stop();
        }
    });

    widgets::right(ui, |ui| {
        let label = |(w, h): (u32, u32)| format!("{w}x{h}");
        egui::ComboBox::from_id_salt("resolution_dropdown")
            .selected_text(label(state.resolution))
            .width(96.0)
            .icon(left_panel::chevron)
            .show_ui(ui, |ui| {
                for &resolution in RESOLUTIONS {
                    if ui
                        .selectable_label(resolution == state.resolution, label(resolution))
                        .clicked()
                    {
                        state.set_resolution(resolution);
                    }
                }
            })
            .response
            .on_hover_text("The size the game renders at");
        ui.add_enabled_ui(state.last_frame.is_some(), |ui| {
            if widgets::icon_button(ui, Icon::Camera, "Save a screenshot and copy it").clicked() {
                state.take_screenshot(ui.ctx());
            }
        });
    });
}

/// What the viewport shows while no game runs: a play button over the crystal ball.
fn idle(ui: &mut Ui, state: &mut EditorState, rect: egui::Rect) {
    backdrop(ui, state, rect);

    if state.compile_status == CompileStatus::Compiling {
        build_progress(ui, state, rect);
        return;
    }
    let galley = ui
        .painter()
        .layout_no_wrap("Press Play to launch".to_string(), egui::FontId::proportional(13.0), theme::ACCENT);
    let button = egui::Rect::from_center_size(rect.center(), galley.size() + egui::vec2(48.0, 16.0));
    let response = ui.interact(button, ui.id().with("idle_play"), Sense::click());
    let fill = if response.hovered() { theme::BG_ACTIVE } else { theme::BG_SECONDARY };
    ui.painter()
        .rect(button, 2.0, fill, Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
    let icon = egui::Rect::from_center_size(egui::pos2(button.left() + 20.0, button.center().y), egui::Vec2::splat(13.0));
    icons::paint(ui.painter(), icon, Icon::Play, theme::ACCENT);
    ui.painter()
        .galley(egui::pos2(button.left() + 34.0, button.center().y - galley.size().y / 2.0), galley, theme::ACCENT);
    if response.clicked() {
        state.play();
    }
}

/// A box in the middle with how many crates are built, a bar, and the ones being worked on.
fn build_progress(ui: &mut Ui, state: &EditorState, rect: egui::Rect) {
    let (progress, elapsed) = state.build_progress();
    let size = egui::vec2(360.0_f32.min(rect.width() - 24.0), 76.0);
    let panel = egui::Rect::from_center_size(rect.center(), size);
    let painter = ui.painter_at(panel);
    painter.rect(panel, 2.0, theme::BG_SECONDARY, Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
    let inner = panel.shrink2(egui::vec2(12.0, 10.0));
    let font = egui::FontId::proportional(13.0);

    let title = if progress.total > 0 { format!("Building {} of {}", progress.done, progress.total) } else { "Building".to_string() };
    painter.text(inner.left_top(), egui::Align2::LEFT_TOP, title, font.clone(), theme::ACCENT);
    let seconds = elapsed.as_secs();
    painter.text(inner.right_top(), egui::Align2::RIGHT_TOP, format!("{}:{:02}", seconds / 60, seconds % 60), font, theme::TEXT_MUTED);

    let bar = egui::Rect::from_min_size(inner.left_top() + egui::vec2(0.0, 23.0), egui::vec2(inner.width(), 8.0));
    painter.rect(bar, 1.0, theme::BG_PRIMARY, Stroke::new(1.0_f32, theme::LINE), egui::StrokeKind::Inside);
    let filled = match progress.fraction() {
        Some(fraction) => bar.with_max_x(bar.left() + bar.width() * fraction),
        // no length to show yet: a piece going back and forth says it has not stopped
        None => {
            let along = (elapsed.as_secs_f32() * 1.6).sin() * 0.5 + 0.5;
            let left = bar.left() + bar.width() * 0.8 * along;
            egui::Rect::from_min_max(egui::pos2(left, bar.top()), egui::pos2(left + bar.width() * 0.2, bar.bottom()))
        }
    };
    painter.rect_filled(filled, 1.0, theme::ACCENT);

    let mut detail = egui::text::LayoutJob::simple_singleline(progress.detail, egui::FontId::proportional(12.0), theme::TEXT_MUTED);
    detail.wrap = egui::text::TextWrapping::truncate_at_width(inner.width());
    let detail = painter.layout_job(detail);
    painter.galley(egui::pos2(inner.left(), inner.bottom() - detail.size().y), detail, theme::TEXT_MUTED);
}

/// Fills `rect` with the picture shown while no game runs.
pub fn backdrop(ui: &mut Ui, state: &mut EditorState, rect: egui::Rect) {
    let size = [(rect.width() / 2.0).max(1.0) as usize, (rect.height() / 2.0).max(1.0) as usize];
    if state.idle_texture.as_ref().map(|t| t.size()) != Some(size) {
        state.idle_texture = Some(
            ui.ctx()
                .load_texture("idle_viewport", crystal_ball::image(size), egui::TextureOptions::NEAREST),
        );
    }
    if let Some(texture) = &state.idle_texture {
        ui.painter()
            .image(texture.id(), rect, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// Displays the live game frame. **Uses CPU-readback frames, not the
/// zero-copy shared-texture trick the GLB/PNG/Spine/prefab previews use** —
/// deliberate, see `runner/capture.rs`'s doc comment: the game runner now
/// has its own fully private headless device precisely so it can't race
/// with eframe's own paint loop, which means it can't register directly
/// into eframe's `egui_wgpu::Renderer` either (that would reintroduce the
/// exact cross-thread contention this design avoids). Instead,
/// `runner::capture::take_latest_frame()` hands over plain RGBA bytes each
/// repaint, uploaded into a persistent `egui::TextureHandle`
/// (`state.game_texture_handle`) via `.set(...)` — a real CPU→GPU reupload
/// each frame, same cost the original Tauri build's canvas-per-frame
/// approach already paid, so not a regression versus what was previously
/// working.
fn game_texture(ui: &mut Ui, state: &mut EditorState) {
    if let Some(frame) = crate::runner::capture::take_latest_frame() {
        let color_image = egui::ColorImage::from_rgba_unmultiplied([frame.width as usize, frame.height as usize], &frame.rgba);
        match &mut state.game_texture_handle {
            Some(handle) => handle.set(color_image, egui::TextureOptions::LINEAR),
            None => {
                state.game_texture_handle = Some(
                    ui.ctx()
                        .load_texture("game_viewport", color_image, egui::TextureOptions::LINEAR),
                )
            }
        }
        state.last_frame = Some(frame);
    }

    let Some(handle) = state.game_texture_handle.clone() else {
        // Runner thread hasn't rendered a frame yet (e.g. the instant after
        // pressing Play, before the plugin finishes loading).
        ui.painter()
            .text(ui.max_rect().center(), egui::Align2::CENTER_CENTER, "Waiting for the first frame", egui::FontId::proportional(13.0), theme::TEXT_MUTED);
        return;
    };

    // Fit the texture into the available space, preserving aspect ratio,
    // centered — same behavior as the old `<canvas>`'s CSS `object-fit`.
    let tex_size = handle.size_vec2();
    let avail = ui.available_size();
    let tex_aspect = tex_size.x / tex_size.y.max(1.0);
    let avail_aspect = avail.x / avail.y.max(1.0);
    let size = if avail_aspect > tex_aspect { egui::vec2(avail.y * tex_aspect, avail.y) } else { egui::vec2(avail.x, avail.x / tex_aspect) };

    ui.centered_and_justified(|ui| {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        ui.painter()
            .image(handle.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        forward_input(ui, state, &response, rect, tex_size);
        flash(ui, state, rect);
    });
}

/// A short fade over the game that says a screenshot was taken. Only on screen: the picture is saved from the frame itself.
fn flash(ui: &mut Ui, state: &EditorState, rect: egui::Rect) {
    const SECONDS: f32 = 0.35;
    let Some(age) = state
        .screenshot_at
        .map(|at| at.elapsed().as_secs_f32())
        .filter(|age| *age < SECONDS)
    else {
        return;
    };
    ui.painter()
        .rect_filled(rect, 0.0, theme::CREAM.gamma_multiply(0.8 * (1.0 - age / SECONDS)));
    ui.ctx().request_repaint();
}

/// Forwards pointer/keyboard events from the viewport widget to the running
/// game via `EditorState::send_input` (a no-op unless `mode == Playing`, same
/// guard the old `api.sendInput` callers had). Codes are translated to curio's
/// own `ButtonCode`/`AxisCode` space here, at the egui boundary.
fn forward_input(ui: &mut Ui, state: &mut EditorState, response: &egui::Response, rect: egui::Rect, tex_size: egui::Vec2) {
    use crate::input_codes::{egui_key_to_button_code, modifier_buttons};
    use crate::runner::InputEvent;

    if let Some(pos) = response.hover_pos() {
        let local = pos - rect.min;
        // the image is drawn fitted in egui points; the game reads the cursor in frame pixels
        let fit = rect.size();
        let cursor = if fit.x > 0.0 && fit.y > 0.0 { egui::vec2(local.x * tex_size.x / fit.x, local.y * tex_size.y / fit.y) } else { local };
        state.send_input(InputEvent::Axis { code: AxisCode::Cursor, x: cursor.x, y: cursor.y });
    }

    // press/release per pointer button. egui reports these globally, so a
    // press is only forwarded when it started inside the viewport; releases
    // are always forwarded so the game can never get a stuck button from a
    // drag-release outside the viewport. (`clicked_by` fires on release, so
    // the old version that used it as "press" never released the button.)
    for (button, code) in [(egui::PointerButton::Primary, ButtonCode::MousePrimary), (egui::PointerButton::Secondary, ButtonCode::MouseSecondary)] {
        let (pressed, released, press_origin) = ui.input(|i| (i.pointer.button_pressed(button), i.pointer.button_released(button), i.pointer.press_origin()));
        if pressed && press_origin.is_some_and(|p| rect.contains(p)) {
            state.send_input(InputEvent::Button { code, pressed: true });
        }
        if released {
            state.send_input(InputEvent::Button { code, pressed: false });
        }
    }

    // modifiers come as state, not events; losing focus lets go of them
    let modifiers = if response.has_focus() { ui.input(|i| i.modifiers) } else { egui::Modifiers::NONE };
    if state.mode == EditorMode::Playing {
        let before = modifier_buttons(state.sent_modifiers);
        for ((code, now), (_, before)) in modifier_buttons(modifiers).into_iter().zip(before) {
            if now != before {
                state.send_input(InputEvent::Button { code, pressed: now });
            }
        }
        state.sent_modifiers = modifiers;
    }

    if response.has_focus() || response.clicked() {
        response.request_focus();
    }
    if response.has_focus() {
        // without the lock egui drops focus on Escape and moves it on Tab/arrows, so the game never sees them.
        // set after `request_focus`, which resets the filter.
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            )
        });
        ui.input(|i| {
            for event in &i.events {
                if let egui::Event::Key { physical_key, pressed, .. } = event {
                    if let Some(key) = physical_key {
                        if let Some(code) = egui_key_to_button_code(*key) {
                            state.send_input(InputEvent::Button { code, pressed: *pressed });
                        }
                    }
                }
            }
        });
    }
}
