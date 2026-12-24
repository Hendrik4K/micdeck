; The look of the Windows setup: a Windows 11 wizard like the other
; Hendrik4K setups (installer template §3, reference IcueAuraBridge
; setup/Ui.cs). NSIS stays the engine; its own buttons and texts are hidden
; and every page is drawn from plain controls:
;   - texts are static controls with the Segoe UI Variable fonts,
;   - everything round (icons, check boxes, flags) is a picture from
;     packaging/windows/setup (make_setup_images.py), one set per theme
;     and display scale,
;   - buttons are two rounded static controls (frame and face) that the
;     page timer lights up under the mouse.
; Sizes are in pixels at 100 % and scaled with the window's DPI.
; Everything is a macro with the prefix "" (setup) or "un." (uninstaller),
; because NSIS keeps the functions of both apart.

!include LogicLib.nsh
!include nsDialogs.nsh
!include WinMessages.nsh

; Window at 100 %: the same as the Aura setup.
!define UI_W 600
!define UI_H 484
!define UI_HEAD 64
!define UI_FOOT 54
!define UI_SIDE 164

; Colours of IcueAuraBridge setup/Ui.cs (dark and light).
!define D_bg 0x272727
!define D_header 0x2B2B2B
!define D_footer 0x202020
!define D_line 0x3A3A3A
!define D_card 0x373737
!define D_cardhi 0x3F3F3F
!define D_cardline 0x454545
!define D_fore 0xFFFFFF
!define D_muted 0xA6A6A6
!define D_accent 0x4CC2FF
!define D_accenthi 0x62CDFF
!define D_onaccent 0x000000
!define D_bad 0xFF99A4
!define L_bg 0xFBFBFB
!define L_header 0xFFFFFF
!define L_footer 0xF3F3F3
!define L_line 0xE5E5E5
!define L_card 0xFDFDFD
!define L_cardhi 0xF3F3F3
!define L_cardline 0xD0D0D0
!define L_fore 0x1B1B1B
!define L_muted 0x5F5F5F
!define L_accent 0x005FB8
!define L_accenthi 0x196EBF
!define L_onaccent 0xFFFFFF
!define L_bad 0xC42B1C

; Control styles: WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, plus
!define ST_TEXT 0x54000180 ; SS_NOTIFY | SS_NOPREFIX (word wrap)
!define ST_PIC 0x5400010E  ; SS_NOTIFY | SS_BITMAP
!define ST_BOX 0x54000100  ; SS_NOTIFY
!define ST_BTN 0x54000381  ; SS_NOTIFY | SS_NOPREFIX | SS_CENTER | SS_CENTERIMAGE
!define /ifndef STM_SETIMAGE 0x172
!define NOTIFY_OUTER_NEXT 0x408

Var Dark
Var Lang
Var Dpi
Var Ui
Var CW
Var CH
Var FH
Var Dlg
Var Raw
Var Y
Var BX
Var Blocked
Var Hot
Var HotRaw
Var B1
Var B1b
Var B1k
Var B2
Var B2b
Var B2k
Var B3
Var B3b
Var B3k
Var Rep
Var RowX
Var RowKey
Var RowAddr
Var RowPic
Var RowGap
Var Reveal
Var RevealN
Var RevealT
Var FaceText
Var FaceBold
Var FaceDisp
Var F_title
Var F_sub
Var F_text
Var F_bold
Var F_bullet
Var F_small
Var F_btn
Var F_disp
Var I_side
Var I_head
Var I_ok
Var I_warn
Var I_bad
Var I_todo
Var I_busy
Var I_bigok
Var I_bigbad
Var I_boxon
Var I_boxoff
Var I_radon
Var I_radoff
Var I_de
Var I_deoff
Var I_gb
Var I_gboff
Var I_rep
Var I_rephot

; Text in the current language.
!macro T OUT KEY
  ${If} $Lang == "de"
    StrCpy ${OUT} "${de_${KEY}}"
  ${Else}
    StrCpy ${OUT} "${en_${KEY}}"
  ${EndIf}
!macroend

; Design pixels (100 %) to device pixels.
!macro Px OUT V
  IntOp ${OUT} ${V} * $Dpi
  IntOp ${OUT} ${OUT} + 48
  IntOp ${OUT} ${OUT} / 96
!macroend
!define Px "!insertmacro Px"

; SetCtlColors only takes fixed colours, so each theme has its own line.
!macro Col H FG BG
  ${If} $Dark = 1
    SetCtlColors ${H} ${D_${FG}} ${D_${BG}}
  ${Else}
    SetCtlColors ${H} ${L_${FG}} ${L_${BG}}
  ${EndIf}
!macroend
!macro PaintRole ROLE FG BG
  ${ElseIf} $R5 == "${ROLE}"
    !insertmacro Col $R6 ${FG} ${BG}
!macroend

!macro Bmp VAR NAME
  System::Call 'user32::LoadImageW(p 0, w "$Ui\${NAME}.bmp", i 0, i 0, i 0, i 0x10) p.r0'
  StrCpy ${VAR} $0
!macroend

!macro UiFiles THEME SCALE
  File "${UIDIR}\setup\${THEME}-${SCALE}\*.bmp"
!macroend

!macro Font OUT FACE PT10 WEIGHT
  IntOp $R0 ${PT10} * $Dpi
  IntOp $R0 $R0 + 360
  IntOp $R0 $R0 / 720
  IntOp $R0 0 - $R0
  System::Call 'gdi32::CreateFontW(i R0, i 0, i 0, i 0, i ${WEIGHT}, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "${FACE}") p.R1'
  StrCpy ${OUT} $R1
!macroend

; Options every setup understands: --theme=dark|light, --lang=de|en.
!macro UiOptions
  ReadRegDWORD $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "AppsUseLightTheme"
  ${If} $0 == "0"
    StrCpy $Dark 1
  ${Else}
    StrCpy $Dark 0
  ${EndIf}
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "--theme=" $0
  ${IfNot} ${Errors}
    ${If} $0 == "dark"
      StrCpy $Dark 1
    ${ElseIf} $0 == "light"
      StrCpy $Dark 0
    ${EndIf}
  ${EndIf}
  ClearErrors
  ${GetOptions} $R0 "--lang=" $0
  ${IfNot} ${Errors}
    ${If} $0 == "de"
    ${OrIf} $0 == "en"
      StrCpy $Lang $0
    ${EndIf}
  ${EndIf}
  ${If} $Lang == ""
    ; The language of Windows: German for German, English otherwise.
    System::Call 'kernel32::GetUserDefaultUILanguage() i.r0'
    IntOp $0 $0 & 0x3FF
    ${If} $0 = 7
      StrCpy $Lang "de"
    ${Else}
      StrCpy $Lang "en"
    ${EndIf}
  ${EndIf}
  ${If} $Lang == "de"
    StrCpy $LANGUAGE 1031
  ${Else}
    StrCpy $LANGUAGE 1033
  ${EndIf}
!macroend

!macro UI_FUNCS UN

; Prepare the window: size, theme, fonts and pictures. From .onGUIInit.
Function ${UN}UiInit
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i.r0'
  ${If} $0 < 96
    StrCpy $0 96
  ${EndIf}
  StrCpy $Dpi $0
  IntOp $1 $Dpi * 100
  IntOp $1 $1 / 96

  InitPluginsDir
  StrCpy $Ui "$PLUGINSDIR\ui"
  SetOutPath $Ui
  ${If} $Dark = 1
    ${If} $1 < 113
      !insertmacro UiFiles dark 100
    ${ElseIf} $1 < 138
      !insertmacro UiFiles dark 125
    ${ElseIf} $1 < 163
      !insertmacro UiFiles dark 150
    ${ElseIf} $1 < 188
      !insertmacro UiFiles dark 175
    ${Else}
      !insertmacro UiFiles dark 200
    ${EndIf}
  ${Else}
    ${If} $1 < 113
      !insertmacro UiFiles light 100
    ${ElseIf} $1 < 138
      !insertmacro UiFiles light 125
    ${ElseIf} $1 < 163
      !insertmacro UiFiles light 150
    ${ElseIf} $1 < 188
      !insertmacro UiFiles light 175
    ${Else}
      !insertmacro UiFiles light 200
    ${EndIf}
  ${EndIf}
  SetOutPath $TEMP

  !insertmacro Bmp $I_side side
  !insertmacro Bmp $I_head head
  !insertmacro Bmp $I_ok ok
  !insertmacro Bmp $I_warn warn
  !insertmacro Bmp $I_bad bad
  !insertmacro Bmp $I_todo todo
  !insertmacro Bmp $I_busy busy
  !insertmacro Bmp $I_bigok bigok
  !insertmacro Bmp $I_bigbad bigbad
  !insertmacro Bmp $I_boxon boxon
  !insertmacro Bmp $I_boxoff boxoff
  !insertmacro Bmp $I_radon radioon
  !insertmacro Bmp $I_radoff radiooff
  !insertmacro Bmp $I_de flagde
  !insertmacro Bmp $I_deoff flagdeoff
  !insertmacro Bmp $I_gb flaggb
  !insertmacro Bmp $I_gboff flaggboff
  !insertmacro Bmp $I_rep report
  !insertmacro Bmp $I_rephot reporthot

  ; Segoe UI Variable comes with Windows 11; Windows 10 has Segoe UI.
  ${If} ${FileExists} "$FONTS\SegUIVar.ttf"
    StrCpy $FaceText "Segoe UI Variable Text"
    StrCpy $FaceBold "Segoe UI Variable Text Semibold"
    StrCpy $FaceDisp "Segoe UI Variable Display Semib"
  ${Else}
    StrCpy $FaceText "Segoe UI"
    StrCpy $FaceBold "Segoe UI Semibold"
    StrCpy $FaceDisp "Segoe UI Semibold"
  ${EndIf}
  !insertmacro Font $F_title $FaceBold 100 600
  !insertmacro Font $F_sub $FaceText 95 400
  !insertmacro Font $F_text $FaceText 100 400
  !insertmacro Font $F_bold $FaceBold 100 600
  !insertmacro Font $F_bullet $FaceText 95 400
  !insertmacro Font $F_small $FaceText 90 400
  !insertmacro Font $F_btn $FaceText 95 400
  !insertmacro Font $F_disp $FaceDisp 150 600

  ; Dark title bar in dark mode.
  ${If} $Dark = 1
    System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
  ${EndIf}

  ; Window size from the client area, centred on its screen.
  ${Px} $CW ${UI_W}
  ${Px} $CH ${UI_H}
  ${Px} $FH ${UI_FOOT}
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -16) i.r1'
  System::Call 'user32::GetWindowLongW(p $HWNDPARENT, i -20) i.r2'
  System::Call '*(i 0, i 0, i $CW, i $CH) p.r5'
  System::Call 'user32::AdjustWindowRectExForDpi(p r5, i r1, i 0, i r2, i $Dpi)'
  System::Call '*$5(i .r6, i .r7, i .r8, i .r9)'
  System::Free $5
  IntOp $8 $8 - $6
  IntOp $9 $9 - $7
  System::Call 'user32::MonitorFromWindow(p $HWNDPARENT, i 2) p.r1'
  System::Call '*(i 40, i 0, i 0, i 0, i 0, i 0, i 0, i 0, i 0, i 0) p.r2'
  System::Call 'user32::GetMonitorInfoW(p r1, p r2)'
  System::Call '*$2(i, i, i, i, i, i .r3, i .r4, i .r5, i .r6)'
  System::Free $2
  IntOp $5 $5 - $3
  IntOp $5 $5 - $8
  IntOp $5 $5 / 2
  IntOp $5 $5 + $3
  IntOp $6 $6 - $4
  IntOp $6 $6 - $9
  IntOp $6 $6 / 2
  IntOp $6 $6 + $4
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r5, i r6, i r8, i r9, i 0x14)'
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i 0, i $CW, i $CH, i 0x14)'
  Call ${UN}HideOuter
FunctionEnd

; NSIS's own buttons and texts stay hidden; Enter and Esc still reach them.
Function ${UN}HideOuter
  StrCpy $0 0
  ${Do}
    FindWindow $0 "" "" $HWNDPARENT $0
    ${If} $0 = 0
      ${Break}
    ${EndIf}
    System::Call 'user32::GetDlgCtrlID(p r0) i.r1'
    System::Call 'user32::GetClassNameW(p r0, w .r2, i 64)'
    ${If} $1 != 1018
    ${AndIf} $2 != "#32770"
      ShowWindow $0 ${SW_HIDE}
    ${EndIf}
  ${Loop}
FunctionEnd

; $R6 control, $R5 "text.background" colour pair.
Function ${UN}Paint
  ${If} $R5 == ""
    Return
  !insertmacro PaintRole "bg.bg" bg bg
  !insertmacro PaintRole "fore.bg" fore bg
  !insertmacro PaintRole "muted.bg" muted bg
  !insertmacro PaintRole "bad.bg" bad bg
  !insertmacro PaintRole "accent.bg" accent bg
  !insertmacro PaintRole "fore.header" fore header
  !insertmacro PaintRole "header.header" header header
  !insertmacro PaintRole "line.line" line line
  !insertmacro PaintRole "footer.footer" footer footer
  !insertmacro PaintRole "accent.accent" accent accent
  !insertmacro PaintRole "accenthi.accenthi" accenthi accenthi
  !insertmacro PaintRole "onaccent.accent" onaccent accent
  !insertmacro PaintRole "onaccent.accenthi" onaccent accenthi
  !insertmacro PaintRole "fore.card" fore card
  !insertmacro PaintRole "fore.cardhi" fore cardhi
  !insertmacro PaintRole "muted.card" muted card
  !insertmacro PaintRole "cardline.cardline" cardline cardline
  ${EndIf}
FunctionEnd

; $R0 text, $R1 font, $R3 width -> $R4 height of the wrapped text.
Function ${UN}Measure
  System::Call 'user32::GetDC(p $Dlg) p.r5'
  System::Call 'gdi32::SelectObject(p r5, p R1) p.r6'
  System::Call '*(i 0, i 0, i R3, i 0) p.r7'
  System::Call 'user32::DrawTextW(p r5, w R0, i -1, p r7, i 0xC10)'
  System::Call '*$7(i, i, i, i .R4)'
  System::Free $7
  System::Call 'gdi32::SelectObject(p r5, p r6)'
  System::Call 'user32::ReleaseDC(p $Dlg, p r5)'
FunctionEnd

; $R0 text, $R1 font -> $R4 width on one line.
Function ${UN}MeasureW
  System::Call 'user32::GetDC(p $Dlg) p.r5'
  System::Call 'gdi32::SelectObject(p r5, p R1) p.r6'
  System::Call '*(i 0, i 0, i 0, i 0) p.r7'
  System::Call 'user32::DrawTextW(p r5, w R0, i -1, p r7, i 0xC20)'
  System::Call '*$7(i, i, i .R4, i)'
  System::Free $7
  System::Call 'gdi32::SelectObject(p r5, p r6)'
  System::Call 'user32::ReleaseDC(p $Dlg, p r5)'
FunctionEnd

; A static control at $R2,$R8 sized $R3 x $R4 with style $R7 and text $R0.
Function ${UN}Make
  ${If} $Raw = 1
    System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w R0, i R7, i R2, i R8, i R3, i R4, p $Dlg, p 0, p 0, p 0) p.R6'
  ${Else}
    nsDialogs::CreateControl STATIC $R7 0 $R2 $R8 $R3 $R4 $R0
    Pop $R6
  ${EndIf}
FunctionEnd

; Text $R0 in font $R1 at x $R2, top $Y, width $R3, colours $R5.
; -> $R6 control, $R4 height. $Y stays.
Function ${UN}Label
  Call ${UN}Measure
  StrCpy $R8 $Y
  StrCpy $R7 ${ST_TEXT}
  Call ${UN}Make
  SendMessage $R6 ${WM_SETFONT} $R1 0
  Call ${UN}Paint
FunctionEnd

; Picture $R9 at $R2,$R8 -> $R6.
Function ${UN}Pic
  Push $R0
  Push $R3
  Push $R4
  StrCpy $R0 ""
  StrCpy $R3 0
  StrCpy $R4 0
  StrCpy $R7 ${ST_PIC}
  Call ${UN}Make
  SendMessage $R6 ${STM_SETIMAGE} 0 $R9
  Pop $R4
  Pop $R3
  Pop $R0
FunctionEnd

; Filled area $R2,$R8 sized $R3 x $R4 in colours $R5 -> $R6.
Function ${UN}Box
  Push $R0
  StrCpy $R0 ""
  StrCpy $R7 ${ST_BOX}
  Call ${UN}Make
  Call ${UN}Paint
  Pop $R0
FunctionEnd

Function ${UN}ToBottom
  System::Call 'user32::SetWindowPos(p R6, p 1, i 0, i 0, i 0, i 0, i 0x13)'
FunctionEnd

; Every page starts here.
Function ${UN}PageStart
  nsDialogs::Create 1018
  Pop $Dlg
  StrCpy $Raw 0
  StrCpy $R6 $Dlg
  StrCpy $R5 "bg.bg"
  Call ${UN}Paint
  StrCpy $B1 0
  StrCpy $B2 0
  StrCpy $B3 0
  StrCpy $Rep 0
  StrCpy $Hot 0
  StrCpy $HotRaw 0
  StrCpy $Blocked 0
  StrCpy $RevealN 0
  IntOp $BX $CW - 0
  ${Px} $0 16
  IntOp $BX $BX - $0
  Call ${UN}HideOuter
FunctionEnd

; Header band: Push subtitle, Push title.
Function ${UN}Header
  Pop $R0
  ${Px} $R2 28
  ${Px} $Y 14
  ${Px} $R3 500
  StrCpy $R1 $F_title
  StrCpy $R5 "fore.header"
  Call ${UN}Label
  Pop $R0
  ${Px} $R2 42
  ${Px} $Y 36
  StrCpy $R1 $F_sub
  Call ${UN}Label
  ${Px} $R2 540
  ${Px} $R8 12
  StrCpy $R9 $I_head
  Call ${UN}Pic
  StrCpy $R2 0
  ${Px} $R8 ${UI_HEAD}
  StrCpy $R3 $CW
  ${Px} $R4 1
  StrCpy $R5 "line.line"
  Call ${UN}Box
  Call ${UN}ToBottom
  StrCpy $R8 0
  ${Px} $R4 ${UI_HEAD}
  StrCpy $R5 "header.header"
  Call ${UN}Box
  Call ${UN}ToBottom
  ${Px} $Y 82
FunctionEnd

; Footer band with its line: at the end of a page, behind the buttons.
Function ${UN}Footer
  StrCpy $R2 0
  IntOp $R8 $CH - $FH
  StrCpy $R3 $CW
  ${Px} $R4 1
  StrCpy $R5 "line.line"
  Call ${UN}Box
  Call ${UN}ToBottom
  StrCpy $R4 $FH
  StrCpy $R5 "footer.footer"
  Call ${UN}Box
  Call ${UN}ToBottom
FunctionEnd

; Button face and frame. $R0 text, $R2 x, $R4 width, $R5 kind
; (p main, s other, d main but not available yet), $R9 click handler.
Function ${UN}BtnAt
  Push $R5
  IntOp $R8 $CH - $FH
  ${Px} $1 12
  IntOp $R8 $R8 + $1
  ${Px} $1 30
  ; face, one pixel inside the frame
  Push $R2
  Push $R4
  IntOp $R2 $R2 + 1
  IntOp $R8 $R8 + 1
  IntOp $R3 $R4 - 2
  IntOp $R4 $1 - 2
  StrCpy $R7 ${ST_BTN}
  Call ${UN}Make
  StrCpy $2 $R6
  SendMessage $2 ${WM_SETFONT} $F_btn 0
  IntOp $3 $R3 + 1
  IntOp $4 $R4 + 1
  ${Px} $5 7
  System::Call 'gdi32::CreateRoundRectRgn(i 0, i 0, i r3, i r4, i r5, i r5) p.r6'
  System::Call 'user32::SetWindowRgn(p r2, p r6, i 1)'
  Pop $R4
  Pop $R2
  ; frame
  IntOp $R8 $R8 - 1
  StrCpy $R3 $R4
  StrCpy $R4 $1
  Push $R0
  StrCpy $R0 ""
  StrCpy $R7 ${ST_BOX}
  Call ${UN}Make
  Pop $R0
  StrCpy $3 $R6
  IntOp $4 $R3 + 1
  IntOp $5 $R4 + 1
  ${Px} $6 8
  System::Call 'gdi32::CreateRoundRectRgn(i 0, i 0, i r4, i r5, i r6, i r6) p.r7'
  System::Call 'user32::SetWindowRgn(p r3, p r7, i 1)'
  Call ${UN}ToBottom
  Pop $R5
  ${If} $B1 = 0
    StrCpy $B1 $2
    StrCpy $B1b $3
    StrCpy $B1k $R5
    StrCpy $R7 1
  ${ElseIf} $B2 = 0
    StrCpy $B2 $2
    StrCpy $B2b $3
    StrCpy $B2k $R5
    StrCpy $R7 2
  ${Else}
    StrCpy $B3 $2
    StrCpy $B3b $3
    StrCpy $B3k $R5
    StrCpy $R7 3
  ${EndIf}
  StrCpy $R8 0
  Push $2
  Push $3
  Call ${UN}BtnStyle
  Pop $3
  Pop $2
  ${If} $R5 != "d"
    nsDialogs::OnClick $2 $R9
    nsDialogs::OnClick $3 $R9
  ${EndIf}
  StrCpy $R6 $2
FunctionEnd

; Width of a button with text $R0 -> $R4.
Function ${UN}BtnWidth
  StrCpy $R1 $F_btn
  Call ${UN}MeasureW
  ${Px} $0 28
  IntOp $R4 $R4 + $0
  ${Px} $0 92
  ${If} $R4 < $0
    StrCpy $R4 $0
  ${EndIf}
FunctionEnd

; Next button from the right: $R0 text, $R5 kind, $R9 handler.
Function ${UN}BtnR
  Call ${UN}BtnWidth
  IntOp $BX $BX - $R4
  StrCpy $R2 $BX
  Call ${UN}BtnAt
  ${Px} $0 8
  IntOp $BX $BX - $0
FunctionEnd

!if "${UN}" == ""
; "Abbrechen" at the left (from page two on).
Function ${UN}BtnCancelLeft
  !insertmacro T $R0 cancel
  Call ${UN}BtnWidth
  ${Px} $R2 16
  StrCpy $R5 "s"
  GetFunctionAddress $R9 ${UN}OnCancel
  Call ${UN}BtnAt
FunctionEnd
!endif

; Colours of button $R7 (1..3), lit if $R8 = 1.
Function ${UN}BtnStyle
  ${If} $R7 = 1
    StrCpy $0 $B1
    StrCpy $1 $B1b
    StrCpy $2 $B1k
  ${ElseIf} $R7 = 2
    StrCpy $0 $B2
    StrCpy $1 $B2b
    StrCpy $2 $B2k
  ${Else}
    StrCpy $0 $B3
    StrCpy $1 $B3b
    StrCpy $2 $B3k
  ${EndIf}
  Push $R5
  Push $R6
  ${If} $2 == "p"
    StrCpy $R6 $0
    ${If} $R8 = 1
      StrCpy $R5 "onaccent.accenthi"
    ${Else}
      StrCpy $R5 "onaccent.accent"
    ${EndIf}
    Call ${UN}Paint
    StrCpy $R6 $1
    ${If} $R8 = 1
      StrCpy $R5 "accenthi.accenthi"
    ${Else}
      StrCpy $R5 "accent.accent"
    ${EndIf}
    Call ${UN}Paint
  ${ElseIf} $2 == "s"
    StrCpy $R6 $0
    ${If} $R8 = 1
      StrCpy $R5 "fore.cardhi"
    ${Else}
      StrCpy $R5 "fore.card"
    ${EndIf}
    Call ${UN}Paint
    StrCpy $R6 $1
    StrCpy $R5 "cardline.cardline"
    Call ${UN}Paint
  ${Else}
    StrCpy $R6 $0
    StrCpy $R5 "muted.card"
    Call ${UN}Paint
    StrCpy $R6 $1
    StrCpy $R5 "cardline.cardline"
    Call ${UN}Paint
  ${EndIf}
  System::Call 'user32::InvalidateRect(p r0, p 0, i 1)'
  System::Call 'user32::InvalidateRect(p r1, p 0, i 1)'
  Pop $R6
  Pop $R5
FunctionEnd

; Timer of every page: lights the button under the mouse, shows the
; check rows one after another.
Function ${UN}OnTick
  ${If} $RevealN > 0
    IntOp $RevealT $RevealT + 1
    ${If} $RevealT >= 3
    ${AndIf} $Reveal < $RevealN
      StrCpy $RevealT 0
      IntOp $Reveal $Reveal + 1
      Call ${UN}RevealRow
    ${EndIf}
  ${EndIf}
  System::Call '*(i 0, i 0) p.r5'
  System::Call 'user32::GetCursorPos(p r5)'
  System::Call '*$5(i .r6, i .r7)'
  System::Free $5
  System::Call 'user32::WindowFromPoint(i r6, i r7) p.r8'
  ${If} $8 = $HotRaw
    Return
  ${EndIf}
  StrCpy $HotRaw $8
  StrCpy $9 0
  ${If} $B1 <> 0
  ${AndIf} $B1k != "d"
    ${If} $8 = $B1
    ${OrIf} $8 = $B1b
      StrCpy $9 1
    ${EndIf}
  ${EndIf}
  ${If} $B2 <> 0
  ${AndIf} $B2k != "d"
    ${If} $8 = $B2
    ${OrIf} $8 = $B2b
      StrCpy $9 2
    ${EndIf}
  ${EndIf}
  ${If} $B3 <> 0
  ${AndIf} $B3k != "d"
    ${If} $8 = $B3
    ${OrIf} $8 = $B3b
      StrCpy $9 3
    ${EndIf}
  ${EndIf}
  ${If} $Rep <> 0
  ${AndIf} $8 = $Rep
    StrCpy $9 9
  ${EndIf}
  ${If} $9 = $Hot
    Return
  ${EndIf}
  ${If} $Hot = 9
    SendMessage $Rep ${STM_SETIMAGE} 0 $I_rep
  ${ElseIf} $Hot <> 0
    StrCpy $R7 $Hot
    StrCpy $R8 0
    Call ${UN}BtnStyle
  ${EndIf}
  StrCpy $Hot $9
  ${If} $Hot = 9
    SendMessage $Rep ${STM_SETIMAGE} 0 $I_rephot
  ${ElseIf} $Hot <> 0
    StrCpy $R7 $Hot
    StrCpy $R8 1
    Call ${UN}BtnStyle
  ${EndIf}
FunctionEnd

Function ${UN}StartTimer
  GetFunctionAddress $0 ${UN}OnTick
  nsDialogs::CreateTimer $0 50
FunctionEnd

Function ${UN}OnNext
  Pop $0
  ${If} $Blocked = 1
    Return
  ${EndIf}
  SendMessage $HWNDPARENT ${NOTIFY_OUTER_NEXT} 1 0
FunctionEnd

!if "${UN}" == ""
Function ${UN}OnBack
  Pop $0
  SendMessage $HWNDPARENT ${NOTIFY_OUTER_NEXT} -1 0
FunctionEnd
!endif

Function ${UN}OnCancel
  Pop $0
  SendMessage $HWNDPARENT ${WM_COMMAND} 2 0
FunctionEnd

; A row: picture $R9 at $RowX, title $R0 (bold), detail $R7 (may be "")
; below, at $Y. With $RowAddr set, a click anywhere on the row calls it
; with the row's key $RowKey. -> $RowPic; $Y moves below the row.
Function ${UN}Row
  Push $R7
  ${Px} $R2 $RowX
  StrCpy $R8 $Y
  ${Px} $0 1
  IntOp $R8 $R8 - $0
  Call ${UN}Pic
  StrCpy $RowPic $R6
  Call ${UN}RowBind
  ${Px} $0 30
  IntOp $R2 $R2 + $0
  IntOp $R3 $CW - $R2
  ${Px} $0 32
  IntOp $R3 $R3 - $0
  StrCpy $R1 $F_bold
  StrCpy $R5 "fore.bg"
  Call ${UN}Label
  Call ${UN}RowBind
  IntOp $Y $Y + $R4
  Pop $R0
  ${If} $R0 != ""
    ${Px} $0 2
    IntOp $Y $Y + $0
    StrCpy $R1 $F_small
    StrCpy $R5 "muted.bg"
    Call ${UN}Label
    Call ${UN}RowBind
    IntOp $Y $Y + $R4
  ${EndIf}
  ${Px} $0 $RowGap
  IntOp $Y $Y + $0
FunctionEnd

Function ${UN}RowBind
  ${If} $RowAddr != 0
  ${AndIf} $Raw = 0
    nsDialogs::SetUserData $R6 $RowKey
    nsDialogs::OnClick $R6 $RowAddr
  ${EndIf}
FunctionEnd

; A paragraph $R0 in font $R1 and colours $R5 at x $R2 (100 %), width to
; the right margin; $Y moves below it plus $R9 design pixels.
Function ${UN}Para
  ${Px} $R2 $R2
  IntOp $R3 $CW - $R2
  ${Px} $0 30
  IntOp $R3 $R3 - $0
  Call ${UN}Label
  IntOp $Y $Y + $R4
  ${Px} $0 $R9
  IntOp $Y $Y + $0
FunctionEnd

; Bullet line $R0 under "Das passiert jetzt:".
Function ${UN}Bullet
  StrCpy $R0 "•  $R0"
  StrCpy $R1 $F_bullet
  StrCpy $R5 "muted.bg"
  StrCpy $R2 37
  StrCpy $R9 4
  Call ${UN}Para
FunctionEnd

; The side picture of the welcome and the last page.
Function ${UN}Side
  StrCpy $R2 0
  StrCpy $R8 0
  StrCpy $R9 $I_side
  Call ${UN}Pic
FunctionEnd

!macroend
