#[cfg(test)]
mod tests {
    use curio_core::Color;
    use std::str::FromStr;

    #[test]
    fn from_str_parses_ascii_hex() {
        let c = Color::from_str("#ff8000").ok().expect("valid hex");
        assert_eq!((c.as_r_0255(), c.as_g_0255(), c.as_b_0255(), c.as_a_0255()), (255, 128, 0, 255));
        let c = Color::from_str("0x00ff0080")
            .ok()
            .expect("valid hex with alpha");
        assert_eq!((c.as_r_0255(), c.as_g_0255(), c.as_b_0255(), c.as_a_0255()), (0, 255, 0, 128));
    }

    #[test]
    fn from_str_rejects_non_ascii_hex_without_panicking() {
        for s in ["#aé123", "#aé12345", "0xaé123", "#ééé", "#aé1234"] {
            let result = std::panic::catch_unwind(|| Color::from_str(s).is_err());
            assert_eq!(result.ok(), Some(true), "{s:?} should return Err, not panic");
        }
    }
}
