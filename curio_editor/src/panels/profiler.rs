use crate::panels::widgets;
use crate::runner::PROFILE_HISTORY_LEN;
use crate::state::EditorState;
use crate::theme;
use curio_core::{GpuProfile, PassCounts, ProfileSample};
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
            pass_table(ui, &profile.passes, gpu);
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
    let total = PassCounts::total(&profile.passes);
    let mesh = profile
        .passes
        .iter()
        .find(|x| x.name == "mesh")
        .cloned()
        .unwrap_or_default();
    let stats = &state.stats;
    let bytes = |bytes: Option<u64>| bytes.map_or("unavailable".to_string(), |b| format!("{:.0} MB", b as f64 / 1_048_576.0));
    let facts = [
        ("FPS", format!("{:.0}", stats.fps), "Frames per second over the last half second"),
        ("Draw calls", total.draws.to_string(), "Every draw the engine sent to the GPU in this frame"),
        ("1% low", format!("{:.0}", stats.low_fps), "Frame rate over the slowest 1% of the last 15 seconds"),
        ("Meshes", mesh.instances.to_string(), "Mesh instances drawn by the 3D pass"),
        ("Longest gap", format!("{:.1} ms", stats.worst_ms), "The longest time between two frames in the last 15 seconds"),
        ("Batches", mesh.draws.to_string(), "Draw calls those meshes took: fewer means more were drawn together"),
        ("CPU", ms(profile.total_micros), "CPU time of this frame"),
        ("Triangles", short_count(total.triangles), "Triangles sent to the GPU in this frame, in every pass"),
        ("GPU", gpu, "GPU time of the newest frame measured"),
        ("Memory", bytes(stats.memory), "The editor and the game together: they are one process"),
        ("CPU mean", ms(mean), "Over the frames in the graph"),
        ("CPU max", ms(max), "Over the frames in the graph"),
        ("Frame", profile.frame.to_string(), "Frames since the game started"),
    ];
    let count = if ui.available_width() < 330.0 { 1 } else { 2 };
    ui.columns(count, |columns| {
        for (i, (name, value, tooltip)) in facts.iter().enumerate() {
            let ui = &mut columns[i % count];
            let top = ui.cursor().min;
            widgets::values(ui, 0, name, std::slice::from_ref(value));
            let row = egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top()));
            ui.interact(row, ui.id().with(name), egui::Sense::hover())
                .on_hover_text(*tooltip);
        }
    });
}

/// What each kind of pass drew, with the GPU time of the timed passes that belong to it.
fn pass_table(ui: &mut Ui, passes: &[PassCounts], gpu: Option<&GpuProfile>) {
    if passes.is_empty() {
        return;
    }
    let cells = |ui: &mut Ui, texts: [String; 5], color: egui::Color32| {
        widgets::row(ui, |ui| {
            let rect = ui.max_rect();
            let font = egui::TextStyle::Body.resolve(ui.style());
            let column = rect.width() / 5.0;
            for (i, text) in texts.into_iter().enumerate() {
                let (x, align) = if i == 0 { (rect.left(), egui::Align2::LEFT_CENTER) } else { (rect.left() + column * (i + 1) as f32, egui::Align2::RIGHT_CENTER) };
                ui.painter()
                    .text(egui::pos2(x, rect.center().y), align, text, font.clone(), color);
            }
        });
    };
    cells(ui, ["Pass", "Draws", "Inst", "Tris", "GPU ms"].map(str::to_string), theme::TEXT_MUTED);
    let mut sorted: Vec<&PassCounts> = passes.iter().collect();
    sorted.sort_by(|a, b| b.draws.cmp(&a.draws).then(a.name.cmp(&b.name)));
    for pass in sorted {
        let time = gpu
            .and_then(|gpu| pass_micros(gpu, &pass.name))
            .map_or("-".to_string(), |micros| format!("{:.2}", micros / 1000.0));
        cells(ui, [title_case(&pass.name), pass.draws.to_string(), short_count(pass.instances), short_count(pass.triangles), time], theme::TEXT_PRIMARY);
    }
    if passes.iter().any(|x| x.name == "particles") {
        widgets::note(ui, "Particles are drawn inside the mesh pass, which holds their GPU time.", theme::TEXT_MUTED);
    }
}

/// The time of every timed pass drawing `name`. The names come from the render plugin: "3d", "shadow seat 0", "post bloom".
fn pass_micros(gpu: &GpuProfile, name: &str) -> Option<f64> {
    let prefixes: &[&str] = match name {
        "mesh" => &["3d"],
        "shadow" => &["shadow", "point shadow"],
        "particles" => return None,
        other => &[other],
    };
    let times: Vec<f64> = gpu
        .samples
        .iter()
        .flat_map(|plugin| plugin.children.iter())
        .filter(|sample| prefixes.iter().any(|p| sample.name.starts_with(p)))
        .map(|sample| sample.micros)
        .collect();
    (!times.is_empty()).then(|| times.iter().sum())
}

fn title_case(name: &str) -> String {
    if name == "ui" {
        return "UI".to_string();
    }
    let mut chars = name.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn short_count(n: u64) -> String {
    match n {
        0..10_000 => n.to_string(),
        10_000..1_000_000 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.2}M", n as f64 / 1e6),
    }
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
