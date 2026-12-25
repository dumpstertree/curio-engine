use piles_core::{Surface, Surroundings};

/// What the view stands the pile on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StandOn {
    #[default]
    Flat,
    Slope,
    Wall,
    Corner,
}

impl StandOn {
    pub const ALL: [StandOn; 4] = [StandOn::Flat, StandOn::Slope, StandOn::Wall, StandOn::Corner];

    pub fn name(self) -> &'static str {
        match self {
            StandOn::Flat => "Flat",
            StandOn::Slope => "A slope",
            StandOn::Wall => "Against a wall",
            StandOn::Corner => "In a corner",
        }
    }

    /// For a pile `half` metres from its middle to its edge: the walls run through it, so it heaps against them.
    pub fn surroundings(self, half: f32) -> Surroundings {
        let (from, long, tall) = (half * 0.35, half * 3.0 + 1.0, half * 1.5 + 1.0);
        // behind the pile as the view first shows it: facing -z, and facing +x
        let back = Surface::new([long, 0.0, from], [-long * 2.0, 0.0, 0.0], [0.0, tall, 0.0]);
        let back_from_side = Surface::new([long, 0.0, from], [-long - from, 0.0, 0.0], [0.0, tall, 0.0]);
        let side = Surface::new([-from, 0.0, from], [0.0, 0.0, -long - from], [0.0, tall, 0.0]);
        Surroundings {
            ground_slope: if self == StandOn::Slope { [0.35, 0.0] } else { [0.0; 2] },
            walls: match self {
                StandOn::Wall => vec![back],
                StandOn::Corner => vec![back_from_side, side],
                _ => vec![],
            },
            ..Default::default()
        }
    }
}
