#!/usr/bin/env node
// Construit l'installateur Windows (NSIS) que le launcher télécharge : Asterelle-Setup-<version>-x64.exe.
// Il part du ZIP portable produit par build-rc.mjs (application corrigée, fusibles durcis) et reprend
// le script d'installation de la source (scripts/make-installer.mjs) : installation par utilisateur dans
// %LOCALAPPDATA%\Programs\Asterelle\Versions\<version>, bascule atomique, ancienne version conservée en cas d'échec.
//   node natif/scripts/build-installer.mjs --version 0.8.3      (MAKENSIS=… pour un autre compilateur)
// Rien n'est publié : le fichier reste dans natif/.work/out.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFile, mkdir, readFile, readdir, rm, writeFile, copyFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { unzipSync } from 'fflate';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const work = join(repo, 'natif', '.work');
const at = process.argv.indexOf('--version');
const version = at > 0 ? process.argv[at + 1] : '';
const preview = process.argv.includes('--os-preview');
const appLabel = preview ? 'Asterelle OS Apercu' : 'Asterelle';
if (preview ? !/^0\.9\.0-rc\.[1-9]\d{0,3}$/.test(version) : !/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Version attendue : X.Y.Z (le launcher refuse les suffixes -rc).');
const zipFile = join(work, 'out', `Asterelle-${version}-Windows-x64-portable.zip`);
if (!existsSync(zipFile)) throw new Error(`Lance d’abord « npm run natif:rc -- --version ${version} ».`);

// 1. Dossier déplié (équivalent de release/win-unpacked).
const stage = join(work, 'installer');
const root = join(stage, 'win-unpacked');
await rm(stage, { recursive: true, force: true });
const entries = unzipSync(new Uint8Array(await readFile(zipFile)));
const prefix = Object.keys(entries).every(name => name.startsWith(`Asterelle-${version}-Windows-x64/`)) ? `Asterelle-${version}-Windows-x64/` : '';
for (const [name, bytes] of Object.entries(entries)) {
  if (name.endsWith('/')) continue;
  const target = join(root, ...name.slice(prefix.length).split('/'));
  await mkdir(dirname(target), { recursive: true });
  await writeFile(target, bytes);
}
const icon = join(stage, 'asterelle.ico');
await copyFile(join(work, 'app', 'desktop', 'asterelle.ico'), icon);

// 2. Script NSIS (identique à scripts/make-installer.mjs de la source).
const output = join(work, 'out', `Asterelle-Setup-${version}-x64.exe`);
const nsi = join(stage, 'asterelle-installer.nsi');
const escaped = value => value.replaceAll('$', '$$').replaceAll('"', '$\\"');
const directories = [], files = [];
async function crawl(dir = '', windows = '') {
  for (const entry of (await readdir(join(root, dir), { withFileTypes: true })).sort((a, b) => a.name.localeCompare(b.name))) {
    const next = windows + entry.name;
    if (entry.isDirectory()) { directories.unshift(next); await crawl(join(dir, entry.name), next + '\\'); }
    else if (entry.isFile()) files.push(next);
    else throw new Error('Entrée non régulière : ' + next);
  }
}
await crawl();
const registry = 'Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\' + appLabel;
const source = `Unicode true
Name "${appLabel} ${version}"
OutFile "${escaped(output)}"
InstallDir "$LOCALAPPDATA\\Programs\\${appLabel}"
RequestExecutionLevel user
SetCompressor zlib
Icon "${escaped(icon)}"
UninstallIcon "${escaped(icon)}"
VIProductVersion "${preview ? version.replace('-rc.', '.') : version+'.0'}"
VIAddVersionKey "ProductName" "${appLabel}"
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
  File /r "${escaped(root)}/*"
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
  CreateDirectory "$SMPROGRAMS\\${appLabel}"
  CreateShortcut "$SMPROGRAMS\\${appLabel}\\${appLabel}.lnk" "$ReleaseDir\\Asterelle.exe"
  IfFileExists "$DESKTOP\\${appLabel}.lnk" 0 +2
  CreateShortcut "$DESKTOP\\${appLabel}.lnk" "$ReleaseDir\\Asterelle.exe"
  WriteRegStr HKCU "${registry}" "DisplayName" "${appLabel}"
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
  Delete "$SMPROGRAMS\\${appLabel}\\${appLabel}.lnk"
  RMDir "$SMPROGRAMS\\${appLabel}"
  Delete "$DESKTOP\\${appLabel}.lnk"
  DeleteRegKey HKCU "${registry}"
  removeFiles:
${files.map(file => '  Delete "$INSTDIR\\' + escaped(file) + '"').join('\n')}
  Delete "$INSTDIR\\install-complete.dat"
  Delete "$INSTDIR\\Désinstaller Asterelle.exe"
${directories.map(file => '  RMDir "$INSTDIR\\' + escaped(file) + '"').join('\n')}
  RMDir "$INSTDIR"
SectionEnd
`;
await writeFile(nsi, source);
const build = spawnSync(process.env.MAKENSIS || 'makensis', ['-V2', nsi], { stdio: 'inherit' });
if (build.error) throw build.error;
if (build.status !== 0) process.exit(build.status || 1);

// 3. Relecture : l'installateur contient exactement les fichiers du ZIP portable.
const listing = spawnSync('7z', ['l', '-slt', output], { encoding: 'utf8' });
if (listing.status === 0) {
  const packed = new Set(listing.stdout.split('\n').filter(line => line.startsWith('Path = $_0_') || line.startsWith('Path = $INSTDIR')).map(line => line.replace(/^Path = \$(?:_0_|INSTDIR)[\\/]/, '').replaceAll('\\', '/')));
  const missing = Object.keys(entries).filter(name => !name.endsWith('/')).map(name => name.slice(prefix.length)).filter(name => !packed.has(name));
  console.log(missing.length ? `ÉCHEC relecture : ${missing.length} fichier(s) absent(s), ex. ${missing.slice(0, 3).join(', ')}` : `OK   relecture : ${files.length} fichiers du ZIP portable présents dans l’installateur`);
  if (missing.length) process.exitCode = 1;
} else console.log('(7z absent : relecture de l’installateur non faite)');
const hash = createHash('sha256').update(await readFile(output)).digest('hex');
await appendFile(join(work, 'out', `SHA256SUMS-${version}.txt`), `${hash}  Asterelle-Setup-${version}-x64.exe\n`);
console.log(`Asterelle-Setup-${version}-x64.exe\nSHA-256 ${hash}\n(local, non publié : natif/.work/out)`);
