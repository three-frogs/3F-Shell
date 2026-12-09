; 3F-Shell NSIS 安装脚本
; 编译：.tools\nsis\makensis.exe /V2 installer.nsi
; 产物：..\dist\3F-Shell-<version>-setup.exe

Unicode true
SetCompressor /SOLID lzma
SetCompressorDictSize 32

!define PRODUCT_NAME      "3F-Shell"
!define PRODUCT_VERSION   "0.3.2"
!define PRODUCT_PUBLISHER "3F"
!define PRODUCT_EXE       "3f-shell.exe"
!define PRODUCT_ID        "3F-Shell"
!define UNINST_REG        "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT_ID}"
!define WEBVIEW2_GUID     "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

Name "${PRODUCT_NAME} ${PRODUCT_VERSION}"
OutFile "..\dist\3F-Shell-${PRODUCT_VERSION}-setup.exe"
InstallDir "$LOCALAPPDATA\${PRODUCT_ID}"
InstallDirRegKey HKCU "Software\${PRODUCT_ID}" "InstallDir"
RequestExecutionLevel user
BrandingText "${PRODUCT_NAME} ${PRODUCT_VERSION}"
XPStyle on

VIProductVersion "0.3.2.0"
VIAddVersionKey "ProductName"      "${PRODUCT_NAME}"
VIAddVersionKey "CompanyName"      "${PRODUCT_PUBLISHER}"
VIAddVersionKey "FileDescription"  "${PRODUCT_NAME} 安装程序"
VIAddVersionKey "FileVersion"      "${PRODUCT_VERSION}"
VIAddVersionKey "ProductVersion"   "${PRODUCT_VERSION}"
VIAddVersionKey "LegalCopyright"   "Copyright (C) 2026 ${PRODUCT_PUBLISHER}"

!define MUI_ABORTWARNING
!define MUI_ICON   "app.ico"
!define MUI_UNICON "app.ico"
!define MUI_WELCOMEPAGE_TITLE "安装 ${PRODUCT_NAME} ${PRODUCT_VERSION}"
!define MUI_WELCOMEPAGE_TEXT "这是一个 SSH 远程客户端与文件传输工具。$\r$\n$\r$\n点击「下一步」继续安装。安装目录默认在 %LOCALAPPDATA%\3F-Shell，无需管理员权限。"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PRODUCT_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "立即启动 ${PRODUCT_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ; WebView2 运行时检查（Tauri v2 依赖）
  ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ReadRegStr $1 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ReadRegStr $2 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ${If} $0 == ""
  ${AndIf} $1 == ""
  ${AndIf} $2 == ""
    MessageBox MB_YESNO|MB_ICONEXCLAMATION "未检测到 Microsoft Edge WebView2 运行时，${PRODUCT_NAME} 需要它才能启动。$\r$\n$\r$\n是否现在打开官方下载页面？（可先完成安装，之后再装运行时）" IDNO +2
    ExecShell "open" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
  ${EndIf}
FunctionEnd

Section "安装 ${PRODUCT_NAME}" SecMain
  SetShellVarContext current
  SetOutPath "$INSTDIR"

  File /oname=3f-shell.exe       "..\src-tauri\target\release\3f-shell.exe"
  File /oname=WebView2Loader.dll "..\src-tauri\target\release\WebView2Loader.dll"
  File /oname=app.ico            "app.ico"

  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${PRODUCT_ID}"
  CreateShortCut "$SMPROGRAMS\${PRODUCT_ID}\${PRODUCT_ID}.lnk" "$INSTDIR\${PRODUCT_EXE}" "" "$INSTDIR\${PRODUCT_EXE}" 0
  CreateShortCut "$SMPROGRAMS\${PRODUCT_ID}\卸载 ${PRODUCT_ID}.lnk" "$INSTDIR\uninstall.exe"
  CreateShortCut "$DESKTOP\${PRODUCT_ID}.lnk" "$INSTDIR\${PRODUCT_EXE}" "" "$INSTDIR\${PRODUCT_EXE}" 0

  WriteRegStr   HKCU "Software\${PRODUCT_ID}" "InstallDir" "$INSTDIR"
  WriteRegStr   HKCU "${UNINST_REG}" "DisplayName"     "${PRODUCT_NAME}"
  WriteRegStr   HKCU "${UNINST_REG}" "DisplayVersion"  "${PRODUCT_VERSION}"
  WriteRegStr   HKCU "${UNINST_REG}" "Publisher"       "${PRODUCT_PUBLISHER}"
  WriteRegStr   HKCU "${UNINST_REG}" "DisplayIcon"     "$INSTDIR\${PRODUCT_EXE}"
  WriteRegStr   HKCU "${UNINST_REG}" "InstallLocation" "$INSTDIR"
  WriteRegStr   HKCU "${UNINST_REG}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr   HKCU "${UNINST_REG}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_REG}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_REG}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_REG}" "EstimatedSize" "$0"
SectionEnd

Section "Uninstall"
  SetShellVarContext current

  Delete "$SMPROGRAMS\${PRODUCT_ID}\${PRODUCT_ID}.lnk"
  Delete "$SMPROGRAMS\${PRODUCT_ID}\卸载 ${PRODUCT_ID}.lnk"
  RMDir  "$SMPROGRAMS\${PRODUCT_ID}"
  Delete "$DESKTOP\${PRODUCT_ID}.lnk"

  Delete "$INSTDIR\3f-shell.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\app.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir  "$INSTDIR"

  DeleteRegKey HKCU "${UNINST_REG}"
  DeleteRegKey HKCU "Software\${PRODUCT_ID}"
SectionEnd