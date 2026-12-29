Unicode true
ManifestDPIAware true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
!include "Sections.nsh"
!include "FileFunc.nsh"

!define NAME "Velox Terminal"
!define APPKEY "Software\VeloxTerminal"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\VeloxTerminal"
!define VERB "VeloxTerminal.OpenHere"
!ifndef VERSION
!define VERSION "0.5.0"
!endif
!ifndef OUTPUT_DIR
!define OUTPUT_DIR "..\dist"
!endif

Name "${NAME}"
OutFile "${OUTPUT_DIR}\velox-terminal-${VERSION}-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Velox Terminal"
InstallDirRegKey HKCU "${APPKEY}" "Path"
SetCompressor /SOLID lzma
InstType "Velox Terminal"
InstType "Velox Max"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "Velox Terminal Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Velox Terminal contributors"

!define MUI_ABORTWARNING
!define MUI_ICON "..\assets\velox.ico"
!define MUI_UNICON "..\assets\velox.ico"
!define MUI_LANGDLL_WINDOWTITLE "Velox Terminal"
!define MUI_LANGDLL_INFO "Language / Язык / Idioma"
!define MUI_LANGDLL_ALWAYSSHOW
!define MUI_LANGDLL_ALLLANGUAGES
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Spanish"

LangString Verb ${LANG_ENGLISH} "Open with Velox"
LangString Verb ${LANG_RUSSIAN} "Открыть с помощью Velox"
LangString Verb ${LANG_SPANISH} "Abrir con Velox"
LangString GitTool ${LANG_ENGLISH} "Git graph and branches"
LangString GitTool ${LANG_RUSSIAN} "Граф и ветки Git"
LangString GitTool ${LANG_SPANISH} "Grafo y ramas de Git"
LangString GitInfo ${LANG_ENGLISH} "View commits, branches and changes. Requires Git for Windows on PATH. Ctrl+Alt+G."
LangString GitInfo ${LANG_RUSSIAN} "Коммиты, ветки и изменения. Требуется Git для Windows в PATH. Ctrl+Alt+G."
LangString GitInfo ${LANG_SPANISH} "Consulta commits, ramas y cambios. Requiere Git para Windows en PATH. Ctrl+Alt+G."
LangString CoreInfo ${LANG_ENGLISH} "Install the terminal with a file browser and editor, and add a Start menu shortcut."
LangString CoreInfo ${LANG_RUSSIAN} "Установить терминал с просмотром и редактированием файлов. Добавить ярлык в меню «Пуск»."
LangString CoreInfo ${LANG_SPANISH} "Instalar el terminal con explorador y editor de archivos y añadir un acceso directo al menú Inicio."
LangString VerbInfo ${LANG_ENGLISH} "Add a File Explorer action for folders, drives and folder backgrounds. Velox will start in the selected directory."
LangString VerbInfo ${LANG_RUSSIAN} "Добавить пункт в контекстное меню папок, дисков и свободной области Проводника. Терминал откроется в выбранной папке."
LangString VerbInfo ${LANG_SPANISH} "Añadir una acción en el menú contextual de carpetas, unidades y fondos de carpeta. Velox se abrirá en la ruta elegida."
LangString Occupied ${LANG_ENGLISH} "Choose a new folder or the existing Velox installation folder."
LangString Occupied ${LANG_RUSSIAN} "Выберите новую папку или папку установленного Velox."
LangString Occupied ${LANG_SPANISH} "Elige una carpeta nueva o la instalación existente de Velox."

!macro Register path param
  WriteRegStr HKCU "Software\Classes\${path}\shell\${VERB}" "" "$(Verb)"
  WriteRegStr HKCU "Software\Classes\${path}\shell\${VERB}" "Icon" '$\"$INSTDIR\velox.exe$\",0'
  WriteRegStr HKCU "Software\Classes\${path}\shell\${VERB}\command" "" '$\"$INSTDIR\velox.exe$\" --directory $\"${param}\.$\"'
!macroend

!macro ClearMenu
  DeleteRegKey HKCU "Software\Classes\Directory\shell\${VERB}"
  DeleteRegKey HKCU "Software\Classes\Directory\Background\shell\${VERB}"
  DeleteRegKey HKCU "Software\Classes\Drive\shell\${VERB}"
!macroend

Section "${NAME}" Core
  SectionIn 1 2 RO
  ReadRegStr $0 HKCU "${APPKEY}" "Path"
  StrCmp $0 $INSTDIR install
  IfFileExists "$INSTDIR\velox.exe" occupied
  IfFileExists "$INSTDIR\Uninstall.exe" occupied
  IfFileExists "$INSTDIR\LICENSE" occupied
  IfFileExists "$INSTDIR\aurora.json" occupied
  IfFileExists "$INSTDIR\velox.tools" occupied
  IfFileExists "$INSTDIR\velox.lang" 0 install
occupied:
  MessageBox MB_ICONSTOP "$(Occupied)" /SD IDOK
  Abort
install:
  SetOutPath "$INSTDIR"
  File "..\target\release\velox.exe"
  File "..\themes\aurora.json"
  File "..\LICENSE"
  FileOpen $0 "$INSTDIR\velox.lang" w
  ${If} $LANGUAGE == ${LANG_RUSSIAN}
    FileWrite $0 "ru"
  ${ElseIf} $LANGUAGE == ${LANG_SPANISH}
    FileWrite $0 "es"
  ${Else}
    FileWrite $0 "en"
  ${EndIf}
  FileClose $0
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Velox Terminal.lnk" "$INSTDIR\velox.exe" '--directory "$PROFILE"'
  WriteRegStr HKCU "${APPKEY}" "Path" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "Language" "$LANGUAGE"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\velox.exe"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
  !insertmacro ClearMenu
SectionEnd

Section /o "$(GitTool)" GitPanel
  SectionIn 2
SectionEnd

Section "-Tools"
  SectionIn 1 2 RO
  FileOpen $0 "$INSTDIR\velox.tools" w
  ${If} ${SectionIsSelected} ${GitPanel}
    FileWrite $0 "git"
  ${EndIf}
  FileClose $0
SectionEnd

Section /o "$(Verb)" Explorer
  SectionIn 2
  !insertmacro Register "Directory" "%1"
  !insertmacro Register "Directory\Background" "%V"
  !insertmacro Register "Drive" "%1"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Core} "$(CoreInfo)"
  !insertmacro MUI_DESCRIPTION_TEXT ${GitPanel} "$(GitInfo)"
  !insertmacro MUI_DESCRIPTION_TEXT ${Explorer} "$(VerbInfo)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function .onInit
  SetRegView 64
  ${IfNot} ${RunningX64}
    Abort
  ${EndIf}
  ; Keep the current choices, including edits made in Settings.
  ReadRegStr $0 HKCU "${APPKEY}" "Path"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\velox.exe"
    ClearErrors
    FileOpen $1 "$0\velox.tools" r
    ${IfNot} ${Errors}
      FileRead $1 $2 3
      FileClose $1
      ${If} $2 == "git"
        !insertmacro SelectSection ${GitPanel}
      ${EndIf}
    ${EndIf}
    ClearErrors
    ReadRegStr $1 HKCU "Software\Classes\Directory\shell\${VERB}\command" ""
    ${If} $1 != ""
      !insertmacro SelectSection ${Explorer}
    ${EndIf}
    ; The user can change the language in Velox after installation.
    ClearErrors
    FileOpen $1 "$0\velox.lang" r
    ${IfNot} ${Errors}
      FileRead $1 $2 2
      FileClose $1
      ${If} $2 == "ru"
        StrCpy $LANGUAGE ${LANG_RUSSIAN}
      ${ElseIf} $2 == "es"
        StrCpy $LANGUAGE ${LANG_SPANISH}
      ${ElseIf} $2 == "en"
        StrCpy $LANGUAGE ${LANG_ENGLISH}
      ${EndIf}
    ${EndIf}
    ClearErrors
  ${EndIf}
  IfSilent silent
  !insertmacro MUI_LANGDLL_DISPLAY
  Return
silent:
  ${GetParameters} $0
  ${GetOptions} $0 "/LANG=" $1
  ${If} $1 != ""
    StrCpy $LANGUAGE $1
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/MAX" $1
  ${IfNot} ${Errors}
    !insertmacro SelectSection ${GitPanel}
    !insertmacro SelectSection ${Explorer}
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/GIT" $1
  ${IfNot} ${Errors}
    !insertmacro SelectSection ${GitPanel}
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/EXPLORER" $1
  IfErrors done
  !insertmacro SelectSection ${Explorer}
done:
FunctionEnd

Function un.onInit
  SetRegView 64
  ReadRegStr $LANGUAGE HKCU "${APPKEY}" "Language"
FunctionEnd

Section "Uninstall"
  ReadRegStr $0 HKCU "${APPKEY}" "Path"
  ${If} $0 == $INSTDIR
    !insertmacro ClearMenu
    Delete "$SMPROGRAMS\Velox Terminal.lnk"
    DeleteRegKey HKCU "${UNKEY}"
    DeleteRegKey HKCU "${APPKEY}"
  ${EndIf}
  Delete "$INSTDIR\velox.exe"
  Delete "$INSTDIR\velox.lang"
  Delete "$INSTDIR\velox.tools"
  Delete "$INSTDIR\aurora.json"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
