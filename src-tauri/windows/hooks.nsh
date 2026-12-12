; Fresh installs always get a Desktop shortcut and a Start Menu shortcut.
; Tauri already writes the Start Menu shortcut and, on the finish page, offers
; a desktop checkbox that is on by default. This hook also creates the Desktop
; shortcut during the install section, so a silent install and an unchecked box
; still leave OneKit launchable from the desktop. Updates and /NS are skipped
; inside CreateOrUpdateDesktopShortcut itself.
!macro NSIS_HOOK_POSTINSTALL
  Call CreateOrUpdateDesktopShortcut
!macroend
