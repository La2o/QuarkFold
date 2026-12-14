# Only run on the disposable Windows CI runner. Never replace an existing installation.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows') { throw 'CI only' }
$installer = Get-Item 'artifacts/QuarkFold-*-Windows-x64-Setup.exe'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\QuarkFold'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'QuarkFold.lnk'
$arp = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\QuarkFold'
$classes = 'HKCU:\Software\Classes'
$verbs = @('*\shell\QuarkFold.create', 'Directory\shell\QuarkFold.create')
foreach ($ext in 'zip','7z','rar','qfold','tar','tgz','txz','tbz2','zst','gz','bz2','xz','sz','br','lz4') {
    $verbs += "SystemFileAssociations\.$ext\shell\QuarkFold.extract"
}
$keys = @($verbs | ForEach-Object { "$classes\$_" })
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
foreach ($key in $keys) {
    $verb = if ($key.EndsWith('.create')) { 'create' } else { 'extract' }
    $command = (Get-Item -LiteralPath "$key\command").GetValue('')
    $expected = '"{0}\quarkfold-desktop.exe" --{1} "%1"' -f $dir, $verb
    if ($command -ne $expected) { throw "Incorrect command $command" }
    if ($key -match '\\\.(zst|gz|bz2|xz|sz|br|lz4)\\shell') {
        $filter = 'System.FileName:~>".tar.{0}"' -f $Matches[1]
        if ((Get-Item -LiteralPath $key).GetValue('AppliesTo') -ne $filter) { throw "Wrong archive filter for $key" }
    }
}
foreach ($exe in 'quarkfold.exe','quarkfold-desktop.exe') {
    if ((Get-FileHash "$dir\$exe").Hash -ne (Get-FileHash "target\release\$exe").Hash) { throw "Wrong payload for $exe" }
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
