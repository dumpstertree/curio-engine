use crate::build::paint;
use crate::grow::maths::{V3, add, cross, dot, len, lerp, mul, norm, norm_or, perpendicular, rotate, sub};
use crate::grow::noise::noise;
use crate::grow::rng::{Rng, hash};
use crate::{Atlas, Colour, GrownLevel, GrownMesh, Hold, LayerFile, LayerType, Level, LevelStats, MeshBuilder, Picture, PlantFile, Ribbon, Setting, Skeleton, Sprite, SpriteForm, Stem};

const BARK: u32 = 1;
const LEAF: u32 = 2;
const CLUSTER: u32 = 3;
const FLAT: u32 = 4;
const OUTLINES: [&str; 6] = ["oval", "round", "spear", "heart", "needle", "lobed"];

/// Makes the meshes of each detail level from a grown skeleton, painting the picture they share as it goes.
pub struct Builder<'a> {
    pub plant: &'a PlantFile,
    pub layers: &'a [&'a LayerFile],
    pub skeleton: &'a Skeleton,
    pub pictures: &'a [(String, Picture)],
    pub atlas: Atlas,
    pub leaf_pairs: Vec<[Colour; 2]>,
    pub seed: u64,
    pub moss: f32,
    pub health: f32,
    height: f32,
    trunk_radius: f32,
    moss_side: V3,
    cluster_outline: (String, f32),
    soft_light: f32,
    sway: f32,
    flutter: f32,
}

impl<'a> Builder<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(plant: &'a PlantFile, layers: &'a [&'a LayerFile], skeleton: &'a Skeleton, pictures: &'a [(String, Picture)], leaf_pairs: Vec<[Colour; 2]>, seed: u64, moss: f32, health: f32) -> Builder<'a> {
        let height = skeleton
            .stems
            .iter()
            .flat_map(|s| s.points.iter().map(|p| p.position[1]))
            .chain(skeleton.sprites.iter().map(|s| s.origin[1]))
            .fold(0.1f32, f32::max);
        let trunk_radius = skeleton
            .stems
            .iter()
            .filter(|s| s.depth == 0)
            .map(|s| s.base_radius())
            .fold(0.01f32, f32::max);
        let moss_side = match plant.text("bark.moss_side").as_str() {
            "south" => [0.0, 0.0, 1.0],
            "east" => [1.0, 0.0, 0.0],
            "west" => [-1.0, 0.0, 0.0],
            "up" => [0.0, 1.0, 0.0],
            _ => [0.0, 0.0, -1.0],
        };
        let first_leaf = layers.iter().find(|x| x.kind == LayerType::Leaf);
        let cluster_outline = first_leaf.map_or(("oval".to_string(), 0.45), |x| (x.text("outline"), x.number("widest")));
        Builder {
            plant,
            layers,
            skeleton,
            pictures,
            atlas: Atlas::default(),
            leaf_pairs,
            seed,
            moss,
            health,
            height,
            trunk_radius,
            moss_side,
            cluster_outline,
            soft_light: plant.number("leaf.soft_light"),
            sway: plant.number("sway"),
            flutter: plant.number("flutter"),
        }
    }

    fn picture(&self, name: &str) -> Option<&'a Picture> {
        self.pictures
            .iter()
            .find(|(x, _)| x == name)
            .map(|(_, p)| p)
    }

    pub fn level(&mut self, level: &Level, scale: f32) -> GrownLevel {
        let mut bark = MeshBuilder::new(false);
        let mut leaves = MeshBuilder::new(true);
        let mut stats = LevelStats {
            layer_triangles: vec![0; self.layers.len()],
            ..Default::default()
        };
        let skeleton = self.skeleton;
        for stem in &skeleton.stems {
            if stem.depth > 0 && stem.base_radius() * 2.0 * scale < level.skip_under {
                continue;
            }
            self.tube(&mut bark, stem, level.sides);
            stats.stems += 1;
        }
        let share = level.leaves.clamp(0.01, 1.0);
        let grow = share.powf(-0.3);
        for sprite in &skeleton.sprites {
            if Rng::new(&[sprite.key, 51]).unit() >= share {
                continue;
            }
            let first = leaves.mesh.vertices.len();
            self.sprite(&mut leaves, sprite, grow);
            // a cluster is held by its lower edge and not by its middle
            let foot = match sprite.form {
                SpriteForm::Cluster { .. } => sub(sprite.origin, mul(sprite.along, sprite.length * grow * 0.5)),
                _ => sprite.origin,
            };
            for v in &mut leaves.mesh.vertices[first..] {
                v.wind[2] = self.flutter * len(sub(v.position, foot));
            }
            stats.leaves += 1;
        }
        for ribbon in &skeleton.ribbons {
            self.ribbon(&mut leaves, ribbon);
        }
        let (bark, leaves) = (bark.finish(), leaves.finish());
        for mesh in [&bark, &leaves] {
            for tri in mesh.indices.as_chunks::<3>().0 {
                if let Some(x) = stats
                    .layer_triangles
                    .get_mut(mesh.vertices[tri[0] as usize].layer as usize)
                {
                    *x += 1;
                }
            }
        }
        stats.triangles = bark.triangles() + leaves.triangles();
        stats.draw_calls = [&bark, &leaves].iter().filter(|x| !x.is_empty()).count();
        GrownLevel {
            from: level.from,
            casts_shadows: level.casts_shadows,
            bark,
            leaves,
            flat: false,
            stats,
        }
    }

    // all but the tremble, which goes by how far a corner is from its leaf's foot
    fn wind(&self, p: V3, hold: Hold, swing: f32) -> [f32; 4] {
        let lean = if hold.leans { self.sway * (p[1] / self.height).clamp(0.0, 1.0).powf(1.5) } else { 0.0 };
        [lean, swing, 0.0, hold.bough.map_or(0.0, |x| Rng::new(&[x, 81]).unit())]
    }

    fn inner(&self, p: V3) -> f32 {
        let Some((centre, reach)) = self.skeleton.crown else { return 0.0 };
        let out = (0..3)
            .map(|i| ((p[i] - centre[i]) / reach[i].max(1e-3)).powi(2))
            .sum::<f32>()
            .sqrt();
        (1.0 - out).clamp(0.0, 1.0)
    }

    // `own`, turned by `soft_light` the way the crown faces at `p`, so leaves and bunches that touch are lit alike
    fn soft_normal(&self, s: &Sprite, p: V3, own: V3) -> V3 {
        let outward = match (self.skeleton.crown, self.layers[s.layer].kind) {
            // out from a ball of the crown's own shape
            (Some((centre, reach)), LayerType::Leaf | LayerType::Cluster) => norm_or([0, 1, 2].map(|i| (p[i] - centre[i]) / reach[i].max(1e-3).powi(2)), own),
            _ => s.outward,
        };
        norm_or(lerp(own, outward, self.soft_light), own)
    }

    fn bark_colours(&self, y: f32, radius: f32) -> [Colour; 2] {
        let pair = |name: &str| match self.plant.get(name) {
            Setting::Pair(x) => x,
            _ => [Colour::new(0.25, 0.18, 0.12), Colour::new(0.45, 0.35, 0.27)],
        };
        let thin = 1.0 - (radius / self.trunk_radius).clamp(0.0, 1.0).sqrt();
        let (base, tip) = (pair("bark.colours"), pair("bark.tip_colours"));
        let mut colours = [base[0].mix(tip[0], thin), base[1].mix(tip[1], thin)];
        if let Setting::Colour(Some(ground)) = self.plant.get("ground_colour") {
            let blend = self.plant.number("ground_blend").max(0.01);
            let by = (1.0 - y / blend).clamp(0.0, 1.0);
            colours = colours.map(|c| c.mix(ground, by));
        }
        colours.map(|c| c.dry((1.0 - self.health) * 0.4))
    }

    fn tube(&mut self, out: &mut MeshBuilder, stem: &Stem, sides_share: f32) {
        let layer = self.layers[stem.layer];
        let sides = ((layer.number("sides") * sides_share).round() as usize).max(3);
        let flat = layer.toggle("flat_shaded");
        let (flare, flare_height, lobes) = if stem.grounded && stem.depth == 0 {
            (layer.number("flare"), layer.number("flare_height").max(0.01), layer.number("flare_lobes"))
        } else {
            (0.0, 1.0, 0.0)
        };
        let join = if stem.depth > 0 { layer.number("join") } else { 0.0 };
        let lumps = layer.value("lumps");
        let lump_size = layer.number("lump_size").max(0.01);
        let style = self.plant.text("bark.style");
        let own = (!["plain", "ridged", "plates", "rings", "peeling"].contains(&style.as_str()))
            .then(|| self.picture(&style))
            .flatten();
        let contrast = self.plant.number("bark.contrast");
        let scale = self.plant.number("bark.scale").max(0.01);
        let moss_pair = match self.plant.get("bark.moss") {
            Setting::Pair(x) => x,
            _ => [Colour::new(0.23, 0.35, 0.16); 2],
        };
        let mut r = Rng::new(&[stem.key, 71]);
        let knots: Vec<(f32, f32, f32)> = (0..(layer.value("knots").varied(r.signed(), false) * stem.length)
            .round()
            .clamp(0.0, 64.0) as usize)
            .map(|_| (r.unit() * stem.length, r.unit() * std::f32::consts::TAU, 0.3 + 0.4 * r.unit()))
            .collect();
        let li = stem.layer as u16;
        let pts = &stem.points;
        let mut along = vec![0.0f32; pts.len()];
        for i in 1..pts.len() {
            along[i] = along[i - 1] + len(sub(pts[i].position, pts[i - 1].position));
        }
        let base_r = stem.base_radius().max(1e-4);
        let (moss_on, moss_side) = (self.moss > 0.0, self.moss_side);
        let ring = |i: usize, j: usize| -> (V3, V3) {
            let p = pts[i];
            let s0 = p.side;
            let s1 = norm_or(cross(p.direction, s0), perpendicular(p.direction));
            let face = if moss_on { dot(moss_side, s1).atan2(dot(moss_side, s0)) - std::f32::consts::PI } else { 0.0 };
            let theta = face + std::f32::consts::TAU * j as f32 / sides as f32;
            let out = add(mul(s0, theta.cos()), mul(s1, theta.sin()));
            let a = along[i];
            let mut radius = p.radius;
            if flare > 0.0 && a < flare_height {
                radius *= 1.0 + flare * (1.0 - a / flare_height).powi(2) * (1.0 + 0.6 * (lobes * theta).cos());
            }
            if join > 0.0 {
                radius *= 1.0 + join * (1.0 - a / (base_r * 4.0)).max(0.0).powi(2);
            }
            let lump = lumps.at(0.0, false, p.t);
            if lump > 0.0 {
                radius *= 1.0 + lump * 0.3 * noise(mul(add(p.position, out), 1.0 / lump_size), stem.key);
            }
            for (ka, kt, ks) in &knots {
                let d = ((a - ka) / (base_r * 2.0)).powi(2) + ((theta - kt).sin() * 2.0).powi(2);
                radius *= 1.0 + ks * (-d * 3.0).exp();
            }
            (add(p.position, mul(out, radius)), out)
        };
        for i in 0..pts.len().saturating_sub(1) {
            let mid_r = (pts[i].radius + pts[i + 1].radius) * 0.5;
            let mid_y = (pts[i].position[1] + pts[i + 1].position[1]) * 0.5;
            let colours = self.bark_colours(mid_y, mid_r).map(quantise);
            let moss = (self.moss * 3.0).round() / 3.0;
            let key = hash(&format!("bark {} {} {moss} {style} {contrast}", colours[0].hex(), colours[1].hex()));
            let seed = self.seed;
            let cell = self
                .atlas
                .cell(key, BARK, colours[0].rgb, 32, 32, |p, x, y, w, h| paint::bark(p, (x, y, w, h), &style, colours, contrast, moss, moss_pair, own, seed));
            let v_span = ((along[i + 1] - along[i]) / scale).clamp(0.05, 1.0);
            let wind = |k: usize| (self.wind(pts[k].position, stem.hold, pts[k].swing), self.inner(pts[k].position));
            if flat {
                for j in 0..sides {
                    let c = [ring(i, j), ring(i, j + 1), ring(i + 1, j + 1), ring(i + 1, j)];
                    let n = norm(cross(sub(c[1].0, c[0].0), sub(c[3].0, c[0].0)));
                    let facing = add(add(c[0].1, c[1].1), add(c[2].1, c[3].1));
                    let n = if dot(n, facing) < 0.0 { mul(n, -1.0) } else { n };
                    let uv = [(j, 0.0), (j + 1, 0.0), (j + 1, v_span), (j, v_span)].map(|(jj, v)| self.atlas.uv(cell, jj as f32 / sides as f32, v));
                    let ids: Vec<u32> = (0..4)
                        .map(|k| {
                            let (wind, inner) = wind(if k < 2 { i } else { i + 1 });
                            out.vertex(c[k].0, n, uv[k], wind, inner, li)
                        })
                        .collect();
                    out.quad(ids[0], ids[1], ids[2], ids[3], facing);
                }
            } else {
                let mut rows = [vec![], vec![]];
                for (row, k) in [(0, i), (1, i + 1)] {
                    let (wind, inner) = wind(k);
                    for j in 0..=sides {
                        let (p, n) = ring(k, j);
                        rows[row].push((
                            out.vertex(
                                p,
                                n,
                                self.atlas
                                    .uv(cell, j as f32 / sides as f32, row as f32 * v_span),
                                wind,
                                inner,
                                li,
                            ),
                            n,
                        ));
                    }
                }
                for j in 0..sides {
                    let facing = add(rows[0][j].1, rows[1][j + 1].1);
                    out.quad(rows[0][j].0, rows[0][j + 1].0, rows[1][j + 1].0, rows[1][j].0, facing);
                }
            }
        }
        // the tip, closed to a point or snapped off rough
        let last = pts.len() - 1;
        let p = pts[last];
        let colours = self.bark_colours(p.position[1], p.radius).map(quantise);
        let key = hash(&format!("tip {} {}", colours[0].hex(), colours[1].hex()));
        let cell = self
            .atlas
            .cell(key, BARK, colours[0].rgb, 32, 32, |pic, x, y, w, h| paint::flat(pic, (x, y, w, h), colours));
        let (wind, inner) = (self.wind(p.position, stem.hold, p.swing), self.inner(p.position));
        let rough = stem.broken.unwrap_or(0.0);
        let point = add(p.position, mul(p.direction, p.radius * if stem.broken.is_some() { 0.3 } else { 1.5 }));
        let centre = out.vertex(point, p.direction, self.atlas.uv(cell, 0.5, 0.5), wind, inner, li);
        for j in 0..sides {
            let (a, na) = ring(last, j);
            let (b, nb) = ring(last, j + 1);
            let jag = |q: V3, k: usize| if rough > 0.0 && k.is_multiple_of(2) { add(q, mul(p.direction, p.radius * rough * Rng::new(&[stem.key, k as u64]).unit())) } else { q };
            let ia = out.vertex(jag(a, j), lerp(na, p.direction, 0.5), self.atlas.uv(cell, 0.0, 0.0), wind, inner, li);
            let ib = out.vertex(jag(b, j + 1), lerp(nb, p.direction, 0.5), self.atlas.uv(cell, 1.0, 0.0), wind, inner, li);
            out.triangle(ia, ib, centre, add(add(na, nb), p.direction));
        }
    }

    fn leaf_cell(&mut self, outline: &str, widest: f32, colours: [Colour; 2]) -> [f32; 4] {
        let own = (!OUTLINES.contains(&outline) && outline != "whole")
            .then(|| self.picture(outline))
            .flatten();
        let key = hash(&format!("leaf {outline} {:.2} {} {}", widest, colours[0].hex(), colours[1].hex()));
        let outline = outline.to_string();
        self.atlas
            .cell(key, LEAF, colours[0].rgb, 24, 32, |p, x, y, w, h| paint::leaf(p, (x, y, w, h), &outline, widest, colours, own))
    }

    fn sprite(&mut self, out: &mut MeshBuilder, s: &Sprite, grow: f32) {
        let li = s.layer as u16;
        let (wind, inner) = (self.wind(s.origin, s.hold, s.hold.swing), self.inner(s.origin));
        let colours = s.colours.map(|c| quantise(c.shade(s.shade)));
        let (l, w) = (s.length * grow, s.width * grow);
        let at = |x: f32, y: f32, z: f32| add(add(add(s.origin, mul(s.across, x * w)), mul(s.along, y * l)), mul(s.normal, z));
        match &s.form {
            SpriteForm::Leaf { outline, widest, fold, curl } => {
                let cell = self.leaf_cell(outline, *widest, colours);
                let mut ids = [[0u32; 3]; 3];
                for (yi, y) in [0.0f32, 0.5, 1.0].into_iter().enumerate() {
                    for (xi, x) in [-0.5f32, 0.0, 0.5].into_iter().enumerate() {
                        let z = fold * x.abs() * w - curl * l * 0.4 * y * y;
                        ids[yi][xi] = out.vertex(at(x, y, z), self.soft_normal(s, at(x, y, z), s.normal), self.atlas.uv(cell, x + 0.5, y), wind, inner, li);
                    }
                }
                for yi in 0..2 {
                    for xi in 0..2 {
                        out.quad(ids[yi][xi], ids[yi][xi + 1], ids[yi + 1][xi + 1], ids[yi + 1][xi], s.normal);
                    }
                }
            }
            SpriteForm::Cluster {
                form,
                cards,
                bulge,
                trim,
                picture,
                leaves,
                contrast,
                pixels,
            } => {
                let shade = s.shade;
                let pairs: Vec<[Colour; 2]> = self
                    .leaf_pairs
                    .iter()
                    .map(|p| p.map(|c| quantise(c.shade(shade))))
                    .collect();
                if form == "facets" {
                    let cell = self
                        .atlas
                        .cell(hash(&format!("facets {}", colours[0].hex())), FLAT, colours[0].rgb, 8, 8, |p, x, y, w, h| paint::flat(p, (x, y, w, h), colours));
                    self.clump(out, s, cell, *bulge, grow, wind, inner, li);
                    return;
                }
                let own = (picture != "made").then(|| self.picture(picture)).flatten();
                let (outline, widest) = self.cluster_outline.clone();
                let key = hash(&format!("cluster {} {picture} {leaves} {contrast} {pixels} {}", s.layer, colours[0].hex()));
                let seed = s.layer as u64;
                let size = (*pixels).clamp(16, 256) as u32;
                let (count, contrast) = (*leaves, *contrast);
                let cell = self
                    .atlas
                    .cell(key, CLUSTER, colours[0].rgb, size, size, |p, x, y, w, h| match own {
                        Some(own) => paint::leaf(p, (x, y, w, h), "whole", 0.5, [Colour::new(0.62, 0.62, 0.62); 2], Some(own)),
                        None => paint::cluster(p, (x, y, w, h), &outline, widest, &pairs, count, contrast, 1.0, seed),
                    });
                let cards = if form == "card" || form == "dome" { 1 } else { (*cards).clamp(2, 3) };
                for c in 0..cards {
                    let turn = c as f32 * 180.0 / cards as f32;
                    let across = rotate(s.across, s.along, turn);
                    let normal = norm(cross(across, s.along));
                    let centre = s.origin;
                    let half = l * 0.5;
                    let point = |x: f32, y: f32, z: f32| add(add(add(centre, mul(across, x * half * 2.0)), mul(s.along, y * half * 2.0)), mul(normal, z));
                    let dome = if form == "dome" { *bulge } else { 0.0 };
                    let cut = trim * 0.22;
                    let corners: Vec<(f32, f32)> = if cut > 0.05 {
                        vec![(-0.5 + cut, -0.5), (0.5 - cut, -0.5), (0.5, -0.5 + cut), (0.5, 0.5 - cut), (0.5 - cut, 0.5), (-0.5 + cut, 0.5), (-0.5, 0.5 - cut), (-0.5, -0.5 + cut)]
                    } else {
                        vec![(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                    };
                    let mid = out.vertex(point(0.0, 0.0, dome * half), self.soft_normal(s, point(0.0, 0.0, dome * half), normal), self.atlas.uv(cell, 0.5, 0.5), wind, inner, li);
                    let ids: Vec<u32> = corners
                        .iter()
                        .map(|&(x, y)| (x, y, point(x, y, -dome * half * 0.3)))
                        .map(|(x, y, p)| out.vertex(p, self.soft_normal(s, p, normal), self.atlas.uv(cell, x + 0.5, 0.5 - y), wind, inner, li))
                        .collect();
                    for k in 0..ids.len() {
                        out.triangle(mid, ids[k], ids[(k + 1) % ids.len()], normal);
                    }
                }
            }
            SpriteForm::Bloom { form, petals, petal_wide, cup, heart } => self.bloom(out, s, form, *petals, *petal_wide, *cup, *heart, colours, grow, wind, inner, li),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn clump(&mut self, out: &mut MeshBuilder, s: &Sprite, cell: [f32; 4], bulge: f32, grow: f32, wind: [f32; 4], inner: f32, li: u16) {
        let r = s.length * grow * 0.5;
        let mut rng = Rng::new(&[s.key, 91]);
        let axes = [s.across, s.along, s.normal];
        let points: Vec<V3> = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]]
            .iter()
            .map(|d: &[f32; 3]| {
                let k = r * (1.0 + bulge * rng.signed() * 0.5);
                add(s.origin, add(add(mul(axes[0], d[0] * k), mul(axes[1], d[1] * k)), mul(axes[2], d[2] * k)))
            })
            .collect();
        let faces = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)];
        for (a, b, c) in faces {
            let centre = mul(add(add(points[a], points[b]), points[c]), 1.0 / 3.0);
            let n = norm(sub(centre, s.origin));
            let ids = [a, b, c].map(|k| out.vertex(points[k], self.soft_normal(s, points[k], n), self.atlas.uv(cell, 0.5, k as f32 / 6.0), wind, inner, li));
            out.triangle(ids[0], ids[1], ids[2], n);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bloom(&mut self, out: &mut MeshBuilder, s: &Sprite, form: &str, petals: usize, petal_wide: f32, cup: f32, heart: [Colour; 2], colours: [Colour; 2], grow: f32, wind: [f32; 4], inner: f32, li: u16) {
        let size = s.length * grow.sqrt();
        let face = s.along;
        let flat_cell = |b: &mut Self, c: [Colour; 2]| {
            b.atlas
                .cell(hash(&format!("flat {} {}", c[0].hex(), c[1].hex())), FLAT, c[0].rgb, 8, 8, |p, x, y, w, h| paint::flat(p, (x, y, w, h), c))
        };
        match form {
            "flower" | "bell" => {
                let cup = if form == "bell" { cup.max(0.8) } else { cup };
                let cell = self
                    .atlas
                    .cell(hash(&format!("petal {} {}", colours[0].hex(), colours[1].hex())), LEAF, colours[0].rgb, 16, 24, |p, x, y, w, h| paint::petal(p, (x, y, w, h), colours));
                let petals = petals.clamp(1, 32);
                let half_width = petal_wide * size * (std::f32::consts::PI / petals as f32).min(1.2) * 0.5;
                for k in 0..petals {
                    let dir = rotate(s.across, face, k as f32 * 360.0 / petals as f32);
                    let side = norm(cross(face, dir));
                    let tip = add(add(s.origin, mul(dir, size * 0.5 * (1.0 - cup * 0.5))), mul(face, cup * size * 0.45));
                    let middle = add(add(s.origin, mul(dir, size * 0.25)), mul(face, cup * size * 0.12));
                    let n = norm(lerp(face, mul(dir, -1.0), cup * 0.5));
                    let ids = [(s.origin, 0.5, 0.0), (add(middle, mul(side, -half_width)), 0.0, 0.5), (tip, 0.5, 1.0), (add(middle, mul(side, half_width)), 1.0, 0.5)].map(|(p, u, v)| out.vertex(p, n, self.atlas.uv(cell, u, v), wind, inner, li));
                    out.quad(ids[0], ids[1], ids[2], ids[3], n);
                }
                let cell = flat_cell(self, heart);
                let centre = out.vertex(add(s.origin, mul(face, size * 0.04)), face, self.atlas.uv(cell, 0.5, 0.0), wind, inner, li);
                let ring: Vec<u32> = (0..6)
                    .map(|k| out.vertex(add(s.origin, mul(rotate(s.across, face, k as f32 * 60.0), size * 0.12)), face, self.atlas.uv(cell, 0.5, 1.0), wind, inner, li))
                    .collect();
                for k in 0..6 {
                    out.triangle(centre, ring[k], ring[(k + 1) % 6], face);
                }
            }
            _ => {
                // ball, cone and catkin are solids round their axis
                let cell = flat_cell(self, colours);
                let (length, rings, sides): (f32, usize, usize) = match form {
                    "cone" => (size * 1.3, 4, 6),
                    "catkin" => (size * 2.5, 5, 5),
                    _ => (size, 4, 6),
                };
                let radius = |t: f32| match form {
                    "cone" => size * 0.4 * (1.0 - t * 0.85) * (t * 6.0).min(1.0),
                    "catkin" => size * 0.15 * (1.0 - t * 0.6),
                    _ => size * 0.5 * (std::f32::consts::PI * t).sin(),
                };
                let mut grid = vec![];
                for i in 0..=rings {
                    let t = i as f32 / rings as f32;
                    let row: Vec<(u32, V3)> = (0..=sides)
                        .map(|j| {
                            let out_dir = rotate(s.across, face, j as f32 * 360.0 / sides as f32);
                            let p = add(add(s.origin, mul(face, length * t)), mul(out_dir, radius(t)));
                            (out.vertex(p, out_dir, self.atlas.uv(cell, j as f32 / sides as f32, t), wind, inner, li), out_dir)
                        })
                        .collect();
                    grid.push(row);
                }
                for i in 0..rings {
                    for j in 0..sides {
                        out.quad(grid[i][j].0, grid[i][j + 1].0, grid[i + 1][j + 1].0, grid[i + 1][j].0, grid[i][j].1);
                    }
                }
            }
        }
    }

    fn ribbon(&mut self, out: &mut MeshBuilder, r: &Ribbon) {
        let li = r.layer as u16;
        let colours = r.colours.map(quantise);
        let cell = self.leaf_cell("whole", 0.5, colours);
        let mut rows: Vec<[u32; 3]> = vec![];
        let mut normals = vec![];
        for (i, (p, across, half, t, swing)) in r.points.iter().enumerate() {
            let dir = if i + 1 < r.points.len() { sub(r.points[i + 1].0, *p) } else { sub(*p, r.points[i.saturating_sub(1)].0) };
            let n = norm_or(cross(*across, dir), [0.0, 1.0, 0.0]);
            let (wind, inner) = (self.wind(*p, r.hold, *swing), self.inner(*p));
            let row = [(-1.0, 0.0), (0.0, 0.5), (1.0, 1.0)].map(|(k, u): (f32, f32)| {
                let wind = [wind[0], wind[1], self.flutter * half * k.abs(), wind[3]];
                out.vertex(add(*p, mul(*across, half * k)), n, self.atlas.uv(cell, u, *t), wind, inner, li)
            });
            rows.push(row);
            normals.push(n);
        }
        for i in 0..rows.len().saturating_sub(1) {
            let t = r.points[i].3;
            let torn = |side: usize| {
                r.tears
                    .iter()
                    .enumerate()
                    .any(|(k, x)| k % 2 == side && (t - x).abs() < 0.5 / r.points.len() as f32)
            };
            for side in 0..2 {
                if !torn(side) {
                    out.quad(rows[i][side], rows[i][side + 1], rows[i + 1][side + 1], rows[i + 1][side], normals[i]);
                }
            }
        }
    }

    /// Two crossed cards with pictures of `full` from the front and the side.
    pub fn flat(&mut self, full: &GrownLevel, from: f32) -> GrownLevel {
        let points: Vec<V3> = full
            .bark
            .vertices
            .iter()
            .chain(&full.leaves.vertices)
            .map(|v| v.position)
            .collect();
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &points {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        if points.is_empty() {
            return GrownLevel { from, flat: true, ..Default::default() };
        }
        let height = (hi[1] - lo[1]).max(0.01);
        let wide = (hi[0] - lo[0]).max(hi[2] - lo[2]).max(0.01);
        let rows = 96u32;
        let columns = ((rows as f32 * wide / height).round() as u32).clamp(8, 256);
        let centre = [(lo[0] + hi[0]) * 0.5, 0.0, (lo[2] + hi[2]) * 0.5];
        let mut out = MeshBuilder::new(true);
        for (axis, across) in [(0usize, [1.0, 0.0, 0.0]), (2, [0.0, 0.0, 1.0])] {
            let picture = self.raster(full, axis, centre[axis] - wide * 0.5, lo[1], wide, height, columns, rows);
            let key = hash(&format!("flat {axis} {}", self.atlas.cells()));
            let cell = self
                .atlas
                .cell(key, FLAT + 1, [0.0; 3], columns, rows, |p, x, y, w, h| {
                    for j in 0..h {
                        for i in 0..w {
                            p.set(x + i, y + j, picture.get(i, j));
                        }
                    }
                });
            let normal = norm(cross(across, [0.0, 1.0, 0.0]));
            let corner = |u: f32, v: f32| add(add(centre, mul(across, (u - 0.5) * wide)), [0.0, lo[1] + (1.0 - v) * height, 0.0]);
            let ids = [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)].map(|(u, v)| out.vertex(corner(u, v), normal, self.atlas.uv(cell, u, v), [self.sway * (1.0 - v), 0.0, 0.0, 0.0], 0.0, 0));
            out.quad(ids[0], ids[1], ids[2], ids[3], normal);
        }
        let leaves = out.finish();
        let stats = LevelStats {
            triangles: leaves.triangles(),
            stems: 0,
            leaves: 0,
            draw_calls: 1,
            layer_triangles: vec![0; self.layers.len()],
        };
        GrownLevel {
            from,
            casts_shadows: full.casts_shadows,
            bark: GrownMesh::default(),
            leaves,
            flat: true,
            stats,
        }
    }

    // draws `level` seen along the axis other than `axis` and y, into a picture of `columns` by `rows`
    #[allow(clippy::too_many_arguments)]
    fn raster(&self, level: &GrownLevel, axis: usize, left: f32, bottom: f32, wide: f32, height: f32, columns: u32, rows: u32) -> Picture {
        let mut picture = Picture::new(columns, rows);
        let mut depth = vec![f32::MAX; (columns * rows) as usize];
        let deep = if axis == 0 { 2 } else { 0 };
        let light = norm([0.3, 0.8, 0.5]);
        for mesh in [&level.bark, &level.leaves] {
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v = [tri[0], tri[1], tri[2]].map(|i| mesh.vertices[i as usize]);
                let screen = v.map(|x| [(x.position[axis] - left) / wide * columns as f32, (1.0 - (x.position[1] - bottom) / height) * rows as f32, x.position[deep]]);
                let (x0, x1) = (
                    screen
                        .iter()
                        .map(|p| p[0])
                        .fold(f32::MAX, f32::min)
                        .max(0.0) as u32,
                    (screen.iter().map(|p| p[0]).fold(f32::MIN, f32::max).ceil() as u32).min(columns),
                );
                let (y0, y1) = (
                    screen
                        .iter()
                        .map(|p| p[1])
                        .fold(f32::MAX, f32::min)
                        .max(0.0) as u32,
                    (screen.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as u32).min(rows),
                );
                let area = (screen[1][0] - screen[0][0]) * (screen[2][1] - screen[0][1]) - (screen[2][0] - screen[0][0]) * (screen[1][1] - screen[0][1]);
                if area.abs() < 1e-9 {
                    continue;
                }
                for y in y0..y1 {
                    for x in x0..x1 {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let w1 = ((px - screen[0][0]) * (screen[2][1] - screen[0][1]) - (screen[2][0] - screen[0][0]) * (py - screen[0][1])) / area;
                        let w2 = ((screen[1][0] - screen[0][0]) * (py - screen[0][1]) - (px - screen[0][0]) * (screen[1][1] - screen[0][1])) / area;
                        let w0 = 1.0 - w1 - w2;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let z = w0 * screen[0][2] + w1 * screen[1][2] + w2 * screen[2][2];
                        let at = (y * columns + x) as usize;
                        if z >= depth[at] {
                            continue;
                        }
                        let u = w0 * v[0].uv[0] + w1 * v[1].uv[0] + w2 * v[2].uv[0];
                        let vv = w0 * v[0].uv[1] + w1 * v[1].uv[1] + w2 * v[2].uv[1];
                        let texel = self
                            .atlas
                            .picture
                            .get((u * self.atlas.picture.width as f32) as u32, vv as u32);
                        if texel[3] < 128 {
                            continue;
                        }
                        let n = norm(add(add(mul(v[0].normal, w0), mul(v[1].normal, w1)), mul(v[2].normal, w2)));
                        let lit = 0.65 + 0.45 * dot(n, light).abs();
                        depth[at] = z;
                        picture.set(
                            x,
                            y,
                            [0, 1, 2]
                                .map(|c| (texel[c] as f32 * lit).min(255.0) as u8)
                                .into_iter()
                                .chain([255])
                                .collect::<Vec<u8>>()
                                .try_into()
                                .unwrap(),
                        );
                    }
                }
            }
        }
        picture
    }
}

/// Close enough colours share a cell.
fn quantise(c: Colour) -> Colour {
    Colour {
        rgb: c.rgb.map(|x| (x.clamp(0.0, 1.0) * 24.0).round() / 24.0),
    }
}
