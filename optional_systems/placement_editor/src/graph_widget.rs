//! Needs and likes edited over a graph of how often the map has each value in this space.
use crate::colours;
use curio_editor_api::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use placement_core::Like;

struct Graph {
    rect: Rect,
    response: egui::Response,
}

impl Graph {
    fn new(ui: &mut Ui, bars: Option<&Vec<u32>>, inside: &dyn Fn(f32) -> f32) -> Graph {
        let width = ui.available_width().clamp(120.0, 260.0);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 54.0), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
        let Some(bars) = bars else {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "no values here", egui::FontId::proportional(11.0), ui.visuals().weak_text_color());
            return Graph { rect, response };
        };
        // roots, so a few squares still show beside many
        let most = (bars.iter().copied().max().unwrap_or(1).max(1) as f32).sqrt();
        let step = rect.width() / bars.len() as f32;
        for (i, count) in bars.iter().enumerate().filter(|x| *x.1 > 0) {
            let t = (i as f32 + 0.5) / bars.len() as f32;
            let height = ((*count as f32).sqrt() / most * (rect.height() - 6.0)).max(2.0);
            let left = rect.left() + i as f32 * step;
            let bar = Rect::from_min_max(Pos2::new(left, rect.bottom() - height), Pos2::new(left + step - 0.5, rect.bottom()));
            painter.rect_filled(bar, CornerRadius::ZERO, colours::mix(Color32::from_gray(70), colours::heat(t), inside(t)));
        }
        Graph { rect, response }
    }

    fn x(&self, value: f32) -> f32 {
        self.rect.left() + value * self.rect.width()
    }

    fn pointer(&self) -> Option<f32> {
        self.response
            .interact_pointer_pos()
            .map(|p| ((p.x - self.rect.left()) / self.rect.width()).clamp(0.0, 1.0))
    }
}

fn tidy(x: f32) -> f32 {
    (x * 100.0).round() / 100.0
}

/// A range to drag: either end, or both from between them. True when it changed.
pub fn range(ui: &mut Ui, bars: Option<&Vec<u32>>, range: &mut [f32; 2]) -> bool {
    let before = *range;
    let [low, high] = *range;
    let graph = Graph::new(ui, bars, &|t| if (low..=high).contains(&t) { 1.0 } else { 0.0 });
    let painter = ui.painter_at(graph.rect.expand(3.0));
    let caught = Rect::from_min_max(Pos2::new(graph.x(low), graph.rect.top()), Pos2::new(graph.x(high), graph.rect.bottom()));
    painter.rect_filled(caught, 0.0, Color32::from_white_alpha(18));
    for x in *range {
        painter.line_segment([Pos2::new(graph.x(x), graph.rect.top()), Pos2::new(graph.x(x), graph.rect.bottom())], Stroke::new(2.0_f32, colours::MARKED));
    }
    // what is held: 0 the low end, 1 the high end, 2 both; and where it was taken
    let id = graph.response.id.with("held");
    let mut held: Option<(u8, f32)> = ui.data(|d| d.get_temp(id)).flatten();
    if let Some(at) = graph.pointer() {
        if graph.response.drag_started() || graph.response.clicked() {
            let near = 9.0 / graph.rect.width();
            let which = if at > low + near && at < high - near {
                2
            } else if (at - low).abs() < (at - high).abs() || at < low {
                0
            } else {
                1
            };
            held = Some((which, at));
        }
        match held {
            Some((0, _)) if !graph.response.clicked() || at < low => range[0] = tidy(at).min(high),
            Some((1, _)) if !graph.response.clicked() || at > high => range[1] = tidy(at).max(low),
            Some((2, from)) if graph.response.dragged() => {
                let by = (at - from).clamp(-low, 1.0 - high);
                *range = [tidy(low + by), tidy(high + by)];
                if *range != before {
                    held = Some((2, at));
                }
            }
            _ => {}
        }
    }
    if !graph.response.dragged() {
        held = None;
    }
    ui.data_mut(|d| d.insert_temp(id, held));
    graph
        .response
        .on_hover_text("Drag either end of the range, or both from between them. The bars are how many squares have each value");
    ui.horizontal(|ui| {
        for (i, name) in ["low", "high"].into_iter().enumerate() {
            ui.label(RichText::new(name).small().weak());
            ui.add(
                egui::DragValue::new(&mut range[i])
                    .speed(0.005)
                    .range(0.0..=1.0),
            );
        }
        if range[0] > range[1] {
            // an end that is typed past the other takes it along
            if range[0] != before[0] { range[1] = range[0] } else { range[0] = range[1] }
        }
        let share = share(bars, *range);
        let text = RichText::new(match share {
            Some(x) if x > 0.0 && x < 0.01 => "under 1% of squares".to_string(),
            Some(x) => format!("{:.0}% of squares", x * 100.0),
            None => String::new(),
        })
        .small();
        ui.label(if share == Some(0.0) { text.color(colours::WARNING) } else { text.weak() });
    });
    *range != before
}

// how much of the space the range catches, by the graph's bars
fn share(bars: Option<&Vec<u32>>, [low, high]: [f32; 2]) -> Option<f32> {
    let bars = bars?;
    let all: u32 = bars.iter().sum();
    let count = bars.len() as f32;
    let caught: u32 = bars
        .iter()
        .enumerate()
        .filter(|(i, _)| (*i as f32 + 1.0) / count >= low && *i as f32 / count <= high)
        .map(|x| x.1)
        .sum();
    Some(caught as f32 / all.max(1) as f32)
}

/// A peak to drag, and how much it matters. True when it changed.
pub fn peak(ui: &mut Ui, bars: Option<&Vec<u32>>, like: &mut Like) -> bool {
    let before = *like;
    let graph = Graph::new(ui, bars, &|t| before.factor(t));
    let painter = ui.painter_at(graph.rect.expand(4.0));
    let mut steps: Vec<f32> = (0..=40).map(|i| i as f32 / 40.0).chain([like.at]).collect();
    steps.sort_by(f32::total_cmp);
    let line: Vec<Pos2> = steps
        .into_iter()
        .map(|t| Pos2::new(graph.x(t), graph.rect.bottom() - before.factor(t) * (graph.rect.height() - 6.0)))
        .collect();
    painter.add(egui::Shape::line(line, Stroke::new(1.5_f32, colours::MARKED)));
    painter.circle_filled(Pos2::new(graph.x(like.at), graph.rect.top() + 6.0), 4.0, colours::MARKED);
    if let Some(at) = graph
        .pointer()
        .filter(|_| graph.response.dragged() || graph.response.clicked())
    {
        like.at = tidy(at);
    }
    graph
        .response
        .on_hover_text("Drag the peak to the value the rule likes best. The line is what a square's score is multiplied by");
    ui.horizontal(|ui| {
        ui.label(RichText::new("at").small().weak());
        ui.add(
            egui::DragValue::new(&mut like.at)
                .speed(0.005)
                .range(0.0..=1.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("weight").small().weak());
        ui.add(egui::Slider::new(&mut like.weight, 0.0..=1.0))
            .on_hover_text("How much it cares: 0 not at all, 1 leaves nothing where the map is as far off as it can be");
    });
    *like != before
}
