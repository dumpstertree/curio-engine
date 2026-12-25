//! The places a surface is tried in: corners of a room, each with something about it, and any `.space` of the project. The
//! names of their maps, shapes and spots are examples and mean nothing to the engine.
use placement_core::{Shape, Space};
use std::sync::Arc;
use surfaces_core::{Column, End, Face, Floor, Place, Spot};

/// The sample places, in the order offered.
pub const TRY_PLACES: [&str; 4] = ["Dry room", "By water", "Lit by a lamp", "Doorway"];

// metres of the room's sides, and of its walls and those round a space
const SIDE: f32 = 6.0;
pub const HEIGHT: f32 = 3.0;

/// One of `TRY_PLACES`: a floor that meets two walls, with a column on it.
pub fn try_place(name: &str) -> Option<Place> {
    if !TRY_PLACES.contains(&name) {
        return None;
    }
    let squares = 24;
    let mut space = Space::new(squares, squares, SIDE / squares as f32);
    let (water, lamp, door) = ([5.4, 4.6], [3.0, 0.0], [4.4, 0.0]);
    let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let map = |on: bool, of: &dyn Fn([f32; 2]) -> f32| -> Vec<f32> {
        (0..squares * squares)
            .map(|i| if on { of(space.centre(i)).clamp(0.0, 1.0) } else { 0.0 })
            .collect()
    };
    // every place has every map, so that a design made in one can be tried in the others
    let maps = [
        ("wet", map(name == "By water", &|p| 1.3 - far(p, water) / 3.2)),
        ("lit", map(name == "Lit by a lamp", &|p| 1.2 - far(p, lamp) / 3.0)),
        ("trodden", map(name == "Doorway", &|p| 1.4 - (p[0] - door[0] + p[1] * 0.25).abs() / 0.7)),
    ];
    space
        .maps
        .extend(maps.map(|(name, map)| (name.to_string(), map)));
    space.add_shape(Shape::new("emblem").point(2.6, 3.4, 0.0));
    if name == "By water" {
        space.add_shape(Shape::new("water").point(water[0], water[1], 0.6));
    }

    let wall = |foot: [f32; 2], along: [f32; 2], width: f32, ends: [End; 2]| Face {
        ends,
        ..Face::new([foot[0], 0.0, foot[1]], along, width, HEIGHT)
    };
    let mut faces = vec![wall([0.0, SIDE], [0.0, -1.0], SIDE, [End::Open, End::Corner])];
    faces[0].shade = 0.7;
    faces[0].spots.push(Spot::new("banner", 3.4, 1.7));
    if name == "Doorway" {
        let half = 0.6;
        faces.push(wall([0.0, 0.0], [1.0, 0.0], door[0] - half, [End::Corner, End::Open]));
        faces.push(wall([door[0] + half, 0.0], [1.0, 0.0], SIDE - door[0] - half, [End::Open; 2]));
    } else {
        faces.push(wall([0.0, 0.0], [1.0, 0.0], SIDE, [End::Corner, End::Open]));
    }
    faces[1].spots.push(Spot::new("sign", 1.7, 1.8));
    if name == "Lit by a lamp" {
        faces[1].spots.push(Spot::new("lamp", lamp[0], 1.5));
    }
    let mut column = Column::round([4.6, 0.0, 1.9], 0.35, HEIGHT, 20);
    column
        .spots
        .push(Spot::new("band", column.girth() * 0.6, 1.6));
    Some(Place {
        space: Some(Arc::new(space)),
        floors: vec![Floor::new([0.0; 2], [SIDE; 2], 0.0)],
        faces,
        columns: vec![column],
        ..Place::default()
    })
}
