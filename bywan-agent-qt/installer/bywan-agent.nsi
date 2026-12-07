; Bywan Agent (Qt WebEngine) — installer NSIS per-user.
; Kontrak updater sama dengan versi Tauri/Electron: install diam /S ke
; %LOCALAPPDATA%\Programs\Bywan Agent, exe "Bywan Agent.exe", data di
; %APPDATA%\id.bywan.agent tidak disentuh, app dibuka lagi sesudah /S.
; Payload = folder deploy hasil windeployqt (DLL Qt + QtWebEngineProcess
; + resources/locales + frontend). DLL Qt terpisah (dynamic linking)
; supaya patuh LGPL: pengguna bisa mengganti DLL Qt-nya.

Unicode True
RequestExecutionLevel user
Name "Bywan Agent"
OutFile "BywanAgent-Setup-5.0.0.exe"
InstallDir "$LOCALAPPDATA\Programs\Bywan Agent"
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "LogicLib.nsh"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"

Section "Install"
  ; Tutup app lama (Tauri/Qt) sebelum menimpa file.
  nsExec::ExecToLog 'taskkill /IM "Bywan Agent.exe" /F'
  Sleep 800
  SetOutPath "$INSTDIR"
  ; Bersihkan payload lama supaya sisa Tauri/Electron tidak nyangkut.
  RMDir /r "$INSTDIR\frontend"
  File /r "..\deploy\*.*"
  CreateShortcut "$DESKTOP\Bywan Agent.lnk" "$INSTDIR\Bywan Agent.exe"
  CreateDirectory "$SMPROGRAMS\Bywan Agent"
  CreateShortcut "$SMPROGRAMS\Bywan Agent\Bywan Agent.lnk" "$INSTDIR\Bywan Agent.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" \
    "DisplayName" "Bywan Agent"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" \
    "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" \
    "DisplayVersion" "5.0.0"
  ; Mode diam (updater): buka app lagi sendiri.
  ${If} ${Silent}
    Exec '"$INSTDIR\Bywan Agent.exe"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  nsExec::ExecToLog 'taskkill /IM "Bywan Agent.exe" /F'
  RMDir /r "$INSTDIR"
  Delete "$DESKTOP\Bywan Agent.lnk"
  RMDir /r "$SMPROGRAMS\Bywan Agent"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent"
  ; Data pengguna (%APPDATA%\id.bywan.agent) sengaja tidak dihapus.
SectionEnd
