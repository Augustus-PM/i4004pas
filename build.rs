// Pascal çekirdeğini (pascal/*.pas) Free Pascal ile paylaşımlı kütüphane olarak derler.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// Hesap makinesi yazılımını derlemek için projenin kendi assembler'ı kullanılır.
#[allow(dead_code)]
#[path = "src/asm.rs"]
mod asm;

const SOURCES: &[&str] = &["i4004core.pas", "i4004.pas", "hesapmak.pas"];
const FIRMWARE: &str = "programs/hesap.asm";

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();

    println!("cargo:rerun-if-env-changed=FPC");
    // Kaynaklar OUT_DIR'e kopyalanıp orada derlenir; böylece FPC'ye boşluk veya
    // ASCII dışı karakter içeren yol verilmez.
    for name in SOURCES {
        println!("cargo:rerun-if-changed=pascal/{name}");
        fs::copy(manifest.join("pascal").join(name), out.join(name))
            .unwrap_or_else(|e| panic!("pascal/{name} kopyalanamadı: {e}"));
    }

    // Hesap makinesi yazılımı ROM'a çevrilip Pascal sabiti olarak çekirdeğe gömülür.
    println!("cargo:rerun-if-changed={FIRMWARE}");
    println!("cargo:rerun-if-changed=src/asm.rs");
    let source = fs::read_to_string(manifest.join(FIRMWARE))
        .unwrap_or_else(|e| panic!("{FIRMWARE} okunamadı: {e}"));
    let rom = asm::assemble(&source).unwrap_or_else(|e| panic!("{FIRMWARE}: {e}"));
    fs::write(out.join("hesap_rom.inc"), asm::pascal_include(&rom, "HESAP_ROM")).unwrap();

    let (cpu, target, lib) = match (arch.as_str(), os.as_str()) {
        ("x86_64", "windows") => ("x86_64", "win64", "i4004core.dll"),
        ("x86", "windows") => ("i386", "win32", "i4004core.dll"),
        ("x86_64", "linux") => ("x86_64", "linux", "libi4004core.so"),
        ("aarch64", "linux") => ("aarch64", "linux", "libi4004core.so"),
        ("x86_64", "macos") => ("x86_64", "darwin", "libi4004core.dylib"),
        ("aarch64", "macos") => ("aarch64", "darwin", "libi4004core.dylib"),
        _ => panic!("desteklenmeyen hedef: {arch}-{os}"),
    };

    let fpc = find_fpc().unwrap_or_else(|| {
        panic!(
            "Free Pascal derleyicisi (fpc) bulunamadı. Kurun (ör. `winget install \
             FreePascal.FreePascalCompiler`) veya FPC ortam değişkenine fpc yolunu yazın."
        )
    });

    let output = Command::new(&fpc)
        .current_dir(&out)
        .args([&format!("-P{cpu}"), &format!("-T{target}"), "-O2", "-Xs", "i4004core.pas"])
        .output()
        .unwrap_or_else(|e| panic!("{} çalıştırılamadı: {e}", fpc.display()));
    if !output.status.success() {
        panic!(
            "Pascal çekirdeği derlenemedi:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    // `cargo run` / `cargo test` kütüphaneyi bu arama yolundan bulur.
    println!("cargo:rustc-link-search=native={}", out.display());

    // Çalıştırılabilir dosya tek başına da çalışsın diye kütüphaneyi yanına kopyala
    // (OUT_DIR = target/<profil>/build/<paket>.../out; ara dizinler cargo sürümüne göre değişir).
    let build_dir = out.ancestors().find(|dir| dir.file_name().is_some_and(|name| name == "build"));
    if let Some(profile_dir) = build_dir.and_then(Path::parent) {
        let _ = fs::copy(out.join(lib), profile_dir.join(lib));
    }
}

fn find_fpc() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(path) = env::var_os("FPC") {
        candidates.push(path.into());
    }
    candidates.push("fpc".into());
    // Windows kurulumu PATH'e eklenmemiş olabilir: C:\FPC\<sürüm>\bin\<hedef>\fpc.exe
    if cfg!(windows) {
        for version in subdirs(Path::new(r"C:\FPC")) {
            for bin in subdirs(&version.join("bin")) {
                candidates.push(bin.join("fpc.exe"));
            }
        }
    }
    candidates.into_iter().find(|fpc| {
        Command::new(fpc).arg("-iV").output().map(|o| o.status.success()).unwrap_or(false)
    })
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut dirs: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    dirs.reverse();
    dirs
}
