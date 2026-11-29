//! Etkileşimli hata ayıklayıcı.

use std::collections::BTreeSet;
use std::io::{self, Write};

use crate::asm::parse_number;
use crate::cpu::Cpu;
use crate::{format_instr, print_memory, print_port_writes, print_state};

const HELP: &str = "\
  s [n]          n komut yürüt (varsayılan 1)
  c              kesme noktasına veya işlemci durana kadar çalıştır
  b [adres]      kesme noktası ekle/kaldır; adres verilmezse listele
  r              yazmaçları göster
  m              RAM ve portları göster
  d [adres] [n]  n komutu çöz (varsayılan: PC'den 8 komut)
  t <0|1>        TEST pinini ayarla
  i <rom> <n>    ROM giriş portuna (RDR) değer ver
  x              işlemciyi sıfırla
  q              çık
";

/// `c` komutunun sonsuz döngüde takılmaması için üst sınır.
const CONTINUE_LIMIT: u64 = 10_000_000;

pub fn run(rom: &[u8]) -> Result<(), String> {
    let mut cpu = Cpu::new();
    cpu.load_rom(rom);
    let mut breakpoints: BTreeSet<u16> = BTreeSet::new();

    println!("i4004 hata ayıklayıcı — komutlar için 'h'");
    println!("{}", format_instr(rom, cpu.state().pc()));
    loop {
        print!("(i4004) ");
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut input = String::new();
        if io::stdin().read_line(&mut input).map_err(|e| e.to_string())? == 0 {
            return Ok(());
        }
        let parts: Vec<&str> = input.split_whitespace().collect();
        let Some(&command) = parts.first() else { continue };
        if command == "q" {
            return Ok(());
        }
        if let Err(msg) = execute(command, &parts[1..], &mut cpu, rom, &mut breakpoints) {
            println!("hata: {msg}");
        }
    }
}

fn execute(
    command: &str,
    args: &[&str],
    cpu: &mut Cpu,
    rom: &[u8],
    breakpoints: &mut BTreeSet<u16>,
) -> Result<(), String> {
    match command {
        "s" => {
            let count = number(args, 0)?.unwrap_or(1);
            for _ in 0..count {
                println!("{}", format_instr(rom, cpu.state().pc()));
                cpu.step();
                print_port_writes(cpu);
            }
            print_state(cpu);
        }
        "c" => {
            let mut reason = "komut sınırına ulaşıldı";
            for _ in 0..CONTINUE_LIMIT {
                cpu.step();
                print_port_writes(cpu);
                let state = cpu.state();
                if state.halted != 0 {
                    reason = "işlemci durdu";
                    break;
                }
                if breakpoints.contains(&state.pc()) {
                    reason = "kesme noktası";
                    break;
                }
            }
            println!("{reason}");
            print_state(cpu);
            println!("{}", format_instr(rom, cpu.state().pc()));
        }
        "b" => match number(args, 0)? {
            Some(addr) => {
                let addr = (addr & 0xFFF) as u16;
                if breakpoints.remove(&addr) {
                    println!("kesme noktası kaldırıldı: {addr:03X}");
                } else {
                    breakpoints.insert(addr);
                    println!("kesme noktası eklendi: {addr:03X}");
                }
            }
            None => {
                let list: Vec<String> = breakpoints.iter().map(|a| format!("{a:03X}")).collect();
                println!("kesme noktaları: {}", list.join(" "));
            }
        },
        "r" => print_state(cpu),
        "m" => print_memory(cpu),
        "d" => {
            let mut addr = number(args, 0)?.unwrap_or(cpu.state().pc() as i64) as usize & 0xFFF;
            for _ in 0..number(args, 1)?.unwrap_or(8) {
                println!("{}", format_instr(rom, addr as u16));
                addr = (addr + crate::disasm::disasm(rom, addr).1) & 0xFFF;
            }
        }
        "t" => match args {
            ["0"] => cpu.set_test(false),
            ["1"] => cpu.set_test(true),
            _ => return Err("kullanım: t <0|1>".into()),
        },
        "i" => {
            let (Some(chip), Some(value)) = (number(args, 0)?, number(args, 1)?) else {
                return Err("kullanım: i <rom> <değer>".into());
            };
            if !(0..16).contains(&chip) || !(0..16).contains(&value) {
                return Err("rom ve değer 0..15 aralığında olmalı".into());
            }
            cpu.set_rom_input(chip as u32, value as u8);
        }
        "x" => {
            cpu.reset();
            cpu.take_port_writes();
            println!("{}", format_instr(rom, 0));
        }
        "h" | "?" => print!("{HELP}"),
        _ => return Err(format!("bilinmeyen komut: '{command}' (yardım için 'h')")),
    }
    Ok(())
}

fn number(args: &[&str], index: usize) -> Result<Option<i64>, String> {
    match args.get(index) {
        None => Ok(None),
        Some(text) => parse_number(text).map(Some).ok_or(format!("geçersiz sayı: '{text}'")),
    }
}
