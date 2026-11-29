{ Android uygulaması (android/) için JNI köprüsü: com.i4004pas.hesap.Calculator
  sınıfının native yöntemleri. 4004 çekirdeği ve hesap makinesi yazılımı bu
  kütüphanenin içindedir. }
library hesapjni;

{$mode objfpc}{$H+}

uses
  jni, hesapmak;

var
  Calc: TCalc;
  Ready: Boolean = False;

procedure Prepare;
begin
  if not Ready then
  begin
    CalcInit(Calc);
    Ready := True;
  end;
end;

{ Tuşa basar; tuşun işlenmesi için harcanan 4004 makine çevrimini döndürür.
  Yazılım tuşu onaylamazsa -1 döner. }
function Java_com_i4004pas_hesap_Calculator_press(Env: PJNIEnv; Cls: jclass;
  Key: jint): jlong; cdecl;
begin
  Prepare;
  if CalcPress(Calc, Byte(Key)) then
    Result := jlong(Calc.LastCycles)
  else
    Result := -1;
end;

function Java_com_i4004pas_hesap_Calculator_display(Env: PJNIEnv; Cls: jclass): jstring; cdecl;
var
  Buf: array[0..DISPLAY_BUF - 1] of Char;
begin
  Prepare;
  CalcDisplay(Calc, @Buf[0], SizeOf(Buf));
  Result := Env^^.NewStringUTF(Env, @Buf[0]);
end;

exports
  Java_com_i4004pas_hesap_Calculator_press,
  Java_com_i4004pas_hesap_Calculator_display;

begin
end.
