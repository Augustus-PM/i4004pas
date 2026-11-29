//! Pascal ile yazılmış i4004 çekirdeğine (pascal/i4004.pas) FFI bağlantısı.

use std::ffi::c_void;

pub use crate::asm::ROM_SIZE;
pub const RAM_BANKS: u32 = 8;
pub const RAM_CHIPS: u32 = 4;
pub const RAM_REGS: u32 = 4;
pub const RAM_CHARS: u32 = 16;
pub const RAM_STATUS: u32 = 4;

/// Bir makine çevrimi 8 saat periyodudur; 740 kHz'de ≈ 10,81 µs.
pub const CYCLE_SECONDS: f64 = 8.0 / 740_000.0;

const PORT_ROM: i32 = 0;

/// Pascal tarafındaki `TCpuState` ile birebir aynı düzende.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CpuState {
    pub reg: [u8; 16],
    /// `stack[sp]` program sayacıdır.
    pub stack: [u16; 4],
    pub acc: u8,
    pub carry: u8,
    pub test: u8,
    pub sp: u8,
    pub bank: u8,
    pub src: u8,
    pub halted: u8,
    _pad: u8,
    pub cycles: u64,
}

impl CpuState {
    pub fn pc(&self) -> u16 {
        self.stack[self.sp as usize & 3]
    }

    /// Yığındaki dönüş adresleri, en son itilenden başlayarak.
    pub fn return_stack(&self) -> [u16; 3] {
        let sp = self.sp as usize;
        [self.stack[(sp + 3) & 3], self.stack[(sp + 2) & 3], self.stack[(sp + 1) & 3]]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// 4001 ROM yongasının portu (WRR).
    Rom(u8),
    /// 4002 RAM yongasının çıkış portu (WMP).
    Ram { bank: u8, chip: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortWrite {
    pub port: Port,
    pub value: u8,
}

type PortCallback = extern "C" fn(user: *mut c_void, kind: i32, port: i32, value: u8);

#[cfg_attr(windows, link(name = "i4004core", kind = "raw-dylib"))]
#[cfg_attr(not(windows), link(name = "i4004core"))]
unsafe extern "C" {
    fn i4004_state_size() -> u32;
    fn i4004_create() -> *mut c_void;
    fn i4004_destroy(cpu: *mut c_void);
    fn i4004_reset(cpu: *mut c_void);
    fn i4004_load_rom(cpu: *mut c_void, data: *const u8, len: u32, offset: u32) -> u32;
    fn i4004_step(cpu: *mut c_void) -> i32;
    fn i4004_run(cpu: *mut c_void, max_instr: u64) -> u64;
    fn i4004_get_state(cpu: *mut c_void, state: *mut CpuState);
    fn i4004_set_test(cpu: *mut c_void, level: u8);
    fn i4004_ram_char(cpu: *mut c_void, bank: u32, chip: u32, reg: u32, ch: u32) -> u8;
    fn i4004_ram_status(cpu: *mut c_void, bank: u32, chip: u32, reg: u32, index: u32) -> u8;
    fn i4004_ram_port(cpu: *mut c_void, bank: u32, chip: u32) -> u8;
    fn i4004_rom_port(cpu: *mut c_void, chip: u32) -> u8;
    fn i4004_set_rom_input(cpu: *mut c_void, chip: u32, value: u8);
    fn i4004_set_port_callback(cpu: *mut c_void, cb: Option<PortCallback>, user: *mut c_void);
}

extern "C" fn on_port_write(user: *mut c_void, kind: i32, port: i32, value: u8) {
    // SAFETY: `user`, Cpu::new içinde kaydedilen ve Cpu yaşadıkça geçerli olan günlüktür.
    let log = unsafe { &mut *user.cast::<Vec<PortWrite>>() };
    let port = if kind == PORT_ROM {
        Port::Rom(port as u8)
    } else {
        Port::Ram { bank: (port / RAM_CHIPS as i32) as u8, chip: (port % RAM_CHIPS as i32) as u8 }
    };
    log.push(PortWrite { port, value });
}

/// Pascal çekirdeğindeki bir i4004 örneğinin güvenli sarmalayıcısı.
pub struct Cpu {
    raw: *mut c_void,
    /// Çekirdeğin geri çağrısı da buraya yazdığı için ham işaretçi olarak tutulur.
    port_log: *mut Vec<PortWrite>,
}

impl Cpu {
    pub fn new() -> Self {
        let size = unsafe { i4004_state_size() } as usize;
        assert_eq!(size, size_of::<CpuState>(), "Pascal ve Rust CpuState düzenleri uyuşmuyor");
        let raw = unsafe { i4004_create() };
        assert!(!raw.is_null(), "i4004 çekirdeği oluşturulamadı");
        let port_log = Box::into_raw(Box::new(Vec::new()));
        unsafe { i4004_set_port_callback(raw, Some(on_port_write), port_log.cast()) };
        Cpu { raw, port_log }
    }

    /// ROM'un başına `data` yükler (en fazla 4096 bayt).
    pub fn load_rom(&mut self, data: &[u8]) -> usize {
        let len = data.len().min(ROM_SIZE) as u32;
        unsafe { i4004_load_rom(self.raw, data.as_ptr(), len, 0) as usize }
    }

    pub fn reset(&mut self) {
        unsafe { i4004_reset(self.raw) }
    }

    /// Tek komut yürütür; harcanan makine çevrimini döndürür.
    pub fn step(&mut self) -> u32 {
        unsafe { i4004_step(self.raw) as u32 }
    }

    /// İşlemci durana (kendine atlayan JUN) veya `max_instr` komut yürütülene kadar çalışır.
    pub fn run(&mut self, max_instr: u64) -> u64 {
        unsafe { i4004_run(self.raw, max_instr) }
    }

    pub fn state(&self) -> CpuState {
        let mut state = CpuState::default();
        unsafe { i4004_get_state(self.raw, &mut state) };
        state
    }

    pub fn set_test(&mut self, level: bool) {
        unsafe { i4004_set_test(self.raw, level as u8) }
    }

    pub fn ram_char(&self, bank: u32, chip: u32, reg: u32, ch: u32) -> u8 {
        unsafe { i4004_ram_char(self.raw, bank, chip, reg, ch) }
    }

    pub fn ram_status(&self, bank: u32, chip: u32, reg: u32, index: u32) -> u8 {
        unsafe { i4004_ram_status(self.raw, bank, chip, reg, index) }
    }

    pub fn ram_port(&self, bank: u32, chip: u32) -> u8 {
        unsafe { i4004_ram_port(self.raw, bank, chip) }
    }

    pub fn rom_port(&self, chip: u32) -> u8 {
        unsafe { i4004_rom_port(self.raw, chip) }
    }

    /// RDR ile okunacak ROM giriş portu değerini ayarlar.
    pub fn set_rom_input(&mut self, chip: u32, value: u8) {
        unsafe { i4004_set_rom_input(self.raw, chip, value) }
    }

    /// Son çağrıdan beri yapılan port yazmalarını (WRR/WMP) sırasıyla döndürür.
    pub fn take_port_writes(&mut self) -> Vec<PortWrite> {
        // SAFETY: çekirdek yalnızca step/run sırasında yazar; burada başka erişim yok.
        unsafe { std::mem::take(&mut *self.port_log) }
    }
}

impl Drop for Cpu {
    fn drop(&mut self) {
        unsafe {
            i4004_destroy(self.raw);
            drop(Box::from_raw(self.port_log));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asm::assemble;

    fn run(src: &str) -> Cpu {
        let rom = assemble(src).expect("assembler hatası");
        let mut cpu = Cpu::new();
        cpu.load_rom(&rom);
        cpu.run(100_000);
        assert_eq!(cpu.state().halted, 1, "program durmadı");
        cpu
    }

    fn rom_writes(cpu: &mut Cpu) -> Vec<u8> {
        cpu.take_port_writes().iter().map(|w| w.value).collect()
    }

    #[test]
    fn add_sets_carry() {
        let s = run("LDM 7\n XCH R0\n LDM 9\n ADD R0\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (0, 1));
    }

    #[test]
    fn sub_uses_carry_as_inverted_borrow() {
        let s = run("LDM 3\n XCH R0\n LDM 5\n SUB R0\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (2, 1));
        let s = run("LDM 5\n XCH R0\n LDM 3\n SUB R0\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (14, 0));
        // Elde = 1 iken ödünç alınır: 5 - 3 - 1
        let s = run("LDM 3\n XCH R0\n LDM 5\n STC\n SUB R0\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (1, 1));
    }

    #[test]
    fn daa_adjusts_bcd() {
        // 9 + 8 = 17 -> basamak 7, elde 1
        let s = run("LDM 9\n XCH R0\n LDM 8\n ADD R0\n DAA\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (7, 1));
        // 6 + 5 = 11 -> basamak 1, elde 1
        let s = run("LDM 6\n XCH R0\n LDM 5\n ADD R0\n DAA\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (1, 1));
        let s = run("LDM 4\n XCH R0\n LDM 5\n ADD R0\n DAA\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (9, 0));
    }

    #[test]
    fn accumulator_group() {
        let s = run("LDM 9\n STC\n RAL\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (3, 1));
        let s = run("LDM 9\n RAR\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (4, 1));
        let s = run("LDM 0\n DAC\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (15, 0));
        let s = run("LDM 15\n IAC\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (0, 1));
        let s = run("STC\n TCS\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (10, 0));
        let s = run("STC\n TCC\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (1, 0));
        let s = run("LDM 5\n CMA\n CMC\nH: JUN H").state();
        assert_eq!((s.acc, s.carry), (10, 1));
    }

    #[test]
    fn kbp_table() {
        let expected = [0, 1, 2, 15, 3, 15, 15, 15, 4, 15, 15, 15, 15, 15, 15, 15];
        for (input, want) in expected.iter().enumerate() {
            let s = run(&format!("LDM {input}\n KBP\nH: JUN H")).state();
            assert_eq!(s.acc, *want, "KBP {input}");
        }
    }

    #[test]
    fn subroutines_nest_three_deep() {
        let mut cpu = run(
            "      JMS A
                   WRR
             H:    JUN H
             A:    JMS B
                   BBL 1
             B:    JMS C
                   BBL 2
             C:    BBL 3",
        );
        let s = cpu.state();
        assert_eq!((s.acc, s.sp), (1, 0));
        assert_eq!(rom_writes(&mut cpu), [1]);
    }

    #[test]
    fn jcn_at_page_end_jumps_into_next_page() {
        let s = run(
            "      JUN START
                   * = 0xFE
             START: JCN Z, HEDEF
                   * = 0x110
             HEDEF: LDM 5
             H:    JUN H",
        )
        .state();
        assert_eq!(s.acc, 5);
        assert_eq!(s.pc(), 0x111);
    }

    #[test]
    fn jcn_conditions() {
        // ACC != 0 -> Z atlamaz, NZ atlar
        let s = run("LDM 1\n JCN Z, H\n JCN NZ, OK\n LDM 0\nH: JUN H\nOK: LDM 7\n JUN H").state();
        assert_eq!(s.acc, 7);
        let s = run("STC\n JCN NC, H\n JCN C, OK\nH: JUN H\nOK: LDM 7\n JUN H").state();
        assert_eq!(s.acc, 7);
    }

    #[test]
    fn test_pin_controls_jcn_t() {
        let src = "JCN T, DUSUK\n LDM 1\n JUN H\nDUSUK: LDM 2\nH: JUN H";
        assert_eq!(run(src).state().acc, 2);

        let mut cpu = Cpu::new();
        cpu.load_rom(&assemble(src).unwrap());
        cpu.set_test(true);
        cpu.run(100);
        assert_eq!(cpu.state().acc, 1);
    }

    #[test]
    fn fin_and_jin() {
        let s = run("FIM P0, 0x10\n FIN P1\nH: JUN H\n * = 0x10\n DB 0xA7").state();
        assert_eq!((s.reg[2], s.reg[3]), (0xA, 7));
        let s = run("FIM P2, HEDEF\n JIN P2\n LDM 1\nH: JUN H\nHEDEF: LDM 9\n JUN H").state();
        assert_eq!(s.acc, 9);
    }

    #[test]
    fn isz_counts_to_sixteen() {
        let mut cpu = run(include_str!("../programs/sayac.asm"));
        assert_eq!(rom_writes(&mut cpu), (0..16).collect::<Vec<u8>>());
    }

    #[test]
    fn bcd_addition_program() {
        let mut cpu = run(include_str!("../programs/bcd_topla.asm"));
        assert_eq!(rom_writes(&mut cpu), [7, 4, 4, 2]);
        let digits: Vec<u8> = (0..4).map(|ch| cpu.ram_char(0, 0, 0, ch)).collect();
        assert_eq!(digits, [2, 4, 4, 7]);
    }

    #[test]
    fn ram_banks_status_and_ports() {
        let mut cpu = run(
            "      LDM 2
                   DCL          ; banka 2
                   FIM P0, 0x65 ; yonga 1, yazmaç 2, karakter 5
                   SRC P0
                   LDM 11
                   WRM
                   LDM 6
                   WR3
                   WMP
                   CLB
                   RD3
                   XCH R4
                   RDM
             H:    JUN H",
        );
        let s = cpu.state();
        assert_eq!((s.bank, s.reg[4], s.acc), (2, 6, 11));
        assert_eq!(cpu.ram_char(2, 1, 2, 5), 11);
        assert_eq!(cpu.ram_char(0, 1, 2, 5), 0);
        assert_eq!(cpu.ram_status(2, 1, 2, 3), 6);
        assert_eq!(cpu.ram_port(2, 1), 6);
        assert_eq!(
            cpu.take_port_writes(),
            [PortWrite { port: Port::Ram { bank: 2, chip: 1 }, value: 6 }]
        );
    }

    #[test]
    fn rom_ports_read_and_write() {
        let rom = assemble("FIM P0, 0x30\n SRC P0\n RDR\n IAC\n WRR\nH: JUN H").unwrap();
        let mut cpu = Cpu::new();
        cpu.load_rom(&rom);
        cpu.set_rom_input(3, 8);
        cpu.run(100);
        assert_eq!(cpu.rom_port(3), 9);
        assert_eq!(cpu.take_port_writes(), [PortWrite { port: Port::Rom(3), value: 9 }]);
    }

    #[test]
    fn cycles_and_reset() {
        let mut cpu = run("FIM P0, 0x12\n INC R0\nH: JUN H");
        // FIM (2) + INC (1) + JUN (2)
        assert_eq!(cpu.state().cycles, 5);
        cpu.reset();
        let s = cpu.state();
        assert_eq!((s.pc(), s.cycles, s.reg[0]), (0, 0, 0));
        // ROM korunur
        cpu.run(100);
        assert_eq!(cpu.state().reg[0], 2);
    }
}
