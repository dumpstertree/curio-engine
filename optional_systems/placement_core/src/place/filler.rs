use crate::maths::length;
use crate::place::map_context::{MapContext, Traces};
use crate::place::map_set::MapSet;
use crate::place::rng::{hash, join};
use crate::place::rule_plan::RulePlan;
use crate::place::rule_run::RuleRun;
use crate::place::run::Run;
use crate::place::step::Step;
use crate::place::taken::Taken;
use crate::{PlaceOptions, Placed, PlacementFile, Space};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

// seeds whose last result is kept
const KEPT: usize = 8;

/// Fills spaces, keeping what it worked out: when a file is filled again after a change, only the rules from the first
/// that is different are run, and only the maps that changed are worked out. The result is the same as without it.
#[derive(Default)]
pub struct Filler {
    maps: MapSet,
    runs: Vec<Run>,
    fills: u64,
    /// How many rules the last fill had to run.
    pub ran: usize,
}

impl Filler {
    /// None when it was cancelled.
    pub fn fill(&mut self, file: &PlacementFile, space: &Space, seed: u64, options: &PlaceOptions) -> Option<Placed> {
        let (space, mut fixes) = space.checked();
        let space = &*space;
        fixes.extend(file.check(space));
        let stopped = || options.cancelled();
        let space_key = fingerprint(space);
        let mut traces: Traces = Traces::new();
        let before = options
            .over
            .map(|x| x.standing.as_slice())
            .unwrap_or_default();
        if let Some(over) = options.over {
            for (name, values) in over.traces.iter().filter(|x| x.1.len() == space.squares()) {
                traces.insert(name.clone(), (fingerprint_of(values), values.clone()));
            }
        }
        let mut key = join(&[space_key, seed, hash(&format!("{before:?}")), traces.values().fold(0, |a, x| join(&[a, x.0]))]);

        self.fills += 1;
        let index = match self.runs.iter().position(|x| x.seed == seed) {
            Some(i) => i,
            None => {
                self.runs.sort_by_key(|x| std::cmp::Reverse(x.used));
                self.runs.truncate(KEPT - 1);
                self.runs.push(Run { seed, ..Default::default() });
                self.runs.len() - 1
            }
        };
        let run = &mut self.runs[index];
        run.used = self.fills;
        self.ran = 0;

        let mut taken: Option<Taken> = None;
        for (n, rule) in file.rules.iter().filter(|x| x.on).enumerate() {
            let plan = Arc::new(RulePlan::new(file, space, rule));
            let context = MapContext {
                file,
                space,
                space_key,
                seed,
                traces: &traces,
                stopped: &stopped,
            };
            let mut keys = vec![key, hash(&format!("{plan:?}"))];
            keys.extend(plan.maps().iter().map(|x| self.maps.key(&context, x)));
            key = join(&keys);
            if taken.is_none()
                && let Some(step) = run.steps.get(n).filter(|x| x.key == key)
            {
                traces = step.traces.clone();
                continue;
            }
            // the first rule that is different: go on from the one before it
            let taken = taken.get_or_insert_with(|| {
                run.steps.truncate(n);
                let (items, standing) = run
                    .steps
                    .last()
                    .map_or((0, before.len()), |x| (x.items, x.standing));
                run.items.truncate(items);
                run.standing.truncate(standing);
                if n == 0 {
                    run.standing = before.to_vec();
                }
                let mut taken = Taken::new(space.square);
                (0..run.standing.len()).for_each(|i| taken.add(&run.standing, i));
                taken
            });
            let maps = plan
                .maps()
                .into_iter()
                .map(|x| (x.to_string(), self.maps.get(&context, x)))
                .collect();
            let report = RuleRun {
                plan: &plan,
                space,
                seed,
                maps,
                items: &mut run.items,
                standing: &mut run.standing,
                taken,
            }
            .run(&stopped);
            self.ran += 1;
            leave(&mut traces, &plan, run, &report.items, space, key);
            if stopped() {
                // what is half done is not kept; the steps before it are
                let (items, standing) = run
                    .steps
                    .last()
                    .map_or((0, before.len()), |x| (x.items, x.standing));
                run.items.truncate(items);
                run.standing.truncate(standing);
                return None;
            }
            run.steps.push(Step {
                key,
                items: run.items.len(),
                standing: run.standing.len(),
                traces: traces.clone(),
                report,
            });
        }
        // rules taken off the end leave the rest as it was
        let rules = file.rules.iter().filter(|x| x.on).count();
        if run.steps.len() > rules {
            run.steps.truncate(rules);
            let (items, standing) = run
                .steps
                .last()
                .map_or((0, before.len()), |x| (x.items, x.standing));
            run.items.truncate(items);
            run.standing.truncate(standing);
        }
        if rules == 0 {
            run.standing = before.to_vec();
        }

        let mut reports = vec![];
        if options.report {
            let mut found: Traces = options
                .over
                .map(|x| {
                    x.traces
                        .iter()
                        .filter(|x| x.1.len() == space.squares())
                        .map(|(n, v)| (n.clone(), (fingerprint_of(v), v.clone())))
                        .collect()
                })
                .unwrap_or_default();
            for step in &run.steps {
                let context = MapContext {
                    file,
                    space,
                    space_key,
                    seed,
                    traces: &found,
                    stopped: &stopped,
                };
                let mut report = step.report.clone();
                report.maps = file
                    .maps
                    .iter()
                    .map(|x| (x.id.clone(), self.maps.get(&context, &x.id)))
                    .collect();
                reports.push(report);
                found = step.traces.clone();
            }
        }
        self.maps.end_run();
        if stopped() {
            return None;
        }
        Some(Placed {
            items: run.items.clone(),
            standing: run.standing.clone(),
            traces: traces.into_iter().map(|(n, x)| (n, x.1)).collect(),
            reports,
            fixes,
        })
    }

    /// Every map of `file` before any rule ran, by its id: for showing them where there are no rules.
    pub fn maps(&mut self, file: &PlacementFile, space: &Space, seed: u64) -> BTreeMap<String, Arc<Vec<f32>>> {
        let all: Vec<&str> = file.maps.iter().map(|x| x.id.as_str()).collect();
        self.maps_over(file, space, seed, &all, None)
    }

    /// Those of `file`'s maps that `names` has, by id, reading the traces an earlier result left: for a system that uses
    /// placement's maps.
    pub fn maps_over(&mut self, file: &PlacementFile, space: &Space, seed: u64, names: &[&str], over: Option<&Placed>) -> BTreeMap<String, Arc<Vec<f32>>> {
        let (space, _) = space.checked();
        let traces: Traces = over
            .map(|x| {
                x.traces
                    .iter()
                    .filter(|x| x.1.len() == space.squares())
                    .map(|(n, v)| (n.clone(), (fingerprint_of(v), v.clone())))
                    .collect()
            })
            .unwrap_or_default();
        let context = MapContext {
            file,
            space: &space,
            space_key: fingerprint(&space),
            seed,
            traces: &traces,
            stopped: &|| false,
        };
        file.maps
            .iter()
            .filter(|x| names.contains(&x.id.as_str()))
            .map(|x| (x.id.clone(), self.maps.get(&context, &x.id)))
            .collect()
    }
}

/// Adds what the rule's things leave behind to the traces: 1 over the inner half of how far it spreads, fading to 0 at
/// its edge, so what keeps its spacing from the thing can still stand well inside.
fn leave(traces: &mut Traces, plan: &RulePlan, run: &Run, items: &std::ops::Range<usize>, space: &Space, key: u64) {
    for (name, spread) in &plan.leaves {
        let mut values = traces
            .get(name)
            .map_or_else(|| vec![0.0; space.squares()], |x| x.1.to_vec());
        for item in run.items[items.clone()]
            .iter()
            .filter(|x| x.around.is_none())
        {
            let at = [item.position[0], item.position[2]];
            if let Some(square) = space.square_at(at) {
                values[square] = 1.0;
            }
            let squares = |i: usize, count: usize| {
                let from = |x: f32| ((x - space.origin[i]) / space.square).floor();
                from(at[i] - spread).max(0.0) as usize..(from(at[i] + spread).max(-1.0) + 1.0).min(count as f32) as usize
            };
            for v in squares(1, space.depth) {
                for u in squares(0, space.width) {
                    let index = v * space.width + u;
                    let [x, z] = space.centre(index);
                    let value = ((1.0 - length(x - at[0], z - at[1]) / spread.max(1e-6)) * 2.0).min(1.0);
                    if value > values[index] {
                        values[index] = value;
                    }
                }
            }
        }
        traces.insert(name.clone(), (join(&[key, hash(name)]), Arc::new(values)));
    }
}

fn fingerprint_of(values: &[f32]) -> u64 {
    let mut key = DefaultHasher::new();
    values.iter().for_each(|x| x.to_bits().hash(&mut key));
    key.finish()
}

fn fingerprint(space: &Space) -> u64 {
    let mut key = DefaultHasher::new();
    (space.width, space.depth, space.square.to_bits(), space.origin.map(f32::to_bits), &space.open, &space.tags).hash(&mut key);
    space
        .height
        .as_ref()
        .map(|x| fingerprint_of(x))
        .hash(&mut key);
    for (name, values) in &space.maps {
        (name, fingerprint_of(values)).hash(&mut key);
    }
    // few enough to go by their text, which tells every number apart
    format!("{:?}", space.shapes).hash(&mut key);
    key.finish()
}
