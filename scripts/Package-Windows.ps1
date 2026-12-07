param([switch]$PortableOnly)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)
if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) {
    throw 'Ce script doit être exécuté sous Windows.'
}
if ([int](& node -p "process.version.split('.')[0].slice(1)") -lt 24) {
    throw 'Installez Node.js 24 ou une version ultérieure.'
}
& npm.cmd ci
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& npm.cmd test
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if ($PortableOnly) {
    & npm.cmd run package:portable
} else {
    & npm.cmd run package:win
}
exit $LASTEXITCODE
