# Essai réel du lanceur sur une machine Windows jetable (CI) : installation, ouverture,
# version qui ne démarre pas, retour arrière, désinstallation.
# usage : pwsh outils/essai-installateur.ps1 <dossier avec l’archive>
param([Parameter(Mandatory)][string]$Livraison)
# PowerShell prend « ’ » pour une apostrophe de chaîne : les textes qui en portent sont entre guillemets doubles.
$ErrorActionPreference = 'Stop'

function Verifie($ok, $texte) {
  if (-not $ok) { throw "ÉCHEC : $texte" }
  "ok   $texte"
}
function Lance($exe, [string[]]$arguments) {
  # `-Wait` attendrait aussi l'application que le lanceur vient d'ouvrir : on n'attend que lui.
  $p = Start-Process -FilePath $exe -ArgumentList $arguments -PassThru
  $null = $p.Handle # sans cette lecture, ExitCode reste vide
  if (-not $p.WaitForExit(120000)) { $p.Kill(); throw "ÉCHEC : $exe $arguments ne rend pas la main" }
  return $p.ExitCode
}

$nom = 'Asterelle Rust Aperçu'
$place = Join-Path $env:LOCALAPPDATA "Programs\$nom"
if (Test-Path $place) { throw "$place existe déjà : cet essai est réservé à une machine jetable." }
$travail = Join-Path ([IO.Path]::GetTempPath()) "asterelle-essai-$PID"
New-Item -ItemType Directory $travail | Out-Null
$env:ASTERELLE_PROFILS = Join-Path $travail 'Profils'

$zip = Get-ChildItem $Livraison -Filter 'Asterelle-Rust-Apercu-*-x64.zip' | Select-Object -First 1
$empreinte = (Get-FileHash $zip.FullName -Algorithm SHA256).Hash.ToLower()
Verifie ((Get-Content (Join-Path $Livraison 'SHA256SUMS.txt')) -eq "$empreinte  $($zip.Name)") 'SHA256SUMS correspond'
Expand-Archive $zip.FullName (Join-Path $travail 'archive')
$lanceur = Join-Path $travail 'archive\Lanceur.exe'
$info = (Get-Item $lanceur).VersionInfo
Verifie ($info.FileDescription -eq 'Lanceur Asterelle') "description du lanceur : $($info.FileDescription)"
Verifie ((Get-Item (Join-Path $travail 'archive\Asterelle.exe')).VersionInfo.ProductName -eq 'Asterelle') "nom de l’application"

Verifie ((Lance $lanceur @('--installer', "`"$($zip.FullName)`"")) -eq 0) 'installation sans fenêtre'
$version = $zip.Name -replace '^Asterelle-Rust-Apercu-', '' -replace '-x64\.zip$', ''
$app = Join-Path $place "Versions\$version\Asterelle.exe"
Verifie (Test-Path $app) "application dans $app"
$cle = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$nom"
$entree = Get-ItemProperty $cle
Verifie ($entree.DisplayVersion -eq $version) "Applications installées : $($entree.DisplayName) $($entree.DisplayVersion)"
$menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
$raccourci = Join-Path $menu "$nom.lnk"
$lien = (New-Object -ComObject WScript.Shell).CreateShortcut($raccourci)
Verifie ($lien.TargetPath -eq (Join-Path $place 'Lanceur.exe') -and $lien.Arguments -eq '--ouvrir') "raccourci vers $($lien.TargetPath) $($lien.Arguments)"
Verifie (Test-Path (Join-Path $menu 'Lanceur Asterelle.lnk')) 'raccourci du lanceur'

function Ouvertes { @(Get-Process Asterelle -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($place) }) }
$installe = Join-Path $place 'Lanceur.exe'
Verifie ((Lance $installe @('--ouvrir')) -eq 0) 'ouverture par le lanceur'
$ouvertes = Ouvertes
Verifie ($ouvertes.Count -eq 1 -and $ouvertes[0].Path -eq $app) "l’application tourne"
$ouvertes | Stop-Process
Verifie (Test-Path (Join-Path $env:ASTERELLE_PROFILS $nom)) 'profil séparé créé'

# Une version suivante qui s’arrête aussitôt : `where.exe` sans argument rend une erreur.
$suivante = $version -replace '\d+$', { [int]$_.Value + 1 }
$casse = Join-Path $travail 'casse'
New-Item -ItemType Directory $casse | Out-Null
Copy-Item "$env:SystemRoot\System32\where.exe" (Join-Path $casse 'Asterelle.exe')
Copy-Item $lanceur (Join-Path $casse 'Lanceur.exe')
$mauvaise = Join-Path $travail "Asterelle-Rust-Apercu-$suivante-x64.zip"
Compress-Archive "$casse\*" $mauvaise
Verifie ((Lance $installe @('--installer', "`"$mauvaise`"")) -eq 0) "mise à jour vers $suivante, le lanceur installé se remplace"
$etat = Join-Path $place 'lanceur.json'
Verifie ((Get-Content $etat -Raw | ConvertFrom-Json).version -eq $suivante) "$suivante active"
$fenetre = Start-Process -FilePath $installe -ArgumentList '--ouvrir' -PassThru
$fin = (Get-Date).AddSeconds(30)
do { Start-Sleep -Milliseconds 500; $lu = Get-Content $etat -Raw | ConvertFrom-Json } until ($lu.version -eq $version -or (Get-Date) -gt $fin)
Verifie ($lu.version -eq $version -and $lu.ecartee -eq $suivante) "retour automatique à $version, $suivante écartée"
Start-Sleep -Seconds 4
$fenetre.Refresh()
Verifie (-not $fenetre.HasExited) 'le lanceur explique le retour dans sa fenêtre'
Verifie ((Ouvertes).Count -eq 1) 'la version précédente tourne'
$memoire = [math]::Round($fenetre.WorkingSet64 / 1MB, 1)
"     mémoire du lanceur : $memoire Mo"
Stop-Process -Id $fenetre.Id
Ouvertes | Stop-Process
Start-Sleep -Seconds 1

Verifie ((Lance $installe @('--desinstaller', '--silencieux')) -eq 0) 'désinstallation'
$fin = (Get-Date).AddSeconds(30)
while ((Test-Path $place) -and (Get-Date) -lt $fin) { Start-Sleep -Milliseconds 500 }
Verifie (-not (Test-Path $place)) 'dossier effacé, lanceur compris'
Verifie (-not (Test-Path $cle) -and -not (Test-Path $raccourci)) 'entrée et raccourcis retirés'
Verifie (Test-Path (Join-Path $env:ASTERELLE_PROFILS $nom)) 'profil gardé'
Remove-Item $travail -Recurse -Force
'Essai complet réussi'
