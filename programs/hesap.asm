; hesap.asm — i4004 için dört işlemli, kayan noktalı hesap makinesi
;
; Donanım (pascal/hesapmak.pas tarafından modellenir):
;   Tuş takımı : tuş kodunun düşük 4 biti ROM 0, yüksek 4 biti ROM 1 giriş portunda.
;                Tuş beklerken TEST = 1 olur.
;   Onay       : tuş işlenince RAM 0 çıkış portuna 1 yazılır; makine TEST'i 0'a çeker.
;   Ekran      : RAM yazmaç 0'ı (X) gösterir.
;
; Tuş kodları: 0x00..0x09 rakam, 0x10 +, 0x11 -, 0x12 x, 0x13 /, 0x14 =, 0x15 C,
;              0x16 nokta, 0x17 +/-, 0x18 geri al
;
; Sayılar: işaret + en çok 8 basamak mantis (BCD, karakter 0 en düşük basamak)
;          + ondalık basamak sayısı (0..7). Değer = mantis / 10^ondalık.
;
; RAM (banka 0, yonga 0):
;   yazmaç 0 = X: ekrandaki sayı   durum 0 işaret, 1 ondalık, 2 nokta basıldı, 3 hata
;   yazmaç 1 = Y: önceki işlenen   durum 0 işaret, 1 ondalık, 2 bekleyen işlem
;                                  (0 yok, 1 +, 2 -, 3 x, 4 /), 3 yeni giriş bekleniyor
;   yazmaç 2 = T, yazmaç 3 = U: ara değerler (16 basamak)
;
; Yazmaçlar: P0 = hedef, P1 = kaynak RAM adresi (çağrılar arasında R1 = R3 = 0),
;   P2 = çarpan basamağı, R6/R7 = sayaç, R8/R9 = tuş kodu, R10 = işlem, R11 = işaret,
;   R12 = X ondalık, R13 = Y ondalık, R15 = kaydırmada giren/çıkan basamak
;
; Yığın 3 seviyedir: ana döngü -> HESAPLA/YENIGIR -> temel yordamlar.

XR = 0x00
YR = 0x10
TR = 0x20
UR = 0x30

; ===================== sayfa 0: tuş okuma ve tuş işleyicileri =====================

BEKLE:  JCN T, BEKLE            ; TEST = 0: tuş yok
        FIM P0, 0x00
        SRC P0
        RDR
        XCH R8                  ; R8 = kodun düşük 4 biti
        FIM P0, 0x10
        SRC P0
        RDR
        XCH R9                  ; R9 = 0: rakam, 1: işlev

        LD R9
        JCN Z, HATAMI
        LDM 11                  ; R8 = 5 (C) ise 11 + 5 = 16 -> 0
        CLC
        ADD R8
        JCN NZ, HATAMI
        JUN K_SIL               ; C hata durumunda da çalışır

HATAMI: FIM P0, XR
        SRC P0
        RD3
        JCN NZ, BITTI           ; hata varken diğer tuşlar yok sayılır
        LD R9
        JCN Z, K_RAKAM
        LD R8
        JCN Z, K_ISLEM          ; 0 +
        DAC
        JCN Z, K_ISLEM          ; 1 -
        DAC
        JCN Z, K_ISLEM          ; 2 x
        DAC
        JCN Z, K_ISLEM          ; 3 /
        DAC
        JCN Z, K_ESIT           ; 4 =
        DAC                     ; 5 C (yukarıda işlendi)
        DAC
        JCN Z, K_NOKTA          ; 6 .
        DAC
        JCN Z, K_ISARET         ; 7 +/-
        DAC
        JCN Z, K_GERI           ; 8 geri al

BITTI:  FIM P0, XR
        SRC P0
        LDM 1
        WMP                     ; onay
        JUN BEKLE

; --- rakam: X = X * 10 + R8 ---
K_RAKAM: JMS YENIGIR
        FIM P0, XR+7
        SRC P0
        RDM
        JCN NZ, BITTI           ; 8 basamak dolu
        FIM P0, XR
        SRC P0
        RD2
        JCN Z, R_EKLE           ; nokta basılmadı
        RD1
        XCH R12
        LDM 9                   ; ondalık = 7 ise 9 + 7 = 16 -> 0
        CLC
        ADD R12
        JCN Z, BITTI            ; en çok 7 ondalık basamak
        LD R12
        IAC
        WR1                     ; ondalık++
R_EKLE: LD R8
        XCH R15
        JMS SOLA
        JUN BITTI

; --- nokta ---
K_NOKTA: JMS YENIGIR
        FIM P0, XR
        SRC P0
        LDM 1
        WR2
        JUN BITTI

; --- +/-: X'in işaretini çevir ---
K_ISARET: FIM P0, XR
        SRC P0
        RD0
        RAR
        CMC
        TCC
        WR0
        JUN BITTI

; --- geri al: son girilen basamağı veya noktayı sil ---
K_GERI: FIM P0, YR
        SRC P0
        RD3
        JCN NZ, BITTI           ; yalnızca giriş sırasında
        FIM P0, XR
        SRC P0
        RD2
        JCN Z, G_KAY
        RD1
        JCN NZ, G_OND
        CLB
        WR2                     ; noktayı kaldır
        JUN BITTI
G_OND:  DAC
        WR1                     ; ondalık--
G_KAY:  JMS SAGA
        JUN BITTI

; --- C: her şeyi sıfırla ---
K_SIL:  FIM P0, XR
        JMS TEMIZLE
        FIM P0, YR
        JMS TEMIZLE
        JUN BITTI

; --- + - x /: bekleyen işlemi yap, sonucu Y'ye al, yeni işlemi sakla ---
K_ISLEM: FIM P0, YR
        SRC P0
        RD2
        JCN Z, I_KOPYA          ; bekleyen işlem yok
        RD3
        JCN NZ, I_KOPYA         ; yeni sayı girilmedi: yalnızca işlemi değiştir
        JMS HESAPLA
I_KOPYA: FIM P0, YR
        FIM P1, XR
        JMS KOPYA               ; Y = X
        SRC P1
        RD0
        SRC P0
        WR0
        SRC P1
        RD1
        SRC P0
        WR1
        LD R8
        IAC
        WR2                     ; bekleyen işlem = R8 + 1
        LDM 1
        WR3                     ; yeni giriş bekleniyor
        JUN BITTI

; --- = ---
K_ESIT: FIM P0, YR
        SRC P0
        RD2
        JCN Z, E_SON
        JMS HESAPLA
E_SON:  FIM P0, YR
        SRC P0
        CLB
        WR2                     ; bekleyen işlem yok
        LDM 1
        WR3                     ; yeni giriş bekleniyor
        JUN BITTI

; Yeni giriş bekleniyorsa X'i sıfırlar ve giriş durumuna geçer.
YENIGIR: FIM P0, YR
        SRC P0
        RD3
        JCN Z, YG_SON
        CLB
        WR3
        FIM P0, XR
        JMS TEMIZLE
YG_SON: BBL 0

; ===================== sayfa 1: X = Y işlem X =====================

        * = 0x100

HESAPLA: FIM P0, YR
        SRC P0
        RD2
        XCH R10                 ; R10 = işlem
        RD1
        XCH R13                 ; R13 = Y ondalık
        FIM P0, XR
        SRC P0
        RD1
        XCH R12                 ; R12 = X ondalık
        LD R10
        DAC
        JCN Z, HIZALA           ; 1 +
        DAC
        JCN Z, H_CIKAR          ; 2 -
        DAC
        JCN Z, H_CARP           ; 3 x
        JUN BOL                 ; 4 /
H_CARP: JUN CARP

; Y - X = Y + (-X)
H_CIKAR: RD0
        RAR
        CMC
        TCC
        WR0

; Ondalık basamak sayıları eşitlenene kadar az olanı 10 ile çarp.
HIZALA: LD R12
        CLC
        SUB R13
        JCN Z, H_ISARET
        JCN C, H_YKAY
        FIM P0, XR              ; X ondalık < Y ondalık
        CLB
        XCH R15
        JMS SOLA
        INC R12
        JUN HIZALA
H_YKAY: FIM P0, YR
        CLB
        XCH R15
        JMS SOLA
        INC R13
        JUN HIZALA

H_ISARET: FIM P0, XR
        FIM P1, YR
        SRC P0
        RD0
        XCH R11
        SRC P1
        RD0
        CLC
        SUB R11
        JCN NZ, H_FARK
        JMS TOPLA               ; işaretler aynı: X = X + Y
        JUN NORMAL
H_FARK: JMS CIKAR               ; işaretler farklı: X = X - Y
        JCN C, NORMAL           ; ödünç yok: |X| >= |Y|, işaret X'inki
        FIM P0, TR              ; ödünç var: X = -(X - Y), işaret Y'ninki
        JMS TEMIZLE
        FIM P1, XR
        JMS CIKAR               ; T = 0 - X
        FIM P0, XR
        FIM P1, TR
        JMS KOPYA
        SRC P0
        RD0
        RAR
        CMC
        TCC
        WR0
        JUN NORMAL

; Çarpma/bölme sonucu: işaret = X işareti xor Y işareti
ISARET: FIM P1, YR
        SRC P1
        RD0
        XCH R11
        FIM P0, XR
        SRC P0
        RD0
        CLC
        ADD R11
        RAR
        TCC
        WR0

; X'i (16 basamağa kadar mantis, R12 = ondalık) 8 basamak ve en çok 7 ondalığa indirir.
NORMAL: LD R12
        RAL
        JCN C, N_KAY            ; ondalık >= 8
        FIM P0, XR+8
N_UST:  SRC P0
        RDM
        JCN NZ, N_KAY           ; 8 basamaktan uzun
        ISZ R1, N_UST
        JUN N_SIFIR
N_KAY:  LD R12
        JCN Z, HATA             ; atılacak ondalık basamak kalmadı: taşma
        DAC
        XCH R12
        FIM P0, XR
        JMS SAGA
        JUN NORMAL

N_SIFIR: LD R12                 ; sondaki ondalık sıfırları at
        JCN Z, N_YAZ
        FIM P0, XR
        SRC P0
        RDM
        JCN NZ, N_YAZ
        JMS SAGA
        LD R12
        DAC
        XCH R12
        JUN N_SIFIR

N_YAZ:  FIM P0, XR
        SRC P0
        LD R12
        WR1
        CLB
        WR2
N_BOS:  SRC P0
        RDM
        JCN NZ, N_SON
        ISZ R1, N_BOS
        CLB
        WR0                     ; -0 olmaz
N_SON:  BBL 0

HATA:   FIM P0, XR
        SRC P0
        LDM 1
        WR3
        BBL 0

; ===================== sayfa 2: çarpma, bölme, temel yordamlar =====================

        * = 0x200

; T = X * Y: X'in basamakları yüksekten düşüğe, T = T * 10 + basamak * Y
CARP:   FIM P0, TR
        JMS TEMIZLE
        FIM P1, YR
        FIM P2, XR+7
C_BAS:  CLB
        XCH R15
        JMS SOLA
        SRC P2
        RDM
        JCN Z, C_SON
        CMA
        IAC
        XCH R7                  ; R7 = 16 - basamak
C_EKLE: JMS TOPLA
        ISZ R7, C_EKLE
C_SON:  LD R5
        DAC
        XCH R5
        JCN C, C_BAS
        FIM P0, XR
        FIM P1, TR
        JMS KOPYA
        LD R12
        CLC
        ADD R13
        XCH R12                 ; ondalık = X ondalık + Y ondalık
        JUN ISARET

; T = Y * 10^8 / X: geri yüklemeli bölme, kalan U'da
BOL:    FIM P0, XR
B_SIF:  SRC P0
        RDM
        JCN NZ, B_BAS
        ISZ R1, B_SIF
        JUN HATA                ; sıfıra bölme
B_BAS:  FIM P0, TR
        JMS TEMIZLE
        FIM P0, UR
        JMS TEMIZLE
        FIM P0, YR
        LDM 8
        XCH R6
B_ON:   CLB
        XCH R15
        JMS SOLA                ; Y = Y * 10^8
        ISZ R6, B_ON
B_DON:  FIM P0, YR
        CLB
        XCH R15
        JMS SOLA                ; R15 = bölünenin sıradaki basamağı
        FIM P0, UR
        JMS SOLA                ; U = U * 10 + basamak
        FIM P1, XR
        CLB
        XCH R7                  ; R7 = bölüm basamağı
B_CIK:  JMS CIKAR               ; U = U - X
        JCN NC, B_GERI
        INC R7
        JUN B_CIK
B_GERI: JMS TOPLA               ; fazladan çıkarmayı geri al
        LD R7
        XCH R15
        FIM P0, TR
        JMS SOLA                ; T = T * 10 + bölüm basamağı
        ISZ R6, B_DON
        FIM P0, XR
        FIM P1, TR
        JMS KOPYA
        LDM 8
        CLC
        ADD R13
        SUB R12
        XCH R12                 ; ondalık = Y ondalık + 8 - X ondalık
        JUN ISARET

; [P0] = [P0] + [P1] (16 basamak BCD); taşma eldede
TOPLA:  CLC
TOP1:   SRC P1
        RDM
        SRC P0
        ADM
        DAA
        WRM
        INC R3
        ISZ R1, TOP1
        BBL 0

; [P0] = [P0] - [P1] (16 basamak BCD); elde = 0 ise ödünç alındı
CIKAR:  STC
CIK1:   SRC P1
        TCS                     ; ödünç yoksa 10, varsa 9
        SBM
        CLC
        SRC P0
        ADM
        DAA
        WRM
        INC R3
        ISZ R1, CIK1
        BBL 0

; [P0] = [P0] * 10 + R15; çıkan en yüksek basamak R15'te
SOLA:   SRC P0
        RDM
        XCH R15
        WRM
        ISZ R1, SOLA
        BBL 0

; [P0] = [P0] / 10; çıkan en düşük basamak R15'te
SAGA:   CLB
        XCH R15
        LDM 15
        XCH R1
SAG1:   SRC P0
        RDM
        XCH R15
        WRM
        LD R1
        DAC
        XCH R1
        JCN C, SAG1
        INC R1                  ; R1 = 0
        BBL 0

; [P0] = [P1]
KOPYA:  SRC P1
        RDM
        SRC P0
        WRM
        INC R3
        ISZ R1, KOPYA
        BBL 0

; [P0] = 0, durum karakterleri dahil
TEMIZLE: CLB
TEM1:   SRC P0
        WRM
        ISZ R1, TEM1
        WR0
        WR1
        WR2
        WR3
        BBL 0
