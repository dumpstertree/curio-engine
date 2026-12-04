#[cfg(test)]
mod tests {
    use curio_core::{Ledger, NetworkModes};
    use gameplay::traits::{habit::Habit, scope::Scope};

    #[derive(Default)]
    struct MovePlayer;

    impl Scope for MovePlayer {
        fn is_enabled(&mut self, _: &mut Ledger) -> bool {
            true
        }
        fn run_on_instance(&mut self, _: &mut Ledger) -> Vec<NetworkModes> {
            vec![]
        }
    }
    impl Habit for MovePlayer {}

    #[test]
    fn name_defaults_to_the_concrete_type_through_dyn() {
        let habit: Box<dyn Habit> = Box::new(MovePlayer);
        assert!(habit.name().ends_with("MovePlayer"), "got {}", habit.name());
    }
}
