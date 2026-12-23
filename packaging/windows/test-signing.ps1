# No certificate, elevation, installation or Rust build required.
param([string]$MakeNSIS, [string]$MakeAppx)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/sign.ps1"
$root = (Resolve-Path "$PSScriptRoot/../..").Path
if (-not $MakeNSIS) {
    $MakeNSIS = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
    if (-not $MakeNSIS) { $MakeNSIS = "$root/artifacts/nsis-tools/nsis-3.13/makensis.exe" }
}
if (-not $MakeAppx) {
    $sdk = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin'
    $MakeAppx = Get-ChildItem "$sdk\10.*\x64\makeappx.exe" -File |
        Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}
function Assert-Rejected([scriptblock]$Action) {
    try { & $Action } catch { return }
    throw "Expected rejection of $Action"
}

$version = '1.2.3'
$template = Get-Content "$PSScriptRoot/explorer/AppxManifest.xml" -Raw
$preview = New-QuarkFoldMenuManifest -Template $template -Version $version
if ($preview -cne $template.Replace('@VERSION@', $version)) { throw 'Preview manifest changed' }
Assert-Rejected { Get-QuarkFoldSigningCertificate -Thumbprint '' }
Assert-Rejected { Get-QuarkFoldSigningCertificate -Thumbprint ('0' * 39) }
Assert-Rejected { Get-QuarkFoldMenuIdentity -Publisher ([xml]$preview).Package.Identity.Publisher }
$identity = Get-QuarkFoldMenuIdentity -Publisher 'CN=Tools & Widgets'
if ($identity.Family -cne 'La2o.QuarkFold.Explorer_k2pxmr9y7bsy6') { throw 'Incorrect Windows family' }
$manifest = New-QuarkFoldMenuManifest -Template $template -Version $version -Identity $identity
$entry = ([xml]$manifest).Package.Identity
if ($entry.Name -cne $identity.Name -or $entry.Publisher -cne $identity.Publisher -or
    $entry.Version -ne "$version.0" -or $manifest -match 'Preview|OID\.2\.25') {
    throw 'Incorrect signed manifest'
}

# Use isolated fixture inputs. Never launch the resulting installer or sign anything.
$work = Join-Path $PSScriptRoot ('signing-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $packs = "$work/packaging/windows"
    $stage = "$work/stage"
    $out = "$work/artifacts/explorer"
    New-Item -ItemType Directory -Path $packs, $stage, $out, "$work/assets", "$work/target/release" | Out-Null
    Copy-Item -LiteralPath "$root/assets/quarkfold.ico" -Destination "$work/assets"
    Copy-Item -LiteralPath "$root/assets/quarkfold.png" -Destination $stage
    foreach ($file in 'setup.nsi','associations.nsh','modern-menu.nsh','sign.ps1','sign-uninstaller.ps1') {
        Copy-Item -LiteralPath "$PSScriptRoot/$file" -Destination $packs
    }
    foreach ($file in 'LICENSE.md','AUTHORS.md','COMMERCIAL.md','CLA.md','CAB-NOTICES.txt','RELINK.md') {
        Copy-Item -LiteralPath "$root/$file" -Destination $work
    }
    foreach ($file in 'quarkfold.exe','quarkfold-desktop.exe') {
        Set-Content -LiteralPath "$work/target/release/$file" -Value 'fixture'
    }
    Copy-Item -LiteralPath "$work/target/release/quarkfold-desktop.exe" -Destination $stage
    Set-Content -LiteralPath "$out/QuarkFoldExplorer.dll" -Value 'fixture'
    Copy-Item -LiteralPath "$out/QuarkFoldExplorer.dll" -Destination $stage
    $package = "$out/QuarkFold-Explorer-x64.msix"
    foreach ($signed in $false, $true) {
        $defines = @()
        $xml = $preview
        if ($signed) {
            $xml = $manifest
            # An invalid thumbprint must abort NSIS at the uninstaller signing step.
            $defines = Get-QuarkFoldSigningDefines -Identity $identity -Thumbprint 'invalid'
        }
        Set-Content -LiteralPath "$stage/AppxManifest.xml" -Value $xml -Encoding utf8
        & $MakeAppx pack /o /h SHA256 /d $stage /p $package | Out-Null
        if ($LASTEXITCODE) { throw 'MSIX fixture build failed' }
        $defines += @("/DVERSION=$version", "/DMENU_HASH=$((Get-FileHash -LiteralPath $package).Hash)")
        $commands = & $MakeNSIS /V2 /WX /PPO @defines "$packs/setup.nsi"
        if ($LASTEXITCODE) { throw 'Failed to preprocess Setup' }
        $source = $commands -join "`n"
        if ($signed -eq ($source -match '-AllowUnsigned|"runas"') -or
            $signed -ne $source.Contains($identity.Family) -or
            $signed -ne $source.Contains('Remove-AppxPackage -Package $$old.PackageFullName')) {
            throw 'Incorrect signed/unsigned installer branch'
        }
        foreach ($command in $commands) {
            if ($command -match '-Command "(.+)"') {
                # Parse the exact embedded PowerShell, without running it.
                [void][scriptblock]::Create($Matches[1].Replace('$$', '$'))
            }
        }
        $log = & $MakeNSIS /V3 /WX @defines "$packs/setup.nsi" 2>&1
        if ($signed) {
            if (-not $LASTEXITCODE -or ($log -join "`n") -notmatch 'Invalid signing certificate thumbprint') {
                throw "Expected NSIS to stop on signing failure. $log"
            }
        } elseif ($LASTEXITCODE) { throw "Unsigned NSIS fixture build failed. $log" }
    }
    Write-Output 'Explorer identities, MSIX packaging, Setup branches and signing failure checks passed.'
} finally {
    if ((Split-Path (Resolve-Path -LiteralPath $work).Path -Parent) -eq $PSScriptRoot) {
        Remove-Item -LiteralPath $work -Force -Recurse
    }
}
# The intentionally rejected NSIS invocation leaves a nonzero native exit code.
exit 0
