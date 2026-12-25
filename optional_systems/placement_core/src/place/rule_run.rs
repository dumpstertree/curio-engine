use crate::maths::{facing, lerp, wrap};
use crate::place::area_plan::AreaPlan;
use crate::place::gather_plan::GatherPlan;
use crate::place::rng::{Rng, join};
use crate::place::rule_plan::RulePlan;
use crate::place::spot::Spot;
use crate::place::taken::Taken;
use crate::{Item, Obstruction, RuleReport, Shape, Space, Standing, Stop, Turn};
use std::collections::BTreeMap;
use std::sync::Arc;

// how many places in a spot are tried before it is given up
const TRIES: usize = 4;
// a rounding error's worth of room, for things put exactly as far from a line as they must be
const SLACK: f32 = 1e-3;

type Blocked = (Stop, Obstruction);

/// One rule being worked out over a space and what already stands in it.
pub struct RuleRun<'a> {
    pub plan: &'a Arc<RulePlan>,
    pub space: &'a Space,
    pub seed: u64,
    /// The maps the rule reads.
    pub maps: BTreeMap<String, Arc<Vec<f32>>>,
    pub items: &'a mut Vec<Item>,
    pub standing: &'a mut Vec<Standing>,
    pub taken: &'a mut Taken,
}

impl RuleRun<'_> {
    pub fn run(mut self, stopped: &dyn Fn() -> bool) -> RuleReport {
        let plan = self.plan.clone();
        let spots = Spot::all(&plan, self.space);
        let first = self.items.len();
        let elsewhere = if matches!(plan.at, crate::At::Anywhere) { Stop::Closed } else { Stop::OffLine };
        let mut report = RuleReport {
            rule: plan.id.clone(),
            spots: spots.len(),
            stopped: Default::default(),
            grouped: 0,
            gathered: 0,
            items: first..first,
            squares: (0..self.space.squares())
                .map(|i| if self.space.is_open(i) { elsewhere } else { Stop::Closed })
                .collect(),
            obstructions: BTreeMap::new(),
            maps: BTreeMap::new(),
            plan: plan.clone(),
        };
        let mut note = |spot: &Spot, stop: Stop, found: Obstruction| {
            report.stopped[stop as usize] += 1;
            let at = &mut report.squares[spot.square];
            if stop >= *at || *at == Stop::OffLine {
                *at = stop;
                if found == Obstruction::default() {
                    report.obstructions.remove(&spot.square);
                } else {
                    report.obstructions.insert(spot.square, found);
                }
            }
        };

        let likes = self.likes();
        let mut tries: Vec<(f32, f32, usize)> = vec![];
        for (i, spot) in spots.iter().enumerate() {
            if let Err(stop) = self.suits(spot.square) {
                note(spot, stop, Obstruction::default());
                continue;
            }
            let score: f32 = likes
                .iter()
                .map(|(like, values)| like.factor(values.get(spot.square).copied().unwrap_or(0.0)))
                .product();
            let roll = Rng::new(&[self.seed, plan.key, spot.key]).unit();
            if roll < plan.chance * score {
                tries.push((score, roll, i));
            } else {
                note(
                    spot,
                    Stop::Chance,
                    Obstruction {
                        by: String::new(),
                        was: roll,
                        wanted: plan.chance * score,
                    },
                );
            }
        }
        // what suits the rule best claims its spot first, the roll mixing those that are alike
        tries.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
        let best = tries.first().map_or(0.0, |x| x.0);
        let worst = tries.last().map_or(0.0, |x| x.0);

        // the rule's own, apart from the group being put down
        let mut own = Taken::new(self.space.square);
        let mut own_standing: Vec<Standing> = vec![];
        let mut count = 0;
        let mut gathered = 0;
        let mut grouped = 0;
        for (n, (score, _, i)) in tries.into_iter().enumerate() {
            let spot = &spots[i];
            if count >= plan.max || (n % 256 == 0 && stopped()) {
                note(
                    spot,
                    Stop::Max,
                    Obstruction {
                        by: String::new(),
                        was: count as f32,
                        wanted: plan.max as f32,
                    },
                );
                continue;
            }
            let mut rng = Rng::new(&[self.seed, plan.key, spot.key, 1]);
            let mut blocked: Option<Blocked> = None;
            let mut found = None;
            for _ in 0..TRIES {
                let at = spot.place(&plan, self.space, &mut rng, None);
                match self.fits(at, &own, &own_standing) {
                    Ok(()) => {
                        found = Some(at);
                        break;
                    }
                    Err(x) if blocked.as_ref().is_none_or(|b| x.0 > b.0) => blocked = Some(x),
                    Err(_) => {}
                }
            }
            let Some(at) = found else {
                let (stop, by) = blocked.unwrap_or((Stop::Closed, Obstruction::default()));
                note(spot, stop, by);
                continue;
            };
            note(spot, Stop::Placed, Obstruction::default());
            let fit = if best - worst > 0.02 { (score - worst) / (best - worst) } else { 0.5 };
            let mut group = vec![self.put(at, score, fit, join(&[self.seed, plan.key, spot.key, 2]))];
            count += 1;
            let more = rng.whole(plan.group);
            for _ in 1..more {
                if count >= plan.max {
                    break;
                }
                let Some((at, square)) = self.beside(spot, group[0], &mut rng, &own, &own_standing) else { continue };
                let score: f32 = likes
                    .iter()
                    .map(|(like, values)| like.factor(values.get(square).copied().unwrap_or(0.0)))
                    .product();
                let fit = if best - worst > 0.02 { ((score - worst) / (best - worst)).clamp(0.0, 1.0) } else { 0.5 };
                group.push(self.put(at, score, fit, rng.next()));
                count += 1;
                grouped += 1;
            }
            for &item in &group {
                own_standing.push(Standing {
                    at: [self.items[item].position[0], self.items[item].position[2]],
                    spacing: plan.apart,
                    thing: self.items[item].thing.clone(),
                });
                own.add(&own_standing, own_standing.len() - 1);
            }
            for item in group {
                for (n, piece) in plan.around.iter().enumerate() {
                    gathered += self.gather(item, n, piece);
                }
            }
        }
        report.gathered = gathered;
        report.grouped = grouped;
        report.items = first..self.items.len();
        report
    }

    fn likes(&self) -> Vec<(crate::Like, Arc<Vec<f32>>)> {
        let map = |name: &String| self.maps.get(name).cloned().unwrap_or_default();
        self.plan
            .likes
            .iter()
            .map(|(name, like)| (*like, map(name)))
            .collect()
    }

    fn value(&self, map: &str, square: usize) -> f32 {
        self.maps
            .get(map)
            .and_then(|x| x.get(square))
            .copied()
            .unwrap_or(0.0)
    }

    fn has_tags(&self, area: &AreaPlan, square: usize) -> bool {
        area.tags.iter().all(|x| self.space.has_tag(square, x)) && !area.not_tags.iter().any(|x| self.space.has_tag(square, x))
    }

    fn meets(&self, needs: &[(String, [f32; 2])], square: usize) -> bool {
        needs
            .iter()
            .all(|(map, [low, high])| (*low..=*high).contains(&self.value(map, square)))
    }

    /// What about the square itself stops the rule.
    fn suits(&self, square: usize) -> Result<(), Stop> {
        let plan = self.plan;
        let within = |x: &AreaPlan| self.has_tags(x, square) && self.meets(&x.needs, square);
        if !self.space.is_open(square) {
            Err(Stop::Closed)
        } else if !self.has_tags(&plan.own, square) {
            Err(Stop::Tags)
        } else if (plan.in_areas && !plan.areas.iter().any(within)) || plan.not_areas.iter().any(within) {
            Err(Stop::Area)
        } else if !self.meets(&plan.own.needs, square) {
            Err(Stop::Needs)
        } else {
            Ok(())
        }
    }

    /// Whether one of the rule's things can stand exactly at `at`.
    fn fits(&self, at: [f32; 2], own: &Taken, own_standing: &[Standing]) -> Result<(), Blocked> {
        let plain = |stop| (stop, Obstruction::default());
        let square = self.space.square_at(at).ok_or(plain(Stop::Closed))?;
        self.suits(square).map_err(plain)?;
        self.is_clear(at, &self.plan.clear)?;
        self.has_room(at, self.plan.spacing, None)?;
        match own.crowded(own_standing, at, self.plan.apart, None) {
            Some((i, was, wanted)) => Err((Stop::Apart, Obstruction { by: own_standing[i].thing.clone(), was, wanted })),
            None => Ok(()),
        }
    }

    fn shape(&self, name: &str) -> Option<&Shape> {
        self.space.shape(name)
    }

    fn is_clear(&self, at: [f32; 2], clear: &[(String, f32)]) -> Result<(), Blocked> {
        for (name, wanted) in clear.iter().filter(|x| x.1 > 0.0) {
            let was = self.shape(name).map_or(f32::INFINITY, |x| x.distance(at));
            if was < wanted * (1.0 - SLACK) {
                return Err((Stop::Clearance, Obstruction { by: name.clone(), was, wanted: *wanted }));
            }
        }
        Ok(())
    }

    fn has_room(&self, at: [f32; 2], spacing: f32, except: Option<usize>) -> Result<(), Blocked> {
        match self.taken.crowded(self.standing, at, spacing, except) {
            Some((i, was, wanted)) => Err((Stop::Spacing, Obstruction { by: self.standing[i].thing.clone(), was, wanted })),
            None => Ok(()),
        }
    }

    /// Room for one more of the group beside its first, along the line for a rule that goes along one.
    fn beside(&self, spot: &Spot, first: usize, rng: &mut Rng, own: &Taken, own_standing: &[Standing]) -> Option<([f32; 2], usize)> {
        let from = [self.items[first].position[0], self.items[first].position[2]];
        // with no spacing to go by, a group still spreads over a square or so
        let step = self.plan.spacing.max(self.space.square * 0.5);
        for n in 0..12 {
            let d = step * rng.range([1.0, 1.4 + n as f32 * 0.15]);
            let at = if spot.along.is_some() {
                let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                spot.place(self.plan, self.space, rng, Some(d * side))
            } else {
                let [x, z] = rng.direction();
                [from[0] + x * d, from[1] + z * d]
            };
            if self.fits(at, own, own_standing).is_ok() {
                return Some((at, self.space.square_at(at)?));
            }
        }
        None
    }

    fn put(&mut self, at: [f32; 2], score: f32, fit: f32, seed: u64) -> usize {
        let plan = self.plan;
        let mut rng = Rng::new(&[seed]);
        let thing = rng.pick(&plan.things).unwrap_or_default().to_string();
        let size = lerp(rng.unit(), fit, plan.scale_by_fit);
        let lift = rng.range(plan.lift);
        let any = rng.unit() * 360.0;
        let toward = |name: &str, way: f32| {
            let (p, d) = self.shape(name)?.nearest(at)?;
            (d > 1e-6).then(|| facing((p[0] - at[0]) * way, (p[1] - at[1]) * way))
        };
        let turn = match &plan.turn {
            Turn::Any => None,
            Turn::Toward(x) => toward(x, 1.0),
            Turn::Away(x) => toward(x, -1.0),
            Turn::DownSlope => self
                .space
                .square_at(at)
                .map(|x| self.space.rise(x))
                .filter(|x| *x != [0.0; 2])
                .map(|[x, z]| facing(-x, -z)),
        };
        let turn = turn.map_or(any, |x| wrap(x + rng.range([-plan.turn_vary, plan.turn_vary])));
        self.stand(
            Item {
                thing,
                rule: plan.id.clone(),
                position: [at[0], self.space.height_at(at) + lift, at[1]],
                turn,
                scale: lerp(plan.scale[0], plan.scale[1], size),
                seed,
                score,
                around: None,
                data: plan.data.clone(),
                spacing: plan.spacing,
            },
            at,
        )
    }

    fn stand(&mut self, item: Item, at: [f32; 2]) -> usize {
        self.standing
            .push(Standing { at, spacing: item.spacing, thing: item.thing.clone() });
        self.taken.add(self.standing, self.standing.len() - 1);
        self.items.push(item);
        self.items.len() - 1
    }

    /// Gathers `piece` round an item. How many found room.
    fn gather(&mut self, round: usize, n: usize, piece: &GatherPlan) -> usize {
        let middle = self.items[round].clone();
        let center = [middle.position[0], middle.position[2]];
        // items and what stands grow together, so they are as far from their ends
        let except = self.standing.len() - (self.items.len() - round);
        let mut rng = Rng::new(&[middle.seed, n as u64, 3]);
        let wanted = if piece.things.iter().any(|x| x.1 > 0.0) { rng.whole(piece.count) as usize } else { 0 };
        let mut count = 0;
        for _ in 0..wanted * 8 {
            if count >= wanted {
                break;
            }
            let [x, z] = rng.direction();
            let d = rng.range(piece.radius);
            let at = [center[0] + x * d, center[1] + z * d];
            let seed = rng.next();
            let Some(square) = self.space.square_at(at).filter(|x| self.space.is_open(*x)) else { continue };
            if !self.meets(&piece.needs, square) || self.is_clear(at, &piece.clear).is_err() || self.has_room(at, piece.spacing, Some(except)).is_err() {
                continue;
            }
            let mut own = Rng::new(&[seed]);
            let item = Item {
                thing: own.pick(&piece.things).unwrap_or_default().to_string(),
                position: [at[0], self.space.height_at(at), at[1]],
                turn: own.unit() * 360.0,
                scale: own.range(piece.scale),
                seed,
                around: Some(round),
                spacing: piece.spacing,
                ..middle.clone()
            };
            self.stand(item, at);
            count += 1;
        }
        count
    }
}
