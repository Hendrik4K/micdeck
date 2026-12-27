; The pages and steps of the MicDeck setup (see installer.nsi).
;
; Setup:        Welcome > Requirements > Installation type > [Customize]
;               > running > done.
; Started again with the same version: Maintenance (Change, Repair,
; Remove) > [Customize | Remove] > running > done.
; Uninstaller ("Apps"): Remove > running > done.
;
; Rules of the shared installer template: looking has no side effects,
; changes only after a click, settings survive updates (backed up and
; checked first), a running MicDeck is asked to quit and started again,
; a desktop icon the user deleted is not brought back by Change or Repair.

Var Job        ; install, update, change, repair, remove
Var Maint      ; 1: this version is installed already
Var InstVer
Var InstQuit   ; 1: the installed MicDeck understands --quit
Var WasRunning
Var WvVer
Var Build
Var Demo
Var DemoAs
Var Silent
Var LogH
Var Failed
Var Running
Var Mode       ; quick or custom
Var Sel
Var SelC
Var SelM
Var QStart     ; quick setup: Start menu entry
Var QDesk      ; quick setup: desktop icon
Var HasStart
Var HasDesk
Var OptStart
Var OptDesk
Var OptRun
Var OptOpen
Var DelData
Var CbStart
Var CbDesk
Var CbRun
Var CbData
Var CbOpen
Var RowP1
Var RowP2
Var RowP3
Var RowV1
Var RowV2
Var RowV3
Var PrimBtn
Var CkBlock
Var RevY
Var CkT1
Var CkT2
Var CkT3
Var CkT4
Var CkT5
Var CkD1
Var CkD2
Var CkD3
Var CkD4
Var CkD5
Var CkI1
Var CkI2
Var CkI3
Var CkI4
Var CkI5
Var S_quit
Var S_backup
Var S_files
Var S_wv
Var S_links
Var S_apps
Var S_start
Var S_rfiles
Var S_rlinks
Var S_rapps
Var S_rdata
Var StN
Var StD
Var PgF
Var PgW
Var PgH
Var PgStep

!define SETTINGSDIR "$APPDATA\micdeck"
!define LOGFILE "$TEMP\${PRODUCTNAME}-Setup.log"

!macro Log TEXT
  ${If} $LogH != ""
    FileWriteUTF16LE $LogH "${TEXT}$\r$\n"
  ${EndIf}
!macroend

!macro LogOpen
  FileOpen $LogH "${LOGFILE}" w
  ${If} $LogH != ""
    FileWriteWord $LogH 0xFEFF
  ${EndIf}
  ReadRegStr $Build HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentBuildNumber"
  !insertmacro Log "${PRODUCTNAME} setup ${VERSION}, Windows build $Build, language $Lang"
!macroend

; Steps on the running page. From the setup's worker thread: only messages
; to the controls of the page, which the page's thread draws.
!macro StepBusy KEY
  !insertmacro Log "step ${KEY}"
  ${If} $S_${KEY} <> 0
    SendMessage $S_${KEY} ${STM_SETIMAGE} 0 $I_busy
  ${EndIf}
!macroend

!macro StepOk KEY
  !insertmacro Log "  ok"
  ${If} $S_${KEY} <> 0
    SendMessage $S_${KEY} ${STM_SETIMAGE} 0 $I_ok
    IntOp $StD $StD + 1
    IntOp $R8 $CW * $StD
    IntOp $R8 $R8 / $StN
    ${Do}
      IntOp $PgW $PgW + $PgStep
      ${If} $PgW > $R8
        StrCpy $PgW $R8
      ${EndIf}
      System::Call 'user32::SetWindowPos(p $PgF, p 0, i 0, i 0, i $PgW, i $PgH, i 0x16)'
      Sleep 12
    ${LoopUntil} $PgW >= $R8
    Sleep 120
  ${EndIf}
!macroend

!macro Fail KEY
  StrCpy $Failed "${KEY}"
  !insertmacro Log "  FAILED"
  ${If} $S_${KEY} <> 0
    SendMessage $S_${KEY} ${STM_SETIMAGE} 0 $I_bad
  ${EndIf}
!macroend

!macro StepRow UN KEY
  !insertmacro T $R0 st_${KEY}
  StrCpy $R7 ""
  StrCpy $R9 $I_todo
  Call ${UN}Row
  StrCpy $S_${KEY} $RowPic
  IntOp $StN $StN + 1
!macroend

; Removal, from the setup (Maintenance > Remove) and from the uninstaller.
!macro RemoveAll UN END
  nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 = 0
    !insertmacro StepBusy quit
    Call ${UN}StopApp
    ${If} $0 <> 1
      !insertmacro Fail quit
      Goto ${END}
    ${EndIf}
    !insertmacro StepOk quit
  ${EndIf}

  !insertmacro StepBusy rfiles
  Delete "$INSTDIR\${MAINBINARYNAME}.exe"
  !insertmacro DeleteExtras
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro Fail rfiles
    Goto ${END}
  ${EndIf}
  !insertmacro StepOk rfiles

  !insertmacro StepBusy rlinks
  !insertmacro DeleteAppUserModelId
  StrCpy $R2 "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  Call ${UN}DropLink
  StrCpy $R2 "$DESKTOP\${PRODUCTNAME}.lnk"
  Call ${UN}DropLink
  !insertmacro StepOk rlinks

  !insertmacro StepBusy rapps
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
  DeleteRegKey HKCU "${MANUPRODUCTKEY}"
  DeleteRegKey /ifempty HKCU "${MANUKEY}"
  !insertmacro StepOk rapps

  ${If} $DelData = 1
    !insertmacro StepBusy rdata
    RMDir /r "${SETTINGSDIR}"
    RMDir /r "$APPDATA\${BUNDLEID}"
    RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
    ${If} ${FileExists} "${SETTINGSDIR}\*.*"
      !insertmacro Fail rdata
      Goto ${END}
    ${EndIf}
    !insertmacro StepOk rdata
  ${EndIf}
!macroend

; Pages and helpers both the setup and the uninstaller have.
!macro SHARED_PAGES UN

; Asks a running MicDeck to quit (like "Quit" in its menu) and only ends
; it the hard way if it is still there after five seconds.
; -> $0 = 1 when no MicDeck runs any more.
Function ${UN}StopApp
  nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 <> 0
    StrCpy $0 1
    Return
  ${EndIf}
  ${If} $InstQuit = 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro Log "  asking ${PRODUCTNAME} to quit"
    Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --quit'
    ${For} $1 1 50
      Sleep 100
      nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
      Pop $0
      ${If} $0 <> 0
        StrCpy $0 1
        Return
      ${EndIf}
    ${Next}
  ${EndIf}
  !insertmacro Log "  ending ${PRODUCTNAME}"
  nsis_tauri_utils::KillProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $0
  ${For} $1 1 30
    Sleep 100
    nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 <> 0
      StrCpy $0 1
      Return
    ${EndIf}
  ${Next}
  StrCpy $0 0
FunctionEnd

; Deletes shortcut $R2 if it points to this MicDeck.
Function ${UN}DropLink
  ${If} ${FileExists} "$R2"
    !insertmacro IsShortcutTarget "$R2" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro UnpinShortcut "$R2"
      Delete "$R2"
    ${EndIf}
  ${EndIf}
FunctionEnd

Function ${UN}OnCheck
  Pop $0
  nsDialogs::GetUserData $0
  Pop $1
  ${If} $1 == "start"
    IntOp $OptStart $OptStart ^ 1
    StrCpy $2 $OptStart
    StrCpy $3 $CbStart
  ${ElseIf} $1 == "desk"
    IntOp $OptDesk $OptDesk ^ 1
    StrCpy $2 $OptDesk
    StrCpy $3 $CbDesk
  ${ElseIf} $1 == "run"
    IntOp $OptRun $OptRun ^ 1
    StrCpy $2 $OptRun
    StrCpy $3 $CbRun
  ${ElseIf} $1 == "data"
    IntOp $DelData $DelData ^ 1
    StrCpy $2 $DelData
    StrCpy $3 $CbData
  ${Else}
    IntOp $OptOpen $OptOpen ^ 1
    StrCpy $2 $OptOpen
    StrCpy $3 $CbOpen
  ${EndIf}
  ${If} $2 = 1
    SendMessage $3 ${STM_SETIMAGE} 0 $I_boxon
  ${Else}
    SendMessage $3 ${STM_SETIMAGE} 0 $I_boxoff
  ${EndIf}
FunctionEnd

; A check box row: key $RowKey, state $R8, title $R0, detail $R7 -> $RowPic.
Function ${UN}CheckRow
  ${If} $R8 = 1
    StrCpy $R9 $I_boxon
  ${Else}
    StrCpy $R9 $I_boxoff
  ${EndIf}
  GetFunctionAddress $RowAddr ${UN}OnCheck
  Call ${UN}Row
  StrCpy $RowAddr 0
FunctionEnd

; "Problem melden": a prepared GitHub issue, and the log selected in
; Explorer so it can be dragged into the issue.
Function ${UN}OnReport
  Pop $0
  ${If} $LogH != ""
    FileClose $LogH
    StrCpy $LogH ""
  ${EndIf}
  StrCpy $1 "$Failed"
  ${If} $1 == ""
    StrCpy $1 "none"
  ${EndIf}
  ExecShell "open" "${HOMEPAGE}/issues/new?title=Windows%20setup%20${VERSION}%3A%20$Job&body=Setup%3A%20${PRODUCTNAME}%20${VERSION}%0AWindows%20build%3A%20$Build%0AJob%3A%20$Job%0AFailed%20step%3A%20$1%0A%0AWhat%20happened%3A%0A%0A%0AThe%20setup%20log%20is%20%25TEMP%25%5C${PRODUCTNAME}-Setup.log%20(Explorer%20shows%20it)%3A%20please%20drag%20it%20into%20this%20issue."
  ${If} ${FileExists} "${LOGFILE}"
    Exec '"$WINDIR\explorer.exe" /select,"${LOGFILE}"'
  ${EndIf}
FunctionEnd

; Name of step $Failed for the last page -> $R0.
Function ${UN}FailedName
  ${If} $Failed == "quit"
    !insertmacro T $R0 st_quit
  ${ElseIf} $Failed == "backup"
    !insertmacro T $R0 st_backup
  ${ElseIf} $Failed == "files"
    !insertmacro T $R0 st_files
  ${ElseIf} $Failed == "wv"
    !insertmacro T $R0 st_wv
  ${ElseIf} $Failed == "links"
    !insertmacro T $R0 st_links
  ${ElseIf} $Failed == "apps"
    !insertmacro T $R0 st_apps
  ${ElseIf} $Failed == "start"
    !insertmacro T $R0 st_start
  ${ElseIf} $Failed == "rfiles"
    !insertmacro T $R0 st_rfiles
  ${ElseIf} $Failed == "rdata"
    !insertmacro T $R0 st_rdata
  ${Else}
    StrCpy $R0 $Failed
  ${EndIf}
FunctionEnd

Function ${UN}PgRemove
  ${If} $Job != "remove"
    Abort
  ${EndIf}
  Call ${UN}PageStart
  !insertmacro T $0 remove_sub
  Push $0
  !insertmacro T $0 remove_title
  Push $0
  Call ${UN}Header
  !insertmacro T $R0 plan
  StrCpy $R1 $F_bold
  StrCpy $R5 "fore.bg"
  StrCpy $R2 33
  StrCpy $R9 6
  Call ${UN}Para
  ${If} $WasRunning = 1
    !insertmacro T $R0 r_quit
    Call ${UN}Bullet
  ${EndIf}
  !insertmacro T $R0 r_files
  Call ${UN}Bullet
  !insertmacro T $R0 r_links
  Call ${UN}Bullet
  ${Px} $0 14
  IntOp $Y $Y + $0
  StrCpy $RowX 34
  StrCpy $RowGap 10
  StrCpy $RowKey "data"
  StrCpy $R8 $DelData
  !insertmacro T $R0 del_data
  !insertmacro T $R7 del_data_d
  !insertmacro T $1 del_data_d2
  StrCpy $R7 "$R7${SETTINGSDIR}$1"
  Call ${UN}CheckRow
  StrCpy $CbData $RowPic

  !insertmacro T $R0 remove
  StrCpy $R5 "p"
  GetFunctionAddress $R9 ${UN}OnNext
  Call ${UN}BtnR
  !if "${UN}" == "un."
    ; First page of the uninstaller: [Abbrechen] [Entfernen].
    !insertmacro T $R0 cancel
    StrCpy $R5 "s"
    GetFunctionAddress $R9 ${UN}OnCancel
    Call ${UN}BtnR
  !else
    !insertmacro T $R0 back
    StrCpy $R5 "s"
    GetFunctionAddress $R9 ${UN}OnBack
    Call ${UN}BtnR
    Call ${UN}BtnCancelLeft
  !endif
  Call ${UN}Footer
  Call ${UN}StartTimer
  nsDialogs::Show
FunctionEnd

Function ${UN}PgRemoveLeave
  !insertmacro Log "remove, delete settings: $DelData"
FunctionEnd

; The running page is NSIS's own; its controls make way for step rows.
Function ${UN}PgRunShow
  FindWindow $Dlg "#32770" "" $HWNDPARENT
  ; NSIS adds ": Installing" to the title bar; the wizard keeps its name.
  SendMessage $HWNDPARENT ${WM_SETTEXT} 0 "STR:${PRODUCTNAME} ${VERSION}"
  StrCpy $Raw 1
  System::Call 'user32::SetWindowPos(p $Dlg, p 0, i 0, i 0, i $CW, i $CH, i 0x14)'
  StrCpy $R6 $Dlg
  StrCpy $R5 "bg.bg"
  Call ${UN}Paint
  StrCpy $0 0
  ${Do}
    FindWindow $0 "" "" $Dlg $0
    ${If} $0 = 0
      ${Break}
    ${EndIf}
    ShowWindow $0 ${SW_HIDE}
  ${Loop}
  Call ${UN}HideOuter
  StrCpy $B1 0
  StrCpy $B2 0
  StrCpy $B3 0
  ${If} $Job == "remove"
    !insertmacro T $0 rem_sub
    Push $0
    !insertmacro T $0 rem_title
    Push $0
  ${Else}
    !insertmacro T $0 run_sub
    Push $0
    !insertmacro T $0 run_title
    Push $0
  ${EndIf}
  Call ${UN}Header
  ; progress: a line in the accent colour over the header's bottom line
  StrCpy $R2 0
  ${Px} $R8 ${UI_HEAD}
  StrCpy $R3 0
  ${Px} $PgH 3
  StrCpy $R4 $PgH
  StrCpy $R5 "accent.accent"
  Call ${UN}Box
  StrCpy $PgF $R6
  System::Call 'user32::SetWindowPos(p R6, p 0, i 0, i 0, i 0, i 0, i 0x13)'
  StrCpy $PgW 0
  StrCpy $StN 0
  StrCpy $StD 0
  StrCpy $RowX 34
  StrCpy $RowGap 14
  StrCpy $RowAddr 0
  ${Px} $Y 86
  Call ${UN}StepRows
  ${If} $StN < 1
    StrCpy $StN 1
  ${EndIf}
  IntOp $PgStep $CW / $StN
  IntOp $PgStep $PgStep / 10
  ${If} $PgStep < 1
    StrCpy $PgStep 1
  ${EndIf}
  Call ${UN}Footer
FunctionEnd

Function ${UN}PgDone
  ${If} $LogH != ""
    !insertmacro Log "done, failed step: $Failed, running: $Running"
    FileClose $LogH
    StrCpy $LogH ""
  ${EndIf}
  Call ${UN}PageStart
  Call ${UN}Side
  ${Px} $R2 192
  ${Px} $R8 32
  ${If} $Failed == ""
    StrCpy $R9 $I_bigok
  ${Else}
    StrCpy $R9 $I_bigbad
  ${EndIf}
  Call ${UN}Pic
  ${If} $Failed != ""
    !insertmacro T $R0 done_fail
  ${ElseIf} $Job == "remove"
    !insertmacro T $R0 done_removed
  ${ElseIf} $Running = 1
    !insertmacro T $R0 done_ok
  ${Else}
    !insertmacro T $R0 done_set
  ${EndIf}
  StrCpy $R1 $F_disp
  ${Px} $R3 340
  Call ${UN}Measure
  ${Px} $Y 46
  IntOp $0 $R4 / 2
  IntOp $Y $Y - $0
  ${Px} $R2 232
  StrCpy $R5 "fore.bg"
  Call ${UN}Label
  ${Px} $Y 84
  StrCpy $RowX 192
  StrCpy $RowGap 12
  StrCpy $RowAddr 0

  ${If} $Failed != ""
    Call ${UN}FailedName
    !insertmacro T $0 fail_a
    !insertmacro T $1 fail_b
    StrCpy $R0 "$0$R0$1"
    StrCpy $R1 $F_text
    StrCpy $R5 "fore.bg"
    StrCpy $R2 190
    StrCpy $R9 10
    Call ${UN}Para
  ${ElseIf} $Job == "remove"
    !insertmacro T $R0 removed_files
    StrCpy $R1 $F_text
    StrCpy $R5 "fore.bg"
    StrCpy $R2 190
    StrCpy $R9 10
    Call ${UN}Para
    ${If} $DelData = 1
      !insertmacro T $R0 removed_all
    ${Else}
      !insertmacro T $0 removed_kept_a
      !insertmacro T $1 removed_kept_b
      StrCpy $R0 "$0${SETTINGSDIR}$1"
    ${EndIf}
    StrCpy $R1 $F_small
    StrCpy $R5 "muted.bg"
    StrCpy $R2 190
    StrCpy $R9 10
    Call ${UN}Para
  ${Else}
    ${If} $Running = 1
      !insertmacro T $R0 dn_run
      !insertmacro T $R7 dn_run_d
      StrCpy $R9 $I_ok
      Call ${UN}Row
    ${EndIf}
    ${If} $OptStart = 1
      !insertmacro T $R0 opt_start
      !insertmacro T $R7 dn_start_d
      StrCpy $R9 $I_ok
      Call ${UN}Row
    ${EndIf}
    ${If} $OptDesk = 1
      !insertmacro T $R0 opt_desk
      !insertmacro T $R7 dn_desk_d
      StrCpy $R9 $I_ok
      Call ${UN}Row
    ${EndIf}
    !insertmacro T $R0 done_text
    StrCpy $R1 $F_text
    StrCpy $R5 "fore.bg"
    StrCpy $R2 190
    StrCpy $R9 10
    Call ${UN}Para
    !insertmacro T $R0 done_later
    StrCpy $R1 $F_small
    StrCpy $R5 "muted.bg"
    StrCpy $R2 190
    StrCpy $R9 12
    Call ${UN}Para
    StrCpy $RowKey "open"
    StrCpy $R8 $OptOpen
    !insertmacro T $R0 done_open
    StrCpy $R7 ""
    Call ${UN}CheckRow
    StrCpy $CbOpen $RowPic
  ${EndIf}

  ; "Problem melden" under the picture column, like in the other setups
  ${Px} $R2 68
  IntOp $R8 $CH - $FH
  ${Px} $0 15
  IntOp $R8 $R8 + $0
  StrCpy $R9 $I_rep
  Call ${UN}Pic
  StrCpy $Rep $R6
  GetFunctionAddress $0 ${UN}OnReport
  nsDialogs::OnClick $Rep $0

  !insertmacro T $R0 finish
  StrCpy $R5 "p"
  GetFunctionAddress $R9 ${UN}OnNext
  Call ${UN}BtnR
  Call ${UN}Footer
  Call ${UN}StartTimer
  nsDialogs::Show
FunctionEnd

Function ${UN}PgDoneLeave
  ${If} $OptOpen = 1
  ${AndIf} $Failed == ""
  ${AndIf} $Job != "remove"
  ${AndIf} $Demo != 1
    ; The running MicDeck shows its window; this start only hands it over.
    System::Call 'user32::AllowSetForegroundWindow(i -1)'
    Exec '"$INSTDIR\${MAINBINARYNAME}.exe"'
  ${EndIf}
FunctionEnd

!macroend

!insertmacro UI_FUNCS ""
!insertmacro UI_FUNCS "un."
!insertmacro SHARED_PAGES ""
!insertmacro SHARED_PAGES "un."

; ---------------------------------------------------------------- setup only

Function .onInit
  !insertmacro SetContext
  !insertmacro UiOptions
  ${GetParameters} $R0
  StrCpy $Demo 0
  StrCpy $DemoAs ""
  ClearErrors
  ${GetOptions} $R0 "--demo" $0
  ${IfNot} ${Errors}
    StrCpy $Demo 1
    StrCpy $1 $0 1
    ${If} $1 == "="
      StrCpy $DemoAs $0 "" 1
    ${EndIf}
  ${EndIf}
  StrCpy $Silent 0
  ${If} ${Silent}
    StrCpy $Silent 1
  ${EndIf}
  !insertmacro LogOpen

  ReadRegStr $InstVer HKCU "${UNINSTKEY}" "DisplayVersion"
  ReadRegStr $0 HKCU "${MANUPRODUCTKEY}" ""
  ; Otherwise InstallDir, or the folder given with /D=.
  ${If} $InstVer != ""
  ${AndIf} $0 != ""
    StrCpy $INSTDIR $0
  ${EndIf}
  ${If} $DemoAs == "install"
    StrCpy $InstVer ""
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\${PRODUCTNAME}"
  ${ElseIf} $DemoAs == "update"
    StrCpy $InstVer "0.1.44"
  ${ElseIf} $DemoAs == "maint"
    StrCpy $InstVer "${VERSION}"
  ${EndIf}

  StrCpy $Maint 0
  StrCpy $InstQuit 0
  ${If} $InstVer == ""
    StrCpy $Job "install"
  ${Else}
    ; 26.12.28 and 26.12.28+2 compare as equal, but are an update.
    nsis_tauri_utils::SemverCompare "${VERSION}" "$InstVer"
    Pop $0
    ${If} $0 = 0
    ${AndIf} $InstVer == "${VERSION}"
      StrCpy $Maint 1
      StrCpy $Job "change"
    ${Else}
      StrCpy $Job "update"
    ${EndIf}
    nsis_tauri_utils::SemverCompare "$InstVer" "0.1.45"
    Pop $0
    ${If} $0 >= 0
      StrCpy $InstQuit 1
    ${EndIf}
  ${EndIf}
  !insertmacro Log "installed: '$InstVer' in $INSTDIR, job $Job, demo '$DemoAs'"

  ${If} ${RunningX64}
    ReadRegStr $WvVer HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${Else}
    ReadRegStr $WvVer HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${EndIf}
  ${If} $WvVer == ""
    ReadRegStr $WvVer HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2APPGUID}" "pv"
  ${EndIf}
  ${If} $WvVer == "0.0.0.0"
    StrCpy $WvVer ""
  ${EndIf}

  Call CheckRunning

  ; Shortcuts. Without a record from an earlier setup (fresh, or 0.1.44
  ; and older) quick setup makes both. With one, only what is still there:
  ; a desktop icon the user deleted stays deleted.
  StrCpy $HasStart 0
  StrCpy $HasDesk 0
  ${If} ${FileExists} "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    StrCpy $HasStart 1
  ${EndIf}
  ${If} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
    StrCpy $HasDesk 1
  ${EndIf}
  ClearErrors
  ReadRegDWORD $0 HKCU "${MANUPRODUCTKEY}" "StartMenu"
  ReadRegDWORD $1 HKCU "${MANUPRODUCTKEY}" "Desktop"
  ${If} ${Errors}
  ${OrIf} $InstVer == ""
    StrCpy $QStart 1
    StrCpy $QDesk 1
  ${Else}
    StrCpy $QStart $HasStart
    StrCpy $QDesk $HasDesk
  ${EndIf}
  StrCpy $OptStart $QStart
  StrCpy $OptDesk $QDesk
  StrCpy $OptRun 1
  StrCpy $OptOpen 1
  StrCpy $DelData 0
  StrCpy $Mode "quick"
  StrCpy $SelC "quick"
  StrCpy $SelM "change"
  StrCpy $Running 0

  ${If} $Silent = 1
    ${If} $Maint = 1
      StrCpy $Job "repair"
    ${EndIf}
    ${GetOptions} $R0 "/NS" $0
    ${IfNot} ${Errors}
      StrCpy $OptStart 0
      StrCpy $OptDesk 0
    ${EndIf}
    StrCpy $OptRun $WasRunning
    ClearErrors
    ${GetOptions} $R0 "/R" $0
    ${IfNot} ${Errors}
      StrCpy $OptRun 1
    ${EndIf}
    !insertmacro Log "silent: start menu $OptStart, desktop $OptDesk, start $OptRun"
  ${EndIf}
FunctionEnd

Function .onGUIInit
  Call UiInit
FunctionEnd

Function CheckRunning
  StrCpy $WasRunning 0
  nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 = 0
    StrCpy $WasRunning 1
  ${EndIf}
FunctionEnd

Function OnFlag
  Pop $0
  nsDialogs::GetUserData $0
  Pop $1
  ${If} $1 != $Lang
    StrCpy $Lang $1
    ${If} $Lang == "de"
      StrCpy $LANGUAGE 1031
    ${Else}
      StrCpy $LANGUAGE 1033
    ${EndIf}
    SendMessage $HWNDPARENT ${NOTIFY_OUTER_NEXT} 0 0
  ${EndIf}
FunctionEnd

Function OnRadio
  Pop $0
  nsDialogs::GetUserData $0
  Pop $Sel
  Call ShowRadios
FunctionEnd

Function ShowRadios
  ${If} $RowP1 <> 0
    ${If} $Sel == $RowV1
      SendMessage $RowP1 ${STM_SETIMAGE} 0 $I_radon
    ${Else}
      SendMessage $RowP1 ${STM_SETIMAGE} 0 $I_radoff
    ${EndIf}
  ${EndIf}
  ${If} $RowP2 <> 0
    ${If} $Sel == $RowV2
      SendMessage $RowP2 ${STM_SETIMAGE} 0 $I_radon
    ${Else}
      SendMessage $RowP2 ${STM_SETIMAGE} 0 $I_radoff
    ${EndIf}
  ${EndIf}
  ${If} $RowP3 <> 0
    ${If} $Sel == $RowV3
      SendMessage $RowP3 ${STM_SETIMAGE} 0 $I_radon
    ${Else}
      SendMessage $RowP3 ${STM_SETIMAGE} 0 $I_radoff
    ${EndIf}
  ${EndIf}
  ${If} $PrimBtn <> 0
    ${If} $Sel == "quick"
      !insertmacro T $0 install
    ${Else}
      !insertmacro T $0 next
    ${EndIf}
    SendMessage $PrimBtn ${WM_SETTEXT} 0 "STR:$0"
    System::Call 'user32::InvalidateRect(p $PrimBtn, p 0, i 1)'
  ${EndIf}
FunctionEnd

; A radio row: value $RowKey, title $R0, detail $R7 -> $RowPic.
Function RadioRow
  ${If} $Sel == $RowKey
    StrCpy $R9 $I_radon
  ${Else}
    StrCpy $R9 $I_radoff
  ${EndIf}
  GetFunctionAddress $RowAddr OnRadio
  Call Row
  StrCpy $RowAddr 0
FunctionEnd

Function PgWelcome
  ${If} $Maint = 1
    Abort
  ${EndIf}
  Call PageStart
  Call Side
  ${Px} $Y 30
  !insertmacro T $R0 welcome_title
  StrCpy $R1 $F_disp
  StrCpy $R5 "fore.bg"
  StrCpy $R2 190
  StrCpy $R9 14
  Call Para
  !insertmacro T $R0 welcome_p1
  StrCpy $R1 $F_text
  StrCpy $R2 190
  StrCpy $R9 10
  Call Para
  !insertmacro T $R0 welcome_p2
  StrCpy $R2 190
  StrCpy $R9 10
  Call Para
  !insertmacro T $R0 welcome_hint
  StrCpy $R5 "muted.bg"
  StrCpy $R2 190
  Call Para

  ; DE / EN under the picture column, only on this page.
  GetFunctionAddress $9 OnFlag
  IntOp $R8 $CH - $FH
  ${Px} $0 18
  IntOp $R8 $R8 + $0
  ${Px} $R2 52
  ${If} $Lang == "de"
    StrCpy $R9 $I_de
  ${Else}
    StrCpy $R9 $I_deoff
  ${EndIf}
  Call Pic
  nsDialogs::SetUserData $R6 "de"
  nsDialogs::OnClick $R6 $9
  ${Px} $R2 86
  ${If} $Lang == "en"
    StrCpy $R9 $I_gb
  ${Else}
    StrCpy $R9 $I_gboff
  ${EndIf}
  Call Pic
  nsDialogs::SetUserData $R6 "en"
  nsDialogs::OnClick $R6 $9

  !insertmacro T $R0 next
  StrCpy $R5 "p"
  GetFunctionAddress $R9 OnNext
  Call BtnR
  !insertmacro T $R0 cancel
  StrCpy $R5 "s"
  GetFunctionAddress $R9 OnCancel
  Call BtnR
  Call Footer
  Call StartTimer
  nsDialogs::Show
FunctionEnd

Function PgMaint
  ${If} $Maint != 1
    Abort
  ${EndIf}
  Call CheckRunning
  StrCpy $HasStart 0
  StrCpy $HasDesk 0
  ${If} ${FileExists} "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    StrCpy $HasStart 1
  ${EndIf}
  ${If} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
    StrCpy $HasDesk 1
  ${EndIf}
  Call PageStart
  !insertmacro T $0 maint_sub
  StrCpy $0 "$0$InstVer."
  Push $0
  !insertmacro T $0 maint_title
  Push $0
  Call Header
  StrCpy $RowX 34
  StrCpy $RowGap 10
  StrCpy $RowAddr 0
  !insertmacro T $R0 chk_app
  ${If} $WasRunning = 1
    !insertmacro T $R7 m_app_run
    StrCpy $R9 $I_ok
  ${Else}
    !insertmacro T $R7 m_app_idle
    StrCpy $R9 $I_todo
  ${EndIf}
  Call Row
  !insertmacro T $R0 opt_start
  ${If} $HasStart = 1
    !insertmacro T $R7 m_here
    StrCpy $R9 $I_ok
  ${Else}
    !insertmacro T $R7 m_gone
    StrCpy $R9 $I_todo
  ${EndIf}
  Call Row
  !insertmacro T $R0 opt_desk
  ${If} $HasDesk = 1
    !insertmacro T $R7 m_here
    StrCpy $R9 $I_ok
  ${Else}
    !insertmacro T $R7 m_gone
    StrCpy $R9 $I_todo
  ${EndIf}
  Call Row
  ${Px} $0 4
  IntOp $Y $Y + $0
  !insertmacro T $R0 maint_ask
  StrCpy $R1 $F_bold
  StrCpy $R5 "fore.bg"
  StrCpy $R2 33
  StrCpy $R9 10
  Call Para

  StrCpy $Sel $SelM
  StrCpy $RowX 33
  StrCpy $RowKey "change"
  StrCpy $RowV1 "change"
  !insertmacro T $R0 m_change
  !insertmacro T $R7 m_change_d
  Call RadioRow
  StrCpy $RowP1 $RowPic
  StrCpy $RowKey "repair"
  StrCpy $RowV2 "repair"
  !insertmacro T $R0 m_repair
  !insertmacro T $R7 m_repair_d
  Call RadioRow
  StrCpy $RowP2 $RowPic
  StrCpy $RowKey "remove"
  StrCpy $RowV3 "remove"
  !insertmacro T $R0 m_remove
  !insertmacro T $R7 m_remove_d
  Call RadioRow
  StrCpy $RowP3 $RowPic
  StrCpy $PrimBtn 0

  !insertmacro T $R0 next
  StrCpy $R5 "p"
  GetFunctionAddress $R9 OnNext
  Call BtnR
  !insertmacro T $R0 close
  StrCpy $R5 "s"
  GetFunctionAddress $R9 OnCancel
  Call BtnR
  Call Footer
  Call StartTimer
  nsDialogs::Show
FunctionEnd

Function PgMaintLeave
  StrCpy $SelM $Sel
  StrCpy $Job $Sel
  StrCpy $OptStart $HasStart
  StrCpy $OptDesk $HasDesk
  ${If} $Job == "change"
    StrCpy $OptRun 0
  ${Else}
    StrCpy $OptRun 1
  ${EndIf}
  StrCpy $RowP1 0
  StrCpy $RowP2 0
  StrCpy $RowP3 0
  !insertmacro Log "maintenance: $Job"
FunctionEnd

; The five requirement rows, worked out without changing anything.
Function CheckRows
  StrCpy $CkBlock 0
  !insertmacro T $CkT1 chk_win
  ${If} $Build >= 22000
    !insertmacro T $CkD1 chk_win11
    StrCpy $CkD1 "$CkD1$Build"
    StrCpy $CkI1 $I_ok
  ${ElseIf} $Build >= 17763
    !insertmacro T $CkD1 chk_win10
    !insertmacro T $0 chk_win10_note
    StrCpy $CkD1 "$CkD1$Build$0"
    StrCpy $CkI1 $I_warn
  ${Else}
    !insertmacro T $CkD1 chk_winold
    StrCpy $CkI1 $I_bad
    StrCpy $CkBlock 1
  ${EndIf}

  !insertmacro T $CkT2 chk_wv
  ${If} $WvVer != ""
    !insertmacro T $CkD2 chk_wv_ok
    StrCpy $CkD2 "$CkD2$WvVer"
    StrCpy $CkI2 $I_ok
  ${Else}
    !insertmacro T $CkD2 chk_wv_miss
    StrCpy $CkI2 $I_warn
  ${EndIf}

  !insertmacro T $CkT3 chk_disk
  ${GetRoot} "$INSTDIR" $0
  ${DriveSpace} "$0\" "/D=F /S=M" $1
  IntOp $2 $1 * 10
  IntOp $2 $2 / 1024
  IntOp $3 $2 / 10
  IntOp $4 $2 % 10
  ${If} $Lang == "de"
    StrCpy $5 "$3,$4"
  ${Else}
    StrCpy $5 "$3.$4"
  ${EndIf}
  ${If} $1 < 50
    !insertmacro T $CkD3 chk_disk_bad
    StrCpy $CkI3 $I_bad
    StrCpy $CkBlock 1
  ${Else}
    !insertmacro T $CkD3 chk_disk_ok
    StrCpy $CkI3 $I_ok
  ${EndIf}
  StrCpy $CkD3 "$5$CkD3"

  !insertmacro T $CkT4 chk_app
  StrCpy $CkI4 $I_ok
  ${If} $InstVer == ""
    !insertmacro T $CkD4 chk_app_new
  ${Else}
    nsis_tauri_utils::SemverCompare "${VERSION}" "$InstVer"
    Pop $0
    !insertmacro T $CkD4 chk_app_upd_a
    ${If} $0 >= 0
      !insertmacro T $1 chk_app_upd_b
    ${Else}
      !insertmacro T $1 chk_app_newer_b
      StrCpy $CkI4 $I_warn
    ${EndIf}
    StrCpy $CkD4 "$CkD4$InstVer$1"
  ${EndIf}

  Call CheckRunning
  !insertmacro T $CkT5 chk_run
  ${If} $WasRunning = 1
    !insertmacro T $CkD5 chk_run_yes
    StrCpy $CkI5 $I_warn
  ${Else}
    !insertmacro T $CkD5 chk_run_no
    StrCpy $CkI5 $I_ok
  ${EndIf}
  !insertmacro Log "check: build $Build, webview2 '$WvVer', free $CkD3, running $WasRunning"
FunctionEnd

Function RevealRow
  ${If} $Reveal = 1
    StrCpy $R0 $CkT1
    StrCpy $R7 $CkD1
    StrCpy $R9 $CkI1
  ${ElseIf} $Reveal = 2
    StrCpy $R0 $CkT2
    StrCpy $R7 $CkD2
    StrCpy $R9 $CkI2
  ${ElseIf} $Reveal = 3
    StrCpy $R0 $CkT3
    StrCpy $R7 $CkD3
    StrCpy $R9 $CkI3
  ${ElseIf} $Reveal = 4
    StrCpy $R0 $CkT4
    StrCpy $R7 $CkD4
    StrCpy $R9 $CkI4
  ${Else}
    StrCpy $R0 $CkT5
    StrCpy $R7 $CkD5
    StrCpy $R9 $CkI5
  ${EndIf}
  StrCpy $RowX 34
  StrCpy $RowGap 14
  StrCpy $RowAddr 0
  StrCpy $Y $RevY
  ; From the page timer, after nsDialogs::Show: plain child windows.
  StrCpy $Raw 1
  Call Row
  StrCpy $Raw 0
  StrCpy $RevY $Y
FunctionEnd

; The uninstaller's page timer knows no requirement rows.
Function un.RevealRow
FunctionEnd

Function PgCheck
  ${If} $Maint = 1
    Abort
  ${EndIf}
  Call PageStart
  !insertmacro T $0 check_sub
  Push $0
  !insertmacro T $0 check_title
  Push $0
  Call Header
  Call CheckRows
  StrCpy $RevY $Y
  StrCpy $Reveal 1
  StrCpy $RevealT 0
  Call RevealRow
  StrCpy $RevealN 5
  ${If} $CkBlock = 1
    StrCpy $Blocked 1
    !insertmacro T $R0 chk_blocked
    StrCpy $R1 $F_small
    StrCpy $R5 "bad.bg"
    ${Px} $R2 32
    IntOp $R3 $CW - $R2
    IntOp $R3 $R3 - $R2
    IntOp $Y $CH - $FH
    ${Px} $0 30
    IntOp $Y $Y - $0
    Call Label
  ${EndIf}

  !insertmacro T $R0 next
  ${If} $CkBlock = 1
    StrCpy $R5 "d"
  ${Else}
    StrCpy $R5 "p"
  ${EndIf}
  GetFunctionAddress $R9 OnNext
  Call BtnR
  !insertmacro T $R0 back
  StrCpy $R5 "s"
  GetFunctionAddress $R9 OnBack
  Call BtnR
  Call BtnCancelLeft
  Call Footer
  Call StartTimer
  nsDialogs::Show
FunctionEnd

Function PgCheckLeave
  StrCpy $RevealN 0
  ${If} $CkBlock = 1
    Abort
  ${EndIf}
FunctionEnd

Function PgChoose
  ${If} $Maint = 1
    Abort
  ${EndIf}
  Call PageStart
  !insertmacro T $0 choose_sub
  Push $0
  !insertmacro T $0 choose_title
  Push $0
  Call Header
  StrCpy $Sel $SelC
  StrCpy $RowX 33
  StrCpy $RowGap 12
  StrCpy $RowKey "quick"
  StrCpy $RowV1 "quick"
  !insertmacro T $R0 quick
  ${If} $Job == "update"
    !insertmacro T $R7 quick_upd_d
  ${Else}
    !insertmacro T $R7 quick_d
  ${EndIf}
  Call RadioRow
  StrCpy $RowP1 $RowPic
  StrCpy $RowKey "custom"
  StrCpy $RowV2 "custom"
  !insertmacro T $R0 custom
  !insertmacro T $R7 custom_d
  Call RadioRow
  StrCpy $RowP2 $RowPic
  StrCpy $RowP3 0

  ${Px} $0 4
  IntOp $Y $Y + $0
  !insertmacro T $R0 plan
  StrCpy $R1 $F_bold
  StrCpy $R5 "fore.bg"
  StrCpy $R2 33
  StrCpy $R9 6
  Call Para
  ${If} $WasRunning = 1
    !insertmacro T $R0 b_quit
    Call Bullet
  ${EndIf}
  ${If} $Job == "update"
  ${AndIf} ${FileExists} "${SETTINGSDIR}\settings.json"
    !insertmacro T $R0 b_backup
    Call Bullet
  ${EndIf}
  !insertmacro T $R0 b_files
  StrCpy $R0 "$R0$INSTDIR"
  Call Bullet
  !insertmacro T $R0 b_noadmin
  Call Bullet
  ${If} $WvVer == ""
    !insertmacro T $R0 b_wv
    Call Bullet
  ${EndIf}
  ${If} $QStart = 1
    !insertmacro T $R0 b_start
    Call Bullet
  ${EndIf}
  ${If} $QDesk = 1
    !insertmacro T $R0 b_desk
    Call Bullet
  ${EndIf}
  !insertmacro T $R0 b_run
  Call Bullet
  !insertmacro T $R0 b_apps
  Call Bullet

  ; The main button says "Installieren" or "Weiter >"; it keeps one width.
  !insertmacro T $R0 next
  Call BtnWidth
  StrCpy $9 $R4
  !insertmacro T $R0 install
  Call BtnWidth
  ${If} $R4 < $9
    StrCpy $R4 $9
  ${EndIf}
  ${If} $Sel != "quick"
    !insertmacro T $R0 next
  ${EndIf}
  IntOp $BX $BX - $R4
  StrCpy $R2 $BX
  StrCpy $R5 "p"
  GetFunctionAddress $R9 OnNext
  Call BtnAt
  StrCpy $PrimBtn $R6
  ${Px} $0 8
  IntOp $BX $BX - $0
  !insertmacro T $R0 back
  StrCpy $R5 "s"
  GetFunctionAddress $R9 OnBack
  Call BtnR
  Call BtnCancelLeft
  Call Footer
  Call StartTimer
  nsDialogs::Show
FunctionEnd

Function PgChooseLeave
  StrCpy $SelC $Sel
  StrCpy $Mode $Sel
  StrCpy $PrimBtn 0
  StrCpy $RowP1 0
  StrCpy $RowP2 0
  ${If} $Mode == "quick"
    StrCpy $OptStart $QStart
    StrCpy $OptDesk $QDesk
    StrCpy $OptRun 1
  ${EndIf}
  !insertmacro Log "type: $Mode"
FunctionEnd

Function PgCustom
  ${If} $Job == "change"
  ${OrIf} $Mode == "custom"
  ${Else}
    Abort
  ${EndIf}
  ${If} $Job == "repair"
  ${OrIf} $Job == "remove"
    Abort
  ${EndIf}
  Call PageStart
  !insertmacro T $0 custom_sub
  Push $0
  !insertmacro T $0 custom_title
  Push $0
  Call Header
  StrCpy $RowX 34
  StrCpy $RowGap 14
  StrCpy $RowKey "start"
  StrCpy $R8 $OptStart
  !insertmacro T $R0 opt_start
  !insertmacro T $R7 opt_start_d
  Call CheckRow
  StrCpy $CbStart $RowPic
  StrCpy $RowKey "desk"
  StrCpy $R8 $OptDesk
  !insertmacro T $R0 opt_desk
  !insertmacro T $R7 opt_desk_d
  Call CheckRow
  StrCpy $CbDesk $RowPic
  ${If} $Job != "change"
    StrCpy $RowKey "run"
    StrCpy $R8 $OptRun
    !insertmacro T $R0 opt_run
    !insertmacro T $R7 opt_run_d
    Call CheckRow
    StrCpy $CbRun $RowPic
  ${EndIf}

  ${If} $Job == "change"
    !insertmacro T $R0 apply
  ${Else}
    !insertmacro T $R0 install
  ${EndIf}
  StrCpy $R5 "p"
  GetFunctionAddress $R9 OnNext
  Call BtnR
  !insertmacro T $R0 back
  StrCpy $R5 "s"
  GetFunctionAddress $R9 OnBack
  Call BtnR
  Call BtnCancelLeft
  Call Footer
  Call StartTimer
  nsDialogs::Show
FunctionEnd

Function PgCustomLeave
  !insertmacro Log "custom: start menu $OptStart, desktop $OptDesk, start $OptRun"
FunctionEnd

Function StepRows
  StrCpy $S_quit 0
  StrCpy $S_backup 0
  StrCpy $S_files 0
  StrCpy $S_wv 0
  StrCpy $S_links 0
  StrCpy $S_apps 0
  StrCpy $S_start 0
  StrCpy $S_rfiles 0
  StrCpy $S_rlinks 0
  StrCpy $S_rapps 0
  StrCpy $S_rdata 0
  ${If} $Job == "remove"
    Call RemoveRows
    Return
  ${EndIf}
  ${If} $Job != "change"
    ${If} $WasRunning = 1
      !insertmacro StepRow "" quit
    ${EndIf}
    ${If} $Job == "update"
    ${AndIf} ${FileExists} "${SETTINGSDIR}\settings.json"
      !insertmacro StepRow "" backup
    ${EndIf}
    !insertmacro StepRow "" files
    ${If} $WvVer == ""
      !insertmacro StepRow "" wv
    ${EndIf}
  ${EndIf}
  !insertmacro StepRow "" links
  !insertmacro StepRow "" apps
  ${If} $OptRun = 1
    !insertmacro StepRow "" start
  ${EndIf}
FunctionEnd

!macro REMOVE_ROWS UN
Function ${UN}RemoveRows
  ${If} $WasRunning = 1
    !insertmacro StepRow "${UN}" quit
  ${EndIf}
  !insertmacro StepRow "${UN}" rfiles
  !insertmacro StepRow "${UN}" rlinks
  !insertmacro StepRow "${UN}" rapps
  ${If} $DelData = 1
    !insertmacro StepRow "${UN}" rdata
  ${EndIf}
FunctionEnd
!macroend
!insertmacro REMOVE_ROWS ""
!insertmacro REMOVE_ROWS "un."

Function un.StepRows
  StrCpy $S_quit 0
  StrCpy $S_rfiles 0
  StrCpy $S_rlinks 0
  StrCpy $S_rapps 0
  StrCpy $S_rdata 0
  Call un.RemoveRows
FunctionEnd

; Shortcuts as chosen. One that is not wanted goes only if it is ours.
; -> $0 = 1 if all went well.
Function Links
  StrCpy $0 1
  StrCpy $R1 "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${If} $OptStart = 1
    ClearErrors
    CreateShortcut "$R1" "$INSTDIR\${MAINBINARYNAME}.exe"
    ${If} ${Errors}
      Push 0
    ${Else}
      !insertmacro SetLnkAppUserModelId "$R1"
      Push 1
    ${EndIf}
  ${Else}
    StrCpy $R2 $R1
    Call DropLink
    Push 1
  ${EndIf}
  StrCpy $R1 "$DESKTOP\${PRODUCTNAME}.lnk"
  ${If} $OptDesk = 1
    ClearErrors
    CreateShortcut "$R1" "$INSTDIR\${MAINBINARYNAME}.exe"
    ${If} ${Errors}
      Push 0
    ${Else}
      !insertmacro SetLnkAppUserModelId "$R1"
      Push 1
    ${EndIf}
    ${If} ${FileExists} "$R1"
      !insertmacro Log "  desktop icon: $R1"
    ${Else}
      !insertmacro Log "  desktop icon missing after creating it: $R1"
    ${EndIf}
  ${Else}
    StrCpy $R2 $R1
    Call DropLink
    Push 1
  ${EndIf}
  Pop $1
  Pop $0
  ${If} $1 = 0
    StrCpy $0 0
  ${EndIf}
FunctionEnd

; The entry under "Apps" and the setup's record of what it made.
; -> $0 = 1 if all went well.
Function AppsEntry
  ClearErrors
  WriteRegStr HKCU "${MANUPRODUCTKEY}" "" $INSTDIR
  WriteRegDWORD HKCU "${MANUPRODUCTKEY}" "StartMenu" $OptStart
  WriteRegDWORD HKCU "${MANUPRODUCTKEY}" "Desktop" $OptDesk
  WriteRegStr HKCU "${MANUPRODUCTKEY}" "Language" $Lang
  WriteRegStr HKCU "${UNINSTKEY}" "MainBinaryName" "${MAINBINARYNAME}.exe"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegStr HKCU "${UNINSTKEY}" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K /G=0" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$0"
  !if "${HOMEPAGE}" != ""
    WriteRegStr HKCU "${UNINSTKEY}" "URLInfoAbout" "${HOMEPAGE}"
    WriteRegStr HKCU "${UNINSTKEY}" "URLUpdateInfo" "${HOMEPAGE}/releases"
    WriteRegStr HKCU "${UNINSTKEY}" "HelpLink" "${HOMEPAGE}/issues"
  !endif
  StrCpy $0 1
  ${If} ${Errors}
    StrCpy $0 0
  ${EndIf}
FunctionEnd

; Settings stay where they are; the backup next to them is checked.
; -> $0 = 1 if the copy has the size of the original.
Function BackupSettings
  StrCpy $0 0
  ClearErrors
  CopyFiles /SILENT "${SETTINGSDIR}\settings.json" "${SETTINGSDIR}\settings.backup.json"
  ${If} ${Errors}
    Return
  ${EndIf}
  FileOpen $1 "${SETTINGSDIR}\settings.json" r
  FileSeek $1 0 END $2
  FileClose $1
  FileOpen $1 "${SETTINGSDIR}\settings.backup.json" r
  FileSeek $1 0 END $3
  FileClose $1
  ${If} $2 == $3
  ${AndIf} $2 != ""
    StrCpy $0 1
  ${EndIf}
  !insertmacro Log "  settings $2 bytes, backup $3 bytes"
FunctionEnd

; Starts MicDeck in the notification area and waits until it runs.
; -> $0 = 1 if it still runs a moment later.
Function StartApp
  System::Call 'user32::AllowSetForegroundWindow(i -1)'
  Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --hidden'
  ${For} $1 1 50
    Sleep 200
    nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 0
      Sleep 1500
      nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
      Pop $0
      ${If} $0 = 0
        StrCpy $0 1
        Return
      ${EndIf}
      ${Break}
    ${EndIf}
  ${Next}
  StrCpy $0 0
FunctionEnd

Function InstallWebView2
  StrCpy $0 0
  !if "${INSTALLWEBVIEW2MODE}" == "downloadBootstrapper"
    Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
    NSISdl::download "https://go.microsoft.com/fwlink/p/?LinkId=2124703" "$TEMP\MicrosoftEdgeWebview2Setup.exe"
    Pop $1
    !insertmacro Log "  download: $1"
    ${If} $1 == "success"
      ExecWait '"$TEMP\MicrosoftEdgeWebview2Setup.exe" ${WEBVIEW2INSTALLERARGS} /install' $2
      Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
      !insertmacro Log "  installer: $2"
      ${If} $2 = 0
        StrCpy $0 1
      ${EndIf}
    ${EndIf}
  !else
    !error "The MicDeck setup only knows webviewInstallMode downloadBootstrapper."
  !endif
FunctionEnd

; --demo: the pages as they are, the steps only shown.
!macro DemoStep KEY
  ${If} $S_${KEY} <> 0
    !insertmacro StepBusy ${KEY}
    Sleep 450
    !insertmacro StepOk ${KEY}
  ${EndIf}
!macroend
Function DemoRun
  !insertmacro DemoStep quit
  !insertmacro DemoStep backup
  !insertmacro DemoStep files
  !insertmacro DemoStep wv
  !insertmacro DemoStep links
  !insertmacro DemoStep apps
  !insertmacro DemoStep start
  !insertmacro DemoStep rfiles
  !insertmacro DemoStep rlinks
  !insertmacro DemoStep rapps
  !insertmacro DemoStep rdata
  ${If} $OptRun = 1
    StrCpy $Running 1
  ${EndIf}
FunctionEnd

; ------------------------------------------------------------ uninstaller

Function un.onInit
  !insertmacro SetContext
  ReadRegStr $Lang HKCU "${MANUPRODUCTKEY}" "Language"
  !insertmacro UiOptions
  StrCpy $Job "remove"
  StrCpy $InstQuit 1
  StrCpy $Demo 0
  StrCpy $Running 0
  StrCpy $OptOpen 0
  StrCpy $DelData 0
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/DELETEDATA" $0
  ${IfNot} ${Errors}
    StrCpy $DelData 1
  ${EndIf}
  !insertmacro LogOpen
  !insertmacro Log "uninstall from $INSTDIR"
  StrCpy $WasRunning 0
  nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 = 0
    StrCpy $WasRunning 1
  ${EndIf}
FunctionEnd

Function un.onGUIInit
  Call un.UiInit
FunctionEnd
