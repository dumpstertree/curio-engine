use crate::field_widgets::typed;
use crate::placement_editor::key_of;
use crate::{Part, PlanView, Tool, colours, space_meshes};
use curio_editor_api::egui::{self, Color32, Key, Modifiers, Pos2, RichText, Sense, Ui, Vec2};
use curio_editor_api::{Asset, AssetEditor, Drawing, ViewOptions};
use placement_core::{Fix, Shape, Space, sample_spaces};

/// Draws `.space` files: points, lines and areas, open squares, tags and height.
pub struct SpaceEditor {
    shown: String,
    parsed: Option<(u64, Space, Vec<Fix>)>,
    // what is being changed until the button is let go, so a stroke is saved and undone as one
    stroke: Option<Space>,
    // counts the changes of a stroke, for the picture of the ground
    strokes: u64,
    held: Option<Part>,
    // corners of the line or area being drawn
    corners: Vec<[f32; 2]>,
    tool: Tool,
    shape: Option<String>,
    part: Option<Part>,
    tag: Option<String>,
    brush: f32,
    strength: f32,
    in_3d: bool,
    plan: PlanView,
    frame_next: bool,
}

impl Default for SpaceEditor {
    fn default() -> SpaceEditor {
        SpaceEditor {
            shown: String::new(),
            parsed: None,
            stroke: None,
            strokes: 0,
            held: None,
            corners: vec![],
            tool: Tool::Move,
            shape: None,
            part: None,
            tag: None,
            brush: 1.5,
            strength: 0.5,
            in_3d: false,
            plan: PlanView::default(),
            frame_next: true,
        }
    }
}

impl SpaceEditor {
    fn space(&mut self, asset: &Asset) -> (Space, Vec<Fix>) {
        let hash = key_of(&*asset.text);
        if self.parsed.as_ref().is_none_or(|(h, ..)| *h != hash) {
            let (space, fixes) = Space::read(asset.text);
            self.parsed = Some((hash, space, fixes));
        }
        self.parsed
            .as_ref()
            .map(|x| (x.1.clone(), x.2.clone()))
            .unwrap_or((Space::new(20, 20, 1.0), vec![]))
    }

    fn opened(&mut self, asset: &Asset) {
        let path = asset.path.to_string_lossy();
        if self.shown != path {
            *self = SpaceEditor {
                shown: path.to_string(),
                brush: self.brush,
                strength: self.strength,
                in_3d: self.in_3d,
                ..Default::default()
            };
        }
    }

    pub fn pick(&mut self, tool: Tool) {
        self.corners.clear();
        self.held = None;
        self.tool = tool;
    }

    /// Names the shape that points, lines and areas are added to.
    pub fn choose_shape(&mut self, name: &str) {
        self.shape = Some(name.to_string());
        self.part = None;
    }

    /// The name points, lines and areas go to.
    fn target(&self, space: &Space) -> String {
        self.shape
            .clone()
            .unwrap_or_else(|| free_name(space, "shape"))
    }

    /// What pressing at `at` does with the tool that is picked. True when the space changed.
    pub fn press(&mut self, space: &mut Space, at: [f32; 2], reach: f32) -> bool {
        match self.tool {
            Tool::Move => {
                let found = nearest_part(space, at, reach);
                self.held = found.as_ref().map(|x| x.1);
                self.part = self.held;
                if let Some((name, _)) = found {
                    self.shape = Some(name);
                }
                false
            }
            Tool::Point => {
                let name = self.target(space);
                space.add_shape(Shape::new(&name).point(at[0], at[1], 0.0));
                self.part = space.shape(&name).map(|x| Part::Point(x.points.len() - 1));
                self.shape = Some(name);
                true
            }
            Tool::Line | Tool::Area => {
                self.corners.push(at);
                false
            }
            _ => self.paint(space, at),
        }
    }

    /// Ends the line or area being drawn, when it has corners enough.
    pub fn finish(&mut self, space: &mut Space) -> bool {
        let corners = std::mem::take(&mut self.corners);
        let line = self.tool == Tool::Line;
        if corners.len() < if line { 2 } else { 3 } {
            return false;
        }
        let name = self.target(space);
        let shape = Shape::new(&name);
        space.add_shape(if line { shape.line(&corners) } else { shape.area(&corners) });
        self.shape = Some(name);
        true
    }

    /// Moves what is held to `at`.
    pub fn drag(&mut self, space: &mut Space, at: [f32; 2]) -> bool {
        if self.tool.paints() {
            return self.paint(space, at);
        }
        let (Some(name), Some(part)) = (&self.shape, self.held) else { return false };
        let Some(shape) = space.shapes.iter_mut().find(|x| x.name == *name) else { return false };
        match part {
            Part::Point(i) => shape
                .points
                .get_mut(i)
                .map(|p| (p[0], p[1]) = (at[0], at[1])),
            Part::Line(i, k) => shape
                .lines
                .get_mut(i)
                .and_then(|x| x.get_mut(k))
                .map(|p| *p = at),
            Part::Area(i, k) => shape
                .areas
                .get_mut(i)
                .and_then(|x| x.get_mut(k))
                .map(|p| *p = at),
        }
        .is_some()
    }

    fn paint(&mut self, space: &mut Space, at: [f32; 2]) -> bool {
        let count = space.squares();
        if matches!(self.tool, Tool::Raise | Tool::Lower) && space.height.is_none() {
            space.height = Some(vec![0.0; count]);
        }
        if let Tool::Tag(tag) = &self.tool {
            space.tags.entry(tag.clone()).or_insert(vec![false; count]);
        }
        let mut changed = false;
        let reach = self.brush.max(space.square * 0.5);
        for i in 0..count {
            let [x, z] = space.centre(i);
            let d = (x - at[0]).hypot(z - at[1]);
            // always the square under the pointer, however small the brush
            if d > reach && space.square_at(at) != Some(i) {
                continue;
            }
            let mut mark = |list: &mut Vec<bool>, to: bool| {
                changed |= list[i] != to;
                list[i] = to;
            };
            match &self.tool {
                Tool::Open => mark(&mut space.open, true),
                Tool::Close => mark(&mut space.open, false),
                Tool::Tag(tag) | Tool::Untag(tag) => {
                    if let Some(list) = space.tags.get_mut(tag) {
                        mark(list, matches!(self.tool, Tool::Tag(_)));
                    }
                }
                Tool::Raise | Tool::Lower => {
                    if let Some(height) = &mut space.height {
                        // most in the middle of the brush, so it makes a hill and not a step
                        let t = 1.0 - (d / reach).min(1.0);
                        let by = self.strength * 0.1 * t * t * (3.0 - 2.0 * t);
                        height[i] += if self.tool == Tool::Raise { by } else { -by };
                        changed |= by > 0.0;
                    }
                }
                _ => {}
            }
        }
        changed
    }

    fn delete_part(&mut self, space: &mut Space) -> bool {
        let (Some(name), Some(part)) = (self.shape.clone(), self.part.take()) else { return false };
        self.held = None;
        let Some(shape) = space.shapes.iter_mut().find(|x| x.name == name) else { return false };
        match part {
            Part::Point(i) if i < shape.points.len() => drop(shape.points.remove(i)),
            Part::Line(i, _) if i < shape.lines.len() => drop(shape.lines.remove(i)),
            Part::Area(i, _) if i < shape.areas.len() => drop(shape.areas.remove(i)),
            _ => return false,
        }
        true
    }

    fn toolbar(&mut self, ui: &mut Ui, space: &mut Space) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Frame")
                .on_hover_text("Frame the space (F)")
                .clicked()
            {
                self.frame_next = true;
            }
            ui.selectable_value(&mut self.in_3d, false, "From above");
            ui.selectable_value(&mut self.in_3d, true, "3D")
                .on_hover_text("To look at. Drawing is done from above");
            ui.separator();
            let mut picked = None;
            for (tool, name, help) in [
                (Tool::Move, "Move", "Click a point or a corner to choose it, and drag to move it"),
                (Tool::Point, "Point", "Click to add a point to the chosen shape"),
                (Tool::Line, "Line", "Click each corner; double-click or Enter ends it, Escape gives it up"),
                (Tool::Area, "Area", "Click each corner; double-click or Enter closes it, Escape gives it up"),
                (Tool::Open, "Open", "Paint squares things may go on"),
                (Tool::Close, "Close", "Paint squares nothing may go on"),
                (Tool::Raise, "Raise", "Paint the ground higher"),
                (Tool::Lower, "Lower", "Paint the ground lower"),
            ] {
                if ui
                    .selectable_label(self.tool == tool, name)
                    .on_hover_text(help)
                    .clicked()
                {
                    picked = Some(tool);
                }
            }
            if let Some(tag) = &self.tag {
                for (tool, name) in [(Tool::Tag(tag.clone()), format!("Tag {tag}")), (Tool::Untag(tag.clone()), format!("Untag {tag}"))] {
                    if ui
                        .selectable_label(self.tool == tool, name)
                        .on_hover_text("Paint squares that have the chosen tag, or no longer have it")
                        .clicked()
                    {
                        picked = Some(tool);
                    }
                }
            }
            if let Some(x) = picked {
                self.pick(x);
            }
            if self.tool.paints() {
                ui.separator();
                ui.label("Brush");
                ui.add(egui::Slider::new(&mut self.brush, 0.1..=20.0).logarithmic(true))
                    .on_hover_text("How far it reaches (units)");
                if matches!(self.tool, Tool::Raise | Tool::Lower) {
                    ui.label("Strength");
                    ui.add(egui::Slider::new(&mut self.strength, 0.05..=5.0).logarithmic(true));
                    if ui.button("Flatten").clicked() && space.height.is_some() {
                        space.height = None;
                        changed = true;
                    }
                }
            }
        });
        changed
    }

    fn lists(&mut self, ui: &mut Ui, space: &mut Space) -> bool {
        let mut changed = false;
        ui.label(RichText::new("SHAPES").small().strong());
        for (i, shape) in space.shapes.iter().enumerate() {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().rect_filled(rect, 2.0, colours::nth(i + 1));
                if ui
                    .selectable_label(self.shape.as_ref() == Some(&shape.name), &shape.name)
                    .clicked()
                {
                    self.shape = Some(shape.name.clone());
                    self.part = None;
                }
                let count = shape.points.len() + shape.lines.len() + shape.areas.len();
                ui.label(RichText::new(count.to_string()).small().weak());
            });
        }
        if ui
            .button("+ Add shape")
            .on_hover_text("Then pick Point, Line or Area and draw it. The name is what rules know it by")
            .clicked()
        {
            let name = free_name(space, "shape");
            space.add_shape(Shape::new(&name));
            self.shape = Some(name);
            if !matches!(self.tool, Tool::Point | Tool::Line | Tool::Area) {
                self.pick(Tool::Point);
            }
            changed = true;
        }
        ui.add_space(6.0);
        ui.label(RichText::new("TAGS").small().strong());
        for (tag, squares) in &space.tags {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(self.tag.as_ref() == Some(tag), tag)
                    .on_hover_text("Shown over the space while it is chosen")
                    .clicked()
                {
                    self.tag = if self.tag.as_ref() == Some(tag) { None } else { Some(tag.clone()) };
                    if matches!(self.tool, Tool::Tag(_) | Tool::Untag(_)) {
                        self.tool = Tool::Move;
                    }
                }
                let count = squares.iter().filter(|x| **x).count();
                ui.label(RichText::new(count.to_string()).small().weak());
            });
        }
        if ui.button("+ Add tag").clicked() {
            let name = (1..)
                .map(|n| format!("tag {n}"))
                .find(|x| !space.tags.contains_key(x))
                .unwrap_or_default();
            space
                .tags
                .insert(name.clone(), vec![false; space.squares()]);
            self.tag = Some(name.clone());
            self.pick(Tool::Tag(name));
            changed = true;
        }
        if !space.maps.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("MAPS OF THE GAME").small().strong());
            for name in space.maps.keys() {
                ui.label(name);
            }
        }
        changed
    }

    fn colours<'a>(&'a self, space: &'a Space) -> impl Fn(usize) -> Color32 + 'a {
        let heights = space.height.as_ref().map(|x| {
            let low = x.iter().copied().fold(f32::MAX, f32::min);
            let high = x.iter().copied().fold(f32::MIN, f32::max);
            (x, low, (high - low).max(1e-6))
        });
        let tag = self.tag.as_ref().and_then(|x| space.tags.get(x));
        move |i| {
            let open = space.is_open(i);
            let mut colour = if open { Color32::from_gray(66) } else { Color32::from_gray(26) };
            if let Some((height, low, span)) = &heights {
                colour = colours::mix(colour, Color32::from_gray(if open { 170 } else { 70 }), (height[i] - low) / span);
            }
            if tag.is_some_and(|x| x[i]) {
                colour = colours::mix(colour, colours::nth(1), 0.55);
            }
            colour
        }
    }

    fn centre(&mut self, ui: &mut Ui, asset: &mut Asset, space: &mut Space) -> bool {
        let size = ui.available_size().max(Vec2::splat(80.0));
        if self.in_3d {
            self.show_3d(ui, size, asset, space);
            return false;
        }
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if std::mem::take(&mut self.frame_next) || self.plan.zoom == 0.0 {
            self.plan.frame(space, rect);
        }
        self.plan.navigate(ui, &response, true);
        let mut changed = false;
        let primary = egui::PointerButton::Primary;
        if let Some(pointer) = response.interact_pointer_pos().or(response.hover_pos()) {
            let at = self.plan.from_screen(rect, pointer);
            let pressed = response.contains_pointer() && ui.input(|i| i.pointer.primary_pressed());
            if pressed && self.stroke.is_none() {
                let mut now = space.clone();
                let did = self.press(&mut now, at, 9.0 / self.plan.zoom);
                if did || self.held.is_some() {
                    self.stroke = Some(now);
                    self.strokes += 1;
                }
            } else if response.dragged_by(primary) {
                let mut now = self.stroke.take().unwrap_or_else(|| space.clone());
                if self.drag(&mut now, at) {
                    self.strokes += 1;
                }
                self.stroke = Some(now);
            }
            if response.double_clicked() && !self.corners.is_empty() {
                // the second click put a corner on the first one's
                self.corners.pop();
                changed |= self.finish(space);
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            if let Some(now) = self.stroke.take() {
                changed |= *space != now;
                *space = now;
                self.held = None;
            }
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_gray(16));
        let shown = self.stroke.as_ref().unwrap_or(space);
        let text = self.parsed.as_ref().map_or(0, |x| x.0);
        let key = key_of((text, self.strokes, self.stroke.is_some(), changed, &self.tag));
        let mut plan = std::mem::take(&mut self.plan);
        plan.ground(ui, &painter, rect, shown, key, &self.colours(shown));
        for (i, shape) in shown.shapes.iter().enumerate() {
            let chosen = self.shape.as_ref() == Some(&shape.name);
            let colour = colours::mix(colours::nth(i + 1), Color32::WHITE, if chosen { 0.75 } else { 0.35 });
            plan.shape(&painter, rect, shape, colour, if chosen { 2.5 } else { 1.5 }, true);
            for corner in shape.lines.iter().chain(&shape.areas).flatten() {
                painter.circle_filled(plan.to_screen(rect, *corner), if chosen { 4.0 } else { 2.5 }, colour);
            }
        }
        if let Some(p) = self
            .part
            .and_then(|x| place_of(shown, self.shape.as_deref()?, x))
        {
            painter.circle_stroke(plan.to_screen(rect, p), 8.0, (2.0, Color32::WHITE));
        }
        if let Some(pointer) = response.hover_pos() {
            if self.tool.paints() {
                painter.circle_stroke(pointer, (self.brush * plan.zoom).max(2.0), (1.0, Color32::WHITE));
            }
            let points: Vec<Pos2> = self
                .corners
                .iter()
                .map(|x| plan.to_screen(rect, *x))
                .chain([pointer])
                .collect();
            if points.len() > 1 {
                painter.add(egui::Shape::line(points, egui::Stroke::new(2.0_f32, Color32::WHITE)));
            }
        }
        self.plan = plan;
        changed
    }

    fn show_3d(&mut self, ui: &mut Ui, size: Vec2, asset: &mut Asset, space: &Space) {
        let Some(viewer) = asset.view.as_deref_mut() else {
            ui.label("The 3D view needs the GPU, which the editor could not open");
            return;
        };
        let mut meshes = space_meshes::ground(space, 0, &self.colours(space));
        for (i, shape) in space.shapes.iter().enumerate() {
            meshes.push(space_meshes::shape(space, shape, 0, colours::mix(colours::nth(i + 1), Color32::WHITE, 0.45)));
        }
        let mut options = ViewOptions::new(&asset.path.to_string_lossy());
        options.frame = std::mem::take(&mut self.frame_next);
        viewer.show(ui, size, &Drawing { meshes, moving: false }, &options);
    }

    fn keys(&mut self, ui: &Ui, space: &mut Space) -> bool {
        if ui.memory(|m| m.focused().is_some()) || !ui.rect_contains_pointer(ui.max_rect()) {
            return false;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if pressed(Key::F) {
            self.frame_next = true;
        }
        if pressed(Key::Escape) {
            self.corners.clear();
        }
        let mut changed = false;
        if pressed(Key::Enter) {
            changed |= self.finish(space);
        }
        if pressed(Key::Delete) {
            changed |= self.delete_part(space);
        }
        changed
    }
}

/// A shape's name that is not taken.
fn free_name(space: &Space, base: &str) -> String {
    (1..)
        .map(|n| format!("{base} {n}"))
        .find(|x| space.shape(x).is_none())
        .unwrap_or_default()
}

fn place_of(space: &Space, shape: &str, part: Part) -> Option<[f32; 2]> {
    let shape = space.shape(shape)?;
    match part {
        Part::Point(i) => shape.points.get(i).map(|p| [p[0], p[1]]),
        Part::Line(i, k) => shape.lines.get(i)?.get(k).copied(),
        Part::Area(i, k) => shape.areas.get(i)?.get(k).copied(),
    }
}

/// The point or corner nearest to `at` within `reach`, and its shape's name.
fn nearest_part(space: &Space, at: [f32; 2], reach: f32) -> Option<(String, Part)> {
    let mut best: Option<(f32, String, Part)> = None;
    let mut look = |name: &str, p: [f32; 2], room: f32, part: Part| {
        let d = (p[0] - at[0]).hypot(p[1] - at[1]);
        if d <= room && best.as_ref().is_none_or(|x| d < x.0) {
            best = Some((d, name.to_string(), part));
        }
    };
    for shape in &space.shapes {
        for (i, p) in shape.points.iter().enumerate() {
            look(&shape.name, [p[0], p[1]], reach.max(p[2]), Part::Point(i));
        }
        for (i, line) in shape.lines.iter().enumerate() {
            for (k, p) in line.iter().enumerate() {
                look(&shape.name, *p, reach, Part::Line(i, k));
            }
        }
        for (i, area) in shape.areas.iter().enumerate() {
            for (k, p) in area.iter().enumerate() {
                look(&shape.name, *p, reach, Part::Area(i, k));
            }
        }
    }
    best.map(|x| (x.1, x.2))
}

impl AssetEditor for SpaceEditor {
    fn extensions(&self) -> &[&str] {
        &["space"]
    }

    fn starting_points(&self) -> Vec<(String, String)> {
        sample_spaces()
            .into_iter()
            .map(|(name, space)| (name.to_string(), space.write()))
            .collect()
    }

    fn show(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(asset);
        let (mut space, fixes) = self.space(asset);
        let mut changed = self.keys(ui, &mut space);
        changed |= self.toolbar(ui, &mut space);
        ui.separator();
        if !fixes.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("{} things were put right", fixes.len())).color(colours::FIXED))
                .id_salt("space_fixes")
                .show(ui, |ui| {
                    for fix in &fixes {
                        ui.label(RichText::new(fix.to_string()).small());
                    }
                });
        }
        egui::SidePanel::left("space_lists")
            .resizable(true)
            .default_width(180.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("space_lists")
                    .auto_shrink(false)
                    .show(ui, |ui| changed |= self.lists(ui, &mut space));
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| changed |= self.centre(ui, asset, &mut space));
        if changed {
            *asset.text = space.write();
        }
    }

    fn show_inspector(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.opened(asset);
        let (mut space, _) = self.space(asset);
        let before = space.clone();
        ui.label(RichText::new("SPACE").strong());
        let (mut width, mut depth) = (space.width, space.depth);
        egui::Grid::new("space_size").show(ui, |ui| {
            ui.label("squares across");
            ui.add(egui::DragValue::new(&mut width).range(1..=2000));
            ui.end_row();
            ui.label("squares along");
            ui.add(egui::DragValue::new(&mut depth).range(1..=2000));
            ui.end_row();
            ui.label("a square is")
                .on_hover_text("How long its side is, in the game's own units. Shapes stay where they are");
            ui.add(
                egui::DragValue::new(&mut space.square)
                    .speed(0.01)
                    .range(0.01..=1000.0),
            );
            ui.end_row();
            ui.label("starts at")
                .on_hover_text("Where the corner of the first square is");
            ui.horizontal(|ui| {
                for x in &mut space.origin {
                    ui.add(egui::DragValue::new(x).speed(0.1));
                }
            });
            ui.end_row();
        });
        if (width, depth) != (space.width, space.depth) {
            space = space.resized(width, depth);
        }
        ui.separator();
        if let Some(name) = self.shape.clone() {
            let taken = |space: &Space, x: &str| space.shape(x).is_some();
            if let Some(i) = space.shapes.iter().position(|x| x.name == name) {
                ui.label(RichText::new(format!("{}   (shape)", name.to_uppercase())).strong());
                ui.horizontal(|ui| {
                    ui.label("name");
                    if let Some(x) = typed(ui, "shape_name", &name, 140.0) {
                        let x = x.trim().to_string();
                        if !x.is_empty() && !taken(&space, &x) {
                            space.shapes[i].name = x.clone();
                            self.shape = Some(x);
                        }
                    }
                });
                if let Some(part) = self.part {
                    if let (Part::Point(k), Some(p)) = (
                        part,
                        match part {
                            Part::Point(k) => space.shapes[i].points.get_mut(k),
                            _ => None,
                        },
                    ) {
                        ui.label(format!("point {}", k + 1));
                        ui.horizontal(|ui| {
                            ui.label("radius");
                            ui.add(
                                egui::DragValue::new(&mut p[2])
                                    .speed(0.05)
                                    .range(0.0..=1000.0),
                            );
                        });
                    }
                    if ui.button("Delete this one").clicked() {
                        self.delete_part(&mut space);
                    }
                }
                if ui.button("Delete the shape").clicked() {
                    space.shapes.retain(|x| x.name != name);
                    self.shape = None;
                    self.part = None;
                }
                ui.separator();
            }
        }
        if let Some(tag) = self.tag.clone().filter(|x| space.tags.contains_key(x)) {
            ui.label(RichText::new(format!("{}   (tag)", tag.to_uppercase())).strong());
            ui.horizontal(|ui| {
                ui.label("name");
                if let Some(x) = typed(ui, "tag_name", &tag, 140.0) {
                    let x = x.trim().to_string();
                    if !x.is_empty() && !space.tags.contains_key(&x) {
                        if let Some(squares) = space.tags.remove(&tag) {
                            space.tags.insert(x.clone(), squares);
                        }
                        self.tag = Some(x);
                        self.pick(Tool::Move);
                    }
                }
            });
            if ui.button("Delete the tag").clicked() {
                space.tags.remove(&tag);
                self.tag = None;
                self.pick(Tool::Move);
            }
        }
        if space != before {
            *asset.text = space.write();
        }
    }
}
