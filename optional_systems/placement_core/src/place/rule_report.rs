use crate::place::area_plan::AreaPlan;
use crate::place::rule_plan::RulePlan;
use crate::{Item, LikeScore, Obstruction, Space, Stop};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// What came of one rule: how many spots each thing stopped, what stopped it on each square, and the maps as it found them.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleReport {
    /// The rule's id.
    pub rule: String,
    /// How many spots it had: the open squares, or the stretches of the line it goes along.
    pub spots: usize,
    /// How many spots each `Stop` ended, in the order of `Stop::ALL`; together they are all the spots.
    pub stopped: [usize; Stop::ALL.len()],
    /// How many more were put down as the rest of a group.
    pub grouped: usize,
    /// How many were gathered round what it placed.
    pub gathered: usize,
    /// Its part of the result's items.
    pub items: Range<usize>,
    /// What stopped it on each square; where a square has several spots, the one that got furthest.
    pub squares: Vec<Stop>,
    /// What was in the way on the squares where something was.
    pub obstructions: BTreeMap<usize, Obstruction>,
    /// Every map of the file as the rule found it.
    pub maps: BTreeMap<String, Arc<Vec<f32>>>,
    pub(crate) plan: Arc<RulePlan>,
}

impl RuleReport {
    pub fn count(&self, stop: Stop) -> usize {
        self.stopped[stop as usize]
    }

    /// How many the rule placed, without what is gathered round them.
    pub fn placed(&self) -> usize {
        self.count(Stop::Placed) + self.grouped
    }

    /// How many spots got as far as `stop` or further.
    pub fn reached(&self, stop: Stop) -> usize {
        self.stopped[stop as usize..].iter().sum()
    }

    /// What stopped the most spots, when something did.
    pub fn main_reason(&self) -> Option<Stop> {
        Stop::ALL
            .into_iter()
            .filter(|x| *x != Stop::Placed && self.count(*x) > 0)
            .max_by_key(|x| self.count(*x))
    }

    pub fn value(&self, map: &str, square: usize) -> f32 {
        self.maps
            .get(map)
            .and_then(|x| x.get(square))
            .copied()
            .unwrap_or(0.0)
    }

    /// What each like makes of a square; the square's score is their factors multiplied.
    pub fn likes(&self, square: usize) -> Vec<LikeScore> {
        self.plan
            .likes
            .iter()
            .map(|(map, like)| {
                let value = self.value(map, square);
                LikeScore {
                    map: map.clone(),
                    value,
                    like: *like,
                    factor: like.factor(value),
                }
            })
            .collect()
    }

    pub fn score(&self, square: usize) -> f32 {
        self.likes(square).iter().map(|x| x.factor).product()
    }

    /// One sentence on what stopped the rule on a square.
    pub fn why(&self, space: &Space, square: usize) -> String {
        let Some(stop) = self.squares.get(square) else { return "This is outside the space".to_string() };
        let found = self.obstructions.get(&square).cloned().unwrap_or_default();
        let Obstruction { by, was, wanted } = found;
        match stop {
            Stop::Closed => "Nothing may stand here: the square is not open".to_string(),
            Stop::OffLine => match &self.plan.at {
                crate::At::Along(line) => format!("The rule goes along {line}, which does not pass here"),
                crate::At::Anywhere => "The rule does not look here".to_string(),
            },
            Stop::Tags => tags_why(&self.plan.own, space, square).unwrap_or_default(),
            Stop::Area => {
                if let Some(x) = self
                    .plan
                    .not_areas
                    .iter()
                    .find(|x| self.suits(x, space, square))
                {
                    return format!("It is in the area {}, which the rule keeps out of", x.id);
                }
                let reasons: Vec<String> = self
                    .plan
                    .areas
                    .iter()
                    .map(|x| {
                        let why = tags_why(x, space, square)
                            .or_else(|| self.needs_why(x, square))
                            .unwrap_or_default();
                        format!("not in the area {}: {why}", x.id)
                    })
                    .collect();
                if reasons.is_empty() { "The file has none of the areas the rule stays in".to_string() } else { reasons.join("; ") }
            }
            Stop::Needs => self.needs_why(&self.plan.own, square).unwrap_or_default(),
            Stop::Chance => format!("It was not tried: its roll was {was:.2}, and its chance {wanted:.2} ({:.2} × a score of {:.2})", self.plan.chance, self.score(square)),
            Stop::Max if !self.plan.things.iter().any(|x| x.1 > 0.0) => "It was good, but the rule names nothing to place".to_string(),
            Stop::Max => format!("It was good, but the rule had placed its most, {wanted}"),
            Stop::Clearance => format!("{by} is {was:.2} away, and the rule keeps {wanted:.2}"),
            Stop::Spacing => format!("{by} is {was:.2} away, needs at least {wanted:.2}"),
            Stop::Apart => format!("{by} of the same rule is {was:.2} away, needs at least {wanted:.2}"),
            Stop::Placed => format!("Something was placed here, with a score of {:.2}", self.score(square)),
        }
    }

    /// A placed thing's square, for `likes` and `score`.
    pub fn square_of(&self, space: &Space, item: &Item) -> Option<usize> {
        space.square_at([item.position[0], item.position[2]])
    }

    fn suits(&self, area: &AreaPlan, space: &Space, square: usize) -> bool {
        tags_why(area, space, square).is_none() && self.needs_why(area, square).is_none()
    }

    fn needs_why(&self, area: &AreaPlan, square: usize) -> Option<String> {
        area.needs.iter().find_map(|(map, [low, high])| {
            let value = self.value(map, square);
            if value < *low {
                Some(format!("{map} is {value:.2}, needs at least {low}"))
            } else if value > *high {
                Some(format!("{map} is {value:.2}, needs at most {high}"))
            } else {
                None
            }
        })
    }
}

fn tags_why(area: &AreaPlan, space: &Space, square: usize) -> Option<String> {
    if let Some(tag) = area.tags.iter().find(|x| !space.has_tag(square, x)) {
        return Some(format!("the square does not have the tag {tag}"));
    }
    area.not_tags
        .iter()
        .find(|x| space.has_tag(square, x))
        .map(|tag| format!("the square has the tag {tag}"))
}
