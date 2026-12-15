# Contrôle sur un poste GitHub Windows jetable, sans toucher à une installation stable.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
  throw 'Ce contrôle est réservé au poste Windows temporaire de CI.'
}
$version = $env:VERSION
if ($version -notmatch '^0\.9\.0-rc\.\d+$') { throw 'Numéro de préversion absent.' }
function Invoke-AsterelleProcess([string]$Path, [string[]]$Parameters) {
  $process = Start-Process -FilePath $Path -ArgumentList $Parameters -PassThru
  if (!$process.WaitForExit(90000)) { $process.Kill($true); throw "Lancement trop long ($Path)" }
  if ($process.ExitCode -ne 0) { throw "Échec de $Path ($($process.ExitCode))" }
}
$setup = (Resolve-Path ".\Asterelle-Setup-$version-x64.exe").Path
$zip = (Resolve-Path ".\Asterelle-$version-Windows-x64-portable.zip").Path
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Asterelle OS Apercu'
$installed = Join-Path $dir "Versions\$version"
if (Test-Path $dir) { throw 'Profil de test non vierge.' }
Expand-Archive -LiteralPath $zip -DestinationPath '.\portable'
$portable = (Get-ChildItem -LiteralPath '.\portable' -Filter 'Asterelle.exe' -Recurse -File)
if (@($portable).Count -ne 1) { throw 'Exécutable portable absent ou ambigu.' }
Invoke-AsterelleProcess $portable.FullName @('--asterelle-smoke')
$profile = Join-Path $env:APPDATA 'Asterelle OS Apercu'
if (!(Test-Path $profile)) { throw 'Profil de préversion absent.' }
Write-Host 'OK  Windows portable, profil isolé et démarrage intégré'
Invoke-AsterelleProcess $setup @('/S')
if ((Get-Content -Raw (Join-Path $installed 'install-complete.dat')) -ne $version) { throw 'Installation incomplète.' }
$exe = Join-Path $installed 'Asterelle.exe'
foreach ($file in @('Asterelle.exe','resources\app.asar')) {
  $reference = (Get-FileHash (Join-Path $portable.DirectoryName $file)).Hash
  if ($reference -ne (Get-FileHash (Join-Path $installed $file)).Hash) { throw "Écart $file" }
}
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Asterelle OS Apercu\Asterelle OS Apercu.lnk'
if (!(Test-Path $shortcut)) { throw 'Raccourci Windows absent.' }
Invoke-AsterelleProcess $exe @('--asterelle-smoke')
Write-Host 'OK  Installation Windows, raccourci et lancement du binaire installé'
Invoke-AsterelleProcess $setup @('/S')
Invoke-AsterelleProcess $exe @('--asterelle-smoke')
Write-Host 'OK  Réinstallation et second démarrage'
