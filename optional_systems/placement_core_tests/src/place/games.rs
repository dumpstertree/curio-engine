#[cfg(test)]
mod tests {
    use crate::checks::{count, distance, file, holds, report};
    use placement_core::{DataValue, Shape, Space, sample_space};

    fn things(placed: &placement_core::Placed, rule: &str) -> Vec<placement_core::Item> {
        placed
            .items
            .iter()
            .filter(|x| x.rule == rule && x.around.is_none())
            .cloned()
            .collect()
    }

    fn at(item: &placement_core::Item) -> [f32; 2] {
        [item.position[0], item.position[2]]
    }

    #[test]
    fn a_forest() {
        let forest = file(include_str!("../../games/forest.placement"));
        let space = sample_space("Hills").unwrap();
        let placed = report(&forest, &space, 3);
        assert!(placed.fixes.is_empty(), "{:?}", placed.fixes);
        holds(&forest, &space, &placed);
        assert!(
            count(&placed, "trees") > 15 && count(&placed, "ferns") > 15 && count(&placed, "reeds") > 5,
            "{:?}",
            placed
                .reports
                .iter()
                .map(|x| x.placed())
                .collect::<Vec<_>>()
        );
        let trees = things(&placed, "trees");
        for fern in things(&placed, "ferns") {
            assert!(trees.iter().any(|x| distance(x, &fern) < 3.0));
        }
        let river = space.shape("river").unwrap();
        assert!(
            things(&placed, "reeds")
                .iter()
                .all(|x| river.distance(at(x)) < 3.0)
        );
        assert!(
            trees
                .iter()
                .all(|x| (x.position[1] - space.height_at(at(x))).abs() < 1e-4)
        );
    }

    #[test]
    fn a_dungeon() {
        let dungeon = file(include_str!("../../games/dungeon.placement"));
        let space = sample_space("Connected rooms").unwrap();
        let placed = report(&dungeon, &space, 5);
        assert!(placed.fixes.is_empty(), "{:?}", placed.fixes);
        holds(&dungeon, &space, &placed);
        let wall = space.shape("wall").unwrap();
        let barrels = things(&placed, "barrels");
        assert!(barrels.len() > 10);
        for barrel in &barrels {
            assert!((wall.distance(at(barrel)) - 0.45).abs() < 0.01);
            assert!(space.shape("door").unwrap().distance(at(barrel)) > 0.99);
            // away from the wall: a step that way is further from it
            let turn = barrel.turn.to_radians();
            let step = [barrel.position[0] + turn.sin() * 0.05, barrel.position[2] + turn.cos() * 0.05];
            assert!(wall.distance(step) > 0.46, "{barrel:?}");
        }
        assert!(placed.items.iter().any(|x| x.around.is_some()));
        let mushrooms = things(&placed, "mushrooms");
        assert!(mushrooms.len() > 5);
        // the room without a lamp, and corners lamps do not reach
        assert!(
            mushrooms
                .iter()
                .any(|x| x.position[0] < 13.0 && x.position[2] > 14.0)
        );
    }

    #[test]
    fn an_arena_shooter() {
        let arena = file(include_str!("../../games/arena.placement"));
        let mut space = Space::new(50, 50, 1.0);
        space.origin = [-25.0, -25.0];
        space.add_shape(
            Shape::new("spawn")
                .point(-20.0, -20.0, 1.0)
                .point(20.0, 20.0, 1.0),
        );
        let mut cover = Shape::new("cover");
        for [x, z] in [[-10.0, 8.0], [0.0, 0.0], [12.0, -8.0], [-14.0, 18.0], [16.0, -20.0]] {
            cover = cover.area(&[[x, z], [x + 4.0, z], [x + 4.0, z + 2.0], [x, z + 2.0]]);
        }
        space.add_shape(cover);
        let placed = report(&arena, &space, 11);
        assert!(placed.fixes.is_empty(), "{:?}", placed.fixes);
        holds(&arena, &space, &placed);
        let spawn = space.shape("spawn").unwrap();
        let (pickups, enemies) = (things(&placed, "pickups"), things(&placed, "enemies"));
        assert!(pickups.len() >= 4 && enemies.len() >= 4, "{} {}", pickups.len(), enemies.len());
        assert!(pickups.iter().all(|x| spawn.distance(at(x)) > 9.0));
        for (i, enemy) in enemies.iter().enumerate() {
            assert!(space.shape("cover").unwrap().distance(at(enemy)) < 4.0);
            assert!(enemies[i + 1..].iter().all(|x| distance(x, enemy) >= 8.0));
            assert_eq!(enemy.data["team"], DataValue::from("red"));
            assert_eq!(enemy.data["patrol"].as_f64(), Some(4.5));
        }
    }

    #[test]
    fn a_town() {
        let town = file(include_str!("../../games/town.placement"));
        let mut space = sample_space("Street").unwrap();
        // the game's own map: richer to the east
        let wealth = (0..space.squares())
            .map(|i| space.centre(i)[0] / 40.0)
            .collect();
        space.maps.insert("wealth".to_string(), wealth);
        let placed = report(&town, &space, 2);
        assert!(placed.fixes.is_empty(), "{:?}", placed.fixes);
        holds(&town, &space, &placed);
        let road = space.shape("road").unwrap();
        let stalls = things(&placed, "stalls");
        assert!(stalls.len() > 6);
        for stall in &stalls {
            assert!((road.distance(at(stall)) - 2.0).abs() < 0.01);
            let turn = stall.turn.to_radians();
            assert!(road.distance([stall.position[0] + turn.sin(), stall.position[2] + turn.cos()]) < 1.01, "it does not face the road");
        }
        let statues = things(&placed, "statues");
        assert!(
            !statues.is_empty()
                && statues
                    .iter()
                    .all(|x| x.position[0] > 27.0 && (road.distance(at(x)) - 4.0).abs() < 0.01)
        );
        assert!(
            things(&placed, "beggars")
                .iter()
                .all(|x| x.position[0] < 12.5)
        );
    }

    #[test]
    fn a_2d_star_map() {
        let map = file(include_str!("../../games/star_map.placement"));
        let mut space = Space::new(64, 36, 10.0);
        space.add_shape(Shape::new("trade_route").line(&[[0.0, 50.0], [300.0, 200.0], [640.0, 180.0]]));
        let placed = report(&map, &space, 8);
        assert!(placed.fixes.is_empty(), "{:?}", placed.fixes);
        holds(&map, &space, &placed);
        let stations = things(&placed, "stations");
        assert!(
            !stations.is_empty()
                && stations
                    .iter()
                    .all(|x| space.shape("trade_route").unwrap().distance(at(x)) < 32.0)
        );
        let asteroids: Vec<_> = placed
            .items
            .iter()
            .filter(|x| x.thing == "asteroid")
            .collect();
        assert!(asteroids.len() > 10);
        for asteroid in asteroids {
            let d = distance(asteroid, &placed.items[asteroid.around.unwrap()]);
            assert!((11.9..30.1).contains(&d));
        }
        assert!(placed.items.iter().all(|x| x.position[1] == 0.0));
    }
}
