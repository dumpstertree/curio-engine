//! Line icons drawn with `egui::Painter` on a 16x16 grid: the bundled fonts have no symbols to use instead.

use eframe::egui::{self, Color32, Painter, Rect, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Menu,
    Play,
    Pause,
    Resume,
    Stop,
    Screen,
    Terminal,
    Bars,
    User,
    Warning,
    ChevronDown,
    ChevronRight,
    Plus,
    Cross,
    Search,
    Reload,
    Camera,
    Move,
    Rotate,
    Scale,
    ArrowUp,
    ArrowDown,
    Pencil,
    Bin,
    Copy,
    Bulb,
    Folder,
    Image,
    Cube,
    Runner,
    Layers,
    File,
    Branch,
    Pull,
    Link,
    Undo,
    Redo,
}

impl Icon {
    pub fn for_file(name: &str, is_dir: bool) -> Icon {
        if is_dir {
            return Icon::Folder;
        }
        match crate::fs_ops::file_ext(name).as_str() {
            ".png" => Icon::Image,
            ".glb" => Icon::Cube,
            ".anim" => Icon::Runner,
            ".comp" => Icon::Layers,
            _ => Icon::File,
        }
    }

    /// A guess from the name, so a game's own facets and records get an icon too.
    pub fn for_component(name: &str) -> Icon {
        let name = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if has(&["transform"]) {
            Icon::Move
        } else if has(&["light", "sun"]) {
            Icon::Bulb
        } else if has(&["camera"]) {
            Icon::Camera
        } else if has(&["image", "texture", "sprite"]) {
            Icon::Image
        } else if has(&["anim", "tween"]) {
            Icon::Runner
        } else if has(&["screen", "ui"]) {
            Icon::Screen
        } else if has(&["renderer", "mesh", "collider"]) {
            Icon::Cube
        } else {
            Icon::Layers
        }
    }
}

/// Draws `icon` to fill the square `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let unit = rect.width() / 16.0;
    let at = |(x, y): (f32, f32)| rect.min + egui::vec2(x, y) * unit;
    let stroke = Stroke::new((1.4 * unit).max(1.0), color);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(points.iter().copied().map(at).collect(), stroke));
    };
    let closed = |points: &[(f32, f32)]| {
        painter.add(Shape::closed_line(points.iter().copied().map(at).collect(), stroke));
    };
    let solid = |points: &[(f32, f32)]| {
        painter.add(Shape::convex_polygon(points.iter().copied().map(at).collect(), color, Stroke::NONE));
    };
    let circle = |x: f32, y: f32, r: f32| {
        painter.circle_stroke(at((x, y)), r * unit, stroke);
    };
    // degrees, clockwise from the right
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        let points: Vec<(f32, f32)> = (0..=14)
            .map(|i| (from + (to - from) * i as f32 / 14.0).to_radians())
            .map(|a| (x + r * a.cos(), y + r * a.sin()))
            .collect();
        painter.add(Shape::line(points.into_iter().map(at).collect(), stroke));
    };

    match icon {
        Icon::Menu => {
            for y in [4.0, 8.0, 12.0] {
                line(&[(2.0, y), (14.0, y)]);
            }
        }
        Icon::Play => solid(&[(4.0, 2.5), (13.0, 8.0), (4.0, 13.5)]),
        Icon::Pause => {
            solid(&[(4.0, 3.0), (6.5, 3.0), (6.5, 13.0), (4.0, 13.0)]);
            solid(&[(9.5, 3.0), (12.0, 3.0), (12.0, 13.0), (9.5, 13.0)]);
        }
        Icon::Resume => {
            solid(&[(3.0, 3.0), (4.8, 3.0), (4.8, 13.0), (3.0, 13.0)]);
            solid(&[(7.0, 3.0), (14.0, 8.0), (7.0, 13.0)]);
        }
        Icon::Stop => solid(&[(3.5, 3.5), (12.5, 3.5), (12.5, 12.5), (3.5, 12.5)]),
        Icon::Screen => {
            closed(&[(1.5, 3.0), (14.5, 3.0), (14.5, 11.0), (1.5, 11.0)]);
            line(&[(8.0, 11.0), (8.0, 14.0)]);
            line(&[(5.5, 14.0), (10.5, 14.0)]);
        }
        Icon::Terminal => {
            line(&[(2.5, 4.0), (6.5, 8.0), (2.5, 12.0)]);
            line(&[(8.5, 12.5), (13.5, 12.5)]);
        }
        Icon::Bars => {
            line(&[(3.0, 13.0), (3.0, 8.0)]);
            line(&[(8.0, 13.0), (8.0, 3.0)]);
            line(&[(13.0, 13.0), (13.0, 6.0)]);
        }
        Icon::User => {
            circle(8.0, 5.0, 2.8);
            arc(8.0, 14.5, 5.5, 185.0, 355.0);
        }
        Icon::Warning => {
            closed(&[(8.0, 2.0), (14.5, 14.0), (1.5, 14.0)]);
            line(&[(8.0, 6.5), (8.0, 10.0)]);
            line(&[(8.0, 11.5), (8.0, 12.5)]);
        }
        Icon::ChevronDown => line(&[(3.0, 5.5), (8.0, 10.5), (13.0, 5.5)]),
        Icon::ChevronRight => line(&[(5.5, 3.0), (10.5, 8.0), (5.5, 13.0)]),
        Icon::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
        Icon::Cross => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::Search => {
            circle(7.0, 7.0, 4.2);
            line(&[(10.2, 10.2), (14.0, 14.0)]);
        }
        Icon::Reload => {
            arc(8.0, 8.0, 5.2, 0.0, -300.0);
            line(&[(13.4, 2.0), (13.4, 6.0), (9.6, 6.0)]);
        }
        Icon::Camera => {
            closed(&[(1.5, 5.0), (4.0, 5.0), (5.0, 3.0), (11.0, 3.0), (12.0, 5.0), (14.5, 5.0), (14.5, 13.0), (1.5, 13.0)]);
            circle(8.0, 8.7, 2.3);
        }
        Icon::Move => {
            line(&[(8.0, 1.5), (8.0, 14.5)]);
            line(&[(1.5, 8.0), (14.5, 8.0)]);
            line(&[(6.0, 3.5), (8.0, 1.5), (10.0, 3.5)]);
            line(&[(6.0, 12.5), (8.0, 14.5), (10.0, 12.5)]);
            line(&[(3.5, 6.0), (1.5, 8.0), (3.5, 10.0)]);
            line(&[(12.5, 6.0), (14.5, 8.0), (12.5, 10.0)]);
        }
        Icon::Rotate => {
            arc(8.0, 8.5, 5.5, 140.0, 320.0);
            line(&[(13.0, 1.5), (13.0, 5.5), (9.0, 5.5)]);
        }
        Icon::Scale => {
            closed(&[(2.5, 8.5), (7.5, 8.5), (7.5, 13.5), (2.5, 13.5)]);
            line(&[(8.5, 7.5), (13.5, 2.5)]);
            line(&[(9.5, 2.5), (13.5, 2.5), (13.5, 6.5)]);
        }
        Icon::ArrowUp => {
            line(&[(8.0, 13.0), (8.0, 3.0)]);
            line(&[(4.0, 7.0), (8.0, 3.0), (12.0, 7.0)]);
        }
        Icon::ArrowDown => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(4.0, 9.0), (8.0, 13.0), (12.0, 9.0)]);
        }
        Icon::Pencil => closed(&[(3.0, 13.0), (3.7, 10.0), (11.0, 2.7), (13.3, 5.0), (6.0, 12.3)]),
        Icon::Bin => {
            line(&[(3.0, 4.5), (13.0, 4.5)]);
            line(&[(6.0, 4.5), (6.0, 2.5), (10.0, 2.5), (10.0, 4.5)]);
            line(&[(4.5, 4.5), (5.0, 13.5), (11.0, 13.5), (11.5, 4.5)]);
        }
        Icon::Copy => {
            closed(&[(5.5, 5.5), (13.5, 5.5), (13.5, 13.5), (5.5, 13.5)]);
            line(&[(10.5, 5.5), (10.5, 2.5), (2.5, 2.5), (2.5, 10.5), (5.5, 10.5)]);
        }
        Icon::Bulb => {
            arc(8.0, 6.5, 4.5, 125.0, 415.0);
            line(&[(5.5, 10.5), (6.0, 14.0), (10.0, 14.0), (10.5, 10.5)]);
        }
        Icon::Folder => closed(&[(1.5, 4.0), (6.0, 4.0), (7.5, 6.0), (14.5, 6.0), (14.5, 13.5), (1.5, 13.5)]),
        Icon::Image => {
            closed(&[(2.0, 3.0), (14.0, 3.0), (14.0, 13.0), (2.0, 13.0)]);
            line(&[(2.0, 11.0), (5.5, 7.5), (8.5, 10.5), (10.5, 9.0), (14.0, 12.0)]);
            circle(10.5, 6.0, 1.0);
        }
        Icon::Cube => {
            closed(&[(8.0, 1.5), (14.0, 4.7), (14.0, 11.3), (8.0, 14.5), (2.0, 11.3), (2.0, 4.7)]);
            line(&[(2.0, 4.7), (8.0, 8.0), (14.0, 4.7)]);
            line(&[(8.0, 8.0), (8.0, 14.5)]);
        }
        Icon::Runner => {
            circle(9.5, 3.0, 1.5);
            line(&[(9.0, 5.5), (7.5, 9.5), (10.5, 11.5), (10.0, 15.0)]);
            line(&[(7.5, 9.5), (5.0, 13.5)]);
            line(&[(4.5, 7.5), (8.5, 6.0), (12.0, 8.0)]);
        }
        Icon::Layers => {
            closed(&[(8.0, 2.0), (14.0, 5.0), (8.0, 8.0), (2.0, 5.0)]);
            line(&[(2.0, 8.0), (8.0, 11.0), (14.0, 8.0)]);
            line(&[(2.0, 11.0), (8.0, 14.0), (14.0, 11.0)]);
        }
        Icon::Branch => {
            circle(4.5, 3.5, 1.7);
            circle(4.5, 12.5, 1.7);
            circle(11.5, 5.5, 1.7);
            line(&[(4.5, 5.2), (4.5, 10.8)]);
            line(&[(11.5, 7.2), (11.0, 9.0), (9.0, 9.9), (5.3, 11.0)]);
        }
        Icon::Pull => {
            line(&[(8.0, 2.0), (8.0, 10.0)]);
            line(&[(4.5, 7.0), (8.0, 10.5), (11.5, 7.0)]);
            line(&[(3.0, 13.5), (13.0, 13.5)]);
        }
        Icon::Link => {
            // two rings of a chain
            line(&[(7.0, 5.0), (9.0, 3.0), (11.0, 2.5), (13.0, 4.0), (13.5, 6.0), (11.5, 8.5), (9.5, 10.0), (7.5, 9.5)]);
            line(&[(9.0, 11.0), (7.0, 13.0), (5.0, 13.5), (3.0, 12.0), (2.5, 10.0), (4.5, 7.5), (6.5, 6.0), (8.5, 6.5)]);
        }
        Icon::Undo => {
            line(&[(5.5, 2.5), (2.5, 5.5), (5.5, 8.5)]);
            line(&[(2.5, 5.5), (10.0, 5.5)]);
            arc(10.0, 9.0, 3.5, -90.0, 90.0);
            line(&[(10.0, 12.5), (5.0, 12.5)]);
        }
        Icon::Redo => {
            line(&[(10.5, 2.5), (13.5, 5.5), (10.5, 8.5)]);
            line(&[(13.5, 5.5), (6.0, 5.5)]);
            arc(6.0, 9.0, 3.5, 270.0, 90.0);
            line(&[(6.0, 12.5), (11.0, 12.5)]);
        }
        Icon::File => {
            closed(&[(4.0, 1.5), (9.5, 1.5), (12.5, 5.0), (12.5, 14.5), (4.0, 14.5)]);
        }
    }
}
