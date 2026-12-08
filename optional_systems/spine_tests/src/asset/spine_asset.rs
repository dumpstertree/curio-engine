#[cfg(test)]
mod tests {
    use spine::{SpineAnimation, SpineAsset};

    // one 20x10 px box on the root bone, slid 100 px right over one second. spine-c 3.8 reads
    // the header hash unchecked, so a fixture without one crashes like a malformed export would
    const JSON: &str = r#"{
        "skeleton": { "hash": "fixture", "spine": "3.8.99", "width": 20, "height": 10 },
        "bones": [ { "name": "root" } ],
        "slots": [ { "name": "box", "bone": "root", "attachment": "box" } ],
        "skins": [ { "name": "default", "attachments": { "box": { "box": { "width": 20, "height": 10 } } } } ],
        "animations": {
            "slide": { "bones": { "root": { "translate": [ { "time": 0, "x": 0, "y": 0 }, { "time": 1, "x": 100, "y": 0 } ] } } },
            "idle": { "bones": { "root": { "translate": [ { "time": 0, "x": 0, "y": 0 } ] } } }
        }
    }"#;
    // the vendored runtime is spine-c 3.8, so the atlas is in the 3.8 layout (a 4.x atlas crashes it)
    const ATLAS: &str = "box.png\nsize: 32,32\nformat: RGBA8888\nfilter: Linear,Linear\nrepeat: none\nbox\n  rotate: false\n  xy: 0, 0\n  size: 20, 10\n  orig: 20, 10\n  offset: 0, 0\n  index: -1\n";

    fn asset() -> SpineAsset {
        match SpineAsset::from_parts(JSON.as_bytes(), ATLAS.as_bytes(), vec![1, 2, 3]) {
            Ok(asset) => asset,
            Err(error) => panic!("the test skeleton did not load: {}", error),
        }
    }

    #[test]
    fn from_parts_reads_the_skeleton_and_keeps_the_png() {
        let asset = asset();
        assert_eq!(asset.animation_names(), vec!["idle".to_string(), "slide".to_string()]);
        assert_eq!((asset.bone_count(), asset.slot_count()), (1, 1));
        assert_eq!(asset.texture_png(), &[1, 2, 3]);
        assert!(asset.animation("missing").is_none());
    }

    #[test]
    fn every_animation_is_baked_at_the_bake_rate() {
        let slide = asset().animation("slide").unwrap();
        assert_eq!(slide.frames().len(), SpineAnimation::FPS as usize);
        assert!((slide.duration() - 1.0).abs() < 0.0001);
        // a zero-length animation still bakes one frame, so it always has something to show
        assert_eq!(asset().animation("idle").unwrap().frames().len(), 1);
    }

    #[test]
    fn a_region_bakes_to_one_textured_quad_in_world_units() {
        let slide = asset().animation("slide").unwrap();
        let last = slide.frame(slide.frames().len() - 1).unwrap();
        assert_eq!(last.meshes().len(), 1);
        let mesh = &last.meshes()[0];
        assert_eq!(mesh.positions.len(), 4);
        assert_eq!(mesh.indices, vec![0, 1, 2, 2, 3, 0]);
        // 20x10 px at 0.01 units per px, slid the full 100 px to x = 1
        let [min_x, min_y, max_x, max_y] = last.bounds().unwrap();
        assert!((min_x - 0.9).abs() < 0.001 && (max_x - 1.1).abs() < 0.001, "{} {}", min_x, max_x);
        assert!((min_y + 0.05).abs() < 0.001 && (max_y - 0.05).abs() < 0.001, "{} {}", min_y, max_y);
        // uvs cover the 20x10 region of the 32x32 page
        let max_u = mesh.uvs.iter().map(|uv| uv[0]).fold(0.0, f32::max);
        let max_v = mesh.uvs.iter().map(|uv| uv[1]).fold(0.0, f32::max);
        assert!((max_u - 0.625).abs() < 0.001 && (max_v - 0.3125).abs() < 0.001, "{} {}", max_u, max_v);
    }

    #[test]
    fn the_animation_bounds_cover_every_frame() {
        let slide = asset().animation("slide").unwrap();
        let [min_x, _, max_x, _] = slide.bounds().unwrap();
        let first = slide.frame(0).unwrap().bounds().unwrap();
        assert!((min_x - first[0]).abs() < 0.0001);
        assert!((max_x - 1.1).abs() < 0.001);
    }

    // b-u9u9: every slot shares its skin's attachments, whose refcounts spine-c does not guard,
    // so many animations over many slots crashed the process when they baked on several threads
    #[test]
    fn many_animations_sharing_attachments_bake_without_crashing() {
        let slots: Vec<String> = (0..8)
            .map(|i| format!(r#"{{ "name": "s{}", "bone": "root", "attachment": "box" }}"#, i))
            .collect();
        let skins: Vec<String> = (0..8)
            .map(|i| format!(r#""s{}": {{ "box": {{ "width": 20, "height": 10 }} }}"#, i))
            .collect();
        let animations: Vec<String> = (0..32)
            .map(|i| format!(r#""a{}": {{ "bones": {{ "root": {{ "translate": [ {{ "time": 0, "x": 0, "y": 0 }}, {{ "time": 2, "x": {}, "y": 0 }} ] }} }} }}"#, i, i))
            .collect();
        let json = format!(
            r#"{{ "skeleton": {{ "hash": "fixture", "spine": "3.8.99", "width": 20, "height": 10 }}, "bones": [ {{ "name": "root" }} ], "slots": [ {} ], "skins": [ {{ "name": "default", "attachments": {{ {} }} }} ], "animations": {{ {} }} }}"#,
            slots.join(", "),
            skins.join(", "),
            animations.join(", ")
        );
        for _ in 0..20 {
            let asset = SpineAsset::from_parts(json.as_bytes(), ATLAS.as_bytes(), Vec::new()).unwrap();
            assert_eq!(asset.animation_names().len(), 32);
            for name in asset.animation_names() {
                let animation = asset.animation(&name).unwrap();
                assert_eq!(animation.frames().len(), 2 * SpineAnimation::FPS as usize);
                assert!(
                    animation
                        .frames()
                        .iter()
                        .all(|frame| frame.meshes().len() == 8)
                );
            }
        }
    }

    #[test]
    fn a_bad_export_is_an_error_not_a_panic() {
        assert!(SpineAsset::from_parts(b"not json", ATLAS.as_bytes(), Vec::new()).is_err());
        assert!(SpineAsset::from_zip(b"not a zip").is_err());
    }
}
