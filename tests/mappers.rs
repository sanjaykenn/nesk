//! Tests bank switching with small hand-assembled programs, whose results are read from RAM.

use nesk::NES;

/// Offset of the bank number in each PRG and CHR bank
const MARKER: usize = 0x0F00;

/// Builds a ROM with the program in each PRG bank, so that it continues to run when switching banks.
/// The PRG banks contain their number at $xF00 and the CHR banks at $0F00.
fn build_rom(mapper: u8, prg_banks: u8, chr_banks: u8, program: &[u8]) -> Vec<u8> {
    let mut rom = vec![0x4E, 0x45, 0x53, 0x1A, prg_banks, chr_banks, mapper << 4, mapper & 0xF0, 0, 0, 0, 0, 0, 0, 0, 0];

    for bank in 0..prg_banks {
        let mut prg = vec![0xEA; 0x4000];
        prg[..program.len()].copy_from_slice(program);
        // Endless loop
        let end = (0xC000 + program.len() as u16).to_le_bytes();
        prg[program.len()..program.len() + 3].copy_from_slice(&[0x4C, end[0], end[1]]);
        prg[MARKER] = bank;
        prg[0x3FFC..0x3FFE].copy_from_slice(&[0x00, 0xC0]);
        rom.extend(prg)
    }

    for bank in 0..chr_banks {
        let mut chr = vec![0; 0x2000];
        chr[MARKER] = bank;
        rom.extend(chr)
    }

    rom
}

/// Runs the program and returns the first bytes of RAM
fn run<const SIZE: usize>(rom: &[u8]) -> [u8; SIZE] {
    let mut nes = NES::from_ines(rom).unwrap();
    for _ in 0..20_000 {
        nes.tick()
    }
    std::array::from_fn(|address| nes.peek(address as u16).unwrap())
}

/// LDA #value, STA address
fn write(address: u16, value: u8) -> Vec<u8> {
    let [low, high] = address.to_le_bytes();
    vec![0xA9, value, 0x8D, low, high]
}

/// LDA address, STA result
fn read(address: u16, result: u8) -> Vec<u8> {
    let [low, high] = address.to_le_bytes();
    vec![0xAD, low, high, 0x85, result]
}

fn select_vram(address: u16) -> Vec<u8> {
    let [low, high] = address.to_le_bytes();
    [write(0x2006, high), write(0x2006, low)].concat()
}

/// The first read only fills the buffer
fn read_vram(address: u16, result: u8) -> Vec<u8> {
    [select_vram(address), read(0x2007, result), read(0x2007, result)].concat()
}

#[test]
fn unsupported_mapper_is_rejected() {
    assert_eq!(NES::from_ines(&build_rom(0xFF, 1, 1, &[])).err().unwrap(), "Mapper 255 is not supported");
}

#[test]
fn uxrom_switches_first_prg_bank() {
    let program = [
        read(0x8F00, 0x00),
        write(0x8000, 3),
        read(0x8F00, 0x01),
        write(0xFFFF, 6),
        read(0x8F00, 0x02),
        // The second bank always is the last one
        read(0xCF00, 0x03),
        // CHR RAM
        select_vram(0x1234),
        write(0x2007, 0x55),
        read_vram(0x1234, 0x04),
    ].concat();
    assert_eq!(run(&build_rom(2, 8, 0, &program)), [0, 3, 6, 7, 0x55]);
}

#[test]
fn cnrom_switches_chr_bank() {
    let program = [
        read_vram(0x0F00, 0x00),
        write(0x8000, 2),
        read_vram(0x0F00, 0x01),
        write(0xFFFF, 3),
        read_vram(0x0F00, 0x02),
        // CHR ROM is not writable
        select_vram(0x0F00),
        write(0x2007, 0x55),
        read_vram(0x0F00, 0x03),
        read(0x8F00, 0x04),
        read(0xCF00, 0x05),
    ].concat();
    assert_eq!(run(&build_rom(3, 2, 4, &program)), [0, 2, 3, 3, 0, 1]);
}

#[test]
fn axrom_switches_prg_bank_and_nametable() {
    let program = [
        write(0x8000, 0x02),
        read(0x8F00, 0x00),
        read(0xCF00, 0x01),
        // Writing a different value to each nametable
        select_vram(0x2000),
        write(0x2007, 0x55),
        write(0xFFFF, 0x13),
        read(0x8F00, 0x02),
        read(0xCF00, 0x03),
        select_vram(0x2000),
        write(0x2007, 0x66),
        // The selected nametable is visible at all addresses
        read_vram(0x2C00, 0x04),
        write(0x8000, 0x00),
        read_vram(0x2C00, 0x05),
        read_vram(0x2400, 0x06),
    ].concat();
    assert_eq!(run(&build_rom(7, 8, 0, &program)), [4, 5, 6, 7, 0x66, 0x55, 0x55]);
}

#[test]
fn text_in_old_headers_is_ignored() {
    let mut rom = build_rom(0, 1, 1, &write(0x0000, 0x55));
    rom[7..16].copy_from_slice(b"DiskDude!");
    assert_eq!(run(&rom), [0x55]);
}

#[test]
fn nes_2_header_specifies_ram_size() {
    let program = [write(0x6000, 0x55), read(0x6800, 0x00), read(0x7000, 0x01)].concat();
    let mut rom = build_rom(0, 1, 1, &program);
    assert_eq!(run(&rom), [0x00, 0x00]);

    // 2 KB, which are mirrored
    rom[7] = 0x08;
    rom[10] = 5;
    assert_eq!(run(&rom), [0x55, 0x55]);

    // The mapper has 12 bits
    rom[8] = 0x01;
    assert_eq!(NES::from_ines(&rom).err().unwrap(), "Mapper 256 is not supported");
}
