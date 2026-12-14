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
Invoke-SetupCheck $installer.FullName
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
