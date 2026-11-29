// Pascal tabanlı i4004 işlemci emülatörü
//
// İşlemci çekirdeği Free Pascal ile yazılmıştır (pascal/i4004.pas) ve paylaşımlı
// kütüphane olarak derlenir. Bu program çekirdeğin üzerine assembler, disassembler,
// komut satırı ve hata ayıklayıcı ekler.

mod asm;
mod calc;
mod cpu;
mod debugger;
mod disasm;

use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use calc::Calc;
use cpu::{CYCLE_SECONDS, Cpu, Port, PortWrite, ROM_SIZE};

const USAGE: &str = "\
i4004pas — Pascal çekirdekli Intel 4004 emülatörü

Kullanım:
  i4004pas run <dosya> [--max N] [--trace] [--test 0|1]   programı çalıştır
  i4004pas debug <dosya>                                  etkileşimli hata ayıklayıcı
  i4004pas asm <kaynak.asm> [-o çıktı.bin|çıktı.inc]      ROM görüntüsü üret
  i4004pas disasm <dosya>                                 komut dökümü
  i4004pas calc [tuşlar]                                  4004 üzerinde hesap makinesi

<dosya> .asm uzantılıysa önce derlenir, değilse ham ROM görüntüsü olarak yüklenir.
Program kendine atlayan bir JUN komutuna (ör. `DUR: JUN DUR`) ulaşınca durur.
asm, çıktı uzantısı .inc ise ROM'u Pascal sabit dizisi olarak yazar.
calc tuşları: 0-9 . + - * / =   c: sil   n: +/-   <: geri al   (ör. i4004pas calc \"12.5*4=\")
";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run_cli(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("hata: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run_cli(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first() else {
        print!("{USAGE}");
        return Ok(());
    };
    let rest = &args[1..];
    match command.as_str() {
        "run" => cmd_run(rest),
        "debug" => cmd_debug(rest),
        "asm" => cmd_asm(rest),
        "disasm" => cmd_disasm(rest),
        "calc" => cmd_calc(rest),
        "help" | "-h" | "--help" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(format!("bilinmeyen komut: '{other}' (yardım için: i4004pas help)")),
    }
}

fn cmd_run(args: &[String]) -> Result<(), String> {
    let mut file = None;
    let mut max: u64 = 1_000_000;
    let mut trace = false;
    let mut test = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--trace" => trace = true,
            "--max" => {
                let value = iter.next().ok_or("--max bir sayı bekler")?;
                max = value.parse().map_err(|_| format!("geçersiz --max değeri: '{value}'"))?;
            }
            "--test" => {
                test = match iter.next().map(String::as_str) {
                    Some("0") => false,
                    Some("1") => true,
                    _ => return Err("--test 0 veya 1 bekler".into()),
                };
            }
            _ if file.is_none() && !arg.starts_with('-') => file = Some(arg),
            _ => return Err(format!("beklenmeyen argüman: '{arg}'")),
        }
    }
    let rom = load_program(file.ok_or("çalıştırılacak dosya belirtilmedi")?)?;

    let mut cpu = Cpu::new();
    cpu.load_rom(&rom);
    cpu.set_test(test);

    let executed = if trace {
        let mut count = 0;
        while count < max {
            println!("{}", format_instr(&rom, cpu.state().pc()));
            cpu.step();
            count += 1;
            print_port_writes(&mut cpu);
            let state = cpu.state();
            println!("        ACC={:X} CY={} R={}", state.acc, state.carry, hex_digits(&state.reg));
            if state.halted != 0 {
                break;
            }
        }
        count
    } else {
        let count = cpu.run(max);
        print_port_writes(&mut cpu);
        count
    };

    println!();
    if cpu.state().halted != 0 {
        println!("İşlemci durdu: {executed} komut yürütüldü.");
    } else {
        println!("Komut sınırına ulaşıldı ({executed}); program durmadı.");
    }
    print_state(&cpu);
    print_memory(&cpu);
    Ok(())
}

fn cmd_debug(args: &[String]) -> Result<(), String> {
    let [file] = args else { return Err("kullanım: i4004pas debug <dosya>".into()) };
    debugger::run(&load_program(file)?)
}

fn cmd_asm(args: &[String]) -> Result<(), String> {
    let (source, output) = match args {
        [source] => (source, Path::new(source).with_extension("bin")),
        [source, flag, output] if flag == "-o" => (source, output.into()),
        _ => return Err("kullanım: i4004pas asm <kaynak.asm> [-o çıktı.bin|çıktı.inc]".into()),
    };
    let rom = assemble_file(source)?;
    // .inc: Pascal'a gömülecek sabit dizi; sabitin adı dosya adından gelir.
    let data = match output.file_stem().and_then(|stem| stem.to_str()) {
        Some(stem) if output.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("inc")) => {
            asm::pascal_include(&rom, &stem.to_uppercase()).into_bytes()
        }
        _ => rom.clone(),
    };
    fs::write(&output, data).map_err(|e| format!("{} yazılamadı: {e}", output.display()))?;
    println!("{}: {} bayt", output.display(), rom.len());
    Ok(())
}

fn cmd_disasm(args: &[String]) -> Result<(), String> {
    let [file] = args else { return Err("kullanım: i4004pas disasm <dosya>".into()) };
    let rom = load_program(file)?;
    let mut addr = 0;
    while addr < rom.len() {
        println!("{}", format_instr(&rom, addr as u16));
        addr += disasm::disasm(&rom, addr).1;
    }
    Ok(())
}

/// Tuşları 4004 üzerinde çalışan hesap makinesine (programs/hesap.asm) gönderir.
/// Argüman verilmezse satır satır standart girdiden okur.
fn cmd_calc(args: &[String]) -> Result<(), String> {
    let mut calc = Calc::new();
    if !args.is_empty() {
        return calc_line(&mut calc, &args.concat());
    }
    println!("i4004 hesap makinesi — tuşlar: 0-9 . + - * / =   c: sil   n: +/-   <: geri al   q: çık");
    let stdin = io::stdin();
    loop {
        print!("[{}] > ", calc.display());
        io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Ok(());
        }
        if line.trim().eq_ignore_ascii_case("q") {
            return Ok(());
        }
        if let Err(msg) = calc_line(&mut calc, &line) {
            println!("{msg}");
        }
    }
}

fn calc_line(calc: &mut Calc, keys: &str) -> Result<(), String> {
    let mut cycles = 0;
    for ch in keys.chars().filter(|c| !c.is_whitespace()) {
        let key = calc::key_code(ch).ok_or_else(|| format!("bilinmeyen tuş: '{ch}'"))?;
        calc.press(key)?;
        cycles += calc.last_cycles();
    }
    println!(
        "{}    ({cycles} çevrim, 740 kHz'de {:.1} ms)",
        calc.display(),
        cycles as f64 * CYCLE_SECONDS * 1000.0
    );
    Ok(())
}

fn assemble_file(path: &str) -> Result<Vec<u8>, String> {
    let source = fs::read_to_string(path).map_err(|e| format!("{path} okunamadı: {e}"))?;
    asm::assemble(&source).map_err(|e| format!("{path}: {e}"))
}

/// `.asm` dosyalarını derler, diğerlerini ham ROM görüntüsü olarak okur.
fn load_program(path: &str) -> Result<Vec<u8>, String> {
    let is_asm = Path::new(path).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("asm"));
    if is_asm {
        return assemble_file(path);
    }
    let rom = fs::read(path).map_err(|e| format!("{path} okunamadı: {e}"))?;
    if rom.len() > ROM_SIZE {
        return Err(format!("{path}: {} bayt, ROM en fazla {ROM_SIZE} bayt olabilir", rom.len()));
    }
    Ok(rom)
}

/// "adres  baytlar  komut" biçiminde tek satır.
fn format_instr(rom: &[u8], pc: u16) -> String {
    let (text, len) = disasm::disasm(rom, pc as usize);

    let bytes: String = (0..len)
        .map(|i| format!("{:02X}", rom.get(pc as usize + i).copied().unwrap_or(0)))
        .collect();
    format!("{pc:03X}  {bytes:<4}  {text}")

} 


fn hex_digits(nibbles: &[u8]) -> String {
    nibbles.iter().map(|n| format!("{n:X}")).collect()
}

fn print_port_writes(cpu: &mut Cpu) {
    for PortWrite { port, value } in cpu.take_port_writes() {
        match port {
            Port::Rom(chip) => println!("  ROM {chip} portu <- {value:X} ({value})"),
            Port::Ram { bank, chip } => {
                println!("  RAM banka {bank} yonga {chip} portu <- {value:X} ({value})")
            }
        }
    }
}

fn print_state(cpu: &Cpu) {
    let s = cpu.state();
    let [r1, r2, r3] = s.return_stack();
    println!(
        "PC={:03X}  ACC={:X}  CY={}  TEST={}  SRC={:02X}  BANKA={}",
        s.pc(),
        s.acc,
        s.carry,
        s.test,
        s.src,
        s.bank
    );
    println!("R0..R15: {}", hex_digits(&s.reg));
    println!("Yığın:   {r1:03X} {r2:03X} {r3:03X}");
    println!(
        "Çevrim:  {} (740 kHz'de {:.3} ms)",
        s.cycles,
        s.cycles as f64 * CYCLE_SECONDS * 1000.0
    );
}

/// Sıfır olmayan RAM yazmaçlarını ve portları listeler.
fn print_memory(cpu: &Cpu) {
    for bank in 0..cpu::RAM_BANKS {
        for chip in 0..cpu::RAM_CHIPS {
            for reg in 0..cpu::RAM_REGS {
                let main: Vec<u8> =
                    (0..cpu::RAM_CHARS).map(|ch| cpu.ram_char(bank, chip, reg, ch)).collect();
                let status: Vec<u8> =
                    (0..cpu::RAM_STATUS).map(|i| cpu.ram_status(bank, chip, reg, i)).collect();
                if main.iter().chain(&status).any(|&n| n != 0) {
                    println!(
                        "RAM banka {bank} yonga {chip} yazmaç {reg}: {}  durum: {}",
                        hex_digits(&main),
                        hex_digits(&status)
                    );
                }
            }
            let port = cpu.ram_port(bank, chip);
            if port != 0 {
                println!("RAM banka {bank} yonga {chip} portu: {port:X}");
            }
        }
    }
    for chip in 0..16 {
        let port = cpu.rom_port(chip);
        if port != 0 {
            println!("ROM {chip} portu: {port:X}");
        }
    }
}
