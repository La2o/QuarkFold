param([Parameter(Mandatory)][string]$Version, [string]$SigningThumbprint)
$ErrorActionPreference='Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid version' }
$root = (Resolve-Path "$PSScriptRoot\..\..\..").Path
. "$PSScriptRoot/../sign.ps1"
$identity = $null
if ($PSBoundParameters.ContainsKey('SigningThumbprint')) {
    $cert = Get-QuarkFoldSigningCertificate -Thumbprint $SigningThumbprint
    $identity = Get-QuarkFoldMenuIdentity -Publisher $cert.Subject
    Assert-QuarkFoldAuthenticode -Path "$root\target\release\quarkfold-desktop.exe" -Thumbprint $cert.Thumbprint
}
if (-not (Get-Command cl.exe -ErrorAction SilentlyContinue) -or $env:VSCMD_ARG_TGT_ARCH -ne 'x64') {
    $vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $vs) { throw 'Install the MSVC x64 build tools and Windows SDK' }
    & "$vs\Common7\Tools\Launch-VsDevShell.ps1" -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
}
$out = Join-Path $root 'artifacts\explorer'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Push-Location $out
try {
    $flags = @('/nologo','/W4','/WX','/EHsc','/std:c++17','/O2','/MT','/DUNICODE','/D_UNICODE','/guard:cf','/utf-8')
    if ($identity) { $flags += "/DQF_MENU_FAMILY=$($identity.Family)" }
    & cl.exe @flags /LD "$PSScriptRoot\command.cpp" /FeQuarkFoldExplorer.dll /link /guard:cf "/DEF:$PSScriptRoot\command.def" user32.lib runtimeobject.lib
    if ($LASTEXITCODE) { throw 'Explorer command compilation failed' }
    if ($identity) {
        Invoke-QuarkFoldSigning -Thumbprint $SigningThumbprint -Files "$out\QuarkFoldExplorer.dll"
    }
    & cl.exe @flags "$PSScriptRoot\test.cpp" /Fetest.exe
    if ($LASTEXITCODE) { throw 'Explorer test compilation failed' }
    New-Item -ItemType Directory -Force -Path 'sample folder' | Out-Null
    Set-Content -LiteralPath 'sample & text.txt' -Value 'fixture'
    Set-Content -LiteralPath 'sample.qfold' -Value 'fixture'
    Set-Content -LiteralPath 'sample (2).zip' -Value 'fixture'
    & .\test.exe "$out\QuarkFoldExplorer.dll" "$out\sample & text.txt" "$out\sample folder" "$out\sample.qfold" "$out\sample (2).zip"
    if ($LASTEXITCODE) { throw 'Explorer command test failed' }

    # Keep application and COM code inside the MSIX rather than referencing
    # a user-writable installation from a system-wide registration.
    $stage = Join-Path $out ('package-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    try {
        Copy-Item -LiteralPath "$root\target\release\quarkfold-desktop.exe", "$root\assets\quarkfold.png", "$out\QuarkFoldExplorer.dll" -Destination $stage
        foreach ($doc in 'LICENSE.md','AUTHORS.md','COMMERCIAL.md','CLA.md','CAB-NOTICES.txt','RELINK.md') {
            Copy-Item -LiteralPath (Join-Path $root $doc) -Destination $stage
        }
        $template = Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw
        New-QuarkFoldMenuManifest -Template $template -Version $Version -Identity $identity |
            Set-Content "$stage\AppxManifest.xml" -Encoding utf8
        $package = "$out\QuarkFold-Explorer-x64.msix"
        & makeappx.exe pack /o /h SHA256 /d $stage /p $package
        if ($LASTEXITCODE) { throw 'Explorer identity package build failed' }
        if ($identity) {
            Invoke-QuarkFoldSigning -Thumbprint $cert.Thumbprint -Files $package
        }
    } finally {
        if ((Split-Path (Resolve-Path $stage).Path -Parent) -eq $out) {
            Remove-Item -LiteralPath $stage -Recurse -Force
        }
    }
} finally { Pop-Location }
