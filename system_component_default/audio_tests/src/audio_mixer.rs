#[cfg(test)]
mod tests {
    use audio::gain_to_db;

    fn db(gain: f32) -> f32 {
        gain_to_db(gain).0
    }

    #[test]
    fn unit_gain_is_zero_db() {
        assert!(db(1.0).abs() < 1e-5);
    }

    #[test]
    fn half_gain_is_about_minus_six_db() {
        assert!((db(0.5) + 6.0206).abs() < 1e-3);
    }

    #[test]
    fn zero_and_negative_gain_are_silence() {
        assert_eq!(db(0.0), -60.0);
        assert_eq!(db(-1.0), -60.0);
    }

    #[test]
    fn tiny_gain_clamps_to_silence_floor() {
        assert_eq!(db(0.0005), -60.0);
        assert!(db(0.002) >= -60.0);
    }

    #[test]
    fn gain_above_one_boosts() {
        assert!((db(2.0) - 6.0206).abs() < 1e-3);
    }
}
