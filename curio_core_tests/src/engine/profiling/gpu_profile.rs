#[cfg(test)]
mod tests {
    use curio_core::{FrameProfile, GpuProfile, ProfileSample};

    fn plugin(name: &str, passes: &[(&str, f64)]) -> ProfileSample {
        let mut sample = ProfileSample::new(name, passes.iter().map(|x| x.1).sum());
        for (pass, micros) in passes {
            sample.add_child(ProfileSample::new(pass, *micros));
        }
        sample
    }

    #[test]
    fn default_is_unavailable_and_new_is_available() {
        assert!(!GpuProfile::default().available);
        assert!(!GpuProfile::unavailable().available);
        assert!(GpuProfile::new().available);
        assert!(!GpuProfile::new().is_measured());
    }

    #[test]
    fn set_replaces_a_plugins_older_measurement() {
        let mut gpu = GpuProfile::new();
        gpu.set(plugin("Graphics", &[("3d", 300.0)]));
        gpu.set(plugin("Graphics", &[("3d", 200.0), ("ui overlay", 50.0)]));
        gpu.set(plugin("Other", &[("pass", 10.0)]));

        assert!(gpu.is_measured());
        assert_eq!(gpu.samples.len(), 2);
        assert_eq!(gpu.samples[0].children.len(), 2);
        assert_eq!(gpu.total_micros, 260.0);
    }

    #[test]
    fn accumulate_then_scale_gives_the_mean_per_measurement() {
        let mut first = GpuProfile::new();
        first.set(plugin("Graphics", &[("3d", 300.0), ("post bloom", 100.0)]));
        let mut second = GpuProfile::new();
        second.set(plugin("Graphics", &[("3d", 100.0), ("post bloom", 100.0)]));

        let mut sum = GpuProfile::default();
        sum.accumulate(&first);
        sum.accumulate(&second);
        sum.scale(0.5);

        assert!(sum.available);
        assert_eq!(sum.total_micros, 300.0);
        assert_eq!(sum.samples[0].children[0].micros, 200.0);
        assert_eq!(sum.samples[0].children[1].micros, 100.0);
    }

    #[test]
    fn frame_profile_json_without_gpu_still_reads() {
        let back: FrameProfile = serde_json::from_str(r#"{"frame":4,"total_micros":2.0,"samples":[]}"#).expect("a profile written before gpu timing must still deserialize");

        assert_eq!(back.frame, 4);
        assert_eq!(back.gpu, None);
    }

    #[test]
    fn frame_profile_with_gpu_round_trips() {
        let mut frame = FrameProfile::new(2);
        let mut gpu = GpuProfile::new();
        gpu.set(plugin("Graphics", &[("shadow seat 0", 40.0), ("3d", 300.0)]));
        frame.gpu = Some(gpu);

        let json = serde_json::to_string(&frame).expect("FrameProfile must serialize");
        let back: FrameProfile = serde_json::from_str(&json).expect("FrameProfile must deserialize");

        assert_eq!(back, frame);
    }
}
