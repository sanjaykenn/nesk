//! Regression tests which run small hand-assembled programs on the public API.
//! Programs report results through the backdrop color, as rendering is never enabled.

use nesk::NES;

/// STA $2006 twice, pointing the VRAM address to the backdrop color at $3F00
const SELECT_BACKDROP: [u8; 10] = [0xA9, 0x3F, 0x8D, 0x06, 0x20, 0xA9, 0x00, 0x8D, 0x06, 0x20];

const COLOR_01: [u8; 3] = [0, 30, 116];
const COLOR_02: [u8; 3] = [8, 16, 144];
const COLOR_03: [u8; 3] = [48, 0, 136];

/// Builds an NROM image with vertical mirroring.
/// The main program is placed at $C000 and followed by an endless loop.
fn build_rom(main: &[u8], nmi: &[u8], irq: &[u8]) -> Vec<u8> {
    let mut prg = vec![0xEA; 0x4000];
    prg[..main.len()].copy_from_slice(main);
    prg[main.len()..main.len() + 3].copy_from_slice(&[0x4C, main.len() as u8, 0xC0]);
    prg[0x100..0x100 + nmi.len()].copy_from_slice(nmi);
    prg[0x200..0x200 + irq.len()].copy_from_slice(irq);
    prg[0x3FFA..].copy_from_slice(&[0x00, 0xC1, 0x00, 0xC0, 0x00, 0xC2]);

    let mut rom = vec![0x4E, 0x45, 0x53, 0x1A, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    rom.extend(prg);
    rom.extend([0; 0x2000]);
    rom
}

/// Returns the backdrop color at the end of each full frame
fn run(rom: &[u8], frames: usize) -> Vec<[u8; 3]> {
    let mut nes = NES::from_ines(rom).unwrap();
    let mut colors = Vec::new();

    // The first output only completes the pre-render scanline
    while colors.len() < frames + 1 {
        nes.tick();
        if let Some(pixels) = nes.get_screen_output() {
            colors.push(pixels[239][0])
        }
    }

    colors.split_off(1)
}

#[test]
fn palette_ignores_upper_bits() {
    // LDA #$C1, STA $2007
    let main = [&SELECT_BACKDROP[..], &[0xA9, 0xC1, 0x8D, 0x07, 0x20]].concat();
    assert_eq!(run(&build_rom(&main, &[0x40], &[0x40]), 1), [COLOR_01]);
}
