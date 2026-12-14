Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\MistNote"
Name "雾笺 Mist"
OutFile "..\out\Mist-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Mist"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Mist"
VIAddVersionKey "FileDescription" "雾笺 Mist 安装向导"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Mist contributors"
!define MUI_ICON "..\target\Mist.ico"
!define MUI_UNICON "..\target\Mist.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT "安装向导将为当前用户安装雾笺 Mist。$\r$\n$\r$\n升级前请右击托盘图标退出雾笺，并断开 MCP 客户端。已有笔记和设置会保留在本机。"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Mist.exe"
!define MUI_FINISHPAGE_RUN_TEXT "启动雾笺"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
Function .onInit
  ReadRegStr $0 HKCU "${APPKEY}" "InstallLocation"
  StrCmp $0 "" +2
    StrCpy $INSTDIR $0
FunctionEnd
Section "雾笺主程序" Main
  SectionIn RO
  SetOutPath "$INSTDIR"
  File /oname=Mist.exe "..\target\release\mist-note.exe"
  File "..\target\release\mist-mcp.exe"
  File "..\target\Mist.ico"
  File /oname=Mist-LICENSE.txt "..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\雾笺 Mist.lnk" "$INSTDIR\Mist.exe" "" "$INSTDIR\Mist.ico"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "雾笺 Mist"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\Mist.ico"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd
Section "桌面快捷方式" DesktopIcon
  CreateShortcut "$DESKTOP\雾笺 Mist.lnk" "$INSTDIR\Mist.exe" "" "$INSTDIR\Mist.ico"
SectionEnd
Section "AI 任务记录 Skill" Skill
  SetOutPath "$INSTDIR\mist-progress"
  File "..\skills\mist-progress\SKILL.md"
  SetOutPath "$INSTDIR\mist-progress\agents"
  File "..\skills\mist-progress\agents\openai.yaml"
SectionEnd
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Main} "包含任务清单、桌面胶囊、提醒与本机 MCP 服务。"
  !insertmacro MUI_DESCRIPTION_TEXT ${DesktopIcon} "在桌面创建雾笺快捷方式。"
  !insertmacro MUI_DESCRIPTION_TEXT ${Skill} "将 mist-progress 文件放入安装目录，供 AI 客户端导入。"
!insertmacro MUI_FUNCTION_DESCRIPTION_END
Section "Uninstall"
  Delete "$INSTDIR\Mist.exe"
  Delete "$INSTDIR\mist-mcp.exe"
  Delete "$INSTDIR\Mist-LICENSE.txt"
  Delete "$INSTDIR\Mist.ico"
  Delete "$INSTDIR\mist-progress\agents\openai.yaml"
  Delete "$INSTDIR\mist-progress\SKILL.md"
  RMDir "$INSTDIR\mist-progress\agents"
  RMDir "$INSTDIR\mist-progress"
  Delete "$SMPROGRAMS\雾笺 Mist.lnk"
  Delete "$DESKTOP\雾笺 Mist.lnk"
  DeleteRegKey HKCU "${APPKEY}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
