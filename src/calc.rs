//! Pascal tarafındaki hesap makinesine (pascal/hesapmak.pas) FFI bağlantısı.
//!
//! Aritmetiğin tamamı 4004 üzerinde çalışan programs/hesap.asm yazılımında yapılır;
//! burada yalnızca tuş gönderilir ve ekran okunur.

use std::ffi::{c_char, c_void};

pub const KEY_ADD: u8 = 0x10;
pub const KEY_SUB: u8 = 0x11;
pub const KEY_MUL: u8 = 0x12;
pub const KEY_DIV: u8 = 0x13;
pub const KEY_EQ: u8 = 0x14;
pub const KEY_CLEAR: u8 = 0x15;
pub const KEY_DOT: u8 = 0x16;
pub const KEY_NEG: u8 = 0x17;
pub const KEY_BACK: u8 = 0x18;

/// Pascal tarafındaki `DISPLAY_BUF`.
const DISPLAY_BUF: usize = 11;

#[cfg_attr(windows, link(name = "i4004core", kind = "raw-dylib"))]
#[cfg_attr(not(windows), link(name = "i4004core"))]
unsafe extern "C" {
    fn calc_create() -> *mut c_void;
    fn calc_destroy(calc: *mut c_void);
    fn calc_press(calc: *mut c_void, key: u8) -> i32;
    fn calc_display(calc: *mut c_void, buf: *mut c_char, size: i32) -> i32;
    fn calc_last_cycles(calc: *mut c_void) -> u64;
}

/// Komut satırında kullanılan tuş karakterini tuş koduna çevirir.
pub fn key_code(ch: char) -> Option<u8> {
    Some(match ch.to_ascii_lowercase() {
        '0'..='9' => ch as u8 - b'0',
        '+' => KEY_ADD,
        '-' => KEY_SUB,
        '*' | 'x' => KEY_MUL,
        '/' => KEY_DIV,
        '=' => KEY_EQ,
        'c' => KEY_CLEAR,
        '.' | ',' => KEY_DOT,
        'n' => KEY_NEG,
        '<' => KEY_BACK,
        _ => return None,
    })
}

pub struct Calc {
    raw: *mut c_void,
}

impl Calc {
    pub fn new() -> Self {
        let raw = unsafe { calc_create() };
        assert!(!raw.is_null(), "hesap makinesi oluşturulamadı");
        Calc { raw }
    }

    /// Tuşa basar ve 4004 yazılımı tuşu işleyene kadar bekler.
    pub fn press(&mut self, key: u8) -> Result<(), String> {
        if unsafe { calc_press(self.raw, key) } == 0 {
            return Err(format!("4004 yazılımı 0x{key:02X} tuşunu onaylamadı"));
        }
        Ok(())
    }

    /// Ekrandaki sayı; hata durumunda "E".
    pub fn display(&self) -> String {
        let mut buf = [0u8; DISPLAY_BUF];
        let len = unsafe { calc_display(self.raw, buf.as_mut_ptr().cast(), buf.len() as i32) };
        String::from_utf8_lossy(&buf[..len as usize]).into_owned()
    }

    /// Son tuşun işlenmesi için harcanan makine çevrimi.
    pub fn last_cycles(&self) -> u64 {
        unsafe { calc_last_cycles(self.raw) }
    }
}

impl Drop for Calc {
    fn drop(&mut self) {
        unsafe { calc_destroy(self.raw) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press_all(calc: &mut Calc, keys: &str) {
        for ch in keys.chars() {
            let key = key_code(ch).unwrap_or_else(|| panic!("bilinmeyen tuş '{ch}'"));
            calc.press(key).unwrap();
        }
    }

    fn calc(keys: &str) -> String {
        let mut calc = Calc::new();
        press_all(&mut calc, keys);
        calc.display()
    }

    #[track_caller]
    fn check(cases: &[(&str, &str)]) {
        for (keys, want) in cases {
            assert_eq!(calc(keys), *want, "tuşlar: {keys}");
        }
    }

    #[test]
    fn number_entry() {
        check(&[
            ("", "0"),
            ("7", "7"),
            ("007", "7"),
            ("123456789", "12345678"),
            (".", "0."),
            (".05", "0.05"),
            ("1.50", "1.50"),
            ("1..5", "1.5"),
            ("0.12345678", "0.1234567"),
            ("1234567.89", "1234567.8"),
            ("5n", "-5"),
            ("5nn", "5"),
            ("n5", "-5"),
        ]);
    }

    #[test]
    fn backspace() {
        check(&[
            ("123<", "12"),
            ("1<", "0"),
            ("1.25<", "1.2"),
            ("1.2<", "1."),
            ("1.<", "1"),
            ("1.<<", "0"),
            // Sonuç üzerinde geri al çalışmaz
            ("12+3=<", "15"),
        ]);
    }

    #[test]
    fn addition_and_subtraction() {
        check(&[
            ("12+34=", "46"),
            ("99999+1=", "100000"),
            ("5-8=", "-3"),
            ("8-5=", "3"),
            ("5-5=", "0"),
            ("5n+5=", "0"),
            ("5n-3=", "-8"),
            ("5n+8=", "3"),
            ("3-5n=", "8"),
            ("1.5+2.25=", "3.75"),
            ("0.1+0.2=", "0.3"),
            ("2.5+2.5=", "5"),
            ("100-0.001=", "99.999"),
            ("12345678-0.1234567=", "12345677"),
            ("0.0000001+0.0000009=", "0.000001"),
        ]);
    }

    #[test]
    fn multiplication() {
        check(&[
            ("12*12=", "144"),
            ("0*5=", "0"),
            ("5n*3=", "-15"),
            ("5n*3n=", "15"),
            ("0*5n=", "0"),
            ("1.5*1.5=", "2.25"),
            ("9999*9999=", "99980001"),
            ("1234.5678*1000=", "1234567.8"),
            ("1234.5678*1234.5678=", "1524157.6"),
            ("0.0000001*0.1=", "0"),
            ("0.001*0.001=", "0.000001"),
        ]);
    }

    #[test]
    fn division() {
        check(&[
            ("10/4=", "2.5"),
            ("1/8=", "0.125"),
            ("1/3=", "0.3333333"),
            ("2/3=", "0.6666666"),
            ("100/3=", "33.333333"),
            ("12345678/1=", "12345678"),
            ("1/12345678=", "0"),
            ("1/1234567=", "0.0000008"),
            ("7n/2=", "-3.5"),
            ("7n/2n=", "3.5"),
            ("0/7=", "0"),
            ("0.5/0.25=", "2"),
            ("99999999/0.0000001=", "E"),
            ("1/0.0000001=", "10000000"),
        ]);
    }

    #[test]
    fn chained_operations() {
        check(&[
            // Öncelik yok: işlemler girildiği sırayla yapılır
            ("2+3*4=", "20"),
            ("2-5+10=", "7"),
            ("100/8*3-0.5=", "37"),
            ("5+3=*2=", "16"),
            ("5+=", "10"),
            // Art arda iki işlem tuşu: sonuncusu geçerli
            ("5+*3=", "15"),
            ("5+3=7", "7"),
            ("5+3==", "8"),
            ("9=", "9"),
            ("2+3c4*5=", "20"),
        ]);
    }

    #[test]
    fn errors() {
        check(&[
            ("7/0=", "E"),
            ("7/0=5+1=", "E"),
            ("7/0=c", "0"),
            ("7/0=c2+2=", "4"),
            ("99999999+1=", "E"),
            ("99999999*99999999=", "E"),
            ("12345678*10=", "E"),
            ("99999999+0.9=", "99999999"),
        ]);
    }

    #[test]
    fn reports_cycles_per_key() {
        let mut calc = Calc::new();
        press_all(&mut calc, "99999999/7");
        let digit = calc.last_cycles();
        press_all(&mut calc, "=");
        let divide = calc.last_cycles();
        assert!(digit > 0 && divide > digit, "rakam {digit}, bölme {divide}");
        assert_eq!(calc.display(), "14285714");
    }

    // --- 4004 yazılımının rastgele işlemlerde bir başvuru modeliyle karşılaştırılması ---

    /// Değer = işaret * mantis / 10^ondalık; None = hata.
    type Number = Option<(bool, u128, u32)>;

    const LIMIT: u128 = 100_000_000;

    fn normalize(negative: bool, mut mantissa: u128, mut decimals: u32) -> Number {
        while decimals >= 8 || mantissa >= LIMIT {
            if decimals == 0 {
                return None;
            }
            mantissa /= 10;
            decimals -= 1;
        }
        while decimals > 0 && mantissa % 10 == 0 {
            mantissa /= 10;
            decimals -= 1;
        }
        Some((negative && mantissa != 0, mantissa, decimals))
    }

    fn apply(op: char, y: Number, x: Number) -> Number {
        let ((y_neg, y_man, y_dec), (mut x_neg, x_man, x_dec)) = (y?, x?);
        match op {
            '+' | '-' => {
                x_neg ^= op == '-';
                let decimals = x_dec.max(y_dec);
                let x_man = x_man * 10u128.pow(decimals - x_dec);
                let y_man = y_man * 10u128.pow(decimals - y_dec);
                if x_neg == y_neg {
                    normalize(x_neg, x_man + y_man, decimals)
                } else if x_man >= y_man {
                    normalize(x_neg, x_man - y_man, decimals)
                } else {
                    normalize(y_neg, y_man - x_man, decimals)
                }
            }
            '*' => normalize(x_neg ^ y_neg, x_man * y_man, x_dec + y_dec),
            '/' if x_man == 0 => None,
            '/' => normalize(x_neg ^ y_neg, y_man * LIMIT / x_man, y_dec + 8 - x_dec),
            _ => unreachable!(),
        }
    }

    fn show(number: Number) -> String {
        let Some((negative, mantissa, decimals)) = number else { return "E".into() };
        let digits = format!("{mantissa:0width$}", width = decimals as usize + 1);
        let (int, frac) = digits.split_at(digits.len() - decimals as usize);
        let sign = if negative { "-" } else { "" };
        if decimals == 0 { format!("{sign}{int}") } else { format!("{sign}{int}.{frac}") }
    }

    struct Rng(u64);

    impl Rng {
        fn next(&mut self, bound: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) % bound
        }

        /// Rastgele bir işlenen ve onu giren tuşlar.
        fn operand(&mut self) -> (Number, String) {
            let digits = self.next(8) as u32 + 1;
            let mantissa = self.next(10u64.pow(digits)) as u128;
            let decimals = self.next(8) as u32;
            let negative = self.next(4) == 0;
            let text = format!("{mantissa:0width$}", width = decimals as usize + 1);
            let (int, frac) = text.split_at(text.len() - decimals as usize);
            let mut keys = format!("{int}.{frac}");
            if negative {
                keys.push('n');
            }
            (Some((negative, mantissa, decimals)), keys)
        }
    }

    #[test]
    fn random_expressions_match_reference_model() {
        let mut rng = Rng(0x4004_1971_0B5E_55ED);
        for _ in 0..1500 {
            let (mut expected, mut keys) = rng.operand();
            for _ in 0..rng.next(3) + 1 {
                let op = ['+', '-', '*', '/'][rng.next(4) as usize];
                let (operand, operand_keys) = rng.operand();
                expected = apply(op, expected, operand);
                keys.push(op);
                keys.push_str(&operand_keys);
            }
            keys.push('=');
            assert_eq!(calc(&keys), show(expected), "tuşlar: {keys}");
        }
    }
}
