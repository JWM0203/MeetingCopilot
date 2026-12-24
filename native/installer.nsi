Unicode true
RequestExecutionLevel user
Name "MeetingCopilot Native"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\MeetingCopilotNativePreview"
Icon "..\build\icon.ico"
UninstallIcon "..\build\icon.ico"
SetCompressor /SOLID lzma
!include "FileFunc.nsh"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\MeetingCopilotNativePreview"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Desktop"
  SetShellVarContext current
  ; The test mode writes only to the supplied isolated directory.
  ClearErrors
  ${GetParameters} $0
  ${GetOptions} $0 "/SMOKE" $1
  IfErrors normal
  StrCmp $INSTDIR "$LOCALAPPDATA\Programs\MeetingCopilotNativePreview" 0 copy
  Abort
normal:
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\MeetingCopilotNativePreview"
copy:
  SetOutPath "$INSTDIR"
  File "${STAGE}\MeetingCopilot.exe"
  ; The portable executable has a runtime window icon, but no Explorer icon resource.
  File /oname=MeetingCopilot.ico "..\build\icon.ico"
  File "${STAGE}\LICENSE"
  File "${STAGE}\LICENSE-Sonora.txt"
  File "${STAGE}\requirements-funasr.txt"
  File "${STAGE}\requirements-moss.txt"
  SetOutPath "$INSTDIR\tools"
  File "${STAGE}\tools\funasr_stream_server.py"
  File "${STAGE}\tools\funasr_device.py"
  File "${STAGE}\tools\moss_asr_server.py"
  File "${STAGE}\tools\moss_asr_utils.py"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  StrCmp $INSTDIR "$LOCALAPPDATA\Programs\MeetingCopilotNativePreview" 0 done
  ; Keep the RC1 install path and uninstall key so existing installs upgrade in place.
  CreateShortcut "$SMPROGRAMS\MeetingCopilot Native.lnk" "$INSTDIR\MeetingCopilot.exe" "" "$INSTDIR\MeetingCopilot.ico" 0
  ; Current-user desktop (including a redirected desktop); keep older Electron links distinct.
  ClearErrors
  CreateShortcut "$DESKTOP\MeetingCopilot Native.lnk" "$INSTDIR\MeetingCopilot.exe" "" "$INSTDIR\MeetingCopilot.ico" 0
  IfErrors 0 +2
  DetailPrint "Could not create the desktop shortcut. Use the Start menu instead."
  Delete "$SMPROGRAMS\MeetingCopilot Native Preview.lnk"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "MeetingCopilot Native"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\MeetingCopilot.ico"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
done:
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  ; Keep the user profile and any files added by the user.
  Delete "$INSTDIR\MeetingCopilot.exe"
  IfFileExists "$INSTDIR\MeetingCopilot.exe" 0 cleaned
  Abort
cleaned:
  Delete "$INSTDIR\MeetingCopilot.ico"
  Delete "$INSTDIR\tools\funasr_stream_server.py"
  Delete "$INSTDIR\tools\funasr_device.py"
  Delete "$INSTDIR\tools\moss_asr_server.py"
  Delete "$INSTDIR\tools\moss_asr_utils.py"
  RMDir "$INSTDIR\tools"
  Delete "$INSTDIR\requirements-funasr.txt"
  Delete "$INSTDIR\requirements-moss.txt"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\LICENSE-Sonora.txt"
  StrCmp $INSTDIR "$LOCALAPPDATA\Programs\MeetingCopilotNativePreview" 0 done
  Delete "$SMPROGRAMS\MeetingCopilot Native Preview.lnk"
  Delete "$SMPROGRAMS\MeetingCopilot Native.lnk"
  Delete "$DESKTOP\MeetingCopilot Native.lnk"
  DeleteRegKey HKCU "${APPKEY}"
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "MeetingCopilotNative"
  StrCmp $0 '"$INSTDIR\MeetingCopilot.exe"' 0 done
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "MeetingCopilotNative"
done:
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
