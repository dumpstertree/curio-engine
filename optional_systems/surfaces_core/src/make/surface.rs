use crate::make::chart::Chart;
use crate::make::layer_plan::LayerPlan;
use crate::make::own_map::OwnMap;
use crate::make::pattern_look::PatternLook;
use crate::make::sheets;
use crate::make::source::Source;
use crate::make::spot_plan::SpotPlan;
use crate::make::worker::Worker;
use crate::pieces::outlines::Outlines;
use crate::pieces::pattern_plan::PatternPlan;
use crate::place::wall_lines::WallLines;
use crate::{Colour, Face, Fix, LayerAt, LayerType, Look, Made, Parts, PieceAt, Place, Skin, Stain, StainSheet, SurfaceAt, SurfaceFile, SurfaceOptions};
use design_core::maths::{V3, add, mul};
use design_core::rng::{Rng, hash};
use design_core::share::each_with;
use placement_core::{Placed, PlacementFile, Space, SpaceMaps};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

// places looked at along each side of a square of the space for its maps
const LOOKS: usize = 3;
// metres of a cell stains are looked up by
const CELL: f32 = 2.0;

/// A design where it lies, ready to make any piece of it. Making one is quick: no texel is made until it is asked for.
#[derive(Debug, Clone)]
pub struct Surface {
    pub(crate) key: u64,
    /// Metres to a texel.
    pub(crate) texel: f32,
    pub(crate) over: bool,
    pub(crate) own: Option<Colour>,
    pub(crate) tint: Option<(Colour, f32)>,
    pub(crate) lift: f32,
    pub(crate) largest: u32,
    pub(crate) age: f32,
    pub(crate) age_by: Option<Arc<Vec<f32>>>,
    pub(crate) near: f32,
    // how far in front of a wall's foot the ground's maps are read
    pub(crate) before: f32,
    pub(crate) gap: f32,
    pub(crate) look: PatternLook,
    pub(crate) pattern: Option<PatternPlan>,
    pub(crate) layers: Vec<LayerPlan>,
    pub(crate) space: Option<Space>,
    pub(crate) place: Place,
    // the floor, then the faces and the columns in the place's order
    pub(crate) charts: Vec<Chart>,
    pub(crate) skins: Vec<Option<Arc<Outlines>>>,
    pub(crate) sound: Vec<bool>,
    pub(crate) walls: WallLines,
    // whether anything asks for walls near a floor, or which way a wall's own mesh faces
    pub(crate) asks_walls: bool,
    pub(crate) asks_up: bool,
    pub(crate) stains: Vec<Stain>,
    stain_cells: HashMap<[i32; 2], Vec<u32>>,
    pub(crate) stain_sheets: Vec<StainSheet>,
    /// The layer stains lie right over; none is under them all.
    pub(crate) stains_over: Option<usize>,
    pub(crate) shown_map: (String, Option<Source>),
    /// What was out of range or missing, and what was done instead. The file's own are not here.
    pub fixes: Vec<Fix>,
}

impl Surface {
    pub fn new(file: &SurfaceFile, place: &Place, options: &SurfaceOptions) -> Surface {
        let mut fixes = vec![];
        let seed = options.seed;
        let mut names = file.map_names();
        names.push(options.shown_map.clone());
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let space = place.space.as_ref().map(|space| {
            let (space, wrong) = space.checked();
            fixes.extend(wrong.into_iter().map(|x| Fix::new(&x.at, x.what)));
            space.into_owned()
        });
        let maps = space.as_ref().map_or(SpaceMaps::default(), |space| {
            let files: Vec<&PlacementFile> = place
                .placement
                .as_deref()
                .into_iter()
                .chain([&file.ground])
                .collect();
            SpaceMaps::new(space, &files, &names, place.map_seed.unwrap_or(seed), place.placed.as_deref())
        });
        let by = file.text("age_by");
        let age_by = maps.get(&by);
        if !by.is_empty() && age_by.is_none() {
            fixes.push(Fix::new("age_by", format!("the ground has no map `{by}`; `age` is used")));
        }

        let mut charts = vec![Chart::Floor];
        let mut skins = vec![None];
        let mut sound = vec![true];
        let mut outlines: HashMap<*const Skin, Arc<Outlines>> = HashMap::new();
        for (i, face) in place.faces.iter().enumerate() {
            let is_sound = face.is_sound();
            if !is_sound {
                fixes.push(Fix::new(&format!("faces/{i}"), "is no wall: its place, way or size is not one; left out"));
            }
            let face = if is_sound { face.clone() } else { Face::new([0.0; 3], [1.0, 0.0], 1.0, 1.0) };
            skins.push(face.skin.as_ref().map(|x| {
                outlines
                    .entry(Arc::as_ptr(x))
                    .or_insert_with(|| Arc::new(Outlines::new(x)))
                    .clone()
            }));
            charts.push(Chart::wall(&face));
            sound.push(is_sound);
        }
        for (i, column) in place.columns.iter().enumerate() {
            let is_sound = column.is_sound();
            if !is_sound {
                fixes.push(Fix::new(&format!("columns/{i}"), "is no column: its place, outline or bands are not one; left out"));
            }
            let spare = crate::Column::round([0.0; 3], 1.0, 1.0, 8);
            charts.push(Chart::column(if is_sound { column } else { &spare }));
            skins.push(None);
            sound.push(is_sound);
        }

        let spots = |name: &str| find_spots(name, place, space.as_ref(), &charts, &sound);
        let layers: Vec<LayerPlan> = (0..file.layers.len())
            .filter_map(|i| LayerPlan::new(file, i, space.as_ref(), &maps, seed, &options.pictures, spots, &mut fixes))
            .collect();
        let look = PatternLook::new(file);
        let pattern = PatternPlan::new(&file.pattern, seed);
        let near = file.number("near").max(0.01);
        let shown_map = (
            options.shown_map.clone(),
            match OwnMap::parse(&options.shown_map) {
                Some(x) => Some(Source::Own(x)),
                None => maps.get(&options.shown_map).map(Source::Map),
            },
        );
        let asks = |x: OwnMap| layers.iter().any(|l| l.reads(x)) || matches!(shown_map.1, Some(Source::Own(y)) if y == x);
        let asks_walls = look.border > 0.0 || asks(OwnMap::Foot) || asks(OwnMap::Corner) || layers.iter().any(|x| x.kind == LayerType::Dust);
        let asks_up = asks(OwnMap::FacesUp);
        let walls = if asks_walls { WallLines::new(wall_lines(place, space.as_ref(), &sound), near.max(look.border)) } else { WallLines::default() };
        let age = options
            .age
            .filter(|x| x.is_finite())
            .unwrap_or(file.number("age"))
            .clamp(0.0, 1.0);
        let texels = if options.texels.is_finite() { options.texels.clamp(0.25, 256.0) } else { 16.0 };
        let stains: Vec<Stain> = place
            .stains
            .iter()
            .filter(|x| x.at.iter().chain([&x.strength]).all(|v| v.is_finite()) && x.reach > 0.0 && x.reach < 1e3)
            .copied()
            .collect();
        let before = space.as_ref().map_or(0.25, |x| (x.square * 0.5).max(0.25));
        let mut stain_cells: HashMap<[i32; 2], Vec<u32>> = HashMap::new();
        for (i, x) in stains.iter().enumerate() {
            let cell = |v: f32| (v / CELL).floor() as i32;
            let reach = x.reach + before * 1.5;
            for cz in cell(x.at[2] - reach)..=cell(x.at[2] + reach) {
                for cx in cell(x.at[0] - reach)..=cell(x.at[0] + reach) {
                    stain_cells.entry([cx, cz]).or_default().push(i as u32);
                }
            }
        }
        Surface {
            key: Rng::new(&[seed, hash("surface")]).next(),
            texel: 1.0 / texels,
            over: options.over,
            own: options.own,
            tint: options.tint.filter(|x| x.1 > 0.0),
            lift: if options.lift.is_finite() { options.lift } else { 0.0 },
            largest: options.largest.clamp(64, 16384),
            age,
            age_by,
            near,
            before,
            gap: pattern.as_ref().map_or(0.0, |x| x.gap),
            look,
            pattern,
            stains_over: layers.iter().rposition(|x| x.kind == LayerType::Missing),
            layers,
            space,
            charts,
            skins,
            sound,
            walls,
            asks_walls,
            asks_up,
            stains,
            stain_cells,
            stain_sheets: place
                .stain_sheets
                .iter()
                .filter(|x| x.picture.width > 0 && (0..2).all(|i| x.max[i] > x.min[i]))
                .cloned()
                .collect(),
            place: place.clone(),
            shown_map,
            fixes,
        }
    }

    pub(crate) fn stains_near(&self, at: [f32; 2]) -> &[u32] {
        self.stain_cells
            .get(&at.map(|x| (x / CELL).floor() as i32))
            .map_or(&[], Vec::as_slice)
    }

    /// Where it lies, as it was given.
    pub fn place(&self) -> &Place {
        &self.place
    }

    /// Metres to a texel.
    pub fn texel(&self) -> f32 {
        self.texel
    }

    /// Everything, as pictures and meshes.
    pub fn make_all(&self) -> Made {
        self.make(&self.place.parts())
    }

    /// The pictures and meshes of some of it, worked out on all of the machine's cores. The same as in the whole.
    pub fn make(&self, parts: &Parts) -> Made {
        self.make_as(parts, Look::Real)
    }

    /// `make`, painted as something else than itself.
    pub fn make_as(&self, parts: &Parts, look: Look) -> Made {
        sheets::make(self, parts, look)
    }

    /// Every mark where it is painted: its layer's id and its corners from the left top one round.
    pub fn marks(&self) -> Vec<(String, [V3; 4])> {
        self.layers
            .iter()
            .flat_map(|x| x.marks.iter().map(|m| (x.id.clone(), m.corners())))
            .collect()
    }

    fn ask(&self, worker: &mut Worker, chart: usize, at: [f32; 2]) -> SurfaceAt {
        let texel = worker.texel(chart, at.map(|x| (x / self.texel).floor() as i32), true);
        SurfaceAt {
            // as a picture holds it
            colour: Colour { rgb: texel.colour.bytes().map(|x| x as f32 / 255.0) },
            base: texel.base,
            piece: worker
                .piece
                .as_ref()
                .filter(|_| !texel.gone)
                .map(|(piece, kept)| PieceAt {
                    key: kept.key,
                    middle: {
                        let mut p = self.charts[chart].stand(piece.middle, 0.0).place;
                        if chart == 0 {
                            p[1] = self.floor_height([p[0], p[2]]);
                        }
                        p
                    },
                    size: piece.half.map(|x| x * 2.0),
                    edge: piece.edge,
                }),
            broken: texel.broken,
            height: texel.height,
            layers: self
                .layers
                .iter()
                .zip(&worker.amounts)
                .map(|(x, amount)| LayerAt { id: x.id.clone(), amount: *amount })
                .collect(),
        }
    }

    fn floor_height(&self, at: [f32; 2]) -> f32 {
        self.space.as_ref().map_or(0.0, |x| x.height_at(at))
    }

    /// What the floor is like at x and z.
    pub fn floor_at(&self, at: [f32; 2]) -> SurfaceAt {
        self.ask(&mut Worker::new(self), 0, at.map(|x| if x.is_finite() { x } else { 0.0 }))
    }

    /// What a face of the place is like at metres along it from its left end and up it from its foot; none when there is no
    /// such face.
    pub fn face_at(&self, face: usize, along: f32, up: f32) -> Option<SurfaceAt> {
        self.wall_at(face + 1, [along, up])
            .filter(|_| face < self.place.faces.len())
    }

    /// What a column of the place is like at metres round it from its first corner and up it; none when there is no such
    /// column.
    pub fn column_at(&self, column: usize, round: f32, up: f32) -> Option<SurfaceAt> {
        self.wall_at(column + 1 + self.place.faces.len(), [round, up])
    }

    fn wall_at(&self, chart: usize, at: [f32; 2]) -> Option<SurfaceAt> {
        if !*self.sound.get(chart)? || !at.iter().all(|x| x.is_finite()) {
            return None;
        }
        Some(self.ask(&mut Worker::new(self), chart, self.charts[chart].sheet(at)))
    }

    /// What it is like at a place in the world: on the face or the column that is there, and else on the floor.
    pub fn at(&self, place: [f32; 3]) -> SurfaceAt {
        let mut best = (0.08f32, None);
        for (i, face) in self
            .place
            .faces
            .iter()
            .enumerate()
            .filter(|x| self.sound[x.0 + 1])
        {
            let d = [place[0] - face.foot[0], place[1] - face.foot[1], place[2] - face.foot[2]];
            let out = face.out();
            let along = d[0] * face.along[0] + d[2] * face.along[1];
            let off = (d[0] * out[0] + d[2] * out[1]).abs();
            // at its very foot it is the floor
            if off < best.0 && (0.0..=face.width).contains(&along) && d[1] > 1e-3 && d[1] <= face.height {
                best = (off, self.face_at(i, along, d[1]));
            }
        }
        for i in 0..self.place.columns.len() {
            let chart = i + 1 + self.place.faces.len();
            let Chart::Column { column, corners, .. } = &self.charts[chart] else { continue };
            let up = place[1] - column.foot[1];
            let Some(band) = column
                .bands
                .iter()
                .find(|x| (x.y[0]..=x.y[1]).contains(&up))
            else {
                continue;
            };
            let scale = band.scale[0] + (band.scale[1] - band.scale[0]) * (up - band.y[0]) / (band.y[1] - band.y[0]);
            let p = [place[0] - column.foot[0], place[2] - column.foot[2]].map(|x| x / scale.max(1e-3));
            for k in 0..column.outline.len() {
                let (a, b) = (column.outline[k], column.outline[(k + 1) % column.outline.len()]);
                let l = corners[k + 1] - corners[k];
                let way = [0, 1].map(|n| (b[n] - a[n]) / l.max(1e-6));
                let along = (p[0] - a[0]) * way[0] + (p[1] - a[1]) * way[1];
                let off = ((p[0] - a[0]) * way[1] - (p[1] - a[1]) * way[0]).abs() * scale;
                if off < best.0 && (0.0..=l).contains(&along) && up > 1e-3 && self.sound[chart] {
                    best = (off, self.column_at(i, corners[k] + along, up));
                }
            }
        }
        best.1
            .unwrap_or_else(|| self.floor_at([place[0], place[2]]))
    }

    /// The maps it leaves, a value for each square of its space: `paved` is 1 where a piece lies and 0 where it is gone or
    /// there never was one, `broken` how broken it is, and one for each layer that names one in `leaves`. None without a
    /// space.
    pub fn maps(&self) -> BTreeMap<String, Arc<Vec<f32>>> {
        let Some(space) = &self.space else { return BTreeMap::new() };
        let mut names = vec!["paved".to_string(), "broken".to_string()];
        names.extend(
            self.layers
                .iter()
                .map(|x| x.leaves.clone())
                .filter(|x| !x.is_empty()),
        );
        let rows: Vec<usize> = (0..space.depth).collect();
        let rows = each_with(
            &rows,
            || Worker::new(self),
            |worker, v| {
                let mut row = vec![vec![0.0f32; space.width]; names.len()];
                for u in 0..space.width {
                    let [x, z] = space.centre(v * space.width + u);
                    for k in 0..LOOKS * LOOKS {
                        let on = |k: usize| ((k as f32 + 0.5) / LOOKS as f32 - 0.5) * space.square;
                        let at = [x + on(k % LOOKS), z + on(k / LOOKS)];
                        let texel = worker.texel(0, at.map(|x| (x / self.texel).floor() as i32), false);
                        row[0][u] += (worker.piece.is_some() && !texel.gone) as u8 as f32;
                        row[1][u] += texel.broken;
                        let leaving = (0..self.layers.len()).filter(|i| !self.layers[*i].leaves.is_empty());
                        for (n, layer) in leaving.enumerate() {
                            row[n + 2][u] += worker.amounts[layer];
                        }
                    }
                }
                row
            },
        );
        let mut out: BTreeMap<String, Arc<Vec<f32>>> = BTreeMap::new();
        for (n, name) in names.into_iter().enumerate() {
            let mut map: Vec<f32> = rows
                .iter()
                .flat_map(|x| x[n].iter().map(|x| x / (LOOKS * LOOKS) as f32))
                .collect();
            // two layers can leave the one map
            if let Some(other) = out.get(&name) {
                map.iter_mut()
                    .zip(other.iter())
                    .for_each(|(a, b)| *a = a.max(*b));
            }
            out.insert(name, Arc::new(map));
        }
        out
    }

    /// Adds its maps to what is placed, for a cover or a placement that comes after it to read as traces.
    pub fn leave_in(&self, placed: &mut Placed) {
        placed.traces.extend(self.maps());
    }

    /// Adds its maps to a space of the same squares, for a placement's `game` maps and for covers.
    pub fn add_to(&self, space: &mut Space) {
        for (name, map) in self.maps() {
            space.maps.insert(name, map.to_vec());
        }
    }
}

// where walls and columns meet the floor: the faces there are, or else the sides of the open ground
fn wall_lines(place: &Place, space: Option<&Space>, sound: &[bool]) -> Vec<([f32; 2], [f32; 2], bool)> {
    let line = |face: &Face| {
        let end = face.place(face.width, 0.0, 0.0);
        ([face.foot[0], face.foot[2]], [end[0], end[2]], true)
    };
    let mut out: Vec<_> = place
        .faces
        .iter()
        .zip(&sound[1..])
        .filter(|x| *x.1)
        .map(|x| line(x.0))
        .collect();
    if let (true, Some(space)) = (out.is_empty(), space) {
        out = Face::round_space(space, 1.0).iter().map(line).collect();
    }
    for (column, _) in place
        .columns
        .iter()
        .zip(&sound[1 + place.faces.len()..])
        .filter(|x| *x.1)
    {
        let scale = column.bands.first().map_or(1.0, |x| x.scale[0]);
        let at = |i: usize| [0, 2].map(|k| column.foot[k] + column.outline[i % column.outline.len()][k / 2] * scale);
        out.extend((0..column.outline.len()).map(|i| (at(i), at(i + 1), false)));
    }
    out
}

fn floor_spot(at: [f32; 2], turn: f32) -> SpotPlan {
    let (s, c) = turn.to_radians().sin_cos();
    SpotPlan {
        place: [at[0], 0.0, at[1]],
        right: [c, 0.0, -s],
        down: [s, 0.0, c],
        column: None,
    }
}

// the places called `name`; of no name, the middle of the floor and of every face and column
fn find_spots(name: &str, place: &Place, space: Option<&Space>, charts: &[Chart], sound: &[bool]) -> Vec<SpotPlan> {
    let mut out = vec![];
    if name.is_empty() {
        let middle = match space {
            Some(x) => Some([0, 1].map(|i| x.origin[i] + x.size()[i] * 0.5)),
            None => place
                .floors
                .iter()
                .map(|x| (x.min, x.max))
                .reduce(|a, b| ([0, 1].map(|i| a.0[i].min(b.0[i])), [0, 1].map(|i| a.1[i].max(b.1[i]))))
                .map(|(lo, hi)| [0, 1].map(|i| (lo[i] + hi[i]) * 0.5)),
        };
        out.extend(middle.map(|x| floor_spot(x, 0.0)));
    } else {
        for shape in space
            .iter()
            .flat_map(|x| &x.shapes)
            .filter(|x| x.name == name)
        {
            out.extend(shape.points.iter().map(|p| floor_spot([p[0], p[1]], 0.0)));
            let mean = |list: &Vec<[f32; 2]>| [0, 1].map(|i| list.iter().map(|p| p[i]).sum::<f32>() / list.len().max(1) as f32);
            out.extend(
                shape
                    .lines
                    .iter()
                    .chain(&shape.areas)
                    .map(|x| floor_spot(mean(x), 0.0)),
            );
        }
        for item in place
            .placed
            .iter()
            .flat_map(|x| &x.items)
            .filter(|x| x.rule == name || x.thing == name)
        {
            out.push(floor_spot([item.position[0], item.position[2]], item.turn));
        }
    }
    for (i, chart) in charts.iter().enumerate().filter(|x| sound[x.0]) {
        let (spots, middle) = match chart {
            Chart::Floor => continue,
            Chart::Wall { face, .. } => (&face.spots, [face.width * 0.5, face.height * 0.5]),
            Chart::Column { column, girth, .. } => (&column.spots, [girth * 0.5, column.height() * 0.5]),
        };
        let own: Vec<([f32; 2], f32)> = if name.is_empty() {
            vec![(middle, 0.0)]
        } else {
            spots
                .iter()
                .filter(|x| x.name == name)
                .map(|x| (x.at, x.turn))
                .collect()
        };
        for (at, turn) in own {
            let [along, down] = chart.ways(at[0]);
            let (s, c) = turn.to_radians().sin_cos();
            out.push(SpotPlan {
                place: chart.stand(chart.sheet(at), 0.0).place,
                right: add(mul(along, c), mul(down, s)),
                down: add(mul(down, c), mul(along, -s)),
                column: matches!(chart, Chart::Column { .. }).then_some((i, at)),
            });
        }
    }
    out
}
