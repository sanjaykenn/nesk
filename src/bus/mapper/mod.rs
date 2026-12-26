use crate::bus::cpu_bus::CPUBus;
use crate::bus::ppu_bus::PPUBus;

mod cartridge;
mod ines;
mod mapper_00;
mod mapper_01;
mod mapper_02;
mod mapper_03;
mod mapper_04;
mod mapper_07;
mod utils;
mod mapper;

pub trait Mapper {
    fn cpu_read(&mut self, bus: &mut CPUBus, address: u16) -> u8;
    fn cpu_write(&mut self, bus: &mut CPUBus, address: u16, value: u8);
    /// Reads cartridge memory without side effects
    fn cpu_peek(&self, address: u16) -> Option<u8>;
    /// Returns the PRG RAM if it is battery-backed
    fn get_battery_ram(&self) -> Option<&[u8]>;
    fn get_battery_ram_mut(&mut self) -> Option<&mut [u8]>;
    fn ppu_read(&mut self, bus: &mut PPUBus, address: u16) -> u8;
    fn ppu_write(&mut self, bus: &mut PPUBus, address: u16, value: u8);
    /// See `PPUMemory::tick`
    fn ppu_tick(&mut self, address: Option<u16>);
    /// The IRQ line of the cartridge
    fn get_irq(&self) -> bool;
}

pub use mapper::from_ines;
