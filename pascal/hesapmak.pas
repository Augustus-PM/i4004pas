{ i4004 tabanlı hesap makinesi.

  4004 çekirdeğine programs/hesap.asm yazılımını yükler ve çevresindeki donanımı
  modeller: tuş takımı (ROM giriş portları + TEST pini), onay hattı (RAM 0 çıkış
  portu) ve RAM yazmaç 0'ı gösteren ekran. Tüm aritmetik 4004 kodunda yapılır. }
unit hesapmak;

{$mode objfpc}{$H+}

interface

uses
  i4004;

const
  { Tuş kodları: 0..9 rakamlar }
  KEY_ADD   = $10;
  KEY_SUB   = $11;
  KEY_MUL   = $12;
  KEY_DIV   = $13;
  KEY_EQ    = $14;
  KEY_CLEAR = $15;
  KEY_DOT   = $16;
  KEY_NEG   = $17;
  KEY_BACK  = $18;

  DISPLAY_DIGITS = 8;
  { '-' + basamaklar + '.' + sonlandırıcı }
  DISPLAY_BUF = DISPLAY_DIGITS + 3;

type
  PCalc = ^TCalc;
  TCalc = record
    Cpu: TI4004;
    LastCycles: QWord;  { son tuşun işlenmesi için harcanan makine çevrimi }
  end;

procedure CalcInit(out M: TCalc);
function CalcPress(var M: TCalc; Key: Byte): Boolean;
function CalcDisplay(const M: TCalc; Buf: PChar; Size: LongInt): LongInt;

implementation

{ programs/hesap.asm'den üretilir: i4004pas asm programs/hesap.asm -o hesap_rom.inc }
{$I hesap_rom.inc}

const
  { En uzun işlem (bölme) birkaç on bin komut sürer }
  KEY_STEP_LIMIT = 2000000;

  { X yazmacının durum karakterleri }
  ST_SIGN  = 0;
  ST_DP    = 1;
  ST_DOT   = 2;
  ST_ERROR = 3;

procedure CalcInit(out M: TCalc);
begin
  CpuInit(M.Cpu);
  CpuLoadRom(M.Cpu, @HESAP_ROM[0], SizeOf(HESAP_ROM), 0);
  M.LastCycles := 0;
end;

{ Tuşa basar ve yazılım tuşu onaylayana kadar işlemciyi çalıştırır.
  Yazılım onay vermezse False döner. }
function CalcPress(var M: TCalc; Key: Byte): Boolean;
var
  Ack: ^Byte;
  Start: QWord;
  Steps: LongInt;
begin
  Ack := @M.Cpu.Ram[0, 0].Port;
  M.Cpu.RomIn[0] := Key and $F;
  M.Cpu.RomIn[1] := Key shr 4;
  Ack^ := 0;
  M.Cpu.S.Test := 1;
  Start := M.Cpu.S.Cycles;
  Steps := 0;
  while (Ack^ = 0) and (Steps < KEY_STEP_LIMIT) do
  begin
    CpuStep(M.Cpu);
    Inc(Steps);
  end;
  M.Cpu.S.Test := 0;
  M.LastCycles := M.Cpu.S.Cycles - Start;
  Result := Ack^ <> 0;
end;

{ Ekran içeriğini ("-12.5", "0.", hata için "E") Buf'a sıfır sonlandırmalı yazar;
  uzunluğu döndürür. Size en az DISPLAY_BUF olmalıdır. }
function CalcDisplay(const M: TCalc; Buf: PChar; Size: LongInt): LongInt;
var
  X: ^TRamChip;
  I, Top, Dp: LongInt;

  procedure Put(Ch: Char);
  begin
    if Result < Size - 1 then
    begin
      Buf[Result] := Ch;
      Inc(Result);
    end;
  end;

begin
  Result := 0;
  if (Buf = nil) or (Size < 1) then
    Exit;
  X := @M.Cpu.Ram[0, 0];
  if X^.Status[0, ST_ERROR] <> 0 then
    Put('E')
  else
  begin
    Dp := X^.Status[0, ST_DP];
    { Tam kısımda en az bir basamak gösterilir }
    Top := DISPLAY_DIGITS - 1;
    while (Top > Dp) and (X^.Main[0, Top] = 0) do
      Dec(Top);
    if X^.Status[0, ST_SIGN] <> 0 then
      Put('-');
    for I := Top downto 0 do
    begin
      Put(Chr(Ord('0') + X^.Main[0, I]));
      if (I = Dp) and ((Dp > 0) or (X^.Status[0, ST_DOT] <> 0)) then
        Put('.');
    end;
  end;
  Buf[Result] := #0;
end;

end.
