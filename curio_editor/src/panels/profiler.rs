use crate::runner::PROFILE_HISTORY_LEN;
use crate::state::EditorState;
use crate::theme;
use curio_core::{GpuProfile, ProfileSample};
use eframe::egui::{self, RichText, Ui};

// the 60 fps budget, drawn as a line on the frame graph
const BUDGET_MICROS: f64 = 16_667.0;
const NAME_WIDTH: f32 = 320.0;
const TIME_WIDTH: f32 = 110.0;

pub fn show(ui: &mut Ui, state: &mut EditorState) {
    header(ui, state);
    ui.add_space(4.0);
    let highlight = if state.profiler_show_slowest { state.slowest_index } else { None };
    frame_graph(ui, &state.profile_history, highlight);
    ui.add_space(6.0);

    let profile = if state.profiler_show_slowest { &state.slowest_profile } else { &state.profile };
    let gpu = if state.profiler_show_slowest { &state.slowest_gpu_profile } else { &state.gpu_profile };
    ui.columns(2, |columns| {
        cpu_tree(&mut columns[0], &profile.samples, profile.total_micros);
        gpu_tree(&mut columns[1], gpu.as_ref());
    });
}

fn cpu_tree(ui: &mut Ui, samples: &[ProfileSample], total: f64) {
    ui.label(RichText::new("CPU").strong().color(theme::TEXT_SECONDARY));
    egui::ScrollArea::vertical()
        .id_salt("profiler cpu")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if samples.is_empty() {
                ui.label(RichText::new("No frames profiled yet: press Play").color(theme::TEXT_MUTED));
                return;
            }
            let left = ui.cursor().min.x;
            for sample in sorted(samples) {
                sample_tree(ui, sample, total, left, sample.name.clone(), 0);
            }
        });
}

/// Time per rendering pass on the GPU, measured a frame or more after the passes ran.
fn gpu_tree(ui: &mut Ui, gpu: Option<&GpuProfile>) {
    ui.label(RichText::new("GPU").strong().color(theme::TEXT_SECONDARY))
        .on_hover_text("GPU time per rendering pass from timestamp queries; it arrives a frame or more after the frame ran");
    egui::ScrollArea::vertical()
        .id_salt("profiler gpu")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let message = match gpu {
                None => Some("No GPU timing reported yet"),
                Some(gpu) if !gpu.available => Some("GPU timing unavailable: this device has no timestamp-query support"),
                Some(gpu) if !gpu.is_measured() => Some("Waiting for GPU pass times"),
                Some(_) => None,
            };
            if let Some(message) = message {
                ui.label(RichText::new(message).color(theme::TEXT_MUTED));
                return;
            }
            let Some(gpu) = gpu else {
                return;
            };
            let left = ui.cursor().min.x;
            for sample in sorted(&gpu.samples) {
                sample_tree(ui, sample, gpu.total_micros, left, format!("gpu/{}", sample.name), 0);
            }
        });
}

fn header(ui: &mut Ui, state: &mut EditorState) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Profiler")
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.separator();
        let (profile, which) = if state.profiler_show_slowest { (&state.slowest_profile, "slowest frame") } else { (&state.profile, "frame") };
        ui.label(RichText::new(format!("{} {}", which, profile.frame)).color(theme::TEXT_SECONDARY));
        ui.label(RichText::new(format!("{} CPU", ms(profile.total_micros))).color(theme::TEXT_PRIMARY));
        let gpu = if state.profiler_show_slowest { &state.slowest_gpu_profile } else { &state.gpu_profile };
        match gpu {
            Some(gpu) if gpu.is_measured() => {
                ui.label(RichText::new(format!("{} GPU", ms(gpu.total_micros))).color(theme::TEXT_PRIMARY));
            }
            Some(gpu) if !gpu.available => {
                ui.label(RichText::new("GPU timing unavailable").color(theme::TEXT_MUTED));
            }
            _ => {}
        }

        let history = &state.profile_history;
        if !history.is_empty() {
            let mean = history.iter().sum::<f64>() / history.len() as f64;
            let max = history.iter().cloned().fold(0.0, f64::max);
            ui.separator();
            ui.label(RichText::new(format!("mean {}  max {}  over {} frames", ms(mean), ms(max), history.len())).color(theme::TEXT_SECONDARY));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if state.profiler_frozen { "Resume" } else { "Freeze" };
            let btn = egui::Button::new(label).fill(if state.profiler_frozen { theme::BG_ACTIVE } else { theme::BG_TERTIARY });
            if ui.add(btn).clicked() {
                state.profiler_frozen = !state.profiler_frozen;
            }
            let slowest = egui::Button::new("Slowest").fill(if state.profiler_show_slowest { theme::BG_ACTIVE } else { theme::BG_TERTIARY });
            if ui
                .add(slowest)
                .on_hover_text("Show the slowest frame of the graph instead of the latest")
                .clicked()
            {
                state.profiler_show_slowest = !state.profiler_show_slowest;
            }
        });
    });
}

/// One bar per frame, scaled so the 60 fps budget sits halfway unless a frame goes over it.
/// `highlight` marks one frame's bar, the one whose profile is shown.
fn frame_graph(ui: &mut Ui, history: &[f64], highlight: Option<usize>) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, theme::BG_TERTIARY);

    let peak = history.iter().cloned().fold(BUDGET_MICROS * 2.0, f64::max);
    let bar_width = rect.width() / PROFILE_HISTORY_LEN as f32;
    let start = PROFILE_HISTORY_LEN.saturating_sub(history.len());
    for (i, micros) in history.iter().enumerate() {
        let height = (micros / peak) as f32 * rect.height();
        let x = rect.left() + (start + i) as f32 * bar_width;
        let bar = egui::Rect::from_min_max(egui::pos2(x, rect.bottom() - height), egui::pos2(x + bar_width.max(1.0), rect.bottom()));
        let color = if highlight == Some(i) {
            theme::ACCENT
        } else if *micros > BUDGET_MICROS {
            theme::RED
        } else {
            theme::GREEN
        };
        painter.rect_filled(bar, 0.0, color);
    }

    let budget_y = rect.bottom() - (BUDGET_MICROS / peak) as f32 * rect.height();
    painter.line_segment([egui::pos2(rect.left(), budget_y), egui::pos2(rect.right(), budget_y)], egui::Stroke::new(1.0, theme::TEXT_MUTED));
    response.on_hover_text("CPU time per frame (update, tick and render). The line is the 60 fps budget, red bars are over it.");
}

// `left` is where the tree starts, so every row's time and bar columns line up whatever its depth
fn sample_tree(ui: &mut Ui, sample: &ProfileSample, total: f64, left: f32, path: String, depth: usize) {
    if sample.children.is_empty() {
        ui.horizontal(|ui| {
            // line leaves up with the labels of rows that have a toggle
            ui.add_space(ui.spacing().indent);
            sample_row(ui, sample, total, left);
        });
        return;
    }
    let id = ui.make_persistent_id(("profiler", &path));
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, depth < 3)
        .show_header(ui, |ui| sample_row(ui, sample, total, left))
        .body(|ui| {
            for child in sorted(&sample.children) {
                sample_tree(ui, child, total, left, format!("{}/{}", path, child.name), depth + 1);
            }
        });
}

fn sample_row(ui: &mut Ui, sample: &ProfileSample, total: f64, left: f32) {
    let share = if total > 0.0 { (sample.micros / total).clamp(0.0, 1.0) } else { 0.0 };

    let name_width = (NAME_WIDTH - (ui.cursor().min.x - left)).max(40.0);
    let (name_rect, name_response) = ui.allocate_exact_size(egui::vec2(name_width, ui.spacing().interact_size.y), egui::Sense::hover());
    ui.painter()
        .with_clip_rect(name_rect)
        .text(name_rect.left_center(), egui::Align2::LEFT_CENTER, short_name(&sample.name), egui::FontId::proportional(13.0), theme::TEXT_PRIMARY);
    name_response.on_hover_text(&sample.name);

    ui.add_sized(
        egui::vec2(TIME_WIDTH, ui.spacing().interact_size.y),
        egui::Label::new(
            RichText::new(format!("{}  {:>5.1}%", ms(sample.micros), share * 100.0))
                .monospace()
                .color(theme::TEXT_SECONDARY),
        ),
    );

    let bar_width = ui.available_width().max(40.0);
    let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, 10.0), egui::Sense::hover());
    ui.painter().rect_filled(bar_rect, 2.0, theme::BG_TERTIARY);
    let filled = egui::Rect::from_min_size(bar_rect.min, egui::vec2(bar_rect.width() * share as f32, bar_rect.height()));
    ui.painter().rect_filled(filled, 2.0, theme::ACCENT);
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
