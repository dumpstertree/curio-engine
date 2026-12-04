use crate::state::{CompileStatus, EditorMode, EditorState, LogLevel};
use crate::theme;
use curio_core::{AxisCode, ButtonCode};
use eframe::egui::{self, RichText, Ui};

const RESOLUTIONS: &[&str] = &["1280x720", "1920x1080", "2560x1440"];

/// Strips ANSI escape sequences (`ESC[...m`) emitted by the `colored` crate.
/// The original TS console overlay parsed these into colored spans; that's
/// left as a follow-up (see doc comment on `console_overlay`) — for now the
/// text is just de-escaped so it's at least readable.
fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for c2 in chars.by_ref() {
                if c2 == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn show(ui: &mut Ui, state: &mut EditorState) {
    ui.vertical(|ui| {
        ui.set_width(ui.available_width());

        viewport_toolbar(ui, state);
        ui.add_space(4.0);

        let viewport_height = (ui.available_height() - 44.0).max(120.0); // leave room for play bar
        egui::Frame::NONE.fill(theme::BG_TERTIARY).show(ui, |ui| {
            // Both min *and* max are pinned here so this frame can never grow
            // past the space we budgeted for it — without the max bound,
            // `centered_and_justified` calls inside `viewport()` (used for
            // both the "Press Play" placeholder and the game texture) would
            // happily expand to fill *all* remaining vertical space in the
            // outer vertical layout, pushing `play_bar` below the visible
            // area the moment its content changed shape (e.g. on Play).
            ui.set_min_size(egui::vec2(ui.available_width(), viewport_height));
            ui.set_max_height(viewport_height);
            viewport(ui, state);
        });

        compile_error_modal(ui, state);

        ui.add_space(4.0);
        play_bar(ui, state);
    });
}

// ── Viewport toolbar ────────────────────────────────────────────────────────

fn viewport_toolbar(ui: &mut Ui, state: &mut EditorState) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Resolution")
                .small()
                .color(theme::TEXT_SECONDARY),
        );
        egui::ComboBox::from_id_salt("resolution_dropdown")
            .selected_text(RESOLUTIONS[0])
            .show_ui(ui, |ui| {
                for r in RESOLUTIONS {
                    ui.selectable_label(false, *r);
                }
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if state.console_open {
                "Console (open)".to_string()
            } else if state.unread_logs > 0 {
                format!("Console ({})", state.unread_logs.min(99))
            } else {
                "Console".to_string()
            };
            let btn = egui::Button::new(label).fill(if state.console_open { theme::BG_ACTIVE } else { theme::BG_TERTIARY });
            if ui.add(btn).clicked() {
                state.toggle_console();
            }
            let btn = egui::Button::new("Profiler").fill(if state.profiler_open { theme::BG_ACTIVE } else { theme::BG_TERTIARY });
            if ui.add(btn).clicked() {
                state.profiler_open = !state.profiler_open;
            }
        });
    });
}

// ── Viewport body ───────────────────────────────────────────────────────────

fn viewport(ui: &mut Ui, state: &mut EditorState) {
    // Captured before any content is added: `show()` already pinned this
    // ui's min *and* max size to the viewport's budgeted rect, so this is
    // exactly the center-viewport area (not the whole window) — used below
    // to confine the console overlay to it instead of the full screen.
    let viewport_rect = ui.max_rect();

    if state.mode == EditorMode::Stopped {
        // `centered_and_justified` + a nested `vertical_centered` wasn't
        // reliably centering this block vertically (nesting a real
        // vertical layout inside a "center a single child" layout is
        // fragile). Instead, compute the block's own rect directly and
        // place a child ui exactly there — guaranteed correct regardless
        // of layout nesting.
        let block_size = egui::vec2(viewport_rect.width(), 66.0);
        let block_rect = egui::Rect::from_center_size(viewport_rect.center(), block_size);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(block_rect), |ui| {
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                let painter = ui.painter_at(rect);
                painter.circle_stroke(rect.center(), 17.0, egui::Stroke::new(1.2, theme::TEXT_MUTED));
                let c = rect.center();
                painter.add(egui::Shape::convex_polygon(vec![c + egui::vec2(-4.0, -7.0), c + egui::vec2(10.0, 0.0), c + egui::vec2(-4.0, 7.0)], theme::TEXT_MUTED, egui::Stroke::NONE));
                ui.add_space(6.0);
                ui.label(RichText::new("Press Play to launch").color(theme::TEXT_MUTED));
            });
        });
    } else {
        game_texture(ui, state);
    }

    console_overlay(ui, state, viewport_rect);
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
    }

    let Some(handle) = state.game_texture_handle.clone() else {
        // Runner thread hasn't rendered a frame yet (e.g. the instant after
        // pressing Play, before the plugin finishes loading).
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("Waiting for first frame...").color(theme::TEXT_MUTED));
        });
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
    });
}

/// Forwards pointer/keyboard events from the viewport widget to the running
/// game via `EditorState::send_input` (a no-op unless `mode == Playing`, same
/// guard the old `api.sendInput` callers had). Codes are translated to curio's
/// own `ButtonCode`/`AxisCode` space here, at the egui boundary.
fn forward_input(ui: &mut Ui, state: &mut EditorState, response: &egui::Response, rect: egui::Rect, tex_size: egui::Vec2) {
    use crate::input_codes::egui_key_to_button_code;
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

// ── Console overlay ─────────────────────────────────────────────────────────

fn console_overlay(ui: &mut Ui, state: &EditorState, viewport_rect: egui::Rect) {
    if !state.console_open {
        return;
    }
    // Anchored to the viewport's own bottom-left corner (not the screen's),
    // and clamped to stay within it, so the console sits inside the center
    // viewport instead of spilling over the side panels/status bar.
    egui::Area::new("console_overlay".into())
        .fixed_pos(viewport_rect.left_bottom())
        .pivot(egui::Align2::LEFT_BOTTOM)
        .constrain_to(viewport_rect)
        .show(ui.ctx(), |ui| {
            egui::Frame::NONE
                .fill(theme::BG_PRIMARY.gamma_multiply(0.96))
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.set_width(viewport_rect.width());
                    ui.set_max_height(220.0_f32.min(viewport_rect.height()));
                    egui::ScrollArea::vertical()
                        .stick_to_bottom(true)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if state.logs.is_empty() {
                                ui.weak("No output yet");
                            }
                            for line in &state.logs {
                                let color = match line.level {
                                    LogLevel::Error => theme::RED,
                                    LogLevel::Warn => theme::YELLOW,
                                    LogLevel::Info => theme::BLUE,
                                };
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&line.time)
                                            .monospace()
                                            .small()
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.label(
                                        RichText::new(strip_ansi(&line.message))
                                            .monospace()
                                            .small()
                                            .color(color),
                                    );
                                });
                            }
                        });
                });
        });
}

// ── Compile error modal ─────────────────────────────────────────────────────

fn compile_error_modal(ui: &mut Ui, state: &mut EditorState) {
    if state.compile_status != CompileStatus::Error || state.compile_error.is_empty() {
        return;
    }
    let mut open = true;
    egui::Window::new("Compile Failed")
        .collapsible(false)
        .resizable(true)
        .open(&mut open)
        .show(ui.ctx(), |ui| {
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(&state.compile_error)
                            .monospace()
                            .color(theme::RED),
                    );
                });
        });
    if !open {
        state.compile_error.clear();
    }
}

// ── Play bar ─────────────────────────────────────────────────────────────────

fn play_bar(ui: &mut Ui, state: &mut EditorState) {
    ui.vertical_centered(|ui| {
        ui.horizontal(|ui| {
            let playing = state.mode == EditorMode::Playing;
            let paused = state.mode == EditorMode::Paused;
            let stopped = state.mode == EditorMode::Stopped;

            // `play()` always recompiles and starts a fresh run, so it must
            // only be clickable when actually stopped. It used to also be
            // enabled while Paused — clicking it there triggered a full
            // recompile instead of the resume the button visually implied.
            // Resuming from Paused is the Pause/Resume button's job below.
            if ui
                .add_enabled(stopped, egui::Button::new(RichText::new("Play").color(if playing { theme::PLAY } else { theme::TEXT_PRIMARY })))
                .clicked()
            {
                state.play();
            }
            if ui
                .add_enabled(!stopped, egui::Button::new(if paused { "Resume" } else { "Pause" }))
                .clicked()
            {
                state.pause();
            }
            if ui
                .add_enabled(!stopped, egui::Button::new("Stop"))
                .clicked()
            {
                state.stop();
            }
            // Playing/Paused/Stopped mode is already surfaced in the global
            // status bar (see `status_bar.rs`) — no need to duplicate it here.
        });
    });
}
