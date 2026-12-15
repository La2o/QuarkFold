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
$owned = @($dir, $shortcut, $arp) + $keys
foreach ($path in $owned) {
    if (Test-Path -LiteralPath $path) { throw "Existing installation at $path" }
}
function Invoke-SetupCheck([string]$File) {
    $process = Start-Process -FilePath $File -ArgumentList '/S' -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode -ne 0) { throw "$File failed with exit code $($process.ExitCode)" }
}
# Install the published predecessor in this empty runner profile first.
$prior = Join-Path $env:RUNNER_TEMP 'prior-setup.exe'
Invoke-WebRequest -Uri 'https://github.com/La2o/QuarkFold/releases/download/v0.5.0/QuarkFold-Windows-x64-Setup.exe' -OutFile $prior -MaximumRetryCount 3
if ((Get-FileHash $prior).Hash -ne '32e83190d1cdc91f4a0c14aa013fd85a9e7ced0b815f05660bc88e746b3c66f9') {
    throw 'Unexpected 0.5.0 installer digest'
}
Invoke-SetupCheck $prior
if ((Get-ItemPropertyValue -LiteralPath $arp -Name DisplayVersion) -ne '0.5.0') { throw 'Missing prior version' }
$baseline = Join-Path $env:RUNNER_TEMP 'qfold-050.exe'
Copy-Item -LiteralPath "$dir\quarkfold.exe" -Destination $baseline
if ((Get-FileHash $baseline).Hash -ne '2aa46d12d552f7864b4128379652973873efc546cc666a2197193b3727862dd6') {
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
if ($version -ne $installer.VersionInfo.ProductVersion -or $version -eq '0.5.0') {
    throw "Unexpected version after upgrade $version"
}
if (Test-Path -LiteralPath "$dir\QuarkFoldExplorer-0.5.0.dll") { throw 'Old Explorer library left on disk' }
foreach ($path in $owned) {
    if (-not (Test-Path -LiteralPath $path)) { throw "Missing $path" }
}
$entry = Get-Item -LiteralPath $menu
if ($entry.GetValue('MultiSelectModel') -ne 'Player' -or $entry.GetValue('ExplorerCommandHandler') -ne $id) {
    throw 'Missing multi-selection Explorer handler'
}
$dll = (Get-Item -LiteralPath "$server\InprocServer32").GetValue('')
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
    foreach ($key in $keys) {
        if ((Test-Path -LiteralPath $key) -ne [bool]$enabled) { throw "Unexpected Explorer registration for $key" }
    }
}
Invoke-SetupCheck "$dir\Uninstall.exe"
foreach ($path in $owned) {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left $path" }
}
