; bcd_topla.asm — 4 basamaklı iki BCD sayıyı toplar: 2759 + 4683 = 7442
;
; A: RAM yazmaç 0, karakter 0..3 (en düşük basamak karakter 0'da)
; B: RAM yazmaç 1, karakter 0..3
; Sonuç A'nın üzerine yazılır; basamaklar yüksekten düşüğe ROM 0 portuna gönderilir.

SAYAC = R4

        ; --- A = 2759 ---
        FIM P0, 0x00
        LDM 9
        JMS YAZ
        LDM 5
        JMS YAZ
        LDM 7
        JMS YAZ
        LDM 2
        JMS YAZ

        ; --- B = 4683 ---
        FIM P0, 0x10
        LDM 3
        JMS YAZ
        LDM 8
        JMS YAZ
        LDM 6
        JMS YAZ
        LDM 4
        JMS YAZ

        ; --- A = A + B ---
        FIM P0, 0x00    ; P0 -> A'nın basamağı
        FIM P1, 0x10    ; P1 -> B'nin basamağı
        LDM 12          ; 16 - 4: döngü 4 kez döner
        XCH SAYAC
        CLC
TOPLA:  SRC P1
        RDM             ; ACC = B basamağı
        SRC P0
        ADM             ; ACC = A + B + elde
        DAA             ; BCD düzeltmesi, elde sonraki basamağa taşınır
        WRM
        INC R1
        INC R3
        ISZ SAYAC, TOPLA

        ; --- sonucu en yüksek basamaktan başlayarak porta yaz ---
        FIM P0, 0x03    ; A'nın en yüksek basamağı
        FIM P1, 0x00    ; ROM 0 portu
        LDM 12
        XCH SAYAC
YAZDIR: SRC P0
        RDM
        SRC P1
        WRR
        LD R1           ; R1 = R1 - 1
        DAC
        XCH R1
        ISZ SAYAC, YAZDIR
DUR:    JUN DUR

; ACC'yi P0'ın gösterdiği RAM karakterine yazar, sonraki karaktere geçer.
YAZ:    SRC P0
        WRM
        INC R1
        BBL 0
