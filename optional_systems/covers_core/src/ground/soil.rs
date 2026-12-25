use crate::{Colour, GroundColour};
use placement_core::Space;

// the most colours feet blend into: strands take the nearest of these, and cards, which each cost a picture, of the first
const MOST: usize = 32;
/// The colours a card's foot can take.
pub const CARD_MOST: usize = 8;
// places looked at to choose them
const LOOKS: usize = 4096;
// metres to each side looked at where the ground has no end
const REACH: f32 = 16.0;

/// The ground's colours, boiled down to the few a cover's picture has room for.
#[derive(Debug, Clone)]
pub struct Soil {
    pub ask: GroundColour,
    pub colours: Vec<Colour>,
    /// Fewer of them, for cards.
    pub few: Vec<Colour>,
}

impl Soil {
    pub fn new(ask: &GroundColour, space: Option<&Space>) -> Soil {
        let looks: Vec<Colour> = match space {
            Some(space) => {
                let open: Vec<usize> = (0..space.squares()).filter(|i| space.is_open(*i)).collect();
                let each = (LOOKS / open.len().max(1)).clamp(1, 64);
                let side = (each as f32).sqrt().ceil() as usize;
                open.iter()
                    .step_by((open.len() / LOOKS).max(1))
                    .flat_map(|i| {
                        let [x, z] = space.centre(*i);
                        (0..side * side)
                            .map(move |k| [k % side, k / side].map(|k| ((k as f32 + 0.5) / side as f32 - 0.5) * space.square))
                            .map(move |d| [x + d[0], z + d[1]])
                    })
                    .map(|p| ask.at(p))
                    .collect()
            }
            None => (0..LOOKS)
                .map(|k| [k % 64, k / 64].map(|k| (k as f32 / 63.0 * 2.0 - 1.0) * REACH))
                .map(|p| ask.at(p))
                .collect(),
        };
        Soil {
            ask: ask.clone(),
            colours: fewer(looks.clone(), MOST),
            few: fewer(looks, CARD_MOST),
        }
    }

    /// The nearest of `colours` to the ground's at `at`, and of `few`.
    pub fn nearest(&self, at: [f32; 2]) -> [u8; 2] {
        let own = self.ask.at(at);
        [&self.colours, &self.few].map(|list| {
            let far = |c: &Colour| (0..3).map(|i| (c.rgb[i] - own.rgb[i]).powi(2)).sum::<f32>();
            (0..list.len())
                .min_by(|a, b| far(&list[*a]).total_cmp(&far(&list[*b])))
                .unwrap_or(0) as u8
        })
    }
}

// the group that varies most is halved until there are enough, and each gives its mean
fn fewer(looks: Vec<Colour>, most: usize) -> Vec<Colour> {
    // the channel it varies most in, and how much
    let widest = |list: &[Colour]| {
        (0..3)
            .map(|k| {
                let of = || list.iter().map(|c| c.rgb[k]);
                (k, of().fold(f32::MIN, f32::max) - of().fold(f32::MAX, f32::min))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, 0.0))
    };
    if looks.is_empty() {
        return vec![Colour::new(0.4, 0.35, 0.27)];
    }
    let mut groups = vec![looks];
    while groups.len() < most {
        let (i, (channel, range)) = groups
            .iter()
            .map(|x| widest(x))
            .enumerate()
            .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
            .unwrap_or_default();
        if range < 1.0 / 255.0 {
            break;
        }
        // at the middle of its range, so a rare colour is not lost among many of another
        let mut group = groups.swap_remove(i);
        group.sort_by(|a, b| a.rgb[channel].total_cmp(&b.rgb[channel]));
        let middle = group[0].rgb[channel] + range * 0.5;
        let at = group
            .partition_point(|c| c.rgb[channel] <= middle)
            .clamp(1, group.len() - 1);
        let high = group.split_off(at);
        groups.extend([group, high]);
    }
    groups
        .iter()
        .map(|x| Colour {
            rgb: [0, 1, 2].map(|k| x.iter().map(|c| c.rgb[k]).sum::<f32>() / x.len() as f32),
        })
        .collect()
}
