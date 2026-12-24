; MicDeck setup for Windows: Tauri's NSIS template replaced with a Windows 11
; wizard in the style of the other Hendrik4K setups (installer template §3).
; Tauri fills in the {{…}} values (tauri.windows.conf.json, bundle >
; windows > nsis > template); the look is in setup-ui.nsh, the pages and
; steps are in setup-pages.nsh, the texts in setup-text.nsh and the
; pictures in setup/ (make_setup_images.py).
;
; Options:
;   /S             silent: installs, updates or repairs with the defaults
;   /NS            with /S: no Start menu entry and no desktop icon
;   /R             with /S: start MicDeck afterwards (otherwise only if it
;                  was running before)
;   --theme=dark|light, --lang=de|en   for screenshots
;   --demo[=install|update|maint]      all pages, nothing is changed
; Uninstaller: /S, /DELETEDATA (also delete the settings).

Unicode true
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2

!if "{{compression}}" == "none"
  SetCompress off
!else
  SetCompressor /SOLID "{{compression}}"
!endif

{{#if signed_plugins_path}}
!addplugindir "{{signed_plugins_path}}"
{{/if}}

!include FileFunc.nsh
!include x64.nsh
!include LogicLib.nsh
!include "utils.nsh"
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"

!define WEBVIEW2APPGUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

!define MANUFACTURER "{{manufacturer}}"
!define PRODUCTNAME "{{product_name}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define HOMEPAGE "{{homepage}}"
!define INSTALLMODE "{{install_mode}}"
!define INSTALLERICON "{{installer_icon}}"
!define UNINSTALLERICON "{{uninstaller_icon}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define BUNDLEID "{{bundle_id}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define ARCH "{{arch}}"
!define ADDITIONALPLUGINSPATH "{{additional_plugins_path}}"
!define INSTALLWEBVIEW2MODE "{{install_webview2_mode}}"
!define WEBVIEW2INSTALLERARGS "{{webview2_installer_args}}"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}"
!define MANUKEY "Software\${MANUFACTURER}"
!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"
!define UNINSTALLERSIGNCOMMAND "{{uninstaller_sign_cmd}}"

!if "${INSTALLMODE}" != "currentUser"
  !error "The MicDeck setup installs for the current user only (installMode currentUser)."
!endif

; This file is copied next to Tauri's build output; its own folder in the
; repository follows from the icon path (…\app\src-tauri\icons\icon.ico).
!searchparse /ignorecase "${INSTALLERICON}" "" REPOROOT "\app\src-tauri\" ICONREST
!define UIDIR "${REPOROOT}\packaging\windows"
!if ! /FileExists "${UIDIR}\setup-ui.nsh"
  !error "Setup files not found in ${UIDIR}"
!endif

Name "${PRODUCTNAME}"
Caption "${PRODUCTNAME} ${VERSION}"
UninstallCaption "${PRODUCTNAME} ${VERSION}"
BrandingText " "
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${PRODUCTNAME}"
RequestExecutionLevel user
XPStyle on
ShowInstDetails nevershow
ShowUninstDetails nevershow
Icon "${INSTALLERICON}"
!if "${UNINSTALLERICON}" != ""
  UninstallIcon "${UNINSTALLERICON}"
!else
  UninstallIcon "${INSTALLERICON}"
!endif

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME} Setup"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

!addplugindir "${ADDITIONALPLUGINSPATH}"

!if "${UNINSTALLERSIGNCOMMAND}" != ""
  !uninstfinalize '${UNINSTALLERSIGNCOMMAND}'
!endif

; Windows' own texts (title bar buttons, errors) in German and English.
{{#each languages}}
LoadLanguageFile "${NSISDIR}\Contrib\Language files\\{{this}}.nlf"
{{/each}}

; Files Tauri adds next to the app (resources, sidecars).
!macro DeleteExtras
  {{#each resources}}
  Delete "$INSTDIR\\{{this.[1]}}"
  {{/each}}
  {{#each binaries}}
  Delete "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources_ancestors}}
  RMDir "$INSTDIR\\{{this}}"
  {{/each}}
!macroend

!include "${UIDIR}\setup-text.nsh"
!include "${UIDIR}\setup-ui.nsh"
!include "${UIDIR}\setup-pages.nsh"

Page custom PgWelcome
Page custom PgMaint PgMaintLeave
Page custom PgCheck PgCheckLeave
Page custom PgChoose PgChooseLeave
Page custom PgCustom PgCustomLeave
Page custom PgRemove PgRemoveLeave
Page instfiles "" PgRunShow
Page custom PgDone PgDoneLeave

UninstPage custom un.PgRemove un.PgRemoveLeave
UninstPage instfiles "" un.PgRunShow
UninstPage custom un.PgDone un.PgDoneLeave

Section -Setup
  StrCpy $Failed ""
  ${If} $Demo = 1
    Call DemoRun
    Goto sec_end
  ${EndIf}
  ${If} $Job == "remove"
    !insertmacro RemoveAll "" sec_end
    Goto sec_end
  ${EndIf}

  ${If} $Job != "change"
    ${If} $WasRunning = 1
      !insertmacro StepBusy quit
      Call StopApp
      ${If} $0 <> 1
        !insertmacro Fail quit
        Goto sec_end
      ${EndIf}
      !insertmacro StepOk quit
    ${EndIf}

    ${If} $Job == "update"
    ${AndIf} ${FileExists} "${SETTINGSDIR}\settings.json"
      !insertmacro StepBusy backup
      Call BackupSettings
      ${If} $0 <> 1
        !insertmacro Fail backup
        Goto sec_end
      ${EndIf}
      !insertmacro StepOk backup
    ${EndIf}

    !insertmacro StepBusy files
    ; Started in the meantime? Then it has to make way as well.
    Call StopApp
    CreateDirectory "$INSTDIR"
    SetOutPath "$INSTDIR"
    SetOverwrite try
    ClearErrors
    File "${MAINBINARYSRCPATH}"
    {{#each resources_dirs}}
    CreateDirectory "$INSTDIR\\{{this}}"
    {{/each}}
    {{#each resources}}
    File /a "/oname={{this.[1]}}" "{{no-escape @key}}"
    {{/each}}
    {{#each binaries}}
    File /a "/oname={{this}}" "{{no-escape @key}}"
    {{/each}}
    WriteUninstaller "$INSTDIR\uninstall.exe"
    SetOverwrite on
    SetOutPath "$TEMP"
    ${If} ${Errors}
      !insertmacro Fail files
      Goto sec_end
    ${EndIf}
    !insertmacro StepOk files

    ${If} $WvVer == ""
      !insertmacro StepBusy wv
      Call InstallWebView2
      ${If} $0 <> 1
        !insertmacro Fail wv
        Goto sec_end
      ${EndIf}
      !insertmacro StepOk wv
    ${EndIf}
  ${EndIf}

  !insertmacro StepBusy links
  Call Links
  ${If} $0 <> 1
    !insertmacro Fail links
    Goto sec_end
  ${EndIf}
  !insertmacro StepOk links

  !insertmacro StepBusy apps
  Call AppsEntry
  ${If} $0 <> 1
    !insertmacro Fail apps
    Goto sec_end
  ${EndIf}
  !insertmacro StepOk apps

  ${If} $OptRun = 1
    !insertmacro StepBusy start
    Call StartApp
    ${If} $0 <> 1
      !insertmacro Fail start
      Goto sec_end
    ${EndIf}
    StrCpy $Running 1
    !insertmacro StepOk start
  ${EndIf}

  sec_end:
  ${If} $Failed != ""
    SetErrorLevel 2
  ${EndIf}
  SetAutoClose true
SectionEnd

Section Uninstall
  StrCpy $Failed ""
  !insertmacro RemoveAll "un." un_end
  un_end:
  ${If} $Failed != ""
    SetErrorLevel 2
  ${EndIf}
  SetAutoClose true
SectionEnd
