; sayac.asm — 0'dan 15'e kadar sayar ve her değeri ROM 0 portuna yazar.

        FIM P0, 0x00    ; P0 = 0x00 -> ROM 0 portu
        SRC P0
        CLB
        XCH R2          ; R2 = sayaç = 0
DONGU:  LD R2
        WRR             ; sayacı porta yaz
        ISZ R2, DONGU   ; R2++ ; 0'a sarana kadar devam et
DUR:    JUN DUR
