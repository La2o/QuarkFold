param([string]$MakeNSIS, [switch]$SkipBuild, [string]$SigningThumbprint)
$ErrorActionPreference = 'Stop'
$signing = $PSBoundParameters.ContainsKey('SigningThumbprint')
$menuOptions = @{}
$defines = @()
if ($signing) {
    . "$PSScriptRoot/sign.ps1"
    $cert = Get-QuarkFoldSigningCertificate -Thumbprint $SigningThumbprint
    $identity = Get-QuarkFoldMenuIdentity -Publisher $cert.Subject
    $menuOptions.SigningThumbprint = $cert.Thumbprint
    $defines = Get-QuarkFoldSigningDefines -Identity $identity -Thumbprint $cert.Thumbprint
}
Push-Location (Join-Path $PSScriptRoot '../..')
try {
    if (-not $SkipBuild) {
        cargo build --workspace --release --locked
        if ($LASTEXITCODE) { throw 'Rust release build failed' }
    }
    $hostLine = rustc -vV | Select-String '^host: x86_64-pc-windows-'
    if (-not $hostLine) { throw 'Build this installer on Windows x64 using the native Rust target' }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -eq 'quarkfold-desktop').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a numeric x.y.z version' }
    New-Item -ItemType Directory -Path artifacts -Force | Out-Null
    if ($signing) {
        Invoke-QuarkFoldSigning -Thumbprint $SigningThumbprint -Files @('target/release/quarkfold.exe', 'target/release/quarkfold-desktop.exe')
    } else {
        Write-Warning 'Unsigned development build. Use -SigningThumbprint for a signed Windows installer.'
    }
    & "$PSScriptRoot/explorer/build.ps1" -Version $version @menuOptions
    if (-not $MakeNSIS) {
        $MakeNSIS = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
        if (-not $MakeNSIS) {
            $MakeNSIS = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'NSIS\makensis.exe'
        }
        if (-not (Test-Path -LiteralPath $MakeNSIS)) {
            # Use the portable compiler. No installation or PATH changes.
            $url = 'https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip'
            $hash = 'BA63DFFC4410EE89193E1CB5A41989991BD77C61068DA17E3156D136B7B0B3D8'
            Invoke-WebRequest -Uri $url -OutFile artifacts/nsis.zip
            if ((Get-FileHash artifacts/nsis.zip).Hash -ne $hash) { throw 'NSIS download checksum mismatch' }
            Expand-Archive -LiteralPath artifacts/nsis.zip -DestinationPath artifacts/nsis-tools -Force
            $MakeNSIS = 'artifacts/nsis-tools/nsis-3.13/makensis.exe'
        }
    }
    $menuHash = (Get-FileHash -Algorithm SHA256 -LiteralPath 'artifacts/explorer/QuarkFold-Explorer-x64.msix').Hash
    & $MakeNSIS /V2 /WX "/DVERSION=$version" "/DMENU_HASH=$menuHash" @defines packaging/windows/setup.nsi
    if ($LASTEXITCODE) { throw 'NSIS compilation failed' }
    if ($signing) {
        Invoke-QuarkFoldSigning -Thumbprint $SigningThumbprint -Files "artifacts/QuarkFold-$version-Windows-x64-Setup.exe"
    }
    Get-Item "artifacts/QuarkFold-$version-Windows-x64-Setup.exe"
} finally {
    Pop-Location
}
