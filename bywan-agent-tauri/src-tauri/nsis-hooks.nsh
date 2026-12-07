; Hook installer Tauri supaya update dari updater Electron sekarang
; (manifest installer_url + spawn "/S") diterima tanpa install manual:
; - folder install sama persis: %LOCALAPPDATA%\Programs\Bywan Agent
; - exe sama: "Bywan Agent.exe", shortcut Desktop + Start Menu sama
; - sisa payload Electron dibersihkan, data app di %APPDATA% tidak disentuh
; - mode diam (/S) menjalankan app lagi sesudah install
; Tauri currentUser default-nya $LOCALAPPDATA\Bywan Agent, jadi $INSTDIR
; dipaksa di sini sebelum file disalin; shortcut/uninstaller/registry
; sesudahnya memakai $INSTDIR yang sama.

!macro NSIS_HOOK_PREINSTALL
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Bywan Agent"
  ; WAJIB: template Tauri menjalankan "SetOutPath $INSTDIR" SEBELUM
  ; hook ini, jadi mengubah $INSTDIR saja tidak memindahkan tujuan
  ; salin file (run5: exe mendarat di default $LOCALAPPDATA\Bywan
  ; Agent). SetOutPath ulang di sini mengarahkan File berikutnya,
  ; WriteUninstaller, shortcut, dan registry ke folder Programs.
  CreateDirectory "$INSTDIR"
  SetOutPath "$INSTDIR"
  ; Tutup app lama kalau sedang jalan (update dari dalam app: updater
  ; Electron menjalankan installer /S lalu app lama keluar sendiri;
  ; taskkill memastikan file exe tidak terkunci saat ditimpa).
  nsExec::ExecToLog 'taskkill /IM "Bywan Agent.exe" /F'
  Sleep 500
  ; Bersihkan sisa payload Electron di folder yang sama supaya ukuran
  ; install benar-benar turun. Hanya file/direktori bawaan Electron;
  ; sesi login ada di %APPDATA%\Bywan Agent, tidak disentuh.
  RMDir /r "$INSTDIR\resources"
  RMDir /r "$INSTDIR\locales"
  Delete "$INSTDIR\chrome_100_percent.pak"
  Delete "$INSTDIR\chrome_200_percent.pak"
  Delete "$INSTDIR\resources.pak"
  Delete "$INSTDIR\icudtl.dat"
  Delete "$INSTDIR\snapshot_blob.bin"
  Delete "$INSTDIR\v8_context_snapshot.bin"
  Delete "$INSTDIR\LICENSES.chromium.html"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\version"
  Delete "$INSTDIR\d3dcompiler_47.dll"
  Delete "$INSTDIR\dxcompiler.dll"
  Delete "$INSTDIR\electron_wer.dll"
  Delete "$INSTDIR\ffmpeg.dll"
  Delete "$INSTDIR\libEGL.dll"
  Delete "$INSTDIR\libGLESv2.dll"
  Delete "$INSTDIR\vk_swiftshader.dll"
  Delete "$INSTDIR\vk_swiftshader_icd.json"
  Delete "$INSTDIR\vulkan-1.dll"
  ; Uninstaller lama Electron diganti uninstaller Tauri (uninstall.exe).
  Delete "$INSTDIR\Uninstall Bywan Agent.exe"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Shortcut sama seperti installer Electron: folder Start Menu
  ; "Bywan Agent" berisi app + uninstall, plus Desktop.
  CreateDirectory "$SMPROGRAMS\Bywan Agent"
  CreateShortcut "$SMPROGRAMS\Bywan Agent\Bywan Agent.lnk" "$INSTDIR\Bywan Agent.exe" "" "$INSTDIR\Bywan Agent.exe" 0
  CreateShortcut "$SMPROGRAMS\Bywan Agent\Uninstall Bywan Agent.lnk" "$INSTDIR\uninstall.exe"
  CreateShortcut "$DESKTOP\Bywan Agent.lnk" "$INSTDIR\Bywan Agent.exe" "" "$INSTDIR\Bywan Agent.exe" 0
  ; Registry sama seperti installer Electron supaya entri Programs dan
  ; lokasi install tidak dobel sesudah pindah dari Electron.
  WriteRegStr HKCU "Software\Bywan Agent" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "DisplayName" "Bywan Agent"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "DisplayVersion" "4.8.3"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "Publisher" "Bywan"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "DisplayIcon" "$INSTDIR\Bywan Agent.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent" "NoRepair" 1
  ; Mode diam (/S, dipakai updater): jalankan app lagi sesudah install.
  IfSilent 0 +2
    Exec '"$INSTDIR\Bywan Agent.exe"'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::ExecToLog 'taskkill /IM "Bywan Agent.exe" /F'
  Sleep 500
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$DESKTOP\Bywan Agent.lnk"
  RMDir /r "$SMPROGRAMS\Bywan Agent"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Bywan Agent"
  DeleteRegKey HKCU "Software\Bywan Agent"
  ; Data app di %APPDATA% sengaja tidak dihapus: sesi login aman.
!macroend
