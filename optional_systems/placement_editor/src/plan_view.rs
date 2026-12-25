use crate::{Look, colours};
use curio_editor_api::egui::{self, Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Response, Shape as Drawn, Stroke, TextureHandle, TextureOptions, Ui, Vec2};
use placement_core::{Item, Shape, Space};

// a texture may not be larger on every machine
const MOST_PIXELS: usize = 2048;

/// A flat, to-scale plan of a space, painted by the plugin itself: where it is looked at and how closely.
#[derive(Default)]
pub struct PlanView {
    pub centre: [f32; 2],
    /// Points on the screen for each unit; 0 before the first frame.
    pub zoom: f32,
    ground: Option<(u64, TextureHandle)>,
}

impl PlanView {
    pub fn frame(&mut self, space: &Space, rect: Rect) {
        let [w, d] = space.size();
        self.centre = [space.origin[0] + w / 2.0, space.origin[1] + d / 2.0];
        self.zoom = ((rect.width() - 24.0) / w.max(1e-3))
            .min((rect.height() - 24.0) / d.max(1e-3))
            .max(1e-4);
    }

    pub fn to_screen(&self, rect: Rect, [x, z]: [f32; 2]) -> Pos2 {
        rect.center() + Vec2::new((x - self.centre[0]) * self.zoom, (z - self.centre[1]) * self.zoom)
    }

    pub fn from_screen(&self, rect: Rect, p: Pos2) -> [f32; 2] {
        let d = (p - rect.center()) / self.zoom.max(1e-6);
        [self.centre[0] + d.x, self.centre[1] + d.y]
    }

    /// Scroll to zoom at the pointer, drag to pan: with any button, or not with the first when `drawing`.
    pub fn navigate(&mut self, ui: &Ui, response: &Response, drawing: bool) {
        let rect = response.rect;
        let pans = response.dragged_by(egui::PointerButton::Secondary) || response.dragged_by(egui::PointerButton::Middle) || (!drawing && response.dragged());
        if pans {
            let d = response.drag_delta() / self.zoom.max(1e-6);
            self.centre = [self.centre[0] - d.x, self.centre[1] - d.y];
        }
        if let Some(pointer) = response.hover_pos() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                let before = self.from_screen(rect, pointer);
                self.zoom = (self.zoom * (scroll * 0.003).exp()).clamp(1e-4, 5000.0);
                let after = self.from_screen(rect, pointer);
                self.centre = [self.centre[0] + before[0] - after[0], self.centre[1] + before[1] - after[1]];
            }
        }
    }

    /// The squares, each in the colour `colour` gives it. Asked again only when `key` changes.
    pub fn ground(&mut self, ui: &Ui, painter: &Painter, rect: Rect, space: &Space, key: u64, colour: &dyn Fn(usize) -> Color32) {
        if space.squares() == 0 {
            return;
        }
        if self.ground.as_ref().is_none_or(|x| x.0 != key) {
            let step = space.width.max(space.depth).div_ceil(MOST_PIXELS);
            let size = [space.width.div_ceil(step), space.depth.div_ceil(step)];
            let pixels = (0..size[0] * size[1])
                .map(|i| colour((i / size[0]) * step * space.width + (i % size[0]) * step))
                .collect();
            let image = ColorImage { size, pixels };
            match &mut self.ground {
                Some((was, texture)) => {
                    texture.set(image, TextureOptions::NEAREST);
                    *was = key;
                }
                None => {
                    self.ground = Some((
                        key,
                        ui.ctx()
                            .load_texture("placement_ground", image, TextureOptions::NEAREST),
                    ))
                }
            }
        }
        if let Some((_, texture)) = &self.ground {
            let [w, d] = space.size();
            let area = Rect::from_min_max(self.to_screen(rect, space.origin), self.to_screen(rect, [space.origin[0] + w, space.origin[1] + d]));
            painter.image(texture.id(), area, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
    }

    /// A named shape as labelled outlines.
    pub fn shape(&self, painter: &Painter, rect: Rect, shape: &Shape, colour: Color32, width: f32, label: bool) {
        let stroke = Stroke::new(width, colour);
        let at = |p: &[f32; 2]| self.to_screen(rect, *p);
        for [x, z, radius] in &shape.points {
            let middle = at(&[*x, *z]);
            painter.circle_stroke(middle, (radius * self.zoom).max(3.5), stroke);
            painter.circle_filled(middle, 1.5, colour);
        }
        for line in &shape.lines {
            painter.add(Drawn::line(line.iter().map(at).collect(), stroke));
        }
        for area in &shape.areas {
            painter.add(Drawn::closed_line(area.iter().map(at).collect(), stroke));
        }
        if label {
            if let Some(p) = anchor(shape) {
                let p = at(&p) + Vec2::new(6.0, -6.0);
                let font = FontId::proportional(11.0);
                painter.text(p + Vec2::splat(1.0), Align2::LEFT_BOTTOM, &shape.name, font.clone(), Color32::from_black_alpha(200));
                painter.text(p, Align2::LEFT_BOTTOM, &shape.name, font, colour);
            }
        }
    }

    /// A placed thing at its real size, with an arrow for which way it faces.
    pub fn thing(&self, painter: &Painter, rect: Rect, item: &Item, look: &Look, colour: Color32, chosen: bool) {
        let middle = self.to_screen(rect, [item.position[0], item.position[2]]);
        let radius = look.size * item.scale * self.zoom / 2.0;
        if !rect.expand(radius).contains(middle) {
            return;
        }
        if radius < 2.0 {
            painter.rect_filled(Rect::from_center_size(middle, Vec2::splat((radius * 2.0).max(1.5))), 0.0, colour);
            return;
        }
        let outline = Stroke::new(if chosen { 2.5_f32 } else { 1.0_f32 }, if chosen { Color32::WHITE } else { colours::mix(colour, Color32::BLACK, 0.55) });
        // as many sides as its place among the things, so things are told apart by more than their colour
        match look.sides {
            0 => {
                painter.circle(middle, radius, colour, outline);
            }
            sides => {
                let first = -(item.turn.to_radians()) + std::f32::consts::FRAC_PI_2;
                let corners = (0..sides)
                    .map(|i| middle + radius * Vec2::angled(first + i as f32 / sides as f32 * std::f32::consts::TAU))
                    .collect();
                painter.add(Drawn::convex_polygon(corners, colour, outline));
            }
        }
        if radius > 4.0 {
            let (sin, cos) = item.turn.to_radians().sin_cos();
            let tip = middle + Vec2::new(sin, cos) * radius;
            painter.line_segment([middle, tip], Stroke::new(1.5_f32, colours::mix(colour, Color32::BLACK, 0.75)));
        }
    }

    pub fn ring(&self, painter: &Painter, rect: Rect, at: [f32; 2], radius: f32, colour: Color32, label: &str) {
        let middle = self.to_screen(rect, at);
        painter.circle_stroke(middle, radius * self.zoom, Stroke::new(1.0_f32, colour));
        painter.text(middle + Vec2::new(0.0, -radius * self.zoom), Align2::CENTER_BOTTOM, label, FontId::proportional(10.0), colour);
    }
}

fn anchor(shape: &Shape) -> Option<[f32; 2]> {
    if let Some([x, z, _]) = shape.points.first() {
        return Some([*x, *z]);
    }
    let corners = shape.lines.first().or(shape.areas.first())?;
    let middle = corners.len() / 2;
    let (a, b) = (corners.get(middle.saturating_sub(1))?, corners.get(middle)?);
    Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
}
