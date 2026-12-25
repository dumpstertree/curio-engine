//! Spaces to try a file on in the editor. Their names are examples and mean nothing to the engine.
use crate::{Shape, Space, noise_map};

pub const EMPTY_SPACE: &str = "Empty field";

/// Every sample, in the order offered.
pub fn sample_spaces() -> Vec<(&'static str, Space)> {
    vec![(EMPTY_SPACE, Space::new(40, 40, 1.0)), ("Hills", hills()), ("Connected rooms", rooms()), ("Street", street())]
}

pub fn sample_space(name: &str) -> Option<Space> {
    sample_spaces()
        .into_iter()
        .find(|x| x.0 == name)
        .map(|x| x.1)
}

fn hills() -> Space {
    let mut space = Space::new(56, 48, 1.0);
    let river: Vec<[f32; 2]> = [[0.0, 30.0], [9.0, 27.0], [18.0, 30.0], [27.0, 25.0], [36.0, 19.0], [46.0, 20.0], [56.0, 14.0]].to_vec();
    space.add_shape(Shape::new("river").line(&river));
    space.add_shape(
        Shape::new("rock")
            .point(12.0, 12.0, 2.0)
            .point(42.0, 34.0, 1.5)
            .point(30.0, 8.0, 1.0),
    );
    let bumps = noise_map(&space, 20.0, 3);
    let bank: Vec<f32> = (0..space.squares())
        .map(|i| (space.shapes[0].distance(space.centre(i)) / 12.0).min(1.0))
        .collect();
    space.height = Some(bumps.iter().zip(&bank).map(|(h, b)| h * b * 9.0).collect());
    space.open = (0..space.squares())
        .map(|i| {
            let at = space.centre(i);
            space.shapes[0].distance(at) > 1.0 && space.shapes[1].distance(at) > 0.0
        })
        .collect();
    let wet: Vec<bool> = bank.iter().map(|x| *x < 0.35).collect();
    space
        .tags
        .insert("dry".to_string(), wet.iter().map(|x| !x).collect());
    space.tags.insert("wet".to_string(), wet);
    space
}

fn rooms() -> Space {
    let mut space = Space::new(64, 48, 0.5);
    // corners of each room, low and high, then of the passages between them
    let rooms = [[1.0, 1.0, 12.0, 10.0], [17.0, 1.0, 31.0, 9.0], [2.0, 14.0, 13.0, 23.0], [18.0, 13.0, 30.0, 23.0]];
    let halls = [[12.0, 4.0, 17.0, 6.0], [6.0, 10.0, 8.0, 14.0], [23.0, 9.0, 25.0, 13.0], [13.0, 17.0, 18.0, 19.0]];
    let within = |list: &[[f32; 4]], at: [f32; 2]| {
        list.iter()
            .any(|r| at[0] > r[0] && at[1] > r[1] && at[0] < r[2] && at[1] < r[3])
    };
    space.open = (0..space.squares())
        .map(|i| within(&rooms, space.centre(i)) || within(&halls, space.centre(i)))
        .collect();
    space.tag_where("room", |at| within(&rooms, at));
    space.tag_where("passage", |at| within(&halls, at) && !within(&rooms, at));
    space.add_shape(walls(&space));
    let mut doors = Shape::new("door");
    for p in [[12.0, 5.0], [17.0, 5.0], [7.0, 10.0], [7.0, 14.0], [24.0, 9.0], [24.0, 13.0], [13.0, 18.0], [18.0, 18.0]] {
        doors = doors.point(p[0], p[1], 1.0);
    }
    space.add_shape(doors);
    space.add_shape(
        Shape::new("lamp")
            .point(6.5, 5.0, 0.0)
            .point(24.0, 5.0, 0.0)
            .point(28.0, 21.0, 0.0),
    );
    space
}

/// A line along every edge between an open square and one that is not.
fn walls(space: &Space) -> Shape {
    let mut shape = Shape::new("wall");
    let s = space.square;
    let open = |u: i64, v: i64| u >= 0 && v >= 0 && u < space.width as i64 && v < space.depth as i64 && space.is_open(v as usize * space.width + u as usize);
    // edges in a row are one line
    let mut run = |from: Option<i64>, to: i64, place: &dyn Fn(i64) -> [f32; 2]| {
        if let Some(from) = from {
            shape.lines.push(vec![place(from), place(to)]);
        }
    };
    for (upright, rows, length) in [(false, space.depth as i64, space.width as i64), (true, space.width as i64, space.depth as i64)] {
        for row in 0..=rows {
            // which side is open: a wall that changes sides is two
            let mut from: Option<(i64, bool)> = None;
            for i in 0..=length {
                let (near, far) = if upright { (open(row - 1, i), open(row, i)) } else { (open(i, row - 1), open(i, row)) };
                let now = (i < length && near != far).then_some(near);
                if from.map(|x| x.1) != now {
                    let place = |i: i64| if upright { [row as f32 * s, i as f32 * s] } else { [i as f32 * s, row as f32 * s] };
                    run(from.map(|x| x.0), i, &place);
                    from = now.map(|x| (i, x));
                }
            }
        }
    }
    shape
}

fn street() -> Space {
    let mut space = Space::new(80, 50, 0.5);
    space.add_shape(
        Shape::new("road")
            .line(&[[0.0, 12.0], [14.0, 12.0], [24.0, 14.0], [40.0, 14.0]])
            .line(&[[24.0, 14.0], [22.0, 25.0]]),
    );
    space.add_shape(
        Shape::new("house")
            .area(&[[3.0, 2.0], [10.0, 2.0], [10.0, 7.0], [3.0, 7.0]])
            .area(&[[27.0, 3.0], [36.0, 3.0], [36.0, 9.0], [27.0, 9.0]])
            .area(&[[5.0, 17.0], [16.0, 17.0], [16.0, 23.0], [5.0, 23.0]]),
    );
    space.add_shape(Shape::new("well").point(31.0, 20.0, 0.8));
    let on_road = |x: &Space, at: [f32; 2]| x.shapes[0].distance(at) < 1.5;
    space.open = (0..space.squares())
        .map(|i| {
            let at = space.centre(i);
            space.shapes[1].distance(at) > 0.0 && space.shapes[2].distance(at) > 0.0
        })
        .collect();
    let paved: Vec<bool> = (0..space.squares())
        .map(|i| on_road(&space, space.centre(i)))
        .collect();
    space
        .tags
        .insert("grass".to_string(), paved.iter().map(|x| !x).collect());
    space.tags.insert("paved".to_string(), paved);
    space
}
