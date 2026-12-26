use crate::bus::mapper::utils::Mirroring;
use crate::Region;

const HEADER_SIZE: usize = 16;
const TRAINER_SIZE: usize = 512;
const PRG_BANK_SIZE: usize = 0x4000;
const CHR_BANK_SIZE: usize = 0x2000;

/// iNES 1.0 headers don't reliably specify the RAM sizes, therefore 8 KB are always assumed
const DEFAULT_RAM_SIZE: usize = 0x2000;

/// Content of a ROM file in the iNES or NES 2.0 format
pub struct RomFile {
    pub mapper: u16,
    pub mirroring: Mirroring,
    /// Whether the cartridge has its own memory for four separate nametables
    pub four_screen: bool,
    pub prg_rom: Box<[u8]>,
    pub chr_rom: Box<[u8]>,
    pub prg_ram_size: usize,
    pub chr_ram_size: usize,
    /// Whether the PRG RAM keeps its content when the console is switched off
    pub battery: bool,
}

impl RomFile {
    pub fn parse(binary: &[u8]) -> Result<Self, String> {
        if binary.len() < HEADER_SIZE {
            return Err("Invalid binary size".to_string())
        }

        let (header, content) = binary.split_at(HEADER_SIZE);

        if header[0..4] != [0x4e, 0x45, 0x53, 0x1a] {
            return Err("Invalid header".to_string())
        }

        let mut mapper = (header[6] >> 4) as u16;
        let mut prg_banks = header[4] as usize;
        let mut chr_banks = header[5] as usize;
        let mut prg_ram_size = DEFAULT_RAM_SIZE;
        let mut chr_ram_size = if chr_banks == 0 { DEFAULT_RAM_SIZE } else { 0 };

        if header[7] & 0x0C == 0x08 {
            // NES 2.0
            if header[9] & 0x0F == 0x0F || header[9] & 0xF0 == 0xF0 {
                return Err("ROM sizes in exponent notation are not supported".to_string())
            }

            mapper |= (header[7] & 0xF0) as u16 | (header[8] as u16 & 0x0F) << 8;
            prg_banks |= (header[9] as usize & 0x0F) << 8;
            chr_banks |= (header[9] as usize & 0xF0) << 4;
            prg_ram_size = Self::get_ram_size(header[10]);
            chr_ram_size = Self::get_ram_size(header[11])
        } else if header[12..16] == [0; 4] {
            // Old dumps contain text in the remaining header, so the upper bits of the mapper are not valid there
            mapper |= (header[7] & 0xF0) as u16
        }

        let trainer_size = if header[6] & 0b0000_0100 != 0 { TRAINER_SIZE } else { 0 };
        let prg_size = prg_banks * PRG_BANK_SIZE;
        let chr_size = chr_banks * CHR_BANK_SIZE;

        if content.len() < trainer_size + prg_size + chr_size {
            return Err("Invalid binary size".to_string())
        }

        let (prg_rom, content) = content[trainer_size..].split_at(prg_size);

        Ok(Self {
            mapper,
            mirroring: if header[6] & 1 == 0 { Mirroring::Horizontal } else { Mirroring::Vertical },
            four_screen: header[6] & 0b0000_1000 != 0,
            prg_rom: prg_rom.into(),
            chr_rom: content[..chr_size].into(),
            prg_ram_size,
            chr_ram_size,
            battery: header[6] & 0b0000_0010 != 0,
        })
    }

    /// Returns the total size of the volatile (lower 4 bits) and the battery-backed RAM (upper 4 bits)
    fn get_ram_size(value: u8) -> usize {
        [value & 0x0F, value >> 4].into_iter().filter(|&shift| shift != 0).map(|shift| 64 << shift).sum()
    }
}

impl Region {
    /// Returns the region in the header of a ROM file, or NTSC if there is none
    pub fn from_ines(binary: &[u8]) -> Self {
        let Some(header) = binary.get(..HEADER_SIZE) else {
            return Region::NTSC
        };

        let pal = if header[7] & 0x0C == 0x08 {
            header[12] & 3 == 1
        } else {
            // Old dumps contain text in the remaining header
            header[12..16] == [0; 4] && header[9] & 1 != 0
        };

        if pal { Region::PAL } else { Region::NTSC }
    }
}
