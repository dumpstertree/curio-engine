use crate::place::area_plan::AreaPlan;
use crate::place::gather_plan::GatherPlan;
use crate::place::rng::{hash, join};
use crate::{At, Data, Like, ListKind, Piece, PlacementFile, Setting, Space, Turn};
use std::sync::Arc;

/// A rule with everything it starts from and names filled in, ready to run.
#[derive(Debug, Clone, PartialEq)]
pub struct RulePlan {
    pub id: String,
    /// What its random choices come from.
    pub key: u64,
    pub things: Vec<(String, f32)>,
    pub at: At,
    pub own: AreaPlan,
    pub likes: Vec<(String, Like)>,
    /// It names areas to stay in, though the file may have none of them.
    pub in_areas: bool,
    pub areas: Vec<AreaPlan>,
    pub not_areas: Vec<AreaPlan>,
    pub chance: f32,
    /// For the whole space; 0 when it names nothing to place.
    pub max: usize,
    pub group: [u32; 2],
    pub spacing: f32,
    pub apart: f32,
    pub clear: Vec<(String, f32)>,
    pub around: Vec<GatherPlan>,
    pub scale: [f32; 2],
    pub scale_by_fit: f32,
    pub lift: [f32; 2],
    pub turn: Turn,
    pub turn_vary: f32,
    pub leaves: Vec<(String, f32)>,
    pub data: Arc<Data>,
}

impl RulePlan {
    pub fn new(file: &PlacementFile, space: &Space, rule: &Piece) -> RulePlan {
        let rule = file.resolved(rule);
        let number = |name: &str| rule.get(name).number();
        let areas = |name: &str| {
            rule.get(name)
                .names()
                .iter()
                .filter_map(|x| file.find(ListKind::Areas, x))
                .map(AreaPlan::new)
                .collect::<Vec<_>>()
        };
        let reseed = number("reseed") as u64;
        let id = hash(&rule.id);
        let hundreds = space.open.iter().filter(|x| **x).count() as f32 * space.square * space.square / 100.0;
        let most = match rule.get("max_per").text() {
            _ if !rule.get("things").amounts().iter().any(|x| x.1 > 0.0) => 0.0,
            "hundred" => (number("max") * hundreds).round(),
            _ => number("max"),
        };
        RulePlan {
            key: if reseed == 0 { id } else { join(&[id, reseed]) },
            things: rule.get("things").amounts(),
            at: match rule.get("at") {
                Setting::At(x) => x,
                _ => At::Anywhere,
            },
            own: AreaPlan::new(&rule),
            likes: match rule.get("likes") {
                Setting::Likes(x) => x,
                _ => vec![],
            },
            in_areas: !rule.get("areas").names().is_empty(),
            areas: areas("areas"),
            not_areas: areas("not_areas"),
            chance: number("chance"),
            max: most as usize,
            group: rule.get("group").span().map(|x| x as u32),
            spacing: number("spacing"),
            apart: number("apart"),
            clear: rule.get("clear").amounts(),
            around: file
                .pieces(&rule.get("around"))
                .iter()
                .map(GatherPlan::new)
                .collect(),
            scale: rule.get("scale").span(),
            scale_by_fit: number("scale_by_fit"),
            lift: rule.get("lift").span(),
            turn: match rule.get("turn") {
                Setting::Turn(x) => x,
                _ => Turn::Any,
            },
            turn_vary: number("turn_vary"),
            leaves: rule.get("leaves").amounts(),
            data: Arc::new(match rule.get("data") {
                Setting::Data(x) => x,
                _ => Data::default(),
            }),
            id: rule.id,
        }
    }

    /// The maps it reads.
    pub fn maps(&self) -> Vec<&str> {
        let areas = [&self.own]
            .into_iter()
            .chain(&self.areas)
            .chain(&self.not_areas)
            .flat_map(|x| &x.needs);
        let needs = areas
            .chain(self.around.iter().flat_map(|x| &x.needs))
            .map(|x| x.0.as_str());
        let mut out: Vec<&str> = needs
            .chain(self.likes.iter().map(|x| x.0.as_str()))
            .collect();
        out.sort();
        out.dedup();
        out
    }
}
