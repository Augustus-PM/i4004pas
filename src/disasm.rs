//! i4004 disassembler.

use crate::asm::{MNEMONICS, Operands};

/// `addr` adresindeki komutu çözer; metni ve komut uzunluğunu (bayt) döndürür.
/// Çıktı assembler tarafından yeniden derlenebilir.
pub fn disasm(rom: &[u8], addr: usize) -> (String, usize) {
    let byte = |a: usize| rom.get(a).copied().unwrap_or(0);
    let op = byte(addr);
    let opa = op & 0xF;
    let next = byte(addr + 1);
    // Sayfa içi atlamalar komutu izleyen baytın sayfasına göredir.
    let in_page = ((addr + 2) & 0xF00) | next as usize;
    let long = (opa as usize) << 8 | next as usize;

    match op >> 4 {
        0x1 => (format!("JCN {}, 0x{in_page:03X}", condition_name(opa)), 2),
        0x2 if opa & 1 == 0 => (format!("FIM P{}, 0x{next:02X}", opa >> 1), 2),
        0x2 => (format!("SRC P{}", opa >> 1), 1),
        0x3 if opa & 1 == 0 => (format!("FIN P{}", opa >> 1), 1),
        0x3 => (format!("JIN P{}", opa >> 1), 1),
        0x4 => (format!("JUN 0x{long:03X}"), 2),
        0x5 => (format!("JMS 0x{long:03X}"), 2),
        0x6 => (format!("INC R{opa}"), 1),
        0x7 => (format!("ISZ R{opa}, 0x{in_page:03X}"), 2),
        0x8 => (format!("ADD R{opa}"), 1),
        0x9 => (format!("SUB R{opa}"), 1),
        0xA => (format!("LD R{opa}"), 1),
        0xB => (format!("XCH R{opa}"), 1),
        0xC => (format!("BBL {opa}"), 1),
        0xD => (format!("LDM {opa}"), 1),
        _ => {
            let implied = MNEMONICS
                .iter()
                .find(|&&(_, code, kind)| code == op && kind == Operands::None);
            match implied {
                Some((name, ..)) => (name.to_string(), 1),
                None => (format!("DB 0x{op:02X}"), 1),
            }
        }
    }
}

fn condition_name(cond: u8) -> String {
    if cond & 7 == 0 {
        return cond.to_string();
    }
    let mut name = String::new();
    for (bit, letter) in [(8, 'N'), (4, 'Z'), (2, 'C'), (1, 'T')] {
        if cond & bit != 0 {
            name.push(letter);
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_instructions() {
        let rom = [0x22, 0xA5, 0x25, 0x1C, 0x0A, 0x7F, 0x0A, 0x52, 0x34, 0xDA, 0xFB, 0xFE, 0x00];
        let mut addr = 0;
        let mut lines = Vec::new();
        while addr < rom.len() {
            let (text, len) = disasm(&rom, addr);
            lines.push(text);
            addr += len;
        }
        assert_eq!(
            lines,
            [
                "FIM P1, 0xA5",
                "SRC P2",
                "JCN NZ, 0x00A",
                "ISZ R15, 0x00A",
                "JMS 0x234",
                "LDM 10",
                "DAA",
                "DB 0xFE",
                "NOP"
            ]
        );
    }

    #[test]
    fn in_page_jump_at_page_end_targets_next_page() {
        let mut rom = vec![0; 0x100];
        rom[0xFE] = 0x14;
        rom[0xFF] = 0x10;
        assert_eq!(disasm(&rom, 0xFE).0, "JCN Z, 0x110");
    }
}
