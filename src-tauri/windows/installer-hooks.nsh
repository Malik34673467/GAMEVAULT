; GAMEVAULT installer hooks (Tauri NSIS).
; After installing or updating, Windows is told to reload icons, so the desktop
; shortcut and the taskbar show the current GAMEVAULT logo right away instead
; of an old cached picture.

!macro NSIS_HOOK_POSTINSTALL
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x0000, p 0, p 0)'
!macroend
