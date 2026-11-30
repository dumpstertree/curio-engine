use std::time::Instant;

use curio_core::Commands;
use curio_core::Ledger;
use curio_core::Nerve;
use curio_core::PluginCommon;
// use curio_core::built_in::record::sys_record_time::SysRecordTime;

pub use sys_record_time::ExtensionsLedger;
pub use sys_record_time::SysRecordTime;
mod sys_record_time;

// Longest delta time one tick reports, so a pause or a stall does not land in a single tick.
pub const MAX_DELTA_TIME: f32 = 0.25;
// Set (to any value) before the time plugin is built to tick on every update() with dt = 1 / target_frame_rate.
pub const FIXED_STEP_ENV: &str = "CURIO_FIXED_STEP";
// Step used in fixed-step mode when target_frame_rate is 0 or less.
const DEFAULT_FIXED_STEP: f64 = 1.0 / 60.0;

pub struct SystemComponentDefaultTime {
    instant: Instant,
    fps_average: Vec<f64>,
    timescale: f32,
    next_update: f64,
    fixed_step: bool,
}

impl SystemComponentDefaultTime {
    /// Wall-clock ticks, or fixed-step ones when `FIXED_STEP_ENV` is set.
    pub fn new() -> Box<SystemComponentDefaultTime> {
        Self::with_fixed_step(std::env::var_os(FIXED_STEP_ENV).is_some())
    }

    pub fn with_fixed_step(fixed_step: bool) -> Box<SystemComponentDefaultTime> {
        Box::new(SystemComponentDefaultTime {
            instant: Instant::now(),
            fps_average: Vec::new(),
            timescale: 1.0,
            next_update: 0.0,
            fixed_step,
        })
    }

    pub fn is_fixed_step(&self) -> bool {
        self.fixed_step
    }
}
// impl SystemComponentTime for SystemComponentDefaultTime {}
impl PluginCommon for SystemComponentDefaultTime {
    fn order(&self) -> i32 {
        1000
    }
    fn name(&self) -> String {
        "Time".to_owned()
    }
    fn init(&mut self, ledger: &mut Vec<Ledger>) {
        for ledger in ledger {
            ledger.write::<SysRecordTime>(|x| {
                x.target_frame_rate = 60.0;
            });
        }
    }

    fn tick(&mut self, ledger: &mut Vec<Ledger>, _: &mut Vec<Nerve>) {
        for ledger in ledger {
            // let state_debug = ledger.read::<SysRecordDebug>();

            let state_time = ledger.read::<SysRecordTime>();
            let cur_time = if self.fixed_step {
                let rate = state_time.target_frame_rate as f64;
                state_time.unscaled_time + if rate > 0.0 { 1.0 / rate } else { DEFAULT_FIXED_STEP }
            } else {
                self.instant.elapsed().as_secs_f64()
            };

            let fps = 1.0 / (cur_time - state_time.unscaled_time);
            self.fps_average.push(fps);

            while self.fps_average.len() > 5 {
                self.fps_average.remove(0);
            }

            let mut total = 0.0;
            for fps in &self.fps_average {
                total = total + fps;
            }
            let average_fps = (total / (self.fps_average.len() as f64)).round();

            // is paused
            // let pause_timescale = self.timescale * if state_debug.is_paused { 0.0 } else { 1.0 };

            // edit the state
            ledger.write::<SysRecordTime>(|x| {
                x.frame_num = x.frame_num + 1;
                x.average_fps = average_fps as i32;
                // delta time
                x.unscaled_delta_time = ((cur_time - x.unscaled_time) as f32).min(MAX_DELTA_TIME);
                x.scaled_delta_time = x.unscaled_delta_time;

                // time
                x.scaled_time = x.scaled_time + x.scaled_delta_time as f64;
                x.unscaled_time = cur_time;
            });
        }
    }

    fn update(&mut self, ledger: &mut Vec<Ledger>, _: &mut Vec<Nerve>) -> Vec<Commands> {
        let Some(first) = ledger.first() else {
            return vec![];
        };
        if self.fixed_step {
            return vec![Commands::Tick];
        }
        let target_frame_rate = first.read::<SysRecordTime>().target_frame_rate as f64;

        let cur_time = self.instant.elapsed().as_secs_f64();
        if cur_time < self.next_update {
            return vec![];
        }

        // a rate of zero or less means uncapped
        if target_frame_rate > 0.0 {
            let interval = 1.0 / target_frame_rate;
            // step from the previous deadline so the rate does not drift; restart it after falling a whole interval behind
            self.next_update += interval;
            if self.next_update <= cur_time {
                self.next_update = cur_time + interval;
            }
        }
        vec![Commands::Tick]
    }
}
