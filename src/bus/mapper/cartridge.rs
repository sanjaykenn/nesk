use crate::bus::cpu_bus::CPUBus;
use crate::bus::mapper::ines::RomFile;
use crate::bus::mapper::utils::Mirroring;
use crate::bus::mapper::Mapper;
use crate::bus::ppu_bus::PPUBus;

const FOUR_SCREEN_VRAM_SIZE: usize = 0x1000;

/// Bank switching logic of cartridges without any further hardware.
/// Mappers which don't fit into this can implement `Mapper` directly.
pub trait Board {
    /// Returns the offset in PRG ROM for an address in $8000-$FFFF. Too large offsets are mirrored.
    fn map_prg(&self, address: u16) -> usize;

    /// Returns the offset in PRG RAM for an address in $6000-$7FFF, or `None` if it is disabled.
    /// Too large offsets are mirrored.
    fn map_prg_ram(&self, address: u16) -> Option<usize> {
        Some(address as usize & 0x1FFF)
    }

    /// Returns the offset in CHR memory for an address in $0000-$1FFF. Too large offsets are mirrored.
    fn map_chr(&self, address: u16) -> usize {
        address as usize
    }

    /// Returns the mirroring, which is hard-wired on most cartridges
    fn get_mirroring(&self, hard_wired: Mirroring) -> Mirroring {
        hard_wired
    }

    /// Whether a write is ignored if the CPU has already been writing in the previous cycle.
    /// This is the case for instructions like `INC`, which write twice.
    fn ignores_consecutive_writes(&self) -> bool {
        false
    }

    /// Handles writing to $8000-$FFFF
    fn write_register(&mut self, _address: u16, _value: u8) {}

    /// Called in each PPU cycle with the current address
    fn observe_ppu_address(&mut self, _address: u16) {}

    fn get_irq(&self) -> bool {
        false
    }
}

pub struct Cartridge<B: Board> {
    board: B,
    mirroring: Mirroring,
    /// Replaces the VRAM of the console, whose mirroring is not used then
    four_screen_vram: Option<Box<[u8]>>,
    prg_rom: Box<[u8]>,
    prg_ram: Box<[u8]>,
    battery: bool,
    chr: Box<[u8]>,
    chr_writable: bool,
    /// Whether the last access of the CPU was a write. It accesses the memory in each cycle.
    previous_write: bool,
    ppu_address: u16,
}

impl<B: Board> Cartridge<B> {
    /// Uses CHR RAM if there is no CHR ROM
    pub fn new(board: B, rom: RomFile) -> Result<Self, String> {
        if rom.prg_rom.is_empty() {
            return Err("Cartridge must have PRG ROM".to_string())
        }

        let chr_writable = rom.chr_rom.is_empty();
        let chr = if chr_writable { vec![0; rom.chr_ram_size].into_boxed_slice() } else { rom.chr_rom };

        if chr.is_empty() {
            return Err("Cartridge must have either CHR ROM or CHR RAM".to_string())
        }

        Ok(Self {
            board,
            mirroring: rom.mirroring,
            four_screen_vram: rom.four_screen.then(|| vec![0; FOUR_SCREEN_VRAM_SIZE].into_boxed_slice()),
            prg_rom: rom.prg_rom,
            prg_ram: vec![0; rom.prg_ram_size].into_boxed_slice(),
            battery: rom.battery && rom.prg_ram_size > 0,
            chr,
            chr_writable,
            previous_write: false,
            ppu_address: 0,
        })
    }

    fn get_prg_ram_index(&self, address: u16) -> Option<usize> {
        if address >= 0x6000 && address < 0x8000 && self.prg_ram.len() > 0 {
            self.board.map_prg_ram(address).map(|offset| offset % self.prg_ram.len())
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
        self.previous_write = false;

        if address < 0x4020 {
            bus.read(self, address)
        } else {
            self.cpu_peek(address).unwrap_or(bus.get_open_bus())
        }
    }

    fn cpu_write(&mut self, bus: &mut CPUBus, address: u16, value: u8) {
        let consecutive = std::mem::replace(&mut self.previous_write, true);

        if address < 0x4020 {
            bus.write(self, address, value)
        } else if address >= 0x8000 {
            if !consecutive || !self.board.ignores_consecutive_writes() {
                self.board.write_register(address, value)
            }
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

    fn get_battery_ram(&self) -> Option<&[u8]> {
        self.battery.then_some(&self.prg_ram)
    }

    fn get_battery_ram_mut(&mut self) -> Option<&mut [u8]> {
        self.battery.then_some(&mut self.prg_ram)
    }

    fn ppu_read(&mut self, bus: &mut PPUBus, address: u16) -> u8 {
        self.ppu_address = address;

        if address >= 0x2000 {
            match &self.four_screen_vram {
                Some(vram) => vram[address as usize % FOUR_SCREEN_VRAM_SIZE],
                None => bus.read(self.mirror(address))
            }
        } else {
            self.chr[self.get_chr_index(address)]
        }
    }

    fn ppu_write(&mut self, bus: &mut PPUBus, address: u16, value: u8) {
        self.ppu_address = address;

        if address >= 0x2000 {
            match &mut self.four_screen_vram {
                Some(vram) => vram[address as usize % FOUR_SCREEN_VRAM_SIZE] = value,
                None => bus.write(self.mirror(address), value)
            }
        } else if self.chr_writable {
            self.chr[self.get_chr_index(address)] = value
        }
    }

    fn ppu_tick(&mut self, address: Option<u16>) {
        self.ppu_address = address.unwrap_or(self.ppu_address);
        self.board.observe_ppu_address(self.ppu_address)
    }

    fn get_irq(&self) -> bool {
        self.board.get_irq()
    }
}
