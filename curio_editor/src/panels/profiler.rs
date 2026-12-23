use crate::panels::widgets;
use crate::runner::PROFILE_HISTORY_LEN;
use crate::state::EditorState;
use crate::theme;
use curio_core::{GpuProfile, ProfileSample};
use eframe::egui::{self, RichText, Ui};

// the 60 fps budget, drawn as a line on the frame graph
const BUDGET_MICROS: f64 = 16_667.0;
// below this width the CPU and GPU trees stack instead of sharing the row
const SIDE_BY_SIDE_WIDTH: f32 = 640.0;

pub fn show(ui: &mut Ui, state: &mut EditorState) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let slowest = state.profiler_show_slowest;
    let (profile, gpu) = if slowest { (&state.slowest_profile, state.slowest_gpu_profile.as_ref()) } else { (&state.profile, state.gpu_profile.as_ref()) };
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            summary(ui, state);
            frame_graph(ui, &state.profile_history, if slowest { state.slowest_index } else { None });
            if ui.available_width() >= SIDE_BY_SIDE_WIDTH {
                ui.columns(2, |columns| {
                    cpu_tree(&mut columns[0], &profile.samples, profile.total_micros);
                    gpu_tree(&mut columns[1], gpu);
                });
            } else {
                cpu_tree(ui, &profile.samples, profile.total_micros);
                gpu_tree(ui, gpu);
            }
        });
}

pub fn header_buttons(ui: &mut Ui, state: &mut EditorState) {
    let label = if state.profiler_frozen { "Resume" } else { "Freeze" };
    if widgets::tab(ui, label, state.profiler_frozen)
        .on_hover_text("Hold the numbers still")
        .clicked()
    {
        state.profiler_frozen = !state.profiler_frozen;
    }
    if widgets::tab(ui, "Slowest", state.profiler_show_slowest)
        .on_hover_text("Show the slowest frame of the graph instead of the latest")
        .clicked()
    {
        state.profiler_show_slowest = !state.profiler_show_slowest;
    }
}

fn summary(ui: &mut Ui, state: &EditorState) {
    let (profile, gpu) = if state.profiler_show_slowest { (&state.slowest_profile, &state.slowest_gpu_profile) } else { (&state.profile, &state.gpu_profile) };
    let gpu = match gpu {
        Some(gpu) if gpu.is_measured() => ms(gpu.total_micros),
        Some(gpu) if !gpu.available => "unavailable".to_string(),
        _ => "none yet".to_string(),
    };
    let history = &state.profile_history;
    let mean = history.iter().sum::<f64>() / history.len().max(1) as f64;
    let max = history.iter().cloned().fold(0.0, f64::max);
    let facts = [("FPS", format!("{:.0}", state.stats.fps)), ("Frame", profile.frame.to_string()), ("CPU", ms(profile.total_micros)), ("CPU mean", ms(mean)), ("GPU", gpu), ("CPU max", ms(max))];
    let count = if ui.available_width() < 330.0 { 1 } else { 2 };
    ui.columns(count, |columns| {
        for (i, (name, value)) in facts.iter().enumerate() {
            widgets::values(&mut columns[i % count], 0, name, std::slice::from_ref(value));
        }
    });
}

fn cpu_tree(ui: &mut Ui, samples: &[ProfileSample], total: f64) {
    widgets::section(ui, None, "CPU", true, |_| {});
    if samples.is_empty() {
        widgets::note(ui, "No frames profiled yet: press Play", theme::TEXT_MUTED);
    }
    for sample in sorted(samples) {
        sample_tree(ui, sample, total, format!("cpu/{}", sample.name), 0);
    }
}

/// Time per rendering pass on the GPU, measured a frame or more after the passes ran.
fn gpu_tree(ui: &mut Ui, gpu: Option<&GpuProfile>) {
    widgets::section(ui, None, "GPU", true, |_| {});
    let message = match gpu {
        None => Some("No GPU timing reported yet"),
        Some(gpu) if !gpu.available => Some("GPU timing unavailable: this device has no timestamp-query support"),
        Some(gpu) if !gpu.is_measured() => Some("Waiting for GPU pass times"),
        Some(_) => None,
    };
    if let Some(message) = message {
        widgets::note(ui, message, theme::TEXT_MUTED);
        return;
    }
    let Some(gpu) = gpu else {
        return;
    };
    for sample in sorted(&gpu.samples) {
        sample_tree(ui, sample, gpu.total_micros, format!("gpu/{}", sample.name), 0);
    }
}

/// One bar per frame, scaled so the 60 fps budget sits halfway unless a frame goes over it.
/// `highlight` marks one frame's bar, the one whose profile is shown.
fn frame_graph(ui: &mut Ui, history: &[f64], highlight: Option<usize>) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), egui::Sense::hover());
    let rect = rect.shrink2(egui::vec2(9.0, 6.0));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme::BG_PRIMARY);

    let peak = history.iter().cloned().fold(BUDGET_MICROS * 2.0, f64::max);
    let bar_width = rect.width() / PROFILE_HISTORY_LEN as f32;
    let start = PROFILE_HISTORY_LEN.saturating_sub(history.len());
    for (i, micros) in history.iter().enumerate() {
        let height = (micros / peak) as f32 * rect.height();
        let x = rect.left() + (start + i) as f32 * bar_width;
        let bar = egui::Rect::from_min_max(egui::pos2(x, rect.bottom() - height), egui::pos2(x + bar_width.max(1.0), rect.bottom()));
        let color = if highlight == Some(i) {
            theme::CREAM
        } else if *micros > BUDGET_MICROS {
            theme::RED
        } else {
            theme::ACCENT
        };
        painter.rect_filled(bar, 0.0, color);
    }

    let budget_y = rect.bottom() - (BUDGET_MICROS / peak) as f32 * rect.height();
    painter.line_segment([egui::pos2(rect.left(), budget_y), egui::pos2(rect.right(), budget_y)], egui::Stroke::new(1.0_f32, theme::TEXT_MUTED));
    response.on_hover_text("CPU time per frame (update, tick and render). The line is the 60 fps budget, red bars are over it.");
}

fn sample_tree(ui: &mut Ui, sample: &ProfileSample, total: f64, path: String, depth: usize) {
    let id = egui::Id::new(("profiler", &path));
    let has_children = !sample.children.is_empty();
    let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(depth < 3);
    let share = if total > 0.0 { (sample.micros / total).clamp(0.0, 1.0) } else { 0.0 };

    let (row, toggled) = widgets::tree_row(ui, id, depth, false, has_children.then_some(open), |ui| {
        widgets::right(ui, |ui| {
            ui.label(RichText::new(format!("{:>5.1}%", share * 100.0)).color(theme::TEXT_MUTED));
            ui.label(ms(sample.micros));
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                widgets::row_label(ui, &short_name(&sample.name), theme::TEXT_PRIMARY);
            });
        });
    });
    let bar = egui::Rect::from_min_max(egui::pos2(row.rect.left() + 9.0, row.rect.bottom() - 2.0), row.rect.max - egui::vec2(9.0, 0.0));
    ui.painter()
        .rect_filled(bar.with_max_x(bar.left() + bar.width() * share as f32), 0.0, theme::ACCENT.gamma_multiply(0.6));
    if has_children && (toggled || row.clicked()) {
        ui.data_mut(|d| d.insert_temp(id, !open));
    }
    row.on_hover_text(&sample.name);

    if has_children && open {
        for child in sorted(&sample.children) {
            sample_tree(ui, child, total, format!("{}/{}", path, child.name), depth + 1);
        }
    }
}

/// Heaviest first, so the work worth looking at is at the top.
fn sorted(samples: &[ProfileSample]) -> Vec<&ProfileSample> {
    let mut out: Vec<&ProfileSample> = samples.iter().collect();
    out.sort_by(|a, b| b.micros.total_cmp(&a.micros));
    out
}

/// Habit names are type paths: `game::habits::MovePlayer` shows as `MovePlayer`, and the common
/// `rendering_image::habit::habit_update::Instance` as `rendering_image::habit_update` since many crates reuse the module name.
fn short_name(name: &str) -> String {
    let parts: Vec<&str> = name.split("::").collect();
    match parts.as_slice() {
        [krate, .., module, "Instance"] => format!("{}::{}", krate, module),
        [.., last] => last.to_string(),
        [] => name.to_string(),
    }
}

fn ms(micros: f64) -> String {
    format!("{:.2} ms", micros / 1000.0)
}
