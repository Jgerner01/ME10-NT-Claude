# Zweck:   Testet und baut ME10-NT in der Release-Konfiguration und erzeugt die beiden Dateien, die der Update-Dienst erwartet:
#            dist\ME10-NT-v<Version>-win-x64.zip  und  dist\ME10-NT-v<Version>-win-x64.zip.sha256
#          Die Version stammt aus Cargo.toml. Das Skript veröffentlicht nichts.
# Aufruf:  pwsh -File tools\Release-Paket.ps1
# Autor:   Johann Gerner

$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

$treffer = Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $treffer) { throw "Die Version wurde in Cargo.toml nicht gefunden." }
$tag = "v" + $treffer.Matches[0].Groups[1].Value

cargo test --release
if ($LASTEXITCODE -ne 0) { throw "Tests fehlgeschlagen." }
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build ist fehlgeschlagen." }

$zielordner = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
$exe = Join-Path $zielordner "release\me10_nt.exe"
if (-not (Test-Path $exe)) { throw "$exe wurde nicht erzeugt." }

New-Item -ItemType Directory -Force -Path "dist" | Out-Null
$zipName = "ME10-NT-$tag-win-x64.zip"
$zipPfad = Join-Path "dist" $zipName
Compress-Archive -Path $exe -DestinationPath $zipPfad -Force

$hash = (Get-FileHash -Algorithm SHA256 -Path $zipPfad).Hash
[System.IO.File]::WriteAllText((Join-Path (Resolve-Path "dist") "$zipName.sha256"), "$hash  $zipName`n")

Write-Host "Fertig: $zipPfad und $zipPfad.sha256 (Tag $tag)"

# Kopie unter gleichbleibendem Namen für den Starter (releases/latest/download/...)
Copy-Item $zipPfad "dist\ME10-NT-win-x64.zip" -Force
[System.IO.File]::WriteAllText((Join-Path (Resolve-Path "dist") "ME10-NT-win-x64.zip.sha256"), "$hash  ME10-NT-win-x64.zip`n")

Push-Location "starter"
cargo build --release
$ok = $LASTEXITCODE -eq 0
Pop-Location
if (-not $ok) { throw "Der Starter wurde nicht gebaut." }
Copy-Item (Join-Path $zielordner "release\me10_starter.exe") "dist\ME10-NT-Starter.exe" -Force
# Anleitungen für den Download im Fenster „Info“ (releases/latest/download/...)
Copy-Item "anleitung\*.docx" "dist" -Force
Write-Host "Alle Dateien aus dist an das Release anhaengen."
