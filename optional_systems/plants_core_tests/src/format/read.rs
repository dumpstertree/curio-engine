#[cfg(test)]
mod tests {
    use plants_core::{LayerType, PlantFile, STARTING_POINTS, Setting};

    const EXAMPLE: &str = r#"
format: 1
name: Chapel blossom
note: Old, leaning, thin in the middle.
scale: { value: 1.0, vary: 0.15 }
seeds: [3, 8, 11, 20]
crown: { outline: umbrella, height: 4.5, width: 5.5, base: 2.2, hollow: 0.5, gaps: 0.35 }
bark: { style: ridged, colours: ["3a2622", "7e5c50"] }
leaf: { colours: [["c4708c", "f4b8c8"], ["d488a0", "fcd4dc"]], soft_light: 0.8 }
layers:
  - id: trunk
    type: trunk
    length: { value: 3.2, vary: 0.2 }
    width: 0.34
    wander: 0.35
    flare: 0.6
    layers:
      - id: boughs
        type: branch
        count: 7
        from: 0.5
        length: { value: 2.6, vary: 0.25, along: [[0, 1.0], [1, 0.5]] }
        angle: { value: 62, vary: 10 }
        gravity: -0.15
        fork_chance: 0.4
        layers:
          - id: twigs
            type: branch
            count: 6
            length_by: parent
            length: 0.35
            gravity: 0.3
            layers:
              - { id: blossom, type: cluster, count: 3, at_tip: true, form: cross, size: 0.9 }
"#;

    #[test]
    fn the_tickets_example_reads_without_a_fix() {
        let (plant, fixes) = PlantFile::read(EXAMPLE);
        assert!(fixes.is_empty(), "{fixes:?}");
        assert_eq!(plant.text("name"), "Chapel blossom");
        assert_eq!(plant.text("crown.outline"), "umbrella");
        let twigs = plant.layer("twigs").unwrap();
        assert_eq!(twigs.kind, LayerType::Branch);
        assert_eq!(twigs.text("length_by"), "parent");
        let boughs = plant.layer("boughs").unwrap();
        assert_eq!(boughs.value("length").along.at(1.0), 0.5);
        assert_eq!(boughs.value("angle").vary, 10.0);
        assert_eq!(plant.layer("blossom").unwrap().kind, LayerType::Cluster);
    }

    #[test]
    fn a_left_out_field_takes_its_default() {
        let (plant, _) = PlantFile::read("layers:\n  - { id: t, type: trunk }\n");
        assert_eq!(plant.layer("t").unwrap().number("sides"), 6.0);
        assert_eq!(plant.number("max_triangles"), 6000.0);
        assert_eq!(plant.get("seeds"), Setting::Numbers(vec![1.0, 2.0, 3.0, 4.0]));
    }

    #[test]
    fn out_of_range_values_are_put_right_and_said() {
        let (plant, fixes) = PlantFile::read("layers:\n  - { id: t, type: trunk, sides: 99, segments: -3, length: -1 }\n");
        let t = plant.layer("t").unwrap();
        assert_eq!(t.number("sides"), 16.0);
        assert_eq!(t.number("segments"), 1.0);
        assert_eq!(t.number("length"), 0.0);
        assert_eq!(fixes.len(), 3, "{fixes:?}");
        assert!(fixes.iter().all(|x| x.at.starts_with("layers/t/")));
    }

    #[test]
    fn wrong_types_unknown_fields_and_layers_fall_back() {
        let text = "name: [1]\nwobble: 3\ncrown: { outline: hexagon }\nlayers:\n  - { id: t, type: trunk, on: maybe, layers: [{ id: x, type: dragon }, { id: c, type: climber }] }\n  - { type: leaf }\n";
        let (plant, fixes) = PlantFile::read(text);
        assert_eq!(plant.text("crown.outline"), "none");
        let t = plant.layer("t").unwrap();
        assert!(t.on);
        assert_eq!(t.layers.len(), 1, "the unknown type is left out");
        assert_eq!(t.layers[0].kind, LayerType::Branch, "a climber under a trunk becomes a branch");
        assert_eq!(plant.layers.len(), 1, "a leaf with no parent is left out");
        assert!(fixes.len() >= 6, "{fixes:?}");
    }

    #[test]
    fn broken_files_never_panic() {
        let mut texts: Vec<String> = vec!["", "{", "[1, 2", "- a\n- b", ":::", "layers: 4", "layers: [3, null, {type: 4}]", "levels: [{from: -4}, {from: 2}, {from: 1}]", "states: 3", "states: { dead: { age: 9 } }"]
            .into_iter()
            .map(String::from)
            .collect();
        // every starting point cut short at many places, and with characters swapped
        for (_, text) in STARTING_POINTS {
            for cut in (0..text.len()).step_by(37) {
                texts.push(text[..cut].to_string());
                let mut bytes = text.as_bytes().to_vec();
                bytes[cut] = b"{}[]:-,0x"[cut % 9];
                texts.push(String::from_utf8_lossy(&bytes).to_string());
            }
        }
        for text in &texts {
            let (plant, _) = PlantFile::read(text);
            let again = PlantFile::read(&plant.write()).0;
            assert_eq!(again.all_layers().len(), plant.all_layers().len());
        }
    }

    #[test]
    fn duplicate_ids_are_renamed() {
        let (plant, fixes) = PlantFile::read("layers:\n  - { id: a, type: trunk, layers: [{ id: a, type: branch }] }\n");
        assert_eq!(plant.layers[0].layers[0].id, "a_2");
        assert_eq!(fixes.len(), 1);
    }
}
