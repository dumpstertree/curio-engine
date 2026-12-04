#[cfg(test)]
mod tests {
    use curio_core::Random;

    const DRAWS: usize = 2000;

    #[test]
    fn range_int_never_returns_max_exclusive() {
        for _ in 0..DRAWS {
            assert_eq!(Random::range_int(0, 1), 0);
            let v = Random::range_int(1, 7);
            assert!((1..7).contains(&v), "{v} outside 1..7");
        }
    }

    #[test]
    fn range_int_reaches_every_value_below_max() {
        let mut seen = [false; 6];
        for _ in 0..DRAWS {
            seen[(Random::range_int(1, 7) - 1) as usize] = true;
        }
        assert!(seen.iter().all(|s| *s), "not every value of 1..7 was drawn: {seen:?}");
    }

    #[test]
    fn range_int_reversed_bounds_keep_lower_inclusive() {
        for _ in 0..DRAWS {
            assert_eq!(Random::range_int(1, 0), 0);
            let v = Random::range_int(7, 1);
            assert!((1..7).contains(&v), "{v} outside 1..7");
        }
    }

    #[test]
    fn range_int_equal_bounds_return_that_value() {
        assert_eq!(Random::range_int(5, 5), 5);
    }

    #[test]
    fn range_u8_never_returns_max_exclusive() {
        for _ in 0..DRAWS {
            assert_eq!(Random::range_u8(3, 4), 3);
            assert_eq!(Random::range_u8(4, 3), 3);
            let v = Random::range_u8(0, 255);
            assert!(v < 255, "{v} reached max_exclusive");
        }
        assert_eq!(Random::range_u8(9, 9), 9);
    }

    #[test]
    fn range_float_stays_in_half_open_range() {
        for _ in 0..DRAWS {
            let v = Random::range_float(-1.0, 1.0);
            assert!((-1.0..1.0).contains(&v), "{v} outside -1..1");
            let r = Random::range_float(1.0, -1.0);
            assert!((-1.0..1.0).contains(&r), "{r} outside -1..1");
        }
        assert_eq!(Random::range_float(2.5, 2.5), 2.5);
    }
}
