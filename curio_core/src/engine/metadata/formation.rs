use serde::Serialize;

use crate::{GraphicsMapping, InputMapping, InputSchemes, NetworkModes, Seat, Vector2};

/// A formation of Seats used to define the visuals and input for a Curio
#[derive(Default, Clone, Serialize)]
pub struct Formation {
    pub seats: Vec<Seat>,
}
impl Formation {
    /// Create a custom instance
    pub fn custom(game_instances: Vec<Seat>) -> Formation {
        Formation { seats: game_instances }
    }

    /// Hand out the players' keys: each seat that has a mapping gets the next player's, one mapping per scheme.
    /// Seats without one (the host in every template) take no input, and seats past the last player keep theirs.
    pub fn with_schemes(mut self, schemes: &InputSchemes) -> Formation {
        let seats = self.seats.iter_mut().filter(|x| !x.input.is_empty());
        for (player, seat) in seats.enumerate().take(schemes.players.len()) {
            seat.input = schemes.mappings_for(player);
        }
        self
    }

    /// Create an instance for single player gameplay
    pub fn template_local_single(input: InputMapping) -> Formation {
        Formation {
            seats: vec![
                Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), vec![input], NetworkModes::LocalPeer),
                Seat::new(GraphicsMapping::new(Vector2::new(0.9, 0.9), Vector2::new(1.0, 1.0)), vec![], NetworkModes::LocalHost),
            ],
        }
    }

    /// Create an instance for two player gameplay with a screen on top and a screen on bottom
    pub fn template_local_splitscreen_2p_vertical(input_p1: InputMapping, input_p2: InputMapping) -> Formation {
        Formation {
            seats: vec![
                Seat::new(GraphicsMapping::new(Vector2::new(0.5, 0.0), Vector2::new(1.0, 1.0)), vec![input_p1], NetworkModes::LocalPeer),
                Seat::new(GraphicsMapping::new(Vector2::new(0.5, 0.0), Vector2::new(1.0, 1.0)), vec![input_p2], NetworkModes::LocalPeer),
                Seat::new(GraphicsMapping::new(Vector2::new(0.0, 0.0), Vector2::new(0.5, 1.0)), vec![], NetworkModes::LocalHost),
            ],
        }
    }

    /// Create an instance for two player gameplay with a screen on left and a screen on right
    pub fn template_local_splitscreen_2p_horizontal(input_p1: InputMapping, input_p2: InputMapping) -> Formation {
        Formation {
            seats: vec![
                Seat::new(GraphicsMapping::new(Vector2::new(0.0, 0.0), Vector2::new(1.0, 0.5)), vec![input_p1], NetworkModes::LocalPeer),
                Seat::new(GraphicsMapping::new(Vector2::new(0.0, 0.5), Vector2::new(1.0, 1.0)), vec![input_p2], NetworkModes::LocalPeer),
                Seat::new(GraphicsMapping::new(Vector2::new(0.9, 0.9), Vector2::new(1.0, 1.0)), vec![], NetworkModes::LocalHost),
            ],
        }
    }
}
