//! Runs the test ROMs downloaded by `tests/fetch-roms.sh`.
//! They are ignored by default: `cargo test -- --include-ignored`

use nesk::{Region, NES, TICK_DURATION_NS};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

const TICKS_PER_SECOND: usize = (1e9 / TICK_DURATION_NS) as usize;
const TICKS_PER_POLL: usize = 10_000;

/// Time between a ROM asking for a reset and pressing the button, which has to be at least 100 ms
const POLLS_BEFORE_RESET: usize = TICKS_PER_SECOND / 5 / TICKS_PER_POLL;

fn load_rom(path: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/roms").join(path);
    std::fs::read(&path).unwrap_or_else(|error| {
        panic!("Cannot read {}: {error}. Run tests/fetch-roms.sh first", path.display())
    })
}

/// Runs the ROM until `poll` returns a result. A panic of the emulator is reported as an error.
fn run(rom: &[u8], seconds: usize, poll: impl FnMut(&mut NES) -> Option<Result<(), String>>) -> Result<(), String> {
    run_region(rom, Region::from_ines(rom), seconds, poll)
}

fn run_region(rom: &[u8], region: Region, seconds: usize, mut poll: impl FnMut(&mut NES) -> Option<Result<(), String>>) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(|| {
        let mut nes = NES::from_ines_with_region(rom, region)?;

        for _ in 0..seconds * TICKS_PER_SECOND / TICKS_PER_POLL {
            for _ in 0..TICKS_PER_POLL {
                nes.tick()
            }

            // Discarding the samples, which would accumulate otherwise
            nes.get_speaker_output();

            if let Some(result) = poll(&mut nes) {
                return result
            }
        }

        Err(format!("No passing result after {seconds} seconds"))
    })).unwrap_or_else(|_| Err("Emulator panicked".to_string()))
}

/// Newer ROMs report a status at $6000, followed by a signature and a text
fn run_status(path: &str) -> Result<(), String> {
    let mut started = false;
    let mut reset_polls = 0;

    run(&load_rom(path), 40, |nes| {
        let peek = |address| nes.peek(address).unwrap_or_default();

        if [peek(0x6001), peek(0x6002), peek(0x6003)] != [0xDE, 0xB0, 0x61] {
            return None
        }

        match peek(0x6000) {
            0x80 => {
                started = true;
                None
            },
            0x81 => {
                reset_polls += 1;
                if reset_polls == POLLS_BEFORE_RESET {
                    reset_polls = 0;
                    nes.reset()
                }
                None
            },
            _ if !started => None,
            0 => Some(Ok(())),
            code => {
                let text: Vec<u8> = (0x6004..0x8000).map(peek).take_while(|&char| char != 0).collect();
                Some(Err(format!("Failed with code {code}: {}", String::from_utf8_lossy(&text))))
            }
        }
    })
}

/// Older ROMs store a result code in the zero page.
/// It is only 1 when all tests have passed, other values may still change.
fn run_zero_page(path: &str, address: u16, region: Region) -> Result<(), String> {
    let mut code = None;

    run_region(&load_rom(path), region, 15, |nes| {
        code = nes.peek(address);
        (code == Some(1)).then_some(Ok(()))
    }).map_err(|message| format!("{message}, last result code: {code:?}"))
}

fn run_zero_page_f0(path: &str) -> Result<(), String> {
    run_zero_page(path, 0xF0, Region::NTSC)
}

fn run_zero_page_f8_pal(path: &str) -> Result<(), String> {
    run_zero_page(path, 0xF8, Region::PAL)
}

fn run_zero_page_f8(path: &str) -> Result<(), String> {
    run_zero_page(path, 0xF8, Region::NTSC)
}

/// Some ROMs only print their result, using the ASCII font in their CHR ROM
fn run_screen(path: &str) -> Result<(), String> {
    let rom = load_rom(path);
    let font = &rom[16 + rom[4] as usize * 0x4000..];
    let mut text = String::new();

    run(&rom, 15, |nes| {
        let screen = nes.get_screen_output()?;
        let background = screen[0][0];

        text = (0..30 * 32).map(|cell| {
            let tile: [u8; 8] = std::array::from_fn(|y| (0..8).fold(0, |row, x| {
                row << 1 | (screen[cell / 32 * 8 + y][cell % 32 * 8 + x] != background) as u8
            }));
            (b' '..=b'~').find(|&char| {
                let planes = &font[char as usize * 16..][..16];
                (0..8).all(|y| planes[y] | planes[y + 8] == tile[y])
            }).unwrap_or(b'?') as char
        }).collect();

        text.contains("Passed").then_some(Ok(()))
    }).map_err(|message| format!("{message}, screen: {}", text.split_whitespace().collect::<Vec<_>>().join(" ")))
}

/// Calls the given test groups of nestest directly, as its menu requires user input.
/// The ROM only uses the upper bank, so the calling code is placed in the lower one.
fn run_nestest(groups: &[u16]) -> Result<(), String> {
    let rom = load_rom("other/nestest.nes");
    let (header, content) = rom.split_at(16);

    // LDX #$00, STX $00
    let mut code = vec![0xA2, 0x00, 0x86, 0x00];
    for group in groups {
        // JSR group
        code.push(0x20);
        code.extend(group.to_le_bytes())
    }
    // LDA #$01, STA $6000, followed by an endless loop
    code.extend([0xA9, 0x01, 0x8D, 0x00, 0x60]);
    let end = (0x8000 + code.len() as u16).to_le_bytes();
    code.extend([0x4C, end[0], end[1]]);
    code.resize(0x4000, 0xEA);

    let mut rom = [header, &code, content].concat();
    rom[4] = 2;
    rom[16 + 0x7FFC..16 + 0x7FFE].copy_from_slice(&[0x00, 0x80]);

    run(&rom, 5, |nes| match (nes.peek(0x6000), nes.peek(0x0000)) {
        (Some(1), Some(0)) => Some(Ok(())),
        (Some(1), code) => Some(Err(format!("Failed with code {code:02X?}, see nestest.txt"))),
        _ => None
    })
}

fn expect_pass(result: Result<(), String>) {
    if let Err(message) = result {
        panic!("{message}")
    }
}

/// Fails as soon as the ROM passes, so that the list of known failures stays up to date
fn expect_failure(result: Result<(), String>) {
    match result {
        Ok(()) => panic!("This ROM passes now, please move it to the `passes` module"),
        Err(message) => println!("{message}")
    }
}

macro_rules! rom_tests {
    ($expect:ident, $run:ident, { $($name:ident => $rom:expr,)* }) => {
        $(
            #[test]
            #[ignore = "requires tests/fetch-roms.sh"]
            fn $name() {
                $expect($run($rom))
            }
        )*
    };
}

mod passes {
    use super::*;

    rom_tests!(expect_pass, run_nestest, {
        nestest_official => &[
            0xC72D, 0xC7DB, 0xC885, 0xCBDE, 0xCDF8, 0xCEEE, 0xCFA2,
            0xD174, 0xD4FB, 0xD900, 0xDAE0, 0xDF4A, 0xDBB8, 0xE1AA
        ],
        nestest_unofficial => &[
            0xC6A3, 0xE51E, 0xE73D, 0xE8D3, 0xE916, 0xEB86, 0xEDF6, 0xF066, 0xF2D6, 0xF546
        ],
    });

    rom_tests!(expect_pass, run_status, {
        // The sixth test expects a different revision of MMC3
        mmc3_test_2_1_clocking => "mmc3_test_2/rom_singles/1-clocking.nes",
        mmc3_test_2_2_details => "mmc3_test_2/rom_singles/2-details.nes",
        mmc3_test_2_3_a12_clocking => "mmc3_test_2/rom_singles/3-A12_clocking.nes",
        mmc3_test_2_4_scanline_timing => "mmc3_test_2/rom_singles/4-scanline_timing.nes",
        mmc3_test_2_5_mmc3 => "mmc3_test_2/rom_singles/5-MMC3.nes",

        // Collections of the tests below, which use MMC1
        apu_test_all => "apu_test/apu_test.nes",
        instr_misc_all => "instr_misc/instr_misc.nes",
        instr_test_v5_official_all => "instr_test-v5/official_only.nes",
        instr_timing_all => "instr_timing/instr_timing.nes",

        instr_test_v5_01_basics => "instr_test-v5/rom_singles/01-basics.nes",
        instr_test_v5_10_branches => "instr_test-v5/rom_singles/10-branches.nes",
        instr_test_v5_11_stack => "instr_test-v5/rom_singles/11-stack.nes",
        instr_test_v5_12_jmp_jsr => "instr_test-v5/rom_singles/12-jmp_jsr.nes",
        instr_test_v5_13_rts => "instr_test-v5/rom_singles/13-rts.nes",
        instr_test_v5_14_rti => "instr_test-v5/rom_singles/14-rti.nes",
        instr_test_v5_15_brk => "instr_test-v5/rom_singles/15-brk.nes",
        instr_test_v5_16_special => "instr_test-v5/rom_singles/16-special.nes",
        instr_misc_01_abs_x_wrap => "instr_misc/rom_singles/01-abs_x_wrap.nes",
        instr_misc_02_branch_wrap => "instr_misc/rom_singles/02-branch_wrap.nes",
        instr_misc_03_dummy_reads => "instr_misc/rom_singles/03-dummy_reads.nes",
        instr_timing_2_branch_timing => "instr_timing/rom_singles/2-branch_timing.nes",
        ppu_vbl_nmi_01_vbl_basics => "ppu_vbl_nmi/rom_singles/01-vbl_basics.nes",
        ppu_vbl_nmi_03_vbl_clear_time => "ppu_vbl_nmi/rom_singles/03-vbl_clear_time.nes",
        ppu_vbl_nmi_04_nmi_control => "ppu_vbl_nmi/rom_singles/04-nmi_control.nes",
        ppu_vbl_nmi_09_even_odd_frames => "ppu_vbl_nmi/rom_singles/09-even_odd_frames.nes",
        oam_read => "oam_read/oam_read.nes",
        apu_test_1_len_ctr => "apu_test/rom_singles/1-len_ctr.nes",
        apu_test_2_len_table => "apu_test/rom_singles/2-len_table.nes",
        apu_test_3_irq_flag => "apu_test/rom_singles/3-irq_flag.nes",
        instr_test_v5_02_implied => "instr_test-v5/rom_singles/02-implied.nes",
        instr_test_v5_04_zero_page => "instr_test-v5/rom_singles/04-zero_page.nes",
        instr_test_v5_05_zp_xy => "instr_test-v5/rom_singles/05-zp_xy.nes",
        instr_test_v5_06_absolute => "instr_test-v5/rom_singles/06-absolute.nes",
        instr_test_v5_08_ind_x => "instr_test-v5/rom_singles/08-ind_x.nes",
        instr_test_v5_09_ind_y => "instr_test-v5/rom_singles/09-ind_y.nes",
        instr_test_v5_03_immediate => "instr_test-v5/rom_singles/03-immediate.nes",
        instr_misc_04_dummy_reads_apu => "instr_misc/rom_singles/04-dummy_reads_apu.nes",
        instr_test_v5_07_abs_xy => "instr_test-v5/rom_singles/07-abs_xy.nes",
        instr_timing_1_instr_timing => "instr_timing/rom_singles/1-instr_timing.nes",
        cpu_dummy_writes_oam => "cpu_dummy_writes/cpu_dummy_writes_oam.nes",
        oam_stress => "oam_stress/oam_stress.nes",
        apu_test_4_jitter => "apu_test/rom_singles/4-jitter.nes",
        apu_test_5_len_timing => "apu_test/rom_singles/5-len_timing.nes",
        apu_test_6_irq_flag_timing => "apu_test/rom_singles/6-irq_flag_timing.nes",
        apu_test_7_dmc_basics => "apu_test/rom_singles/7-dmc_basics.nes",
        apu_test_8_dmc_rates => "apu_test/rom_singles/8-dmc_rates.nes",
        apu_reset_4015_cleared => "apu_reset/4015_cleared.nes",
        apu_reset_4017_timing => "apu_reset/4017_timing.nes",
        apu_reset_4017_written => "apu_reset/4017_written.nes",
        apu_reset_irq_flag_cleared => "apu_reset/irq_flag_cleared.nes",
        apu_reset_len_ctrs_enabled => "apu_reset/len_ctrs_enabled.nes",
        apu_reset_works_immediately => "apu_reset/works_immediately.nes",
        cpu_reset_ram_after_reset => "cpu_reset/ram_after_reset.nes",
        cpu_reset_registers => "cpu_reset/registers.nes",
        cpu_interrupts_v2_1_cli_latency => "cpu_interrupts_v2/rom_singles/1-cli_latency.nes",
        cpu_interrupts_v2_4_irq_and_dma => "cpu_interrupts_v2/rom_singles/4-irq_and_dma.nes",
        ppu_vbl_nmi_02_vbl_set_time => "ppu_vbl_nmi/rom_singles/02-vbl_set_time.nes",
        ppu_vbl_nmi_05_nmi_timing => "ppu_vbl_nmi/rom_singles/05-nmi_timing.nes",
        ppu_vbl_nmi_06_suppression => "ppu_vbl_nmi/rom_singles/06-suppression.nes",
        ppu_vbl_nmi_07_nmi_on_timing => "ppu_vbl_nmi/rom_singles/07-nmi_on_timing.nes",
        ppu_vbl_nmi_08_nmi_off_timing => "ppu_vbl_nmi/rom_singles/08-nmi_off_timing.nes",
        cpu_interrupts_v2_2_nmi_and_brk => "cpu_interrupts_v2/rom_singles/2-nmi_and_brk.nes",
        cpu_interrupts_v2_3_nmi_and_irq => "cpu_interrupts_v2/rom_singles/3-nmi_and_irq.nes",
        cpu_interrupts_v2_5_branch_delays_irq => "cpu_interrupts_v2/rom_singles/5-branch_delays_irq.nes",
        ppu_vbl_nmi_10_even_odd_timing => "ppu_vbl_nmi/rom_singles/10-even_odd_timing.nes",
        cpu_dummy_writes_ppumem => "cpu_dummy_writes/cpu_dummy_writes_ppumem.nes",
        cpu_exec_space_test_cpu_exec_space_ppuio => "cpu_exec_space/test_cpu_exec_space_ppuio.nes",
        ppu_open_bus => "ppu_open_bus/ppu_open_bus.nes",
        ppu_read_buffer => "ppu_read_buffer/test_ppu_read_buffer.nes",
        cpu_exec_space_test_cpu_exec_space_apu => "cpu_exec_space/test_cpu_exec_space_apu.nes",
    });

    rom_tests!(expect_pass, run_zero_page_f0, {
        blargg_apu_09_reset_timing => "blargg_apu_2005.07.30/09.reset_timing.nes",
        blargg_apu_10_len_halt_timing => "blargg_apu_2005.07.30/10.len_halt_timing.nes",
        blargg_apu_11_len_reload_timing => "blargg_apu_2005.07.30/11.len_reload_timing.nes",
        blargg_ppu_palette_ram => "blargg_ppu_tests_2005.09.15b/palette_ram.nes",
        blargg_ppu_sprite_ram => "blargg_ppu_tests_2005.09.15b/sprite_ram.nes",
        blargg_ppu_vbl_clear_time => "blargg_ppu_tests_2005.09.15b/vbl_clear_time.nes",
        blargg_ppu_vram_access => "blargg_ppu_tests_2005.09.15b/vram_access.nes",
    });

    rom_tests!(expect_pass, run_zero_page_f8_pal, {
        pal_apu_01_len_ctr => "pal_apu_tests/01.len_ctr.nes",
        pal_apu_02_len_table => "pal_apu_tests/02.len_table.nes",
        pal_apu_03_irq_flag => "pal_apu_tests/03.irq_flag.nes",
        pal_apu_04_clock_jitter => "pal_apu_tests/04.clock_jitter.nes",
        pal_apu_05_len_timing_mode0 => "pal_apu_tests/05.len_timing_mode0.nes",
        pal_apu_06_len_timing_mode1 => "pal_apu_tests/06.len_timing_mode1.nes",
        pal_apu_07_irq_flag_timing => "pal_apu_tests/07.irq_flag_timing.nes",
        pal_apu_08_irq_timing => "pal_apu_tests/08.irq_timing.nes",
        pal_apu_10_len_halt_timing => "pal_apu_tests/10.len_halt_timing.nes",
        pal_apu_11_len_reload_timing => "pal_apu_tests/11.len_reload_timing.nes",
    });

    rom_tests!(expect_pass, run_zero_page_f8, {
        branch_timing_1_branch_basics => "branch_timing_tests/1.Branch_Basics.nes",
        branch_timing_2_backward_branch => "branch_timing_tests/2.Backward_Branch.nes",
        branch_timing_3_forward_branch => "branch_timing_tests/3.Forward_Branch.nes",
        sprite_hit_01_basics => "sprite_hit_tests_2005.10.05/01.basics.nes",
        sprite_hit_02_alignment => "sprite_hit_tests_2005.10.05/02.alignment.nes",
        sprite_hit_03_corners => "sprite_hit_tests_2005.10.05/03.corners.nes",
        sprite_hit_04_flip => "sprite_hit_tests_2005.10.05/04.flip.nes",
        sprite_hit_06_right_edge => "sprite_hit_tests_2005.10.05/06.right_edge.nes",
        sprite_hit_08_double_height => "sprite_hit_tests_2005.10.05/08.double_height.nes",
        sprite_hit_10_timing_order => "sprite_hit_tests_2005.10.05/10.timing_order.nes",
        sprite_hit_11_edge_timing => "sprite_hit_tests_2005.10.05/11.edge_timing.nes",
        sprite_overflow_2_details => "sprite_overflow_tests/2.Details.nes",
        sprite_overflow_4_obscure => "sprite_overflow_tests/4.Obscure.nes",
        sprite_hit_07_screen_bottom => "sprite_hit_tests_2005.10.05/07.screen_bottom.nes",
        sprite_overflow_1_basics => "sprite_overflow_tests/1.Basics.nes",
        sprite_overflow_5_emulator => "sprite_overflow_tests/5.Emulator.nes",
        sprite_hit_05_left_clip => "sprite_hit_tests_2005.10.05/05.left_clip.nes",
        sprite_hit_09_timing_basics => "sprite_hit_tests_2005.10.05/09.timing_basics.nes",
        sprite_overflow_3_timing => "sprite_overflow_tests/3.Timing.nes",
    });

    rom_tests!(expect_pass, run_screen, {
        cpu_dummy_reads => "cpu_dummy_reads/cpu_dummy_reads.nes",
    });
}

/// ROMs which are expected to fail, so these tests are successful as long as the ROM is failing
mod known_failure {
    use super::*;
}
