# Only run on the disposable Windows CI runner. Never replace an existing installation.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows') { throw 'CI only' }
$installer = Get-Item 'artifacts/QuarkFold-*-Windows-x64-Setup.exe'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\QuarkFold'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'QuarkFold.lnk'
$arp = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\QuarkFold'
$classes = 'HKCU:\Software\Classes'
$id = '{E95527F5-874E-424F-8206-DA86763E6888}'
$menu = "$classes\AllFilesystemObjects\shell\QuarkFold.archive"
$server = "$classes\CLSID\$id"
$keys = @($menu, $server)
$prog = 'QuarkFold.Archive'
$caps = 'Software\QuarkFold\Capabilities'
$apps = 'HKCU:\Software\RegisteredApplications'
$owned = @($dir, $shortcut, $arp, "$classes\$prog", "HKCU:\$caps") + $keys
foreach ($path in $owned) {
    if (Test-Path -LiteralPath $path) { throw "Existing installation at $path" }
}
function Invoke-SetupCheck([string]$File) {
    $process = Start-Process -FilePath $File -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "$File failed with exit code $($process.ExitCode)" }
}
# Native Windows 11 registration must be independent of the classic checkbox.
$windows = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$modern = $windows.InstallationType -eq 'Client' -and [int]$windows.CurrentBuildNumber -ge 22000
$family = 'La2o.QuarkFold.ExplorerPreview_s5jzf6qwcf2dg'
$packageName = 'La2o.QuarkFold.ExplorerPreview'
$thumbprint = $null
$setupSignature = Get-AuthenticodeSignature -LiteralPath $installer.FullName
if ($setupSignature.Status -ne 'NotSigned') {
    . "$PSScriptRoot/sign.ps1"
    $thumbprint = $setupSignature.SignerCertificate.Thumbprint
    Assert-QuarkFoldAuthenticode -Path $installer.FullName -Thumbprint $thumbprint
    $identity = Get-QuarkFoldMenuIdentity -Publisher $setupSignature.SignerCertificate.Subject
    $family = $identity.Family
    $packageName = $identity.Name
}
function Get-ModernMenu {
    Get-AppxPackage -Name $packageName | Where-Object PackageFamilyName -eq $family
}
if ($modern -and (Get-AppxPackage -Name 'La2o.QuarkFold.Explorer*')) { throw 'Existing Explorer package' }
function Assert-ModernMenu {
    if ((Get-ItemPropertyValue -LiteralPath $arp -Name ModernMenu) -ne [int]$modern) { throw 'Wrong menu requirement' }
    if (!$modern) { return }
    $package = Get-ModernMenu
    if (!$package -or $package.Status -ne 'Ok' -or $package.Version -ne "$version.0") { throw 'Registration missing or stale' }
    if ($thumbprint -and $package.SignatureKind -notin 'Developer','Enterprise','Store') { throw 'Unsigned Explorer package' }
    $desktop = Join-Path $package.InstallLocation 'quarkfold-desktop.exe'
    if ((Get-FileHash $desktop).Hash -ne (Get-FileHash "$dir\quarkfold-desktop.exe").Hash) { throw 'Explorer desktop differs' }
}
# Check Open with independently of the classic Explorer context menu.
$types = '.qfold','.zip','.7z','.rar','.tar','.cab','.tgz','.epub','.cbz','.gz','.xz'
$zipDefault = (Get-Item 'Registry::HKEY_CLASSES_ROOT\.zip').GetValue('')
function Assert-Viewer([bool]$Installed) {
    if ((Get-Item 'Registry::HKEY_CLASSES_ROOT\.zip').GetValue('') -ne $zipDefault) { throw 'ZIP default changed' }
    $registered = Get-Item -LiteralPath $apps -ErrorAction SilentlyContinue
    $registration = if ($registered) { $registered.GetValue('QuarkFold') }
    if ($Installed) {
        if ($registration -ne $caps) { throw 'Missing Default Apps registration' }
        $command = (Get-Item -LiteralPath "$classes\$prog\shell\open\command").GetValue('')
        if ($command -ne ('"{0}\quarkfold-desktop.exe" "%1"' -f $dir)) { throw 'Invalid viewer command' }
        $advertised = Get-Item -LiteralPath "HKCU:\$caps\FileAssociations"
    } elseif ($registration) { throw 'Stale Default Apps registration' }
    foreach ($ext in $types) {
        $key = Get-Item -LiteralPath "$classes\$ext\OpenWithProgids" -ErrorAction SilentlyContinue
        if ([bool]($key -and $key.GetValueNames().Contains($prog)) -ne $Installed) { throw "Wrong Open with entry for $ext" }
        if ($Installed -and (($advertised.GetValue($ext) -eq $prog) -ne ($ext -notin '.gz','.xz'))) { throw "Wrong capability for $ext" }
    }
}
# Install the published predecessor in this empty runner profile first.
$prior = Join-Path $env:RUNNER_TEMP 'prior-setup.exe'
Invoke-WebRequest -Uri 'https://github.com/La2o/QuarkFold/releases/download/v0.6.0/QuarkFold-Windows-x64-Setup.exe' -OutFile $prior -MaximumRetryCount 3
if ((Get-FileHash $prior).Hash -ne 'b63dadf6f4d11a063a9cf5f9ab054b9f4734b0fd4634f6d36782a6518f9135f7') {
    throw 'Unexpected 0.6.0 installer digest'
}
Invoke-SetupCheck $prior
if ((Get-ItemPropertyValue -LiteralPath $arp -Name DisplayVersion) -ne '0.6.0') { throw 'Missing prior version' }
$baseline = Join-Path $env:RUNNER_TEMP 'qfold-060.exe'
Copy-Item -LiteralPath "$dir\quarkfold.exe" -Destination $baseline
if ((Get-FileHash $baseline).Hash -ne '6a608d41a5fa42d7590f524fb8cd89f1cc68dec2f00b1d2fcddd5ebf1ad4a764') {
    throw 'Incorrect baseline CLI'
}
# Simulate the requesting process and require the actual relaunch. Waiting on
# the whole process tree here would also wait for the reopened desktop.
$parent = Start-Process -FilePath "$PSHOME\pwsh.exe" -ArgumentList '-NoProfile','-NonInteractive','-Command','Start-Sleep -Seconds 4' -WindowStyle Hidden -PassThru
$setup = Start-Process -FilePath $installer.FullName -ArgumentList '/S',"/QFUPDATE=$($parent.Id)" -WindowStyle Hidden -PassThru
if (-not $setup.WaitForExit(60000) -or $setup.ExitCode -ne 0 -or -not $parent.HasExited) {
    throw 'Update failed or did not wait for the requesting app'
}
$desktop = $null
for ($i = 0; $i -lt 100 -and -not $desktop; $i++) {
    $desktop = Get-Process -Name 'quarkfold-desktop' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq "$dir\quarkfold-desktop.exe" }
    Start-Sleep -Milliseconds 100
}
if (-not $desktop) { throw 'Update did not reopen the desktop' }
if (-not $desktop.HasExited) { $desktop.Kill() }
if (-not $desktop.WaitForExit(10000)) { throw 'Desktop did not close' }
$version = (Get-ItemPropertyValue -LiteralPath $arp -Name DisplayVersion)
if ($version -ne $installer.VersionInfo.ProductVersion -or $version -eq '0.6.0') {
    throw "Unexpected version after upgrade $version"
}
if (Test-Path -LiteralPath "$dir\QuarkFoldExplorer-0.6.0.dll") { throw 'Old Explorer library left on disk' }
foreach ($path in $owned) {
    if (-not (Test-Path -LiteralPath $path)) { throw "Missing $path" }
}
Assert-Viewer $true
Assert-ModernMenu
$entry = Get-Item -LiteralPath $menu
if ($entry.GetValue('MultiSelectModel') -ne 'Player' -or $entry.GetValue('ExplorerCommandHandler') -ne $id) {
    throw 'Missing multi-selection Explorer handler'
}
$dll = (Get-Item -LiteralPath "$server\InprocServer32").GetValue('')
if ($thumbprint) {
    foreach ($file in $dll, "$dir\Uninstall.exe", "$dir\quarkfold.exe", "$dir\quarkfold-desktop.exe") {
        Assert-QuarkFoldAuthenticode -Path $file -Thumbprint $thumbprint
    }
}
if ((Split-Path $dll -Parent) -ne $dir -or (Get-FileHash $dll).Hash -ne (Get-FileHash 'artifacts\explorer\QuarkFoldExplorer.dll').Hash) {
    throw 'Wrong Explorer command library'
}
foreach ($exe in 'quarkfold.exe','quarkfold-desktop.exe') {
    if ((Get-FileHash "$dir\$exe").Hash -ne (Get-FileHash "target\release\$exe").Hash) { throw "Wrong payload for $exe" }
}
foreach ($notice in 'LICENSE.md','AUTHORS.md','COMMERCIAL.md','CLA.md','CAB-NOTICES.txt','RELINK.md') {
    if ((Get-FileHash "$dir\$notice").Hash -ne (Get-FileHash $notice).Hash) { throw "Wrong notice for $notice" }
}
& "$dir\quarkfold.exe" formats
if ($LASTEXITCODE) { throw 'Installed CLI did not run' }
# Reinstall with the stored opt-out, then opt back in.
foreach ($enabled in 0, 1) {
    Set-ItemProperty -LiteralPath $arp -Name ExplorerMenus -Value $enabled
    Invoke-SetupCheck $installer.FullName
    Assert-Viewer $true
    Assert-ModernMenu
    foreach ($key in $keys) {
        if ((Test-Path -LiteralPath $key) -ne [bool]$enabled) { throw "Unexpected Explorer registration for $key" }
    }
}
Invoke-SetupCheck "$dir\Uninstall.exe"
Assert-Viewer $false
if ($modern -and (Get-ModernMenu)) { throw "Explorer package left after uninstall" }
foreach ($path in $owned) {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left $path" }
}
