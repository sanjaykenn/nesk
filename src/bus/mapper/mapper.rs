use crate::bus::mapper::cartridge::{Board, Cartridge};
use crate::bus::mapper::mapper_00::Mapper00;
use crate::bus::mapper::mapper_02::Mapper02;
use crate::bus::mapper::mapper_03::Mapper03;
use crate::bus::mapper::mapper_07::Mapper07;
use crate::bus::mapper::utils::Mirroring;
use crate::bus::mapper::Mapper;

/// iNES 1.0 headers don't reliably specify the PRG RAM size, therefore 8 KB are always assumed
const PRG_RAM_SIZE: usize = 0x2000;

pub fn from_ines(binary: &[u8]) -> Result<Box<dyn Mapper>, String> {
    if binary.len() < 16 {
        return Err("Invalid binary size".to_string())
    }

    let header = &binary[0..16];

    if header[0..4] != [0x4e, 0x45, 0x53, 0x1a] {
        return Err("Invalid header".to_string())
    }

    let mut offset = 16;

    if header[6] & 0b0000_0100 != 0 {
        offset += 512;
    }

    if binary.len() < offset {
        return Err("Invalid binary size".to_string())
    }

    let prg_size = header[4] as usize * 0x4000;
    let chr_size = header[5] as usize * 0x2000;
    let chr_ram_size = if header[5] == 0 { 0x2000 } else { 0 };

    if binary.len() < offset + prg_size + chr_size {
        return Err("Invalid binary size".to_string())
    }

    let prg: Box<[u8]> = binary[offset..(offset + prg_size)].into();
    offset += prg_size;

    let chr: Box<[u8]> = binary[offset..(offset + chr_size)].into();

    let mirroring = if header[6] & 1 == 0 { Mirroring::Horizontal } else { Mirroring::Vertical };

    match (header[6] >> 4) | (header[7] & 0xF0) {
        0 => create(Mapper00, mirroring, prg, chr, chr_ram_size),
        2 => create(Mapper02::new(prg_size), mirroring, prg, chr, chr_ram_size),
        3 => create(Mapper03::new(), mirroring, prg, chr, chr_ram_size),
        7 => create(Mapper07::new(), mirroring, prg, chr, chr_ram_size),
        mapper => Err(format!("Mapper {mapper} is not supported"))
    }
}

fn create<B: Board + 'static>(board: B, mirroring: Mirroring, prg: Box<[u8]>, chr: Box<[u8]>, chr_ram_size: usize) -> Result<Box<dyn Mapper>, String> {
    Ok(Box::new(Cartridge::new(board, mirroring, prg, chr, PRG_RAM_SIZE, chr_ram_size)?))
}
