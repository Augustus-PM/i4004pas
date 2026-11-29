# i4004pas

Pascal çekirdekli Intel 4004 (MCS-4) emülatörü.

- **Çekirdek (Free Pascal):** `pascal/i4004.pas` — CPU, 4001 ROM ve 4002 RAM modeli. `pascal/i4004core.pas` bunu C arayüzüyle paylaşımlı kütüphane (`i4004core.dll`) olarak dışa açar.
- **Ön yüz (Rust):** `src/` — çekirdeğe FFI ile bağlanır (`cpu.rs`); assembler, disassembler, komut satırı ve hata ayıklayıcı sağlar.

## Derleme

[Free Pascal](https://www.freepascal.org/) gerekir (`winget install FreePascal.FreePascalCompiler`). `build.rs` derleyiciyi `FPC` ortam değişkeninde, `PATH`'te ve `C:\FPC` altında arar.

```
cargo build
cargo test
```

## Kullanım

```
i4004pas run programs/bcd_topla.asm      # çalıştır, port yazmalarını ve son durumu göster
i4004pas run programs/sayac.asm --trace  # her komutu izle
i4004pas debug programs/bcd_topla.asm    # etkileşimli hata ayıklayıcı ('h' ile yardım)
i4004pas asm programs/sayac.asm          # sayac.bin üret
i4004pas disasm programs/sayac.bin
```

4004'te HLT komutu yoktur; program kendine atlayan bir `JUN` (ör. `DUR: JUN DUR`) ile durdurulur.

## Assembler sözdizimi

```
SAYAC = R4              ; sabit tanımı
        * = 0x100       ; adres sayacı (veya ORG 0x100)
DONGU:  FIM P0, 0x12    ; yazmaç çiftleri P0..P7 (veya 0P..7P)
        JCN NZ, DONGU   ; koşul: N (tersle), Z (ACC=0), C (elde=1), T (TEST=0) veya 0..15
        ISZ SAYAC, DONGU
        DB 1, $FF, %1010
```

## Emülasyon notları

- Yığın gerçek yongadaki gibi 4 adres yazmacından oluşur (PC + 3 seviye); 4. iç içe `JMS` en eski dönüş adresini ezer.
- `DCL`, ACC'nin düşük 3 bitini banka numarası (0..7) olarak kullanır; birden çok CM-RAM hattının aynı anda seçilmesi modellenmez.
- `WPM` (4008/4009 ile program belleğine yazma) işlem yapmaz.
