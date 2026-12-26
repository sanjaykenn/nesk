use crate::cpu::instruction::{Access, AddressingMode, Definition, IndexMode, TargetRegister};
use crate::cpu::instruction::AddressingMode::*;
use crate::cpu::instruction::TargetRegister::*;
use crate::cpu::operations::Operations;
use crate::cpu::operations::Operations::*;

const ZERO_PAGE_X: AddressingMode = ZeroPageIndexed(IndexMode::X);
const ZERO_PAGE_Y: AddressingMode = ZeroPageIndexed(IndexMode::Y);
const ABSOLUTE_X: AddressingMode = AbsoluteIndexed(IndexMode::X);
const ABSOLUTE_Y: AddressingMode = AbsoluteIndexed(IndexMode::Y);
const INDIRECT_X: AddressingMode = Indirect(IndexMode::X);
const INDIRECT_Y: AddressingMode = Indirect(IndexMode::Y);

/// Instructions with their own states or without any operation, which are handled by the CPU directly
const fn control(addressing_mode: AddressingMode) -> Definition {
    Definition { addressing_mode, access: Access::Read, operation: None, read_operation: None, input: A, output: A }
}

/// Computes `output = input <operation> memory`, or `output = <operation> input` if implied
const fn read(addressing_mode: AddressingMode, operation: Operations, input: TargetRegister, output: TargetRegister) -> Definition {
    Definition { addressing_mode, access: Access::Read, operation: Some(operation), read_operation: None, input, output }
}

const fn load(addressing_mode: AddressingMode, output: TargetRegister) -> Definition {
    read(addressing_mode, LOAD, A, output)
}

const fn nop(addressing_mode: AddressingMode) -> Definition {
    read(addressing_mode, NOP, A, A)
}

const fn write(addressing_mode: AddressingMode, input: TargetRegister) -> Definition {
    Definition { addressing_mode, access: Access::Write, operation: None, read_operation: None, input, output: A }
}

const fn modify(addressing_mode: AddressingMode, operation: Operations) -> Definition {
    Definition { addressing_mode, access: Access::Modify, operation: Some(operation), read_operation: None, input: A, output: A }
}

/// Computes `memory = <operation> memory` followed by `A = A <read_operation> memory`
const fn modify_and_read(addressing_mode: AddressingMode, operation: Operations, read_operation: Operations) -> Definition {
    Definition { read_operation: Some(read_operation), ..modify(addressing_mode, operation) }
}

/// Stores `input & (high byte of the base address + 1)`
const fn write_unstable(addressing_mode: AddressingMode, input: TargetRegister) -> Definition {
    Definition { access: Access::WriteUnstable, ..write(addressing_mode, input) }
}

const UNDEFINED: Definition = control(Implied);

pub static INSTRUCTIONS: [Definition; 0x100] = [
    control(Implied),                                // 00 BRK
    read(INDIRECT_X, OR, A, A),                      // 01 ORA
    UNDEFINED,                                       // 02 KIL
    modify_and_read(INDIRECT_X, ASL, OR),            // 03 SLO
    nop(ZeroPage),                                   // 04 NOP
    read(ZeroPage, OR, A, A),                        // 05 ORA
    modify(ZeroPage, ASL),                           // 06 ASL
    modify_and_read(ZeroPage, ASL, OR),              // 07 SLO
    read(Implied, LOAD, SR, SR),                     // 08 PHP
    read(Immediate, OR, A, A),                       // 09 ORA
    read(Implied, ASL, A, A),                        // 0A ASL
    read(Immediate, ANC, A, A),                      // 0B ANC
    nop(Absolute),                                   // 0C NOP
    read(Absolute, OR, A, A),                        // 0D ORA
    modify(Absolute, ASL),                           // 0E ASL
    modify_and_read(Absolute, ASL, OR),              // 0F SLO

    control(Branch),                                 // 10 BPL
    read(INDIRECT_Y, OR, A, A),                      // 11 ORA
    UNDEFINED,                                       // 12 KIL
    modify_and_read(INDIRECT_Y, ASL, OR),            // 13 SLO
    nop(ZERO_PAGE_X),                                // 14 NOP
    read(ZERO_PAGE_X, OR, A, A),                     // 15 ORA
    modify(ZERO_PAGE_X, ASL),                        // 16 ASL
    modify_and_read(ZERO_PAGE_X, ASL, OR),           // 17 SLO
    control(Implied),                                // 18 CLC
    read(ABSOLUTE_Y, OR, A, A),                      // 19 ORA
    nop(Implied),                                    // 1A NOP
    modify_and_read(ABSOLUTE_Y, ASL, OR),            // 1B SLO
    nop(ABSOLUTE_X),                                 // 1C NOP
    read(ABSOLUTE_X, OR, A, A),                      // 1D ORA
    modify(ABSOLUTE_X, ASL),                         // 1E ASL
    modify_and_read(ABSOLUTE_X, ASL, OR),            // 1F SLO

    control(Absolute),                               // 20 JSR
    read(INDIRECT_X, AND, A, A),                     // 21 AND
    UNDEFINED,                                       // 22 KIL
    modify_and_read(INDIRECT_X, ROL, AND),           // 23 RLA
    read(ZeroPage, BIT, A, A),                       // 24 BIT
    read(ZeroPage, AND, A, A),                       // 25 AND
    modify(ZeroPage, ROL),                           // 26 ROL
    modify_and_read(ZeroPage, ROL, AND),             // 27 RLA
    read(Implied, LOAD, SR, SR),                     // 28 PLP
    read(Immediate, AND, A, A),                      // 29 AND
    read(Implied, ROL, A, A),                        // 2A ROL
    read(Immediate, ANC, A, A),                      // 2B ANC
    read(Absolute, BIT, A, A),                       // 2C BIT
    read(Absolute, AND, A, A),                       // 2D AND
    modify(Absolute, ROL),                           // 2E ROL
    modify_and_read(Absolute, ROL, AND),             // 2F RLA

    control(Branch),                                 // 30 BMI
    read(INDIRECT_Y, AND, A, A),                     // 31 AND
    UNDEFINED,                                       // 32 KIL
    modify_and_read(INDIRECT_Y, ROL, AND),           // 33 RLA
    nop(ZERO_PAGE_X),                                // 34 NOP
    read(ZERO_PAGE_X, AND, A, A),                    // 35 AND
    modify(ZERO_PAGE_X, ROL),                        // 36 ROL
    modify_and_read(ZERO_PAGE_X, ROL, AND),          // 37 RLA
    control(Implied),                                // 38 SEC
    read(ABSOLUTE_Y, AND, A, A),                     // 39 AND
    nop(Implied),                                    // 3A NOP
    modify_and_read(ABSOLUTE_Y, ROL, AND),           // 3B RLA
    nop(ABSOLUTE_X),                                 // 3C NOP
    read(ABSOLUTE_X, AND, A, A),                     // 3D AND
    modify(ABSOLUTE_X, ROL),                         // 3E ROL
    modify_and_read(ABSOLUTE_X, ROL, AND),           // 3F RLA

    control(Implied),                                // 40 RTI
    read(INDIRECT_X, EOR, A, A),                     // 41 EOR
    UNDEFINED,                                       // 42 KIL
    modify_and_read(INDIRECT_X, LSR, EOR),           // 43 SRE
    nop(ZeroPage),                                   // 44 NOP
    read(ZeroPage, EOR, A, A),                       // 45 EOR
    modify(ZeroPage, LSR),                           // 46 LSR
    modify_and_read(ZeroPage, LSR, EOR),             // 47 SRE
    read(Implied, LOAD, A, A),                       // 48 PHA
    read(Immediate, EOR, A, A),                      // 49 EOR
    read(Implied, LSR, A, A),                        // 4A LSR
    read(Immediate, ALR, A, A),                      // 4B ALR
    control(Absolute),                               // 4C JMP
    read(Absolute, EOR, A, A),                       // 4D EOR
    modify(Absolute, LSR),                           // 4E LSR
    modify_and_read(Absolute, LSR, EOR),             // 4F SRE

    control(Branch),                                 // 50 BVC
    read(INDIRECT_Y, EOR, A, A),                     // 51 EOR
    UNDEFINED,                                       // 52 KIL
    modify_and_read(INDIRECT_Y, LSR, EOR),           // 53 SRE
    nop(ZERO_PAGE_X),                                // 54 NOP
    read(ZERO_PAGE_X, EOR, A, A),                    // 55 EOR
    modify(ZERO_PAGE_X, LSR),                        // 56 LSR
    modify_and_read(ZERO_PAGE_X, LSR, EOR),          // 57 SRE
    control(Implied),                                // 58 CLI
    read(ABSOLUTE_Y, EOR, A, A),                     // 59 EOR
    nop(Implied),                                    // 5A NOP
    modify_and_read(ABSOLUTE_Y, LSR, EOR),           // 5B SRE
    nop(ABSOLUTE_X),                                 // 5C NOP
    read(ABSOLUTE_X, EOR, A, A),                     // 5D EOR
    modify(ABSOLUTE_X, LSR),                         // 5E LSR
    modify_and_read(ABSOLUTE_X, LSR, EOR),           // 5F SRE

    control(Implied),                                // 60 RTS
    read(INDIRECT_X, ADC, A, A),                     // 61 ADC
    UNDEFINED,                                       // 62 KIL
    modify_and_read(INDIRECT_X, ROR, ADC),           // 63 RRA
    nop(ZeroPage),                                   // 64 NOP
    read(ZeroPage, ADC, A, A),                       // 65 ADC
    modify(ZeroPage, ROR),                           // 66 ROR
    modify_and_read(ZeroPage, ROR, ADC),             // 67 RRA
    read(Implied, LOAD, A, A),                       // 68 PLA
    read(Immediate, ADC, A, A),                      // 69 ADC
    read(Implied, ROR, A, A),                        // 6A ROR
    read(Immediate, ARR, A, A),                      // 6B ARR
    control(Absolute),                               // 6C JMP
    read(Absolute, ADC, A, A),                       // 6D ADC
    modify(Absolute, ROR),                           // 6E ROR
    modify_and_read(Absolute, ROR, ADC),             // 6F RRA

    control(Branch),                                 // 70 BVS
    read(INDIRECT_Y, ADC, A, A),                     // 71 ADC
    UNDEFINED,                                       // 72 KIL
    modify_and_read(INDIRECT_Y, ROR, ADC),           // 73 RRA
    nop(ZERO_PAGE_X),                                // 74 NOP
    read(ZERO_PAGE_X, ADC, A, A),                    // 75 ADC
    modify(ZERO_PAGE_X, ROR),                        // 76 ROR
    modify_and_read(ZERO_PAGE_X, ROR, ADC),          // 77 RRA
    control(Implied),                                // 78 SEI
    read(ABSOLUTE_Y, ADC, A, A),                     // 79 ADC
    nop(Implied),                                    // 7A NOP
    modify_and_read(ABSOLUTE_Y, ROR, ADC),           // 7B RRA
    nop(ABSOLUTE_X),                                 // 7C NOP
    read(ABSOLUTE_X, ADC, A, A),                     // 7D ADC
    modify(ABSOLUTE_X, ROR),                         // 7E ROR
    modify_and_read(ABSOLUTE_X, ROR, ADC),           // 7F RRA

    nop(Immediate),                                  // 80 NOP
    write(INDIRECT_X, A),                            // 81 STA
    nop(Immediate),                                  // 82 NOP
    write(INDIRECT_X, AX),                           // 83 SAX
    write(ZeroPage, Y),                              // 84 STY
    write(ZeroPage, A),                              // 85 STA
    write(ZeroPage, X),                              // 86 STX
    write(ZeroPage, AX),                             // 87 SAX
    read(Implied, DEC, Y, Y),                        // 88 DEY
    nop(Immediate),                                  // 89 NOP
    read(Implied, LOAD, X, A),                       // 8A TXA
    read(Immediate, AND, X, A),                      // 8B XAA (unstable)
    write(Absolute, Y),                              // 8C STY
    write(Absolute, A),                              // 8D STA
    write(Absolute, X),                              // 8E STX
    write(Absolute, AX),                             // 8F SAX

    control(Branch),                                 // 90 BCC
    write(INDIRECT_Y, A),                            // 91 STA
    UNDEFINED,                                       // 92 KIL
    write_unstable(INDIRECT_Y, AX),                  // 93 SHA (unstable)
    write(ZERO_PAGE_X, Y),                           // 94 STY
    write(ZERO_PAGE_X, A),                           // 95 STA
    write(ZERO_PAGE_Y, X),                           // 96 STX
    write(ZERO_PAGE_Y, AX),                          // 97 SAX
    read(Implied, LOAD, Y, A),                       // 98 TYA
    write(ABSOLUTE_Y, A),                            // 99 STA
    read(Implied, LOAD, X, SP),                      // 9A TXS
    write_unstable(ABSOLUTE_Y, SP),                  // 9B TAS (unstable)
    write_unstable(ABSOLUTE_X, Y),                   // 9C SHY (unstable)
    write(ABSOLUTE_X, A),                            // 9D STA
    write_unstable(ABSOLUTE_Y, X),                   // 9E SHX (unstable)
    write_unstable(ABSOLUTE_Y, AX),                  // 9F SHA (unstable)

    load(Immediate, Y),                              // A0 LDY
    load(INDIRECT_X, A),                             // A1 LDA
    load(Immediate, X),                              // A2 LDX
    load(INDIRECT_X, AX),                            // A3 LAX
    load(ZeroPage, Y),                               // A4 LDY
    load(ZeroPage, A),                               // A5 LDA
    load(ZeroPage, X),                               // A6 LDX
    load(ZeroPage, AX),                              // A7 LAX
    read(Implied, LOAD, A, Y),                       // A8 TAY
    load(Immediate, A),                              // A9 LDA
    read(Implied, LOAD, A, X),                       // AA TAX
    load(Immediate, AX),                             // AB LAX (unstable)
    load(Absolute, Y),                               // AC LDY
    load(Absolute, A),                               // AD LDA
    load(Absolute, X),                               // AE LDX
    load(Absolute, AX),                              // AF LAX

    control(Branch),                                 // B0 BCS
    load(INDIRECT_Y, A),                             // B1 LDA
    UNDEFINED,                                       // B2 KIL
    load(INDIRECT_Y, AX),                            // B3 LAX
    load(ZERO_PAGE_X, Y),                            // B4 LDY
    load(ZERO_PAGE_X, A),                            // B5 LDA
    load(ZERO_PAGE_Y, X),                            // B6 LDX
    load(ZERO_PAGE_Y, AX),                           // B7 LAX
    control(Implied),                                // B8 CLV
    load(ABSOLUTE_Y, A),                             // B9 LDA
    read(Implied, LOAD, SP, X),                      // BA TSX
    read(ABSOLUTE_Y, AND, SP, AXSP),                 // BB LAS
    load(ABSOLUTE_X, Y),                             // BC LDY
    load(ABSOLUTE_X, A),                             // BD LDA
    load(ABSOLUTE_Y, X),                             // BE LDX
    load(ABSOLUTE_Y, AX),                            // BF LAX

    read(Immediate, CMP, Y, Y),                      // C0 CPY
    read(INDIRECT_X, CMP, A, A),                     // C1 CMP
    nop(Immediate),                                  // C2 NOP
    modify_and_read(INDIRECT_X, DEC, CMP),           // C3 DCP
    read(ZeroPage, CMP, Y, Y),                       // C4 CPY
    read(ZeroPage, CMP, A, A),                       // C5 CMP
    modify(ZeroPage, DEC),                           // C6 DEC
    modify_and_read(ZeroPage, DEC, CMP),             // C7 DCP
    read(Implied, INC, Y, Y),                        // C8 INY
    read(Immediate, CMP, A, A),                      // C9 CMP
    read(Implied, DEC, X, X),                        // CA DEX
    read(Immediate, SUB, AX, X),                     // CB AXS
    read(Absolute, CMP, Y, Y),                       // CC CPY
    read(Absolute, CMP, A, A),                       // CD CMP
    modify(Absolute, DEC),                           // CE DEC
    modify_and_read(Absolute, DEC, CMP),             // CF DCP

    control(Branch),                                 // D0 BNE
    read(INDIRECT_Y, CMP, A, A),                     // D1 CMP
    UNDEFINED,                                       // D2 KIL
    modify_and_read(INDIRECT_Y, DEC, CMP),           // D3 DCP
    nop(ZERO_PAGE_X),                                // D4 NOP
    read(ZERO_PAGE_X, CMP, A, A),                    // D5 CMP
    modify(ZERO_PAGE_X, DEC),                        // D6 DEC
    modify_and_read(ZERO_PAGE_X, DEC, CMP),          // D7 DCP
    control(Implied),                                // D8 CLD
    read(ABSOLUTE_Y, CMP, A, A),                     // D9 CMP
    nop(Implied),                                    // DA NOP
    modify_and_read(ABSOLUTE_Y, DEC, CMP),           // DB DCP
    nop(ABSOLUTE_X),                                 // DC NOP
    read(ABSOLUTE_X, CMP, A, A),                     // DD CMP
    modify(ABSOLUTE_X, DEC),                         // DE DEC
    modify_and_read(ABSOLUTE_X, DEC, CMP),           // DF DCP

    read(Immediate, CMP, X, X),                      // E0 CPX
    read(INDIRECT_X, SBC, A, A),                     // E1 SBC
    nop(Immediate),                                  // E2 NOP
    modify_and_read(INDIRECT_X, INC, SBC),           // E3 ISC
    read(ZeroPage, CMP, X, X),                       // E4 CPX
    read(ZeroPage, SBC, A, A),                       // E5 SBC
    modify(ZeroPage, INC),                           // E6 INC
    modify_and_read(ZeroPage, INC, SBC),             // E7 ISC
    read(Implied, INC, X, X),                        // E8 INX
    read(Immediate, SBC, A, A),                      // E9 SBC
    nop(Implied),                                    // EA NOP
    read(Immediate, SBC, A, A),                      // EB SBC
    read(Absolute, CMP, X, X),                       // EC CPX
    read(Absolute, SBC, A, A),                       // ED SBC
    modify(Absolute, INC),                           // EE INC
    modify_and_read(Absolute, INC, SBC),             // EF ISC

    control(Branch),                                 // F0 BEQ
    read(INDIRECT_Y, SBC, A, A),                     // F1 SBC
    UNDEFINED,                                       // F2 KIL
    modify_and_read(INDIRECT_Y, INC, SBC),           // F3 ISC
    nop(ZERO_PAGE_X),                                // F4 NOP
    read(ZERO_PAGE_X, SBC, A, A),                    // F5 SBC
    modify(ZERO_PAGE_X, INC),                        // F6 INC
    modify_and_read(ZERO_PAGE_X, INC, SBC),          // F7 ISC
    control(Implied),                                // F8 SED
    read(ABSOLUTE_Y, SBC, A, A),                     // F9 SBC
    nop(Implied),                                    // FA NOP
    modify_and_read(ABSOLUTE_Y, INC, SBC),           // FB ISC
    nop(ABSOLUTE_X),                                 // FC NOP
    read(ABSOLUTE_X, SBC, A, A),                     // FD SBC
    modify(ABSOLUTE_X, INC),                         // FE INC
    modify_and_read(ABSOLUTE_X, INC, SBC),           // FF ISC
];
