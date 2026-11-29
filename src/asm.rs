//! i4004 için iki geçişli assembler.
//!
//! Sözdizimi:
//!   ETIKET: KOMUT işlenen, işlenen   ; yorum
//!   AD = ifade        sabit tanımı
//!   * = ifade         (veya ORG ifade) adres sayacını ayarlar
//!   DB ifade, ...     ham bayt
//! Sayılar: 10, 0x1F, $1F, 0b1010, %1010. Yazmaçlar R0..R15, çiftler P0..P7 (veya 0P..7P).
//! JCN koşulu: N (tersle), Z (ACC=0), C (elde=1), T (TEST=0) harfleri veya 0..15.

use std::collections::HashMap;
use std::fmt;

pub const ROM_SIZE: usize = 4096;

#[derive(Debug)]
pub struct AsmError {
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for AsmError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "satır {}: {}", self.line, self.msg)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Operands {
    None,
    Reg,
    Pair,
    Imm4,
    PairImm8,
    CondAddr8,
    RegAddr8,
    Addr12,
}

impl Operands {
    fn count(self) -> usize {
        match self {
            Operands::None => 0,
            Operands::Reg | Operands::Pair | Operands::Imm4 | Operands::Addr12 => 1,
            Operands::PairImm8 | Operands::CondAddr8 | Operands::RegAddr8 => 2,
        }
    }
}

pub const MNEMONICS: &[(&str, u8, Operands)] = &[
    ("NOP", 0x00, Operands::None),
    ("JCN", 0x10, Operands::CondAddr8),
    ("FIM", 0x20, Operands::PairImm8),
    ("SRC", 0x21, Operands::Pair),
    ("FIN", 0x30, Operands::Pair),
    ("JIN", 0x31, Operands::Pair),
    ("JUN", 0x40, Operands::Addr12),
    ("JMS", 0x50, Operands::Addr12),
    ("INC", 0x60, Operands::Reg),
    ("ISZ", 0x70, Operands::RegAddr8),
    ("ADD", 0x80, Operands::Reg),
    ("SUB", 0x90, Operands::Reg),
    ("LD", 0xA0, Operands::Reg),
    ("XCH", 0xB0, Operands::Reg),
    ("BBL", 0xC0, Operands::Imm4),
    ("LDM", 0xD0, Operands::Imm4),
    ("WRM", 0xE0, Operands::None),
    ("WMP", 0xE1, Operands::None),
    ("WRR", 0xE2, Operands::None),
    ("WPM", 0xE3, Operands::None),
    ("WR0", 0xE4, Operands::None),
    ("WR1", 0xE5, Operands::None),
    ("WR2", 0xE6, Operands::None),
    ("WR3", 0xE7, Operands::None),
    ("SBM", 0xE8, Operands::None),
    ("RDM", 0xE9, Operands::None),
    ("RDR", 0xEA, Operands::None),
    ("ADM", 0xEB, Operands::None),
    ("RD0", 0xEC, Operands::None),
    ("RD1", 0xED, Operands::None),
    ("RD2", 0xEE, Operands::None),
    ("RD3", 0xEF, Operands::None),
    ("CLB", 0xF0, Operands::None),
    ("CLC", 0xF1, Operands::None),
    ("IAC", 0xF2, Operands::None),
    ("CMC", 0xF3, Operands::None),
    ("CMA", 0xF4, Operands::None),
    ("RAL", 0xF5, Operands::None),
    ("RAR", 0xF6, Operands::None),
    ("TCC", 0xF7, Operands::None),
    ("DAC", 0xF8, Operands::None),
    ("TCS", 0xF9, Operands::None),
    ("STC", 0xFA, Operands::None),
    ("DAA", 0xFB, Operands::None),
    ("KBP", 0xFC, Operands::None),
    ("DCL", 0xFD, Operands::None),
];

/// Kaynağı derler; ROM görüntüsünü (adres 0'dan son yazılan bayta kadar) döndürür.
pub fn assemble(src: &str) -> Result<Vec<u8>, AsmError> {
    let mut symbols: HashMap<String, i64> = HashMap::new();
    for r in 0..16 {
        symbols.insert(format!("R{r}"), r);
    }
    for p in 0..8 {
        symbols.insert(format!("P{p}"), p);
    }
    // 1. geçiş etiket adreslerini toplar, 2. geçiş kodu üretir.
    pass(src, &mut symbols, false)?;
    pass(src, &mut symbols, true)
}

struct Output {
    rom: Vec<u8>,
    written: Vec<bool>,
    pc: usize,
    end: usize,
}

impl Output {
    fn emit(&mut self, byte: u8) -> Result<(), String> {
        if self.pc >= ROM_SIZE {
            return Err(format!("program {ROM_SIZE} baytlık ROM'a sığmıyor"));
        }
        if std::mem::replace(&mut self.written[self.pc], true) {
            return Err(format!("0x{:03X} adresine ikinci kez kod yazılıyor", self.pc));
        }
        self.rom[self.pc] = byte;
        self.pc += 1;
        self.end = self.end.max(self.pc);
        Ok(())
    }

    fn set_pc(&mut self, value: i64) -> Result<(), String> {
        if !(0..ROM_SIZE as i64).contains(&value) {
            return Err(format!("adres aralık dışı: {value}"));
        }
        self.pc = value as usize;
        Ok(())
    }
}

fn pass(src: &str, symbols: &mut HashMap<String, i64>, last: bool) -> Result<Vec<u8>, AsmError> {
    let mut out = Output { rom: vec![0; ROM_SIZE], written: vec![false; ROM_SIZE], pc: 0, end: 0 };
    for (index, raw) in src.lines().enumerate() {
        line(raw, symbols, &mut out, last).map_err(|msg| AsmError { line: index + 1, msg })?;
    }
    out.rom.truncate(out.end);
    Ok(out.rom)
}

fn line(
    raw: &str,
    symbols: &mut HashMap<String, i64>,
    out: &mut Output,
    last: bool,
) -> Result<(), String> {
    let mut text = raw.split(';').next().unwrap_or("").trim();

    if let Some((label, rest)) = text.split_once(':') {
        if !last {
            define(symbols, label.trim(), out.pc as i64)?;
        }
        text = rest.trim();
    }
    if text.is_empty() {
        return Ok(());
    }

    if let Some((name, expr)) = text.split_once('=') {
        let value = eval(expr, symbols)?;
        let name = name.trim();
        if name == "*" {
            out.set_pc(value)?;
        } else if !last {
            define(symbols, name, value)?;
        }
        return Ok(());
    }

    let (mnemonic, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let mnemonic = mnemonic.to_uppercase();
    let ops: Vec<&str> =
        rest.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).collect();

    match mnemonic.as_str() {
        "ORG" | ".ORG" => {
            let [expr] = ops[..] else { return Err("ORG tek adres bekler".into()) };
            return out.set_pc(eval(expr, symbols)?);
        }
        "DB" | ".BYTE" => {
            if ops.is_empty() {
                return Err("DB en az bir değer bekler".into());
            }
            for op in ops {
                let value = if last { ranged(eval(op, symbols)?, 0xFF, "bayt")? } else { 0 };
                out.emit(value)?;
            }
            return Ok(());
        }
        _ => {}
    }

    let &(_, opcode, kind) = MNEMONICS
        .iter()
        .find(|(name, ..)| *name == mnemonic)
        .ok_or_else(|| format!("bilinmeyen komut: '{mnemonic}'"))?;
    if ops.len() != kind.count() {
        return Err(format!("{mnemonic} {} işlenen bekler, {} verildi", kind.count(), ops.len()));
    }

    // 1. geçişte yalnızca komut boyutları önemlidir; işlenenler değerlendirilmez.
    if !last {
        let size = match kind {
            Operands::PairImm8 | Operands::CondAddr8 | Operands::RegAddr8 | Operands::Addr12 => 2,
            _ => 1,
        };
        for _ in 0..size {
            out.emit(0)?;
        }
        return Ok(());
    }

    let start = out.pc;
    match kind {
        Operands::None => out.emit(opcode)?,
        Operands::Reg => out.emit(opcode | ranged(eval(ops[0], symbols)?, 15, "yazmaç")?)?,
        Operands::Pair => out.emit(opcode | pair(ops[0], symbols)? << 1)?,
        Operands::Imm4 => out.emit(opcode | ranged(eval(ops[0], symbols)?, 15, "4 bit değer")?)?,
        Operands::PairImm8 => {
            out.emit(opcode | pair(ops[0], symbols)? << 1)?;
            out.emit(ranged(eval(ops[1], symbols)?, 0xFF, "8 bit değer")?)?;
        }
        Operands::CondAddr8 => {
            let cond = match condition(ops[0]) {
                Some(cond) => cond,
                None => ranged(eval(ops[0], symbols)?, 15, "koşul")?,
            };
            out.emit(opcode | cond)?;
            out.emit(same_page(eval(ops[1], symbols)?, start)?)?;
        }
        Operands::RegAddr8 => {
            out.emit(opcode | ranged(eval(ops[0], symbols)?, 15, "yazmaç")?)?;
            out.emit(same_page(eval(ops[1], symbols)?, start)?)?;
        }
        Operands::Addr12 => {
            let addr = eval(ops[0], symbols)?;
            if !(0..ROM_SIZE as i64).contains(&addr) {
                return Err(format!("adres aralık dışı: {addr}"));
            }
            out.emit(opcode | (addr >> 8) as u8)?;
            out.emit(addr as u8)?;
        }
    }
    Ok(())
}

fn define(symbols: &mut HashMap<String, i64>, name: &str, value: i64) -> Result<(), String> {
    let valid = name.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    if !valid {
        return Err(format!("geçersiz ad: '{name}'"));
    }
    if symbols.insert(name.to_uppercase(), value).is_some() {
        return Err(format!("'{name}' zaten tanımlı"));
    }
    Ok(())
}

fn ranged(value: i64, max: i64, what: &str) -> Result<u8, String> {
    if (0..=max).contains(&value) {
        Ok(value as u8)
    } else {
        Err(format!("{what} 0..{max} aralığında olmalı: {value}"))
    }
}

fn pair(op: &str, symbols: &HashMap<String, i64>) -> Result<u8, String> {
    // R2 gibi bir yazmaç adı sessizce yanlış çifte dönüşmesin.
    let upper = op.to_uppercase();
    if upper.strip_prefix('R').is_some_and(|n| n.parse::<u8>().is_ok()) {
        return Err(format!("yazmaç çifti bekleniyor (P0..P7): '{op}'"));
    }
    ranged(eval(op, symbols)?, 7, "yazmaç çifti")
}

/// JCN/ISZ hedefi, komutu izleyen baytla aynı ROM sayfasında olmalıdır.
fn same_page(target: i64, instr_addr: usize) -> Result<u8, String> {
    let page = ((instr_addr + 2) & 0xFFF) >> 8;
    if target >> 8 != page as i64 {
        return Err(format!(
            "atlama hedefi 0x{target:03X} farklı sayfada (komut sayfası {page}); JUN kullanın"
        ));
    }
    Ok(target as u8)
}

fn condition(op: &str) -> Option<u8> {
    let mut cond = 0;
    for c in op.chars() {
        cond |= match c.to_ascii_uppercase() {
            'N' => 8,
            'Z' => 4,
            'C' => 2,
            'T' => 1,
            _ => return None,
        };
    }
    Some(cond)
}

/// `+` ve `-` ile birleştirilmiş sayı ve sembollerden oluşan ifadeyi hesaplar.
fn eval(expr: &str, symbols: &HashMap<String, i64>) -> Result<i64, String> {
    let mut total = 0;
    let mut sign = 1;
    let mut term = String::new();
    for c in expr.chars().filter(|c| !c.is_whitespace()) {
        if c == '+' || c == '-' {
            if term.is_empty() {
                if c == '-' {
                    sign = -sign;
                }
            } else {
                total += sign * term_value(&term, symbols)?;
                term.clear();
                sign = if c == '-' { -1 } else { 1 };
            }
        } else {
            term.push(c);
        }
    }
    if term.is_empty() {
        return Err(format!("eksik ifade: '{}'", expr.trim()));
    }
    Ok(total + sign * term_value(&term, symbols)?)
}

fn term_value(term: &str, symbols: &HashMap<String, i64>) -> Result<i64, String> {
    if let Some(value) = parse_number(term) {
        return Ok(value);
    }
    let upper = term.to_uppercase();
    // Intel yazımı: 0P..7P
    if let [digit @ b'0'..=b'7', b'P'] = upper.as_bytes() {
        return Ok((digit - b'0') as i64);
    }
    symbols.get(&upper).copied().ok_or_else(|| format!("tanımsız sembol: '{term}'"))
}

/// ROM görüntüsünü Pascal çekirdeğine gömülecek sabit dizi olarak yazar.
pub fn pascal_include(rom: &[u8], const_name: &str) -> String {
    let mut text = format!("const
  {const_name}: array[0..{}] of Byte = (", rom.len() - 1);
    for (i, byte) in rom.iter().enumerate() {
        text.push_str(if i % 16 == 0 { "
    " } else { " " });
        text.push_str(&format!("${byte:02X}"));
        if i + 1 < rom.len() {
            text.push(',');
        }
    }
    text.push_str("
  );
");
    text
}

pub fn parse_number(text: &str) -> Option<i64> {
    let lower = text.to_ascii_lowercase();
    let (digits, radix) = if let Some(hex) = lower.strip_prefix("0x").or(lower.strip_prefix('$')) {
        (hex, 16)
    } else if let Some(bin) = lower.strip_prefix("0b").or(lower.strip_prefix('%')) {
        (bin, 2)
    } else {
        (lower.as_str(), 10)
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    i64::from_str_radix(digits, radix).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disasm::disasm;

    #[test]
    fn encodes_instructions() {
        let rom = assemble(
            "       FIM P1, 0xA5
                    SRC 2P
                    JCN NZ, SON
                    ISZ R15, SON
                    JMS 0x234
                    LDM %1010
                    XCH R7
             SON:   JUN SON",
        )
        .unwrap();
        assert_eq!(
            rom,
            [0x22, 0xA5, 0x25, 0x1C, 0x0B, 0x7F, 0x0B, 0x52, 0x34, 0xDA, 0xB7, 0x40, 0x0B]
        );
    }

    #[test]
    fn constants_expressions_and_data() {
        let rom = assemble(
            "SAYAC = R4
             TABLO = 0x20
                    INC SAYAC
                    FIM P0, TABLO+1
                    ORG TABLO
                    DB 1, $FF, TABLO-2",
        )
        .unwrap();
        assert_eq!(rom.len(), 0x23);
        assert_eq!(rom[..3], [0x64, 0x20, 0x21]);
        assert_eq!(rom[0x20..], [1, 0xFF, 0x1E]);
    }

    #[test]
    fn reports_errors_with_line_numbers() {
        let err = assemble("NOP\n JUN YOK").unwrap_err();
        assert_eq!(err.line, 2);
        assert!(err.msg.contains("tanımsız"));

        assert_eq!(assemble("A: NOP\nA: NOP").unwrap_err().line, 2);
        assert_eq!(assemble("LDM 16").unwrap_err().line, 1);
        assert_eq!(assemble("FIM R2, 0").unwrap_err().line, 1);
        assert_eq!(assemble("NOP 1").unwrap_err().line, 1);
        assert_eq!(assemble("XYZ").unwrap_err().line, 1);
        // Farklı sayfaya koşullu atlama yapılamaz
        assert_eq!(assemble("JCN Z, UZAK\n * = 0x200\nUZAK: NOP").unwrap_err().line, 1);
    }

    #[test]
    fn disassembly_reassembles_to_same_bytes() {
        for src in [include_str!("../programs/sayac.asm"), include_str!("../programs/bcd_topla.asm")]
        {
            let rom = assemble(src).unwrap();
            let mut listing = String::new();
            let mut addr = 0;
            while addr < rom.len() {
                let (text, len) = disasm(&rom, addr);
                listing.push_str(&text);
                listing.push('\n');
                addr += len;
            }
            assert_eq!(assemble(&listing).unwrap(), rom);
        }
    }
}
