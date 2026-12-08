//! Penpot `get-file` JSON -> the importer tree `figma::convert` already maps to ui_overlay comps.
//! Penpot keeps shapes in a flat per-page map with absolute page coordinates; this rebuilds the
//! tree, makes positions parent-relative and renames types to the Figma spellings `convert` reads.

use crate::figma::FigmaNode;
use crate::penpot::outline::local_outline;
use crate::penpot::parent_box::ParentBox;
use crate::penpot::parse_ctx::ParseCtx;

use serde_json::Value;

/// `uuid/zero`: the root frame every page's top-level shapes hang from.
pub const ROOT_ID: &str = "00000000-0000-0000-0000-000000000000";

/// `v[key]` by its kebab-case name, or the camelCase spelling the JSON encoder writes.
pub fn field<'a>(v: &'a Value, kebab: &str) -> Option<&'a Value> {
    let map = v.as_object()?;
    if let Some(found) = map.get(kebab) {
        return Some(found);
    }
    map.get(&camel(kebab))
}

fn camel(kebab: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in kebab.chars() {
        if c == '-' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Strings, with a keyword's leading `:` dropped in case one is encoded as `":frame"`.
pub fn str_of(v: &Value, key: &str) -> Option<String> {
    match field(v, key)? {
        Value::String(s) => Some(s.trim_start_matches(':').to_string()),
        _ => None,
    }
}

/// Numbers, also accepting numeric strings (text styles store `font-size` as `"14"`).
pub fn num_of(v: &Value, key: &str) -> Option<f64> {
    match field(v, key)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn bool_of(v: &Value, key: &str) -> bool {
    matches!(field(v, key), Some(Value::Bool(true)))
}

pub fn items<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    match field(v, key) {
        Some(Value::Array(list)) => list.as_slice(),
        _ => &[],
    }
}

/// `"#RRGGBB"` -> `"#rrggbb"`; anything else (gradients, `#rgb`, empty) -> `""`.
fn hex_color(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    if lower.len() == 7 && lower.starts_with('#') && lower[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return lower;
    }
    String::new()
}

/// `"#rrggbb"` with `alpha` (0..1) appended as a fourth byte when it is not opaque.
fn with_alpha(hex: &str, alpha: f64) -> String {
    if hex.is_empty() || alpha >= 1.0 {
        return hex.to_string();
    }
    format!("{hex}{:02x}", (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// `hex` with its alpha (opaque when it has none) multiplied by `factor`.
fn fade(hex: &str, factor: f64) -> String {
    if hex.len() < 7 || factor >= 1.0 {
        return hex.to_string();
    }
    let alpha = hex
        .get(7..9)
        .and_then(|a| u8::from_str_radix(a, 16).ok())
        .unwrap_or(255) as f64
        / 255.0;
    with_alpha(&hex[..7], alpha * factor)
}

/// First visible solid colour of a `fills` list, the first image fill's media reference, and
/// the `fill-opacity` of each (1 when unset).
fn read_fills(fills: &[Value]) -> (String, f64, Option<(String, String)>, f64) {
    let mut hex = String::new();
    let mut hex_opacity = 1.0;
    let mut image = None;
    let mut image_opacity = 1.0;
    for fill in fills {
        if bool_of(fill, "hidden") {
            continue;
        }
        let opacity = num_of(fill, "fill-opacity").unwrap_or(1.0);
        if let Some(img) = field(fill, "fill-image") {
            if image.is_none() {
                if let Some(id) = str_of(img, "id") {
                    image = Some((id, str_of(img, "mtype").unwrap_or_default()));
                    image_opacity = opacity;
                }
            }
            continue;
        }
        if hex.is_empty() {
            hex = hex_color(&str_of(fill, "fill-color").unwrap_or_default());
            hex_opacity = opacity;
        }
    }
    (hex, hex_opacity, image, image_opacity)
}

/// Text `content` tree (root -> paragraph-set -> paragraph -> leaves): the label with paragraphs
/// on their own lines, plus the first leaf's font size and colour.
fn read_text(content: &Value) -> (String, f32, String) {
    let mut paragraphs = Vec::new();
    let mut font_size = 0.0;
    let mut color = String::new();
    collect_text(content, &mut paragraphs, &mut font_size, &mut color);
    // Penpot ends a text with an empty paragraph after a trailing return
    (paragraphs.join("\n").trim_end_matches('\n').to_string(), font_size, color)
}

fn collect_text(node: &Value, paragraphs: &mut Vec<String>, font_size: &mut f32, color: &mut String) {
    if str_of(node, "type").as_deref() == Some("paragraph") {
        paragraphs.push(String::new());
    }
    if let Some(text) = str_of(node, "text") {
        if paragraphs.is_empty() {
            paragraphs.push(String::new());
        }
        paragraphs.last_mut().unwrap().push_str(&text);
        if *font_size == 0.0 {
            *font_size = num_of(node, "font-size").unwrap_or(0.0) as f32;
        }
        if color.is_empty() {
            let (hex, opacity, _, _) = read_fills(items(node, "fills"));
            *color = with_alpha(&hex, opacity);
        }
        if color.is_empty() {
            *color = hex_color(&str_of(node, "fill-color").unwrap_or_default());
        }
    }
    for child in items(node, "children") {
        collect_text(child, paragraphs, font_size, color);
    }
}

/// Box of a shape: `x/y/width/height`, falling back to `selrect` (paths and bools may leave them nil).
pub fn read_box(shape: &Value) -> (f64, f64, f64, f64) {
    let sel = field(shape, "selrect");
    let pick = |key: &str| {
        num_of(shape, key)
            .or_else(|| sel.and_then(|s| num_of(s, key)))
            .unwrap_or(0.0)
    };
    (pick("x"), pick("y"), pick("width"), pick("height"))
}

/// Shape `id` and its subtree, placed in `parent`'s upright box.
pub fn parse_shape(ctx: &mut ParseCtx, id: &str, parent: ParentBox, depth: usize) -> Option<FigmaNode> {
    let shape = ctx.objects.get(id)?;
    let kind_raw = str_of(shape, "type").unwrap_or_default();
    let name = str_of(shape, "name")
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "unnamed".to_string());
    let (x, y, width, height) = read_box(shape);
    // Penpot keeps a turned shape's box upright around its true page-space centre and turns it
    // clockwise; ui_overlay turns a child about its centre inside its parent's upright box.
    let rotation = num_of(shape, "rotation").unwrap_or(0.0);
    let center = (x + width * 0.5, y + height * 0.5);
    let (sin, cos) = parent.rotation.to_radians().sin_cos();
    let (dx, dy) = (center.0 - parent.center.0, center.1 - parent.center.1);
    let local_center = (dx * cos + dy * sin + parent.size.0 * 0.5, -dx * sin + dy * cos + parent.size.1 * 0.5);
    let mut roll = (parent.rotation - rotation) % 360.0;
    if roll > 180.0 {
        roll -= 360.0;
    } else if roll <= -180.0 {
        roll += 360.0;
    }

    let layer_opacity = num_of(shape, "opacity").unwrap_or(1.0);
    let (solid_hex, solid_opacity, mut image, mut image_opacity) = read_fills(items(shape, "fills"));
    let mut fill_hex = with_alpha(&solid_hex, solid_opacity * layer_opacity);
    if kind_raw == "image" {
        if let Some(meta) = field(shape, "metadata") {
            if let Some(media) = str_of(meta, "id") {
                image = Some((media, str_of(meta, "mtype").unwrap_or_default()));
                image_opacity = 1.0;
            }
        }
    }
    // an image leaf paints its texture multiplied by its colour, so a faded image is a white tint
    if image.is_some() {
        fill_hex = with_alpha("#ffffff", image_opacity * layer_opacity);
    }
    if let Some(mode) = str_of(shape, "blend-mode").filter(|m| m != "normal") {
        ctx.warnings
            .push(format!("'{name}' uses blend mode '{mode}': imported as a normal blend"));
    }

    let mut text = None;
    let mut font_size = 0.0;
    if kind_raw == "text" {
        let (label, size, color) = field(shape, "content").map(read_text).unwrap_or_default();
        text = Some(label);
        font_size = size;
        if !color.is_empty() {
            fill_hex = fade(&color, layer_opacity);
        }
    }

    // Flex frames flow like Figma auto-layout; the gap is the one along the flow axis.
    let mut layout_mode = String::new();
    let mut item_spacing = 0.0;
    let layout = str_of(shape, "layout").unwrap_or_default();
    let flex_dir = str_of(shape, "layout-flex-dir").unwrap_or_else(|| "row".to_string());
    let column = flex_dir.starts_with("column");
    if layout == "flex" {
        layout_mode = if column { "VERTICAL".to_string() } else { "HORIZONTAL".to_string() };
        let gap = field(shape, "layout-gap");
        item_spacing = gap
            .and_then(|g| num_of(g, if column { "row-gap" } else { "column-gap" }))
            .unwrap_or(0.0) as f32;
    } else if layout == "grid" {
        layout_mode = "HORIZONTAL".to_string();
        ctx.warnings
            .push(format!("'{name}' uses grid layout: imported as row flow, cells and tracks are dropped"));
    }

    // A component copy (not the main instance) becomes a `base:` reference, like a Figma INSTANCE.
    let mut base = None;
    let is_container = kind_raw == "frame" || kind_raw == "group" || kind_raw == "bool";
    if is_container && !bool_of(shape, "main-instance") {
        if let Some(component_id) = str_of(shape, "component-id") {
            let local = str_of(shape, "component-file")
                .map(|f| f == ctx.file_id)
                .unwrap_or(true);
            let entry = ctx.components.and_then(|map| map.get(&component_id));
            match entry.and_then(|e| str_of(e, "name")) {
                Some(component_name) if local => base = Some(component_name),
                _ => ctx
                    .warnings
                    .push(format!("'{name}' is a copy of a component from another library file: imported inline, no base")),
            }
        }
    }

    // Paths, ellipses and booleans (not component copies) become vector leaves with their outline.
    let mut path = None;
    let mut even_odd = false;
    let is_vector = kind_raw == "path" || kind_raw == "circle" || (kind_raw == "bool" && base.is_none());
    if is_vector {
        match local_outline(ctx.objects, shape) {
            Some((outline, rule)) => {
                path = Some(outline.to_svg());
                even_odd = rule;
            }
            None => ctx.vector_boxes.push(name.clone()),
        }
        let stroked = items(shape, "strokes")
            .iter()
            .any(|stroke| !bool_of(stroke, "hidden") && num_of(stroke, "stroke-width").unwrap_or(1.0) > 0.0);
        if stroked {
            ctx.stroked.push(name.clone());
        }
    }

    let kind = match kind_raw.as_str() {
        "bool" if path.is_some() => "BOOL".to_string(),
        "frame" | "group" | "bool" if base.is_some() => "INSTANCE".to_string(),
        "frame" => "FRAME".to_string(),
        "group" | "bool" => "GROUP".to_string(),
        other => other.to_uppercase(),
    };

    if let Some((media, mtype)) = image.clone() {
        if !bool_of(shape, "hidden") {
            ctx.images
                .push((id.to_string(), name.clone(), media, mtype));
        }
    }

    let mut children = Vec::new();
    // a boolean's children are the operands its outline already combines
    if depth < 256 && !(kind_raw == "bool" && path.is_some()) {
        for child in items(shape, "shapes") {
            let Some(child_id) = child.as_str() else { continue };
            let me = ParentBox { center, size: (width, height), rotation };
            if let Some(node) = parse_shape(ctx, child_id, me, depth + 1) {
                children.push(node);
            }
        }
    }
    // Flex children follow the visual order along the flow axis, whatever their layer order.
    if layout == "flex" {
        children.sort_by(|a, b| {
            let (pa, pb) = if column { (a.ty, b.ty) } else { (a.tx, b.tx) };
            pa.partial_cmp(&pb).unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    Some(FigmaNode {
        id: id.to_string(),
        name,
        kind,
        visible: !bool_of(shape, "hidden"),
        tx: (local_center.0 - width * 0.5) as f32,
        ty: (local_center.1 - height * 0.5) as f32,
        roll_deg: roll as f32,
        roll_about_centre: true,
        width: width as f32,
        height: height as f32,
        layout_mode,
        item_spacing,
        clips: kind_raw == "frame" && !bool_of(shape, "show-content"),
        fill_hex,
        font_size,
        image_fill: image.is_some(),
        path,
        even_odd,
        text,
        base,
        children,
    })
}

/// Top-level shapes of one page (children of its root frame), each parsed with its subtree.
pub fn parse_page(ctx: &mut ParseCtx) -> Vec<FigmaNode> {
    let mut roots = Vec::new();
    let Some(root) = ctx.objects.get(ROOT_ID) else { return roots };
    let ids: Vec<String> = items(root, "shapes")
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();
    for id in ids {
        if let Some(node) = parse_shape(ctx, &id, ParentBox::PAGE, 0) {
            roots.push(node);
        }
    }
    roots
}
