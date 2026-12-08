import { spawnSync } from 'node:child_process';
import fs from 'node:fs/promises';
import { join,resolve } from 'node:path';

const compiler=process.env.MAKENSIS || 'makensis';
const packageInfo=JSON.parse(await fs.readFile(new URL('../package.json',import.meta.url),'utf8'));
const version=packageInfo.version;
if(!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Une version numérique à trois segments est attendue.');
const release=resolve(process.env.ASTERELLE_PACKAGE_DIR||'release');
const root=join(release,'win-unpacked');
const icon=resolve('desktop/asterelle.ico');
const output=join(release,'Asterelle-Setup-'+version+'-x64.exe');
const nsi=join(release,'asterelle-installer.nsi');
const escaped = value=>value.replaceAll('$','$$').replaceAll('"','$\\"');
const directories=[], files=[];
async function crawl(dir='',windows='') {
  for(const entry of (await fs.readdir(join(root,dir),{withFileTypes:true})).sort((a,b)=>a.name.localeCompare(b.name))) {
    const next=windows+entry.name;
    if(entry.isDirectory()) {directories.unshift(next);await crawl(join(dir,entry.name),next+'\\');}
    else if(entry.isFile()) files.push(next);
    else throw new Error('Entrée non régulière : '+next);
  }
}
await crawl();
const registry='Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Asterelle';
const source=`Unicode true
Name "Asterelle ${version}"
OutFile "${escaped(output)}"
InstallDir "$LOCALAPPDATA\\Programs\\Asterelle"
RequestExecutionLevel user
SetCompressor zlib
Icon "${escaped(icon)}"
UninstallIcon "${escaped(icon)}"
VIProductVersion "${version}.0"
VIAddVersionKey "ProductName" "Asterelle"
VIAddVersionKey "FileDescription" "Programme d'installation d'Asterelle"
VIAddVersionKey "FileVersion" "${version}"
VIAddVersionKey "LegalCopyright" "Asterelle"
LoadLanguageFile "\${NSISDIR}\\Contrib\\Language files\\French.nlf"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Var StageDir
Var ReleaseDir

Section "Asterelle"
  SetShellVarContext current
  SetRegView 64
  StrCpy $ReleaseDir "$INSTDIR\\Versions\\${version}"
  IfFileExists "$ReleaseDir\\install-complete.dat" installed
  ClearErrors
  CreateDirectory "$INSTDIR\\Versions"
  IfErrors failed
  GetTempFileName $StageDir "$INSTDIR\\Versions"
  IfErrors failed
  Delete "$StageDir"
  SetOutPath "$StageDir"
  SetOverwrite on
  ClearErrors
  File /r "${escaped(root)}${process.platform==='win32'?'\\':'/'}*"
  IfErrors failed
  WriteUninstaller "$StageDir\\Désinstaller Asterelle.exe"
  IfErrors failed
  FileOpen $0 "$StageDir\\install-complete.dat" w
  IfErrors failed
  FileWrite $0 "${version}"
  FileClose $0
  SetOutPath "$INSTDIR"
  ClearErrors
  Rename "$StageDir" "$ReleaseDir"
  IfErrors failed
  StrCpy $StageDir ""
  installed:
  SetOutPath "$ReleaseDir"
  CreateDirectory "$SMPROGRAMS\\Asterelle"
  CreateShortcut "$SMPROGRAMS\\Asterelle\\Asterelle.lnk" "$ReleaseDir\\Asterelle.exe"
  IfFileExists "$DESKTOP\\Asterelle.lnk" 0 +2
  CreateShortcut "$DESKTOP\\Asterelle.lnk" "$ReleaseDir\\Asterelle.exe"
  WriteRegStr HKCU "${registry}" "DisplayName" "Asterelle"
  WriteRegStr HKCU "${registry}" "DisplayVersion" "${version}"
  WriteRegStr HKCU "${registry}" "DisplayIcon" "$ReleaseDir\\Asterelle.exe"
  WriteRegStr HKCU "${registry}" "InstallLocation" "$ReleaseDir"
  WriteRegStr HKCU "${registry}" "UninstallString" '"$ReleaseDir\\Désinstaller Asterelle.exe"'
  WriteRegDWORD HKCU "${registry}" "NoModify" 1
  WriteRegDWORD HKCU "${registry}" "NoRepair" 1
  Goto done
  failed:
    SetOutPath "$INSTDIR"
    StrCmp $StageDir "" +2
    RMDir /r "$StageDir"
    MessageBox MB_ICONSTOP "La mise à jour n'a pas été installée. L'ancienne version est toujours disponible."
    SetErrorLevel 1
    Abort
  done:
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  ReadRegStr $0 HKCU "${registry}" "InstallLocation"
  StrCmp $0 "$INSTDIR" 0 removeFiles
  Delete "$SMPROGRAMS\\Asterelle\\Asterelle.lnk"
  RMDir "$SMPROGRAMS\\Asterelle"
  Delete "$DESKTOP\\Asterelle.lnk"
  DeleteRegKey HKCU "${registry}"
  removeFiles:
${files.map(file=>'  Delete "$INSTDIR\\'+escaped(file)+'"').join('\n')}
  Delete "$INSTDIR\\install-complete.dat"
  Delete "$INSTDIR\\Désinstaller Asterelle.exe"
${directories.map(file=>'  RMDir "$INSTDIR\\'+escaped(file)+'"').join('\n')}
  RMDir "$INSTDIR"
SectionEnd
`;
await fs.writeFile(nsi,source);
const build=spawnSync(compiler,['-V3',nsi],{stdio:'inherit'});
if(build.error) throw build.error;
if(build.status!==0) process.exitCode=build.status || 1;
else console.log('Installateur : '+output);
