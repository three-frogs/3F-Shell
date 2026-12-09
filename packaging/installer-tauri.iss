; 3F-Shell（Tauri v2 版）Windows 安装脚本 · Inno Setup 6
#define MyAppName "3F-Shell"
#define MyAppVersion "0.3.1"
#define MyAppExeName "3f-shell.exe"

[Setup]
AppId={{A7C41E52-3B8D-4C19-9F6A-6D2E5B0C7A31}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=Three Frogs
AppComments=Windows 下对 Linux 的远程 SSH 登录、终端与文件系统可视化操作
DefaultDirName={autopf}\3F-Shell
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
ArchitecturesInstallIn64BitMode=x64compatible
ArchitecturesAllowed=x64compatible
OutputDir=..\dist
OutputBaseFilename=3F-Shell-Setup-{#MyAppVersion}
SetupIconFile=app.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
; 用户数据保存在 %APPDATA%\3F-Shell，卸载时不会删除账号与分组

[Languages]
Name: "chinesesimp"; MessagesFile: "ChineseSimplified.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\src-tauri\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
; MinGW/GNU 工具链下 WebView2 为动态加载，必须随包分发（MSVC 构建可省）
Source: "..\src-tauri\target\release\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "app.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\app.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\app.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent