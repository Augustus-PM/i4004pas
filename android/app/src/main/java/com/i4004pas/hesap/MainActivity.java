package com.i4004pas.hesap;

import android.app.Activity;
import android.os.Bundle;
import android.util.TypedValue;
import android.view.HapticFeedbackConstants;
import android.widget.Button;
import android.widget.GridLayout;
import android.widget.TextView;

public final class MainActivity extends Activity {
    private static final int COLUMNS = 4;

    private record Key(String label, int code, int background, int description) {
        Key(String label, int code, int background) {
            this(label, code, background, 0);
        }
    }

    // Soldan sağa, yukarıdan aşağıya; "0" iki sütun kaplar.
    private static final Key[] KEYS = {
        new Key("C", Calculator.KEY_CLEAR, R.drawable.key_function, R.string.key_clear),
        new Key("±", Calculator.KEY_NEG, R.drawable.key_function, R.string.key_negate),
        new Key("⌫", Calculator.KEY_BACK, R.drawable.key_function, R.string.key_backspace),
        new Key("÷", Calculator.KEY_DIV, R.drawable.key_operator, R.string.key_divide),
        new Key("7", 7, R.drawable.key_digit),
        new Key("8", 8, R.drawable.key_digit),
        new Key("9", 9, R.drawable.key_digit),
        new Key("×", Calculator.KEY_MUL, R.drawable.key_operator, R.string.key_multiply),
        new Key("4", 4, R.drawable.key_digit),
        new Key("5", 5, R.drawable.key_digit),
        new Key("6", 6, R.drawable.key_digit),
        new Key("−", Calculator.KEY_SUB, R.drawable.key_operator, R.string.key_subtract),
        new Key("1", 1, R.drawable.key_digit),
        new Key("2", 2, R.drawable.key_digit),
        new Key("3", 3, R.drawable.key_digit),
        new Key("+", Calculator.KEY_ADD, R.drawable.key_operator, R.string.key_add),
        new Key("0", 0, R.drawable.key_digit),
        new Key(".", Calculator.KEY_DOT, R.drawable.key_digit, R.string.key_dot),
        new Key("=", Calculator.KEY_EQ, R.drawable.key_equals, R.string.key_equals),
    };

    private TextView display;
    private TextView status;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setContentView(R.layout.main);
        display = findViewById(R.id.display);
        status = findViewById(R.id.status);

        GridLayout grid = findViewById(R.id.keys);
        int cell = 0;
        for (Key key : KEYS) {
            int span = key.code == 0 ? 2 : 1;
            grid.addView(createButton(key), cellParams(cell / COLUMNS, cell % COLUMNS, span));
            cell += span;
        }
        // 4004 süreç yaşadıkça çalışır; ekran döndürülünce kaldığı yerden devam eder.
        showDisplay();
    }

    private Button createButton(Key key) {
        Button button = new Button(this);
        button.setText(key.label);
        button.setTextSize(TypedValue.COMPLEX_UNIT_SP, 26);
        button.setTextColor(getColor(R.color.key_text));
        button.setAllCaps(false);
        button.setBackgroundResource(key.background);
        button.setStateListAnimator(null);
        button.setMinHeight(0);
        button.setMinimumHeight(0);
        button.setMinWidth(0);
        button.setMinimumWidth(0);
        button.setPadding(0, 0, 0, 0);
        if (key.description != 0) {
            button.setContentDescription(getString(key.description));
        }
        button.setOnClickListener(view -> {
            view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
            press(key.code);
        });
        return button;
    }

    private GridLayout.LayoutParams cellParams(int row, int column, int span) {
        GridLayout.LayoutParams params = new GridLayout.LayoutParams(
                GridLayout.spec(row, 1, GridLayout.FILL, 1f),
                GridLayout.spec(column, span, GridLayout.FILL, span));
        params.width = 0;
        params.height = 0;
        int margin = getResources().getDimensionPixelSize(R.dimen.key_margin);
        params.setMargins(margin, margin, margin, margin);
        return params;
    }

    private void press(int key) {
        long cycles = Calculator.press(key);
        showDisplay();
        if (cycles < 0) {
            status.setText(R.string.status_no_response);
        } else {
            status.setText(getString(R.string.status_cycles, cycles, cycles * Calculator.CYCLE_MILLIS));
        }
    }

    private void showDisplay() {
        String text = Calculator.display();
        display.setText(Calculator.ERROR.equals(text) ? getString(R.string.error) : text);
    }
}
