use crate::bus::mapper::cartridge::{Board, Cartridge};
use crate::bus::mapper::ines::RomFile;
use crate::bus::mapper::mapper_00::Mapper00;
use crate::bus::mapper::mapper_01::Mapper01;
use crate::bus::mapper::mapper_02::Mapper02;
use crate::bus::mapper::mapper_03::Mapper03;
use crate::bus::mapper::mapper_04::Mapper04;
use crate::bus::mapper::mapper_07::Mapper07;
use crate::bus::mapper::Mapper;

pub fn from_ines(binary: &[u8]) -> Result<Box<dyn Mapper>, String> {
    let rom = RomFile::parse(binary)?;

    match rom.mapper {
        0 => create(Mapper00, rom),
        1 => create(Mapper01::new(&rom), rom),
        2 => create(Mapper02::new(rom.prg_rom.len()), rom),
        3 => create(Mapper03::new(), rom),
        4 => create(Mapper04::new(rom.prg_rom.len()), rom),
        7 => create(Mapper07::new(), rom),
        mapper => Err(format!("Mapper {mapper} is not supported"))
    }
}

fn create<B: Board + 'static>(board: B, rom: RomFile) -> Result<Box<dyn Mapper>, String> {
    Ok(Box::new(Cartridge::new(board, rom)?))
}
