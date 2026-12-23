#[cfg(test)]
mod tests {
    use curio_core::{FrameProfile, PassCounts};

    #[test]
    fn draws_of_one_name_add_up_and_drain_once() {
        PassCounts::drain();
        PassCounts::count("mesh", 36, 10);
        PassCounts::count("ui", 6, 1);
        PassCounts::count("mesh", 3, 1);

        let passes = PassCounts::drain();
        assert_eq!(passes.len(), 2);
        assert_eq!(
            passes[0],
            PassCounts {
                name: "mesh".to_string(),
                draws: 2,
                instances: 11,
                triangles: 121
            }
        );
        assert_eq!(
            passes[1],
            PassCounts {
                name: "ui".to_string(),
                draws: 1,
                instances: 1,
                triangles: 2
            }
        );
        assert_eq!(
            PassCounts::total(&passes),
            PassCounts {
                name: String::new(),
                draws: 3,
                instances: 12,
                triangles: 123
            }
        );
        assert!(PassCounts::drain().is_empty(), "drained counts are gone");
    }

    #[test]
    fn a_profile_written_before_pass_counts_still_loads() {
        let back: FrameProfile = serde_json::from_str(r#"{"frame":4,"total_micros":2.0,"samples":[]}"#).expect("passes default to none");
        assert!(back.passes.is_empty());
    }
}
