use crate::UiPathCommand;
use curio_core::Vector2;
use std::f32::consts::PI;

/// A vector outline: SVG path data (`M`, `L`, `H`, `V`, `C`, `S`, `Q`, `T`, `A`, `Z`, absolute or
/// relative) parsed into absolute moves, lines and cubics. A Vector leaf fills it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct UiPath {
    pub commands: Vec<UiPathCommand>,
}

impl UiPath {
    /// Parses SVG path data; a malformed command ends the path there, keeping what came before.
    pub fn parse(data: &str) -> UiPath {
        let tokens = tokenize(data);
        let mut commands = Vec::new();
        let mut at = 0;
        let mut current = Vector2::new(0.0, 0.0);
        let mut start = current;
        // the previous cubic's or quadratic's last control point, for S and T
        let mut last_cubic: Option<Vector2> = None;
        let mut last_quad: Option<Vector2> = None;
        let mut letter = ' ';
        while at < tokens.len() {
            if let Token::Letter(c) = tokens[at] {
                letter = c;
                at += 1;
                if c == 'Z' || c == 'z' {
                    commands.push(UiPathCommand::Close);
                    current = start;
                    last_cubic = None;
                    last_quad = None;
                    continue;
                }
            } else if letter == ' ' || letter == 'Z' || letter == 'z' {
                break;
            }
            let relative = letter.is_ascii_lowercase();
            let base = if relative { current } else { Vector2::new(0.0, 0.0) };
            let arity = match letter.to_ascii_uppercase() {
                'M' | 'L' | 'T' => 2,
                'H' | 'V' => 1,
                'S' | 'Q' => 4,
                'C' => 6,
                'A' => 7,
                _ => break,
            };
            let Some(n) = numbers(&tokens, at, arity) else { break };
            at += arity;
            let point = |i: usize| Vector2::new(base.x + n[i], base.y + n[i + 1]);
            let (mut next_cubic, mut next_quad) = (None, None);
            match letter.to_ascii_uppercase() {
                'M' => {
                    current = point(0);
                    start = current;
                    commands.push(UiPathCommand::MoveTo(current));
                    // further pairs after a move are lines
                    letter = if relative { 'l' } else { 'L' };
                }
                'L' | 'H' | 'V' => {
                    current = match letter.to_ascii_uppercase() {
                        'H' => Vector2::new(base.x + n[0], current.y),
                        'V' => Vector2::new(current.x, base.y + n[0]),
                        _ => point(0),
                    };
                    commands.push(UiPathCommand::LineTo(current));
                }
                'C' | 'S' => {
                    let (c1, c2, end) = if letter.eq_ignore_ascii_case(&'C') {
                        (point(0), point(2), point(4))
                    } else {
                        let c1 = last_cubic.map(|c| current * 2.0 - c).unwrap_or(current);
                        (c1, point(0), point(2))
                    };
                    commands.push(UiPathCommand::CubicTo(c1, c2, end));
                    next_cubic = Some(c2);
                    current = end;
                }
                'Q' | 'T' => {
                    let (control, end) = if letter.eq_ignore_ascii_case(&'Q') { (point(0), point(2)) } else { (last_quad.map(|c| current * 2.0 - c).unwrap_or(current), point(0)) };
                    commands.push(quad_to_cubic(current, control, end));
                    next_quad = Some(control);
                    current = end;
                }
                _ => {
                    let end = point(5);
                    arc_to_cubics(current, n[0], n[1], n[2], n[3] != 0.0, n[4] != 0.0, end, &mut commands);
                    current = end;
                }
            }
            last_cubic = next_cubic;
            last_quad = next_quad;
        }
        UiPath { commands }
    }

    /// An ellipse filling the box `x, y, width, height`, as four cubic quarters.
    pub fn ellipse(x: f32, y: f32, width: f32, height: f32) -> UiPath {
        // control distance that makes a cubic quarter hug the circle
        const K: f32 = 0.552_284_8;
        let (rx, ry) = (width * 0.5, height * 0.5);
        let (cx, cy) = (x + rx, y + ry);
        let p = |dx: f32, dy: f32| Vector2::new(cx + dx, cy + dy);
        UiPath {
            commands: vec![
                UiPathCommand::MoveTo(p(rx, 0.0)),
                UiPathCommand::CubicTo(p(rx, ry * K), p(rx * K, ry), p(0.0, ry)),
                UiPathCommand::CubicTo(p(-rx * K, ry), p(-rx, ry * K), p(-rx, 0.0)),
                UiPathCommand::CubicTo(p(-rx, -ry * K), p(-rx * K, -ry), p(0.0, -ry)),
                UiPathCommand::CubicTo(p(rx * K, -ry), p(rx, -ry * K), p(rx, 0.0)),
                UiPathCommand::Close,
            ],
        }
    }

    /// The same path with every point (control points too) moved by `f`; exact for affine maps.
    pub fn map(&self, f: impl Fn(Vector2) -> Vector2) -> UiPath {
        let commands = self
            .commands
            .iter()
            .map(|command| match *command {
                UiPathCommand::MoveTo(p) => UiPathCommand::MoveTo(f(p)),
                UiPathCommand::LineTo(p) => UiPathCommand::LineTo(f(p)),
                UiPathCommand::CubicTo(a, b, p) => UiPathCommand::CubicTo(f(a), f(b), f(p)),
                UiPathCommand::Close => UiPathCommand::Close,
            })
            .collect();
        UiPath { commands }
    }

    /// Absolute SVG path data that parses back to this path.
    pub fn to_svg(&self) -> String {
        let n = |v: f32| {
            let rounded = (v * 1000.0).round() / 1000.0;
            if rounded == 0.0 { "0".to_string() } else { rounded.to_string() }
        };
        let mut out = Vec::new();
        for command in &self.commands {
            out.push(match *command {
                UiPathCommand::MoveTo(p) => format!("M{} {}", n(p.x), n(p.y)),
                UiPathCommand::LineTo(p) => format!("L{} {}", n(p.x), n(p.y)),
                UiPathCommand::CubicTo(a, b, p) => format!("C{} {} {} {} {} {}", n(a.x), n(a.y), n(b.x), n(b.y), n(p.x), n(p.y)),
                UiPathCommand::Close => "Z".to_string(),
            });
        }
        out.join(" ")
    }

    /// Each subpath as a polygon (closed implicitly), curves cut into lines no further than
    /// `tolerance` from the curve. Subpaths with no area to fill are dropped.
    pub fn flatten(&self, tolerance: f32) -> Vec<Vec<Vector2>> {
        let tolerance = tolerance.max(0.001);
        let mut polygons = Vec::new();
        let mut polygon: Vec<Vector2> = Vec::new();
        let mut current = Vector2::new(0.0, 0.0);
        let mut start = current;
        let finish = |polygon: &mut Vec<Vector2>, polygons: &mut Vec<Vec<Vector2>>| {
            if polygon.len() > 1 && polygon.first() == polygon.last() {
                polygon.pop();
            }
            if polygon.len() >= 3 {
                polygons.push(std::mem::take(polygon));
            }
            polygon.clear();
        };
        for command in &self.commands {
            match *command {
                UiPathCommand::MoveTo(p) => {
                    finish(&mut polygon, &mut polygons);
                    polygon.push(p);
                    current = p;
                    start = p;
                }
                UiPathCommand::LineTo(p) => {
                    if polygon.is_empty() {
                        polygon.push(current);
                    }
                    if polygon.last() != Some(&p) {
                        polygon.push(p);
                    }
                    current = p;
                }
                UiPathCommand::CubicTo(a, b, p) => {
                    if polygon.is_empty() {
                        polygon.push(current);
                    }
                    let dd = (current - a * 2.0 + b)
                        .magnitude()
                        .max((a - b * 2.0 + p).magnitude());
                    let steps = ((0.75 * dd / tolerance).sqrt().ceil() as usize).clamp(1, 256);
                    for step in 1..=steps {
                        let t = step as f32 / steps as f32;
                        let u = 1.0 - t;
                        let point = current * (u * u * u) + a * (3.0 * u * u * t) + b * (3.0 * u * t * t) + p * (t * t * t);
                        if polygon.last() != Some(&point) {
                            polygon.push(point);
                        }
                    }
                    current = p;
                }
                UiPathCommand::Close => {
                    finish(&mut polygon, &mut polygons);
                    current = start;
                }
            }
        }
        finish(&mut polygon, &mut polygons);
        polygons
    }
}

#[derive(Clone, Copy, Debug)]
enum Token {
    Letter(char),
    Number(f32),
}

fn tokenize(data: &str) -> Vec<Token> {
    let chars: Vec<char> = data.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    // arc flags may be written as single digits with no separator ("a1 1 0 011 1")
    let mut arc_index: Option<usize> = None;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            tokens.push(Token::Letter(c));
            arc_index = if c == 'a' || c == 'A' { Some(0) } else { None };
            i += 1;
            continue;
        }
        if c.is_whitespace() || c == ',' {
            i += 1;
            continue;
        }
        if let Some(index) = arc_index
            && (index % 7 == 3 || index % 7 == 4)
            && (c == '0' || c == '1')
        {
            tokens.push(Token::Number(if c == '1' { 1.0 } else { 0.0 }));
            arc_index = Some(index + 1);
            i += 1;
            continue;
        }
        let begin = i;
        if c == '+' || c == '-' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < chars.len() && (chars[i].is_ascii_digit() || (chars[i] == '.' && !seen_dot)) {
            seen_dot |= chars[i] == '.';
            i += 1;
        }
        if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
            let mut j = i + 1;
            if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                j += 1;
            }
            if j < chars.len() && chars[j].is_ascii_digit() {
                i = j;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
        }
        let text: String = chars[begin..i].iter().collect();
        match text.parse::<f32>() {
            Ok(value) => {
                tokens.push(Token::Number(value));
                arc_index = arc_index.map(|index| index + 1);
            }
            Err(_) => {
                // not a number or a command: stop here, keeping the commands already read
                tokens.push(Token::Letter('!'));
                break;
            }
        }
    }
    tokens
}

fn numbers(tokens: &[Token], at: usize, count: usize) -> Option<Vec<f32>> {
    let mut out = Vec::with_capacity(count);
    for token in tokens.get(at..at + count)? {
        match token {
            Token::Number(value) if value.is_finite() => out.push(*value),
            _ => return None,
        }
    }
    Some(out)
}

fn quad_to_cubic(from: Vector2, control: Vector2, to: Vector2) -> UiPathCommand {
    UiPathCommand::CubicTo(from + (control - from) * (2.0 / 3.0), to + (control - to) * (2.0 / 3.0), to)
}

// SVG endpoint arc (implementation notes F.6.5) as cubics of at most a quarter turn each
#[allow(clippy::too_many_arguments)]
fn arc_to_cubics(from: Vector2, rx: f32, ry: f32, x_rotation_deg: f32, large_arc: bool, sweep: bool, to: Vector2, out: &mut Vec<UiPathCommand>) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if from == to {
        return;
    }
    if rx == 0.0 || ry == 0.0 {
        out.push(UiPathCommand::LineTo(to));
        return;
    }
    let (sin_phi, cos_phi) = x_rotation_deg.to_radians().sin_cos();
    let (dx, dy) = ((from.x - to.x) * 0.5, (from.y - to.y) * 0.5);
    let x1 = cos_phi * dx + sin_phi * dy;
    let y1 = -sin_phi * dx + cos_phi * dy;
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let numerator = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut coef = if denominator > 0.0 { (numerator / denominator).sqrt() } else { 0.0 };
    if large_arc == sweep {
        coef = -coef;
    }
    let cx1 = coef * rx * y1 / ry;
    let cy1 = -coef * ry * x1 / rx;
    let cx = cos_phi * cx1 - sin_phi * cy1 + (from.x + to.x) * 0.5;
    let cy = sin_phi * cx1 + cos_phi * cy1 + (from.y + to.y) * 0.5;
    let angle = |ux: f32, uy: f32| uy.atan2(ux);
    let theta1 = angle((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut delta = angle((-x1 - cx1) / rx, (-y1 - cy1) / ry) - theta1;
    if sweep && delta < 0.0 {
        delta += 2.0 * PI;
    } else if !sweep && delta > 0.0 {
        delta -= 2.0 * PI;
    }
    let pieces = (delta.abs() / (PI * 0.5)).ceil().max(1.0) as usize;
    let step = delta / pieces as f32;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let on_ellipse = |t: f32| {
        let (s, c) = t.sin_cos();
        Vector2::new(cx + rx * c * cos_phi - ry * s * sin_phi, cy + rx * c * sin_phi + ry * s * cos_phi)
    };
    let tangent = |t: f32| {
        let (s, c) = t.sin_cos();
        Vector2::new(-rx * s * cos_phi - ry * c * sin_phi, -rx * s * sin_phi + ry * c * cos_phi)
    };
    let mut t = theta1;
    for piece in 0..pieces {
        let next = t + step;
        let start = on_ellipse(t);
        let end = if piece + 1 == pieces { to } else { on_ellipse(next) };
        out.push(UiPathCommand::CubicTo(start + tangent(t) * k, end - tangent(next) * k, end));
        t = next;
    }
}
