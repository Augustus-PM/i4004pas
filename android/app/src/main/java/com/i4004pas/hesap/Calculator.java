package com.i4004pas.hesap;

/**
 * Pascal ile yazılmış i4004 çekirdeği üzerinde çalışan hesap makinesi (pascal/hesapjni.pas).
 * Aritmetiğin tamamı emüle edilen 4004'ün yazılımında (programs/hesap.asm) yapılır.
 */
final class Calculator {
    // Tuş kodları: 0..9 rakamlar (pascal/hesapmak.pas ile aynı)
    static final int KEY_ADD = 0x10;
    static final int KEY_SUB = 0x11;
    static final int KEY_MUL = 0x12;
    static final int KEY_DIV = 0x13;
    static final int KEY_EQ = 0x14;
    static final int KEY_CLEAR = 0x15;
    static final int KEY_DOT = 0x16;
    static final int KEY_NEG = 0x17;
    static final int KEY_BACK = 0x18;

    /** Hata durumunda ekranda görünen metin. */
    static final String ERROR = "E";

    /** 4004'ün bir makine çevrimi: 740 kHz saatte 8 periyot. */
    static final double CYCLE_MILLIS = 8000.0 / 740_000.0;

    static {
        System.loadLibrary("hesapjni");
    }

    private Calculator() {
    }

    /** Tuşa basar; işlenmesi için harcanan makine çevrimini, yazılım yanıt vermezse -1 döndürür. */
    static native long press(int key);

    /** Ekrandaki sayı. */
    static native String display();
}
