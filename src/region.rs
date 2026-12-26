use crate::{AVG_FPS, TICK_DURATION_NS};

/// TV standard of the console, which affects the speed of all components
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    /// America and Japan
    NTSC,
    /// Europe and Australia
    PAL,
}

impl Region {
    pub fn get_fps(&self) -> f64 {
        match self {
            Region::NTSC => AVG_FPS,
            Region::PAL => 50.0070
        }
    }

    /// Duration of `NES::tick` in nanoseconds
    pub fn get_tick_duration_ns(&self) -> f64 {
        match self {
            Region::NTSC => TICK_DURATION_NS,
            Region::PAL => 1e9 / 26601712.0
        }
    }

    pub(crate) fn get_ticks_per_cpu_cycle(&self) -> u8 {
        match self {
            Region::NTSC => 12,
            Region::PAL => 16
        }
    }

    pub(crate) fn get_ticks_per_ppu_cycle(&self) -> u8 {
        match self {
            Region::NTSC => 4,
            Region::PAL => 5
        }
    }

    /// The pre-render scanline is the last one of a frame
    pub(crate) fn get_pre_render_scanline(&self) -> usize {
        match self {
            Region::NTSC => 261,
            Region::PAL => 311
        }
    }
}
