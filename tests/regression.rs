//! Regression tests which run small hand-assembled programs on the public API.
//! Programs report results through the backdrop color, as rendering is never enabled.

use nesk::{Region, NES};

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

/// Writes 2 to `write`, reads it back from `read` and shows it as backdrop color
fn assert_vram_mirrored(write: u16, read: u16) {
    let [write_high, write_low] = write.to_be_bytes();
    let [read_high, read_low] = read.to_be_bytes();
    let main = [
        &[0xA9, write_high, 0x8D, 0x06, 0x20, 0xA9, write_low, 0x8D, 0x06, 0x20][..],
        &[0xA9, 0x02, 0x8D, 0x07, 0x20],
        &[0xA9, read_high, 0x8D, 0x06, 0x20, 0xA9, read_low, 0x8D, 0x06, 0x20],
        // The first read only fills the buffer: LDA $2007, LDA $2007, STA $10
        &[0xAD, 0x07, 0x20, 0xAD, 0x07, 0x20, 0x85, 0x10],
        &SELECT_BACKDROP,
        &[0xA5, 0x10, 0x8D, 0x07, 0x20],
    ].concat();
    assert_eq!(run(&build_rom(&main, &[0x40], &[0x40]), 1), [COLOR_02], "{write:04X} -> {read:04X}");
}

#[test]
fn nametables_are_mirrored() {
    assert_vram_mirrored(0x2005, 0x2805);
    assert_vram_mirrored(0x2405, 0x3405);
    assert_vram_mirrored(0x3805, 0x2005);
}

#[test]
fn vram_address_continues_after_palette() {
    // Reading the palette fills the buffer with the nametable data below: LDA $2007
    let main = [&SELECT_BACKDROP[..], &[0xAD, 0x07, 0x20]].concat();
    run(&build_rom(&main, &[0x40], &[0x40]), 1);

    // Incrementing past $3FFF: LDA #$3F, STA $2006, LDA #$FF, STA $2006, LDA $2007, LDA $2007
    let main = [
        0xA9, 0x3F, 0x8D, 0x06, 0x20, 0xA9, 0xFF, 0x8D, 0x06, 0x20, 0xAD, 0x07, 0x20, 0xAD, 0x07, 0x20
    ];
    run(&build_rom(&main, &[0x40], &[0x40]), 1);

    // Incrementing past $7FFF: LDA $2007 in an endless loop
    run(&build_rom(&[0xAD, 0x07, 0x20, 0x4C, 0x00, 0xC0], &[0x40], &[0x40]), 3);
}

/// INC $10 and show the value as backdrop color
fn count_interrupt() -> Vec<u8> {
    [&[0xE6, 0x10][..], &SELECT_BACKDROP, &[0xA5, 0x10, 0x8D, 0x07, 0x20]].concat()
}

#[test]
fn nmi_is_not_repeated_while_enabled() {
    // LDA #$80, STA $2000
    let enable_nmi = [0xA9, 0x80, 0x8D, 0x00, 0x20];
    let nmi = [&count_interrupt()[..], &enable_nmi, &[0x40]].concat();
    let colors = run(&build_rom(&enable_nmi, &nmi, &[0x40]), 4);
    assert_eq!(colors[1..], [COLOR_01, COLOR_02, COLOR_03]);
}

#[test]
fn nmi_is_sent_when_enabled_during_vertical_blank() {
    // The handler toggles NMI once, causing exactly one additional NMI:
    // LDA $10, CMP #$01, BNE +10, LDA #$00, STA $2000, LDA #$80, STA $2000, RTI
    let toggle = [
        0xA5, 0x10, 0xC9, 0x01, 0xD0, 0x0A, 0xA9, 0x00, 0x8D, 0x00, 0x20, 0xA9, 0x80, 0x8D, 0x00, 0x20, 0x40
    ];
    let nmi = [&count_interrupt()[..], &toggle].concat();
    let colors = run(&build_rom(&[0xA9, 0x80, 0x8D, 0x00, 0x20], &nmi, &[0x40]), 3);
    assert_eq!(colors[1..], [COLOR_02, COLOR_03]);
}

#[test]
fn acknowledged_irq_is_not_repeated() {
    // LDA #$00, STA $4017, CLI
    let main = [0xA9, 0x00, 0x8D, 0x17, 0x40, 0x58];
    // LDA $4015 acknowledges the frame interrupt
    let irq = [&[0xAD, 0x15, 0x40][..], &count_interrupt(), &[0x40]].concat();
    let colors = run(&build_rom(&main, &[0x40], &irq), 4);
    assert_eq!(colors[1..], [COLOR_01, COLOR_02, COLOR_03]);
}

#[test]
fn prg_ram_is_available() {
    // LDA #$02, STA $6000, LDA #$03, STA $5000, STA $7000, LDA $6000, STA $10
    let main = [
        &[0xA9, 0x02, 0x8D, 0x00, 0x60, 0xA9, 0x03, 0x8D, 0x00, 0x50, 0x8D, 0x00, 0x70][..],
        &[0xAD, 0x00, 0x60, 0x85, 0x10],
        &SELECT_BACKDROP,
        &[0xA5, 0x10, 0x8D, 0x07, 0x20],
    ].concat();
    assert_eq!(run(&build_rom(&main, &[0x40], &[0x40]), 1), [COLOR_02]);
}

#[test]
fn peek_reads_memory_only() {
    // LDA #$02, STA $10, STA $6000
    let rom = build_rom(&[0xA9, 0x02, 0x85, 0x10, 0x8D, 0x00, 0x60], &[0x40], &[0x40]);
    let mut nes = NES::from_ines(&rom).unwrap();
    for _ in 0..1000 {
        nes.tick()
    }

    assert_eq!(nes.peek(0x0010), Some(0x02));
    assert_eq!(nes.peek(0x0810), Some(0x02));
    assert_eq!(nes.peek(0x6000), Some(0x02));
    assert_eq!(nes.peek(0xC000), Some(0xA9));
    assert_eq!(nes.peek(0x2002), None);
    assert_eq!(nes.peek(0x4015), None);
    assert_eq!(nes.peek(0x5000), None);
}

/// Runs the program for a few scanlines
fn run_short(main: &[u8]) -> NES {
    let mut nes = NES::from_ines(&build_rom(main, &[0x40], &[0x40])).unwrap();
    for _ in 0..10000 {
        nes.tick()
    }
    nes
}

#[test]
fn las_loads_a_x_and_sp() {
    // LDX #$F3, TXS, LDA #$5A, STA $10, LDY #$01, LAS $000F,Y, STA $11, STX $12, TSX, STX $13
    let nes = run_short(&[
        0xA2, 0xF3, 0x9A, 0xA9, 0x5A, 0x85, 0x10, 0xA0, 0x01, 0xBB, 0x0F, 0x00, 0x85, 0x11, 0x86, 0x12, 0xBA, 0x86, 0x13
    ]);
    for address in 0x11..=0x13 {
        assert_eq!(nes.peek(address), Some(0x52))
    }
}

#[test]
fn unstable_stores_use_high_address_byte() {
    // LDA #$F7, LDX #$3F, LDY #$01, SHA $0600,Y
    let nes = run_short(&[0xA9, 0xF7, 0xA2, 0x3F, 0xA0, 0x01, 0x9F, 0x00, 0x06]);
    assert_eq!(nes.peek(0x0601), Some(0x07));

    // LDA #$F7, LDX #$3F, LDY #$01, TAS $0600,Y, TSX, STX $10
    let nes = run_short(&[0xA9, 0xF7, 0xA2, 0x3F, 0xA0, 0x01, 0x9B, 0x00, 0x06, 0xBA, 0x86, 0x10]);
    assert_eq!(nes.peek(0x0601), Some(0x07));
    assert_eq!(nes.peek(0x0010), Some(0x37));

    // Crossing a page replaces the high address byte: LDX #$03, LDY #$01, SHX $04FF,Y
    let nes = run_short(&[0xA2, 0x03, 0xA0, 0x01, 0x9E, 0xFF, 0x04]);
    assert_eq!(nes.peek(0x0500), Some(0x00));
    assert_eq!(nes.peek(0x0100), Some(0x01));
}

#[test]
fn kil_halts_the_cpu() {
    // LDA #$80, STA $2000, KIL, INC $11
    let main = [0xA9, 0x80, 0x8D, 0x00, 0x20, 0x02, 0xE6, 0x11];
    // INC $10, RTI
    let mut nes = NES::from_ines(&build_rom(&main, &[0xE6, 0x10, 0x40], &[0x40])).unwrap();
    for _ in 0..1_000_000 {
        nes.tick()
    }

    // Neither the next instruction nor an NMI is executed
    assert_eq!(nes.peek(0x0010), Some(0x00));
    assert_eq!(nes.peek(0x0011), Some(0x00));
}

/// Renders a frame where tile 0 is solid and fills the background.
/// The backdrop has color 1, the background color 2 and sprites color 3.
fn render(mask: u8, sprite_y: u8, sprite_x: u8) -> Vec<[[u8; 3]; 256]> {
    let mut main = SELECT_BACKDROP.to_vec();
    // LDA #color, STA $2007
    main.extend([0xA9, 0x01, 0x8D, 0x07, 0x20, 0xA9, 0x02, 0x8D, 0x07, 0x20]);
    // LDA #$3F, STA $2006, LDA #$11, STA $2006, LDA #$03, STA $2007
    main.extend([0xA9, 0x3F, 0x8D, 0x06, 0x20, 0xA9, 0x11, 0x8D, 0x06, 0x20, 0xA9, 0x03, 0x8D, 0x07, 0x20]);
    // LDA #value, STA $2004
    for value in [sprite_y, 0, 0, sprite_x] {
        main.extend([0xA9, value, 0x8D, 0x04, 0x20])
    }
    // LDA #$00, STA $2003, STA $2006, STA $2006, LDA #mask, STA $2001
    main.extend([0xA9, 0x00, 0x8D, 0x03, 0x20, 0x8D, 0x06, 0x20, 0x8D, 0x06, 0x20, 0xA9, mask, 0x8D, 0x01, 0x20]);

    let mut rom = build_rom(&main, &[0x40], &[0x40]);
    let tile = rom.len() - 0x2000;
    rom[tile..tile + 8].fill(0xFF);

    let mut nes = NES::from_ines(&rom).unwrap();
    let mut frames = 0;
    loop {
        nes.tick();
        if let Some(pixels) = nes.get_screen_output() {
            frames += 1;
            if frames == 4 {
                return pixels.to_vec()
            }
        }
    }
}

#[test]
fn left_edge_is_clipped() {
    let line = |mask| render(mask, 99, 4)[100];

    // Background only
    assert_eq!(line(0x08)[..9], [[COLOR_01; 8].as_slice(), &[COLOR_02]].concat());
    assert_eq!(line(0x0A)[..9], [COLOR_02; 9]);

    // Sprites only, covering the pixels 4 to 11
    assert_eq!(line(0x10)[..13], [[COLOR_01; 8].as_slice(), &[COLOR_03; 4], &[COLOR_01]].concat());
    assert_eq!(line(0x14)[..13], [[COLOR_01; 4].as_slice(), &[COLOR_03; 8], &[COLOR_01]].concat());
}

#[test]
fn first_scanline_has_no_sprites() {
    let pixels = render(0x10, 239, 100);
    assert_eq!(pixels[0][100], COLOR_01);
}

#[test]
fn oam_is_readable_while_rendering_is_disabled() {
    let nes = run_short(&[
        // LDA #$55, STA $2004, LDA #$00, STA $2003
        0xA9, 0x55, 0x8D, 0x04, 0x20, 0xA9, 0x00, 0x8D, 0x03, 0x20,
        // LDA $2004, CMP #$55, BEQ +2, INC $10, JMP $C00A
        0xAD, 0x04, 0x20, 0xC9, 0x55, 0xF0, 0x02, 0xE6, 0x10, 0x4C, 0x0A, 0xC0
    ]);
    assert_eq!(nes.peek(0x0010), Some(0x00));
}

#[test]
fn sprites_are_evaluated_on_first_scanline() {
    let pixels = render(0x10, 0, 100);
    assert_eq!(pixels[0][100], COLOR_01);
    assert_eq!(pixels[1][100], COLOR_03);
}

/// Returns the samples of the given number of full frames
fn play(rom: &[u8], frames: usize) -> Vec<f64> {
    let mut nes = NES::from_ines(rom).unwrap();
    let mut samples = Vec::new();
    let mut count = 0;

    while count < frames + 1 {
        nes.tick();
        if nes.get_screen_output().is_some() {
            let output = nes.get_speaker_output();
            // The first output only completes the pre-render scanline
            if count > 0 {
                samples.extend(output)
            }
            count += 1
        }
    }

    samples
}

#[test]
fn oam_dma_does_not_stop_audio() {
    // LDA #$80, STA $2000
    let main = [0xA9, 0x80, 0x8D, 0x00, 0x20];
    // LDA #$02, STA $4014, RTI
    let nmi = [0xA9, 0x02, 0x8D, 0x14, 0x40, 0x40];
    let samples = play(&build_rom(&main, &nmi, &[0x40]), 60).len() as f64;
    // 60 frames at 60.0988 Hz with a sample rate of 44100 Hz
    assert!((samples - 44027.5).abs() < 5.0, "{samples} samples");
}

/// Returns the difference between the highest and lowest sample
fn amplitude(samples: &[f64]) -> f64 {
    samples.iter().copied().fold(f64::MIN, f64::max) - samples.iter().copied().fold(f64::MAX, f64::min)
}

#[test]
fn noise_has_correct_period() {
    // LDA #$08, STA $4015, LDA #$3F, STA $400C, LDA #$85, STA $400E, STA $400F
    let main = [
        0xA9, 0x08, 0x8D, 0x15, 0x40, 0xA9, 0x3F, 0x8D, 0x0C, 0x40, 0xA9, 0x85, 0x8D, 0x0E, 0x40, 0x8D, 0x0F, 0x40
    ];
    let samples = play(&build_rom(&main, &[0x40], &[0x40]), 20);
    let samples = &samples[samples.len() / 2..];

    // The short sequence repeats after 93 steps of 96 CPU cycles, which are 220 samples
    let difference = samples.iter().zip(&samples[220..]).map(|(a, b)| (a - b).abs()).sum::<f64>() / (samples.len() - 220) as f64;
    assert!(difference < 0.05 * amplitude(samples), "difference {difference}, amplitude {}", amplitude(samples));
}

#[test]
fn noise_envelope_loops() {
    // LDA #$08, STA $4015, LDA #$20, STA $400C, LDA #$05, STA $400E, STA $400F
    let main = [
        0xA9, 0x08, 0x8D, 0x15, 0x40, 0xA9, 0x20, 0x8D, 0x0C, 0x40, 0xA9, 0x05, 0x8D, 0x0E, 0x40, 0x8D, 0x0F, 0x40
    ];
    let samples = play(&build_rom(&main, &[0x40], &[0x40]), 60);
    assert!(amplitude(&samples[samples.len() * 3 / 4..]) > 0.01);
}

#[test]
fn sweep_without_shift_keeps_period() {
    // LDA #$01, STA $4015, LDA #$BF, STA $4000, LDA #$80, STA $4001, LDA #$00, STA $4002, LDA #$01, STA $4003
    let main = [
        0xA9, 0x01, 0x8D, 0x15, 0x40, 0xA9, 0xBF, 0x8D, 0x00, 0x40, 0xA9, 0x80, 0x8D, 0x01, 0x40,
        0xA9, 0x00, 0x8D, 0x02, 0x40, 0xA9, 0x01, 0x8D, 0x03, 0x40
    ];
    let samples = play(&build_rom(&main, &[0x40], &[0x40]), 60);
    assert!(amplitude(&samples[samples.len() * 3 / 4..]) > 0.01);
}

#[test]
fn dmc_plays_samples() {
    // LDA #$4F, STA $4010, LDA #$0C, STA $4012, LDA #$01, STA $4013, LDA #$10, STA $4015
    let main = [
        0xA9, 0x4F, 0x8D, 0x10, 0x40, 0xA9, 0x0C, 0x8D, 0x12, 0x40, 0xA9, 0x01, 0x8D, 0x13, 0x40, 0xA9, 0x10, 0x8D, 0x15, 0x40
    ];
    let mut rom = build_rom(&main, &[0x40], &[0x40]);
    // The sample is located at $C300: 8 bytes up, 9 bytes down
    rom[16 + 0x300..16 + 0x308].fill(0xFF);
    rom[16 + 0x308..16 + 0x311].fill(0x00);

    let samples = play(&rom, 20);
    assert!(amplitude(&samples[samples.len() / 2..]) > 0.1);
}

#[test]
fn emulator_fits_on_small_stack() {
    // WebAssembly only has a stack of 1 MB by default, and unoptimized builds need several copies
    let rom = build_rom(&[], &[0x40], &[0x40]);
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || run(&rom, 1))
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn reset_recovers_from_kil() {
    // INC $10, KIL
    let mut nes = run_short(&[0xE6, 0x10, 0x02]);
    assert_eq!(nes.peek(0x0010), Some(0x01));

    nes.reset();
    for _ in 0..10000 {
        nes.tick()
    }
    assert_eq!(nes.peek(0x0010), Some(0x02));
}

#[test]
fn scroll_keeps_nametable_and_fine_y() {
    // The address is composed of $2000, $2005 and the second write to $2006
    let nes = run_short(&[
        // Writing $55 to $2405
        0xA9, 0x24, 0x8D, 0x06, 0x20, 0xA9, 0x05, 0x8D, 0x06, 0x20, 0xA9, 0x55, 0x8D, 0x07, 0x20,
        // Nametable 1, tile 5, fine y 2
        0xA9, 0x01, 0x8D, 0x00, 0x20,
        0xA9, 0x28, 0x8D, 0x05, 0x20, 0xA9, 0x02, 0x8D, 0x05, 0x20, 0xA9, 0x28, 0x8D, 0x05, 0x20,
        0xA9, 0x05, 0x8D, 0x06, 0x20,
        // LDA $2007, LDA $2007, STA $10
        0xAD, 0x07, 0x20, 0xAD, 0x07, 0x20, 0x85, 0x10,
    ]);
    assert_eq!(nes.peek(0x0010), Some(0x55));
}

#[test]
fn nametable_is_kept_while_rendering() {
    let mut rom = build_rom(&[
        // Placing tile 1 at the start of the last row of nametable 1
        0xA9, 0x27, 0x8D, 0x06, 0x20, 0xA9, 0xA0, 0x8D, 0x06, 0x20, 0xA9, 0x01, 0x8D, 0x07, 0x20,
        // Setting its color
        0xA9, 0x3F, 0x8D, 0x06, 0x20, 0xA9, 0x01, 0x8D, 0x06, 0x20, 0xA9, 0x02, 0x8D, 0x07, 0x20,
        // Showing the background of nametable 1 without scrolling
        0xA9, 0x01, 0x8D, 0x00, 0x20,
        0xA9, 0x00, 0x8D, 0x05, 0x20, 0x8D, 0x05, 0x20,
        0xA9, 0x0A, 0x8D, 0x01, 0x20,
    ], &[0x40], &[0x40]);
    let tile = 16 + 0x4000 + 16;
    rom[tile..tile + 8].fill(0xFF);
    assert_eq!(run(&rom, 2)[1], COLOR_02);
}

#[test]
fn empty_sprite_slots_are_transparent() {
    let mut rom = build_rom(&[
        // Setting the sprite color $3F1D, which is used by empty slots
        0xA9, 0x3F, 0x8D, 0x06, 0x20, 0xA9, 0x1D, 0x8D, 0x06, 0x20, 0xA9, 0x02, 0x8D, 0x07, 0x20,
        // Moving all sprites out of the screen: LDA #$FF, LDX #$00, STA $0200,X, INX, BNE -6
        0xA9, 0xFF, 0xA2, 0x00, 0x9D, 0x00, 0x02, 0xE8, 0xD0, 0xFA,
        0xA9, 0x02, 0x8D, 0x14, 0x40,
        // Showing sprites
        0xA9, 0x14, 0x8D, 0x01, 0x20,
    ], &[0x40], &[0x40]);
    let tile = 16 + 0x4000 + 0xFF * 16;
    rom[tile..tile + 8].fill(0xFF);

    let mut nes = NES::from_ines(&rom).unwrap();
    let mut frames = 0;
    while frames < 4 {
        nes.tick();
        if let Some(pixels) = nes.get_screen_output() {
            assert_eq!(pixels[120][255], pixels[120][254]);
            frames += 1
        }
    }
}

#[test]
fn region_is_detected_and_affects_speed() {
    let mut rom = build_rom(&[], &[0x40], &[0x40]);
    assert_eq!(NES::from_ines(&rom).unwrap().get_region(), Region::NTSC);
    rom[9] = 1;
    assert_eq!(NES::from_ines(&rom).unwrap().get_region(), Region::PAL);

    for region in [Region::NTSC, Region::PAL] {
        let mut nes = NES::from_ines_with_region(&rom, region).unwrap();
        let ticks = (1e9 / region.get_tick_duration_ns()) as usize;
        let mut frames = 0;
        let mut samples = 0;

        for _ in 0..ticks {
            nes.tick();
            frames += nes.get_screen_output().is_some() as usize;
            samples += nes.get_speaker_output().len()
        }

        // One second. The first output only completes the pre-render scanline.
        assert_eq!(frames - 1, region.get_fps() as usize);
        assert!((44099..=44101).contains(&samples), "{samples}");
    }
}
