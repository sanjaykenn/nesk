use crate::bus::cpu_bus::CPUBus;
use crate::bus::mapper::utils::Mirroring;
use crate::bus::mapper::Mapper;
use crate::bus::ppu_bus::PPUBus;

/// Bank switching logic of cartridges without any further hardware.
/// Mappers which don't fit into this can implement `Mapper` directly.
pub trait Board {
    /// Returns the offset in PRG ROM for an address in $8000-$FFFF. Too large offsets are mirrored.
    fn map_prg(&self, address: u16) -> usize;

    /// Returns the offset in CHR memory for an address in $0000-$1FFF. Too large offsets are mirrored.
    fn map_chr(&self, address: u16) -> usize {
        address as usize
    }

    /// Returns the mirroring, which is hard-wired on most cartridges
    fn get_mirroring(&self, hard_wired: Mirroring) -> Mirroring {
        hard_wired
    }

    /// Handles writing to $8000-$FFFF
    fn write_register(&mut self, _address: u16, _value: u8) {}
}

pub struct Cartridge<B: Board> {
    board: B,
    mirroring: Mirroring,
    prg_rom: Box<[u8]>,
    prg_ram: Box<[u8]>,
    chr: Box<[u8]>,
    chr_writable: bool,
}

impl<B: Board> Cartridge<B> {
    /// Uses CHR RAM if there is no CHR ROM
    pub fn new(board: B, mirroring: Mirroring, prg_rom: Box<[u8]>, chr_rom: Box<[u8]>, prg_ram_size: usize, chr_ram_size: usize) -> Result<Self, String> {
        if prg_rom.is_empty() {
            return Err("Cartridge must have PRG ROM".to_string())
        }

        let chr_writable = chr_rom.is_empty();
        let chr = if chr_writable { vec![0; chr_ram_size].into_boxed_slice() } else { chr_rom };

        if chr.is_empty() {
            return Err("Cartridge must have either CHR ROM or CHR RAM".to_string())
        }

        Ok(Self {
            board,
            mirroring,
            prg_rom,
            prg_ram: vec![0; prg_ram_size].into_boxed_slice(),
            chr,
            chr_writable,
        })
    }

    fn get_prg_ram_index(&self, address: u16) -> Option<usize> {
        if address >= 0x6000 && address < 0x8000 && self.prg_ram.len() > 0 {
            Some((address as usize - 0x6000) % self.prg_ram.len())
        } else {
            None
        }
    }

    fn get_chr_index(&self, address: u16) -> usize {
        self.board.map_chr(address) % self.chr.len()
    }

    fn mirror(&self, address: u16) -> u16 {
        self.board.get_mirroring(self.mirroring).mirror(address)
    }
}

impl<B: Board> Mapper for Cartridge<B> {
    fn cpu_read(&mut self, bus: &mut CPUBus, address: u16) -> u8 {
        if address < 0x4020 {
            bus.read(self, address)
        } else {
            self.cpu_peek(address).unwrap_or(0)
        }
    }

    fn cpu_write(&mut self, bus: &mut CPUBus, address: u16, value: u8) {
        if address < 0x4020 {
            bus.write(self, address, value)
        } else if address >= 0x8000 {
            self.board.write_register(address, value)
        } else if let Some(index) = self.get_prg_ram_index(address) {
            self.prg_ram[index] = value
        }
    }

    fn cpu_peek(&self, address: u16) -> Option<u8> {
        if address >= 0x8000 {
            Some(self.prg_rom[self.board.map_prg(address) % self.prg_rom.len()])
        } else {
            self.get_prg_ram_index(address).map(|index| self.prg_ram[index])
        }
    }

    fn ppu_read(&mut self, bus: &mut PPUBus, address: u16) -> u8 {
        if address >= 0x2000 {
            bus.read(self.mirror(address))
        } else {
            self.chr[self.get_chr_index(address)]
        }
    }

    fn ppu_write(&mut self, bus: &mut PPUBus, address: u16, value: u8) {
        if address >= 0x2000 {
            bus.write(self.mirror(address), value)
        } else if self.chr_writable {
            self.chr[self.get_chr_index(address)] = value
        }
    }
}
