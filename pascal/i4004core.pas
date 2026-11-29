{ i4004 çekirdeğinin ve hesap makinesinin C çağrı kuralıyla dışa açılan arayüzü.
  Rust tarafı (src/cpu.rs, src/calc.rs) bu kütüphaneyi yükler. }
library i4004core;

{$mode objfpc}{$H+}

uses
  i4004, hesapmak;

function i4004_state_size: LongWord; cdecl;
begin
  Result := SizeOf(TCpuState);
end;

function i4004_create: PI4004; cdecl;
begin
  New(Result);
  CpuInit(Result^);
end;

procedure i4004_destroy(Cpu: PI4004); cdecl;
begin
  if Cpu <> nil then
    Dispose(Cpu);
end;

procedure i4004_reset(Cpu: PI4004); cdecl;
begin
  CpuReset(Cpu^);
end;

function i4004_load_rom(Cpu: PI4004; Data: PByte; Len, Offset: LongWord): LongWord; cdecl;
begin
  Result := CpuLoadRom(Cpu^, Data, Len, Offset);
end;

function i4004_step(Cpu: PI4004): LongInt; cdecl;
begin
  Result := CpuStep(Cpu^);
end;

function i4004_run(Cpu: PI4004; MaxInstr: QWord): QWord; cdecl;
begin
  Result := CpuRun(Cpu^, MaxInstr);
end;

procedure i4004_get_state(Cpu: PI4004; out State: TCpuState); cdecl;
begin
  State := Cpu^.S;
end;

procedure i4004_set_test(Cpu: PI4004; Level: Byte); cdecl;
begin
  Cpu^.S.Test := Level and 1;
end;

function i4004_ram_char(Cpu: PI4004; Bank, Chip, Reg, Ch: LongWord): Byte; cdecl;
begin
  Result := Cpu^.Ram[Bank and 7, Chip and 3].Main[Reg and 3, Ch and 15];
end;

function i4004_ram_status(Cpu: PI4004; Bank, Chip, Reg, Index: LongWord): Byte; cdecl;
begin
  Result := Cpu^.Ram[Bank and 7, Chip and 3].Status[Reg and 3, Index and 3];
end;

function i4004_ram_port(Cpu: PI4004; Bank, Chip: LongWord): Byte; cdecl;
begin
  Result := Cpu^.Ram[Bank and 7, Chip and 3].Port;
end;

function i4004_rom_port(Cpu: PI4004; Chip: LongWord): Byte; cdecl;
begin
  Result := Cpu^.RomOut[Chip and 15];
end;

procedure i4004_set_rom_input(Cpu: PI4004; Chip: LongWord; Value: Byte); cdecl;
begin
  Cpu^.RomIn[Chip and 15] := Value and $F;
end;

procedure i4004_set_port_callback(Cpu: PI4004; Proc: TPortWriteProc; User: Pointer); cdecl;
begin
  Cpu^.OnPortWrite := Proc;
  Cpu^.User := User;
end;

{ --- hesap makinesi (hesapmak) --- }

function calc_create: PCalc; cdecl;
begin
  New(Result);
  CalcInit(Result^);
end;

procedure calc_destroy(Calc: PCalc); cdecl;
begin
  if Calc <> nil then
    Dispose(Calc);
end;

function calc_press(Calc: PCalc; Key: Byte): LongInt; cdecl;
begin
  Result := Ord(CalcPress(Calc^, Key));
end;

function calc_display(Calc: PCalc; Buf: PChar; Size: LongInt): LongInt; cdecl;
begin
  Result := CalcDisplay(Calc^, Buf, Size);
end;

function calc_last_cycles(Calc: PCalc): QWord; cdecl;
begin
  Result := Calc^.LastCycles;
end;

exports
  i4004_state_size        name 'i4004_state_size',
  i4004_create            name 'i4004_create',
  i4004_destroy           name 'i4004_destroy',
  i4004_reset             name 'i4004_reset',
  i4004_load_rom          name 'i4004_load_rom',
  i4004_step              name 'i4004_step',
  i4004_run               name 'i4004_run',
  i4004_get_state         name 'i4004_get_state',
  i4004_set_test          name 'i4004_set_test',
  i4004_ram_char          name 'i4004_ram_char',
  i4004_ram_status        name 'i4004_ram_status',
  i4004_ram_port          name 'i4004_ram_port',
  i4004_rom_port          name 'i4004_rom_port',
  i4004_set_rom_input     name 'i4004_set_rom_input',
  i4004_set_port_callback name 'i4004_set_port_callback',
  calc_create             name 'calc_create',
  calc_destroy            name 'calc_destroy',
  calc_press              name 'calc_press',
  calc_display            name 'calc_display',
  calc_last_cycles        name 'calc_last_cycles';

begin
end.
