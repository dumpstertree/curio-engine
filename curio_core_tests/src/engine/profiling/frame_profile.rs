#[cfg(test)]
mod tests {
    use curio_core::{FrameProfile, ProfileSample};

    #[test]
    fn add_counts_top_level_samples_in_the_total() {
        let mut frame = FrameProfile::new(3);
        frame.add(ProfileSample::new("update", 5.0));
        frame.add(ProfileSample::new("tick", 7.0));
        frame.add(ProfileSample::new("tick", 3.0));

        assert_eq!(frame.frame, 3);
        assert_eq!(frame.total_micros, 15.0);
        assert_eq!(frame.samples.len(), 2);
        assert_eq!(frame.samples[1].micros, 10.0);
    }

    #[test]
    fn accumulate_then_scale_gives_the_mean_per_frame() {
        let mut first = FrameProfile::new(1);
        first.add(ProfileSample::new("tick", 10.0));
        let mut second = FrameProfile::new(2);
        second.add(ProfileSample::new("tick", 30.0));
        second.add(ProfileSample::new("render", 4.0));

        let mut sum = FrameProfile::default();
        sum.accumulate(&first);
        sum.accumulate(&second);
        sum.scale(0.5);

        assert_eq!(sum.frame, 2);
        assert_eq!(sum.total_micros, 22.0);
        assert_eq!(sum.samples[0].micros, 20.0);
        // render ran on one frame of two, so it costs half of it per frame
        assert_eq!(sum.samples[1].micros, 2.0);
    }

    #[test]
    fn serializes_to_json_and_back() {
        let mut frame = FrameProfile::new(9);
        let mut tick = ProfileSample::new("tick", 2.0);
        tick.add_child(ProfileSample::new("Gameplay", 2.0));
        frame.add(tick);

        let json = serde_json::to_string(&frame).expect("FrameProfile must serialize");
        let back: FrameProfile = serde_json::from_str(&json).expect("FrameProfile must deserialize");

        assert_eq!(back, frame);
    }
}
