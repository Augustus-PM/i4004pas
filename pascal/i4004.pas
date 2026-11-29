{ Intel 4004 (MCS-4) işlemci çekirdeği.

  Modellenen donanım:
    - 4004 CPU : 4 bit akümülatör, elde biti, 16 adet 4 bit yazmaç,
                 4 adet 12 bit adres yazmacı (PC + 3 seviyeli yığın)
    - 4001 ROM : 16 yonga x 256 bayt, her yongada 4 bit G/Ç portu
    - 4002 RAM : 8 banka x 4 yonga x 4 yazmaç x (16 ana + 4 durum karakteri),
                 her yongada 4 bit çıkış portu }
unit i4004;

{$mode objfpc}{$H+}
{$PACKRECORDS C}

interface

const
  ROM_SIZE   = 4096;
  RAM_BANKS  = 8;
  RAM_CHIPS  = 4;
  RAM_REGS   = 4;
  RAM_CHARS  = 16;
  RAM_STATUS = 4;

  { TPortWriteProc için port türleri }
  PORT_ROM = 0;  { WRR ile yazılan 4001 portu }
  PORT_RAM = 1;  { WMP ile yazılan 4002 portu; Port = banka * 4 + yonga }

type
  TPortWriteProc = procedure(User: Pointer; Kind, Port: LongInt; Value: Byte); cdecl;

  { Rust tarafındaki CpuState ile birebir aynı düzende olmalı }
  TCpuState = record
    Reg: array[0..15] of Byte;
    Stack: array[0..3] of Word;  { Stack[Sp] program sayacıdır }
    Acc: Byte;
    Carry: Byte;
    Test: Byte;                  { TEST pinindeki mantıksal seviye }
    Sp: Byte;
    Bank: Byte;                  { DCL ile seçilen RAM bankası }
    Src: Byte;                   { SRC ile gönderilen son 8 bit adres }
    Halted: Byte;                { son komut kendine atlayan JUN ise 1 }
    Pad: Byte;
    Cycles: QWord;               { toplam makine çevrimi }
  end;

  TRamChip = record
    Main: array[0..RAM_REGS - 1, 0..RAM_CHARS - 1] of Byte;
    Status: array[0..RAM_REGS - 1, 0..RAM_STATUS - 1] of Byte;
    Port: Byte;
  end;
  PRamChip = ^TRamChip;

  PI4004 = ^TI4004;
  TI4004 = record
    S: TCpuState;
    Rom: array[0..ROM_SIZE - 1] of Byte;
    Ram: array[0..RAM_BANKS - 1, 0..RAM_CHIPS - 1] of TRamChip;
    RomOut: array[0..15] of Byte;  { WRR ile yazılan değerler }
    RomIn: array[0..15] of Byte;   { RDR ile okunan, dışarıdan sürülen değerler }
    OnPortWrite: TPortWriteProc;
    User: Pointer;
  end;

procedure CpuInit(out C: TI4004);
procedure CpuReset(var C: TI4004);
function CpuLoadRom(var C: TI4004; Data: PByte; Len, Offset: LongWord): LongWord;
function CpuStep(var C: TI4004): LongInt;
function CpuRun(var C: TI4004; MaxInstr: QWord): QWord;

implementation

procedure CpuInit(out C: TI4004);
begin
  FillChar(C, SizeOf(C), 0);
end;

{ RESET pini: CPU ve RAM temizlenir; ROM içeriği ve dış girişler korunur }
procedure CpuReset(var C: TI4004);
var
  KeepTest: Byte;
begin
  KeepTest := C.S.Test;
  FillChar(C.S, SizeOf(C.S), 0);
  C.S.Test := KeepTest;
  FillChar(C.Ram, SizeOf(C.Ram), 0);
  FillChar(C.RomOut, SizeOf(C.RomOut), 0);
end;

function CpuLoadRom(var C: TI4004; Data: PByte; Len, Offset: LongWord): LongWord;
begin
  Result := 0;
  if (Data = nil) or (Offset >= ROM_SIZE) then
    Exit;
  if Len > ROM_SIZE - Offset then
    Len := ROM_SIZE - Offset;
  Move(Data^, C.Rom[Offset], Len);
  Result := Len;
end;

function Fetch(var C: TI4004): Byte;
var
  PC: Word;
begin
  PC := C.S.Stack[C.S.Sp];
  Result := C.Rom[PC];
  C.S.Stack[C.S.Sp] := (PC + 1) and $FFF;
end;

function GetPair(const C: TI4004; P: Byte): Byte;
begin
  Result := (C.S.Reg[P * 2] shl 4) or C.S.Reg[P * 2 + 1];
end;

procedure SetPair(var C: TI4004; P, Value: Byte);
begin
  C.S.Reg[P * 2] := Value shr 4;
  C.S.Reg[P * 2 + 1] := Value and $F;
end;

{ Sayfa içi atlama. PC komutun sonunu gösterdiği için, sayfanın son
  baytlarındaki bir komut gerçek yongadaki gibi sonraki sayfaya atlar. }
procedure JumpInPage(var C: TI4004; Low: Byte);
begin
  C.S.Stack[C.S.Sp] := (C.S.Stack[C.S.Sp] and $F00) or Low;
end;

function CondTrue(const C: TI4004; Cond: Byte): Boolean;
begin
  Result := False;
  if (Cond and 4) <> 0 then
    Result := Result or (C.S.Acc = 0);
  if (Cond and 2) <> 0 then
    Result := Result or (C.S.Carry = 1);
  if (Cond and 1) <> 0 then
    Result := Result or (C.S.Test = 0);
  if (Cond and 8) <> 0 then
    Result := not Result;
end;

procedure NotifyPort(var C: TI4004; Kind, Port: LongInt; Value: Byte);
begin
  if Assigned(C.OnPortWrite) then
    C.OnPortWrite(C.User, Kind, Port, Value);
end;

{ $Ex: RAM ve G/Ç komutları }
procedure ExecIO(var C: TI4004; Opa: Byte);
var
  Chip: PRamChip;
  ChipNo, R, Ch: Byte;
  Sum: Word;
begin
  ChipNo := C.S.Src shr 6;
  R := (C.S.Src shr 4) and 3;
  Ch := C.S.Src and $F;
  Chip := @C.Ram[C.S.Bank, ChipNo];
  case Opa of
    $0: Chip^.Main[R, Ch] := C.S.Acc;                          { WRM }
    $1: begin                                                  { WMP }
          Chip^.Port := C.S.Acc;
          NotifyPort(C, PORT_RAM, C.S.Bank * RAM_CHIPS + ChipNo, C.S.Acc);
        end;
    $2: begin                                                  { WRR }
          C.RomOut[C.S.Src shr 4] := C.S.Acc;
          NotifyPort(C, PORT_ROM, C.S.Src shr 4, C.S.Acc);
        end;
    $3: ;                                                      { WPM: 4008/4009 gerektirir, modellenmedi }
    $4..$7: Chip^.Status[R, Opa - $4] := C.S.Acc;              { WR0..WR3 }
    $8: begin                                                  { SBM }
          Sum := C.S.Acc + (Chip^.Main[R, Ch] xor $F) + (C.S.Carry xor 1);
          C.S.Acc := Sum and $F;
          C.S.Carry := Sum shr 4;
        end;
    $9: C.S.Acc := Chip^.Main[R, Ch];                          { RDM }
    $A: C.S.Acc := C.RomIn[C.S.Src shr 4];                     { RDR }
    $B: begin                                                  { ADM }
          Sum := C.S.Acc + Chip^.Main[R, Ch] + C.S.Carry;
          C.S.Acc := Sum and $F;
          C.S.Carry := Sum shr 4;
        end;
    $C..$F: C.S.Acc := Chip^.Status[R, Opa - $C];              { RD0..RD3 }
  end;
end;

{ $Fx: akümülatör grubu }
procedure ExecAcc(var C: TI4004; Opa: Byte);
var
  T: Byte;
begin
  with C.S do
    case Opa of
      $0: begin Acc := 0; Carry := 0; end;                     { CLB }
      $1: Carry := 0;                                          { CLC }
      $2: begin                                                { IAC }
            T := Acc + 1;
            Acc := T and $F;
            Carry := T shr 4;
          end;
      $3: Carry := Carry xor 1;                                { CMC }
      $4: Acc := Acc xor $F;                                   { CMA }
      $5: begin                                                { RAL }
            T := (Acc shl 1) or Carry;
            Acc := T and $F;
            Carry := T shr 4;
          end;
      $6: begin                                                { RAR }
            T := Acc and 1;
            Acc := (Acc shr 1) or (Carry shl 3);
            Carry := T;
          end;
      $7: begin Acc := Carry; Carry := 0; end;                 { TCC }
      $8: begin                                                { DAC }
            T := Acc + 15;
            Acc := T and $F;
            Carry := T shr 4;
          end;
      $9: begin                                                { TCS }
            if Carry = 1 then Acc := 10 else Acc := 9;
            Carry := 0;
          end;
      $A: Carry := 1;                                          { STC }
      $B: if (Acc > 9) or (Carry = 1) then                     { DAA }
          begin
            T := Acc + 6;
            Acc := T and $F;
            if T > 15 then
              Carry := 1;
          end;
      $C: case Acc of                                          { KBP }
            0, 1, 2: ;
            4: Acc := 3;
            8: Acc := 4;
          else
            Acc := 15;
          end;
      $D: Bank := Acc and 7;                                   { DCL }
    end;
end;

{ Tek komut yürütür; harcanan makine çevrimi sayısını (1 veya 2) döndürür }
function CpuStep(var C: TI4004): LongInt;
var
  Op, Opa, Arg, T: Byte;
  Start, Addr, Sum: Word;
begin
  Start := C.S.Stack[C.S.Sp];
  C.S.Halted := 0;
  Op := Fetch(C);
  Opa := Op and $F;
  Result := 1;

  case Op shr 4 of
    $0: ;                                                      { NOP }
    $1: begin                                                  { JCN }
          Arg := Fetch(C);
          Result := 2;
          if CondTrue(C, Opa) then
            JumpInPage(C, Arg);
        end;
    $2: if (Opa and 1) = 0 then
        begin                                                  { FIM }
          Arg := Fetch(C);
          Result := 2;
          SetPair(C, Opa shr 1, Arg);
        end
        else
          C.S.Src := GetPair(C, Opa shr 1);                    { SRC }
    $3: if (Opa and 1) = 0 then
        begin                                                  { FIN }
          Addr := (C.S.Stack[C.S.Sp] and $F00) or GetPair(C, 0);
          SetPair(C, Opa shr 1, C.Rom[Addr]);
          Result := 2;
        end
        else
          JumpInPage(C, GetPair(C, Opa shr 1));                { JIN }
    $4: begin                                                  { JUN }
          Addr := (Word(Opa) shl 8) or Fetch(C);
          Result := 2;
          C.S.Stack[C.S.Sp] := Addr;
          { 4004'te HLT yoktur; kendine atlama "dur" olarak kabul edilir }
          if Addr = Start then
            C.S.Halted := 1;
        end;
    $5: begin                                                  { JMS }
          Addr := (Word(Opa) shl 8) or Fetch(C);
          Result := 2;
          C.S.Sp := (C.S.Sp + 1) and 3;
          C.S.Stack[C.S.Sp] := Addr;
        end;
    $6: C.S.Reg[Opa] := (C.S.Reg[Opa] + 1) and $F;             { INC }
    $7: begin                                                  { ISZ }
          Arg := Fetch(C);
          Result := 2;
          C.S.Reg[Opa] := (C.S.Reg[Opa] + 1) and $F;
          if C.S.Reg[Opa] <> 0 then
            JumpInPage(C, Arg);
        end;
    $8: begin                                                  { ADD }
          Sum := C.S.Acc + C.S.Reg[Opa] + C.S.Carry;
          C.S.Acc := Sum and $F;
          C.S.Carry := Sum shr 4;
        end;
    $9: begin                                                  { SUB }
          Sum := C.S.Acc + (C.S.Reg[Opa] xor $F) + (C.S.Carry xor 1);
          C.S.Acc := Sum and $F;
          C.S.Carry := Sum shr 4;
        end;
    $A: C.S.Acc := C.S.Reg[Opa];                               { LD }
    $B: begin                                                  { XCH }
          T := C.S.Acc;
          C.S.Acc := C.S.Reg[Opa];
          C.S.Reg[Opa] := T;
        end;
    $C: begin                                                  { BBL }
          C.S.Sp := (C.S.Sp + 3) and 3;
          C.S.Acc := Opa;
        end;
    $D: C.S.Acc := Opa;                                        { LDM }
    $E: ExecIO(C, Opa);
    $F: ExecAcc(C, Opa);
  end;

  Inc(C.S.Cycles, Result);
end;

{ En fazla MaxInstr komut yürütür; işlemci durursa erken çıkar }
function CpuRun(var C: TI4004; MaxInstr: QWord): QWord;
begin
  Result := 0;
  C.S.Halted := 0;
  while (Result < MaxInstr) and (C.S.Halted = 0) do
  begin
    CpuStep(C);
    Inc(Result);
  end;
end;

end.
