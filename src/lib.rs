use crate::bus::Bus;
use crate::nes::DMA;

mod cpu;
mod ppu;
mod bus;
mod nes;
mod controller;
mod apu;
mod region;

pub use region::Region;

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 240;
pub const PIXEL_SIZE: usize = 3;

/// Only applies to NTSC, see `Region::get_tick_duration_ns`
pub const TICK_DURATION_NS: f64 = 1100000.0 / 23625.0;

/// Only applies to NTSC, see `Region::get_fps`
pub const AVG_FPS: f64 = 60.0988;

pub struct NES {
    bus: Bus,
    dma: DMA,
    dmc_stall: u8,
    apu_irq: bool,
    region: Region,
    /// Remaining ticks until the next cycle of the CPU and the PPU
    cpu_ticks: u8,
    ppu_ticks: u8,
    /// The OAM DMA reads in even cycles and writes in odd ones
    odd_cpu_cycle: bool,
}