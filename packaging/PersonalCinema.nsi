Unicode true
Name "Lunar"
OutFile "${ROOT}\dist\Lunar-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Personal Cinema"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "${ROOT}\assets\cinema.ico"
!include "MUI2.nsh"
!include "LogicLib.nsh"
Var Action
Var Description
Var ProgressTitle
Var FinishTitle

!define MUI_ICON "${ROOT}\assets\cinema.ico"
!define MUI_UNICON "${ROOT}\assets\cinema.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${ROOT}\assets\lunar-welcome.bmp"
!define MUI_WELCOMEPAGE_TITLE "$Action Lunar"
!define MUI_WELCOMEPAGE_TEXT "$Description"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW ShowAction
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_HEADER_TEXT "$ProgressTitle"
!define MUI_PAGE_HEADER_SUBTEXT "Please wait while Setup copies the program files."
!define MUI_INSTFILESPAGE_FINISHHEADER_TEXT "$FinishTitle"
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$FinishTitle"
!define MUI_FINISHPAGE_TEXT "Lunar is ready to use. Click Finish to close Setup."
!define MUI_FINISHPAGE_RUN "$INSTDIR\Lunar.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  IfFileExists "$INSTDIR\PersonalCinema.exe" update
  IfFileExists "$INSTDIR\Lunar.exe" update
  StrCpy $Action "Install"
  StrCpy $ProgressTitle "Installing Lunar"
  StrCpy $FinishTitle "Lunar installed"
  StrCpy $Description "Setup will install Lunar for your Windows account and create a desktop shortcut.$\r$\n$\r$\nDestination folder$\r$\n$INSTDIR"
  Return
update:
  StrCpy $Action "Update"
  StrCpy $ProgressTitle "Updating Lunar"
  StrCpy $FinishTitle "Lunar updated"
  StrCpy $Description "Setup found Lunar in this folder.$\r$\n$INSTDIR$\r$\n$\r$\nQuit Lunar before updating. Your library, watch history and settings will stay in place."
FunctionEnd

Function ShowAction
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:$Action"
FunctionEnd

; Test write access without truncating files. A background cache worker can
; keep the executable open even after the player window has closed.
Function CheckFile
  IfFileExists "$0" 0 done
retry:
  System::Call 'kernel32::CreateFileW(w r0, i 0x40000000, i 0, p 0, i 3, i 0, p 0) p.r1'
  ${If} $1 == -1
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Setup cannot replace $0.$\r$\n$\r$\nQuit Lunar. Check that you can write to this folder, then click Retry." /SD IDCANCEL IDRETRY retry
    SetErrorLevel 1
    Abort
  ${EndIf}
  System::Call 'kernel32::CloseHandle(p r1)'
done:
FunctionEnd

Section "Lunar"
  SetShellVarContext current
  ; Check all destinations before replacing any part of the old installation.
  StrCpy $0 "$INSTDIR\PersonalCinema.exe"
  Call CheckFile
  StrCpy $0 "$INSTDIR\Lunar.exe"
  Call CheckFile
  StrCpy $0 "$INSTDIR\libmpv-2.dll"
  Call CheckFile
  StrCpy $0 "$INSTDIR\vulkan-1.dll"
  Call CheckFile

  SetOutPath "$INSTDIR"
  File "${ROOT}\dist\windows\Lunar.exe"
  File "${ROOT}\dist\windows\libmpv-2.dll"
  File "${ROOT}\dist\windows\vulkan-1.dll"
  File "${ROOT}\dist\windows\README.md"
  File "${ROOT}\dist\windows\LICENSE"
  File "${ROOT}\dist\windows\ThirdParty.txt"
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PersonalCinema" "DisplayIcon"
  ${If} $0 == "$INSTDIR\PersonalCinema.exe"
  Delete "$INSTDIR\PersonalCinema.exe"
  Delete "$DESKTOP\Personal Cinema.lnk"
  Delete "$SMPROGRAMS\Personal Cinema.lnk"
  ${EndIf}
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Lunar.lnk" "$INSTDIR\Lunar.exe"
  CreateShortcut "$SMPROGRAMS\Lunar.lnk" "$INSTDIR\Lunar.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PersonalCinema" "DisplayName" "Lunar"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PersonalCinema" "DisplayVersion" "2.1.0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PersonalCinema" "DisplayIcon" "$INSTDIR\Lunar.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PersonalCinema" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Lunar.lnk"
  Delete "$DESKTOP\Lunar.lnk"
  Delete "$INSTDIR\Lunar.exe"
  Delete "$INSTDIR\libmpv-2.dll"
  Delete "$INSTDIR\vulkan-1.dll"
  Delete "$INSTDIR\ThirdParty.txt"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\PersonalCinema"
SectionEnd
