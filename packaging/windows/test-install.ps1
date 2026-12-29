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
# Up to 0.15.1 all types shared this entry. It must keep opening files for people who chose it.
$prog = 'QuarkFold.Archive'
$groups = [ordered]@{ QFold = 101; Zip = 102; SevenZip = 103; Rar = 104; Cab = 105; Tar = 106; Package = 107; Comic = 108 }
$caps = 'Software\QuarkFold\Capabilities'
$apps = 'HKCU:\Software\RegisteredApplications'
$owned = @($dir, $shortcut, $arp, "$classes\$prog", "HKCU:\$caps") + $keys + @($groups.Keys | ForEach-Object { "$classes\QuarkFold.$_" })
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
$types = [ordered]@{
    '.qfold' = 'QFold'; '.q6lab' = 'QFold'; '.zip' = 'Zip'; '.7z' = 'SevenZip'; '.rar' = 'Rar'; '.cab' = 'Cab'
    '.tar' = 'Tar'; '.tgz' = 'Tar'; '.gz' = 'Tar'; '.xz' = 'Tar'; '.epub' = 'Package'; '.jar' = 'Package'; '.cbz' = 'Comic'; '.cbr' = 'Comic'
}
Add-Type -Namespace QuarkFold -Name Icons -MemberDefinition @'
[DllImport("shell32.dll", CharSet = CharSet.Unicode)]
public static extern uint ExtractIconExW(string file, int index, IntPtr[] large, IntPtr[] small, uint count);
[DllImport("user32.dll")]
public static extern bool DestroyIcon(IntPtr icon);
'@
function Assert-Icon([string]$ProgId, [int]$Number) {
    $value = (Get-Item -LiteralPath "$classes\$ProgId\DefaultIcon").GetValue('')
    if ($value -ne ('"{0}\quarkfold-desktop.exe",{1}' -f $dir, $Number)) { throw "Wrong icon for $ProgId $value" }
    $icon = [IntPtr[]]::new(1)
    [void][QuarkFold.Icons]::ExtractIconExW("$dir\quarkfold-desktop.exe", $Number, $null, $icon, 1)
    if ($icon[0] -eq [IntPtr]::Zero) { throw "The program has no icon $Number" }
    [void][QuarkFold.Icons]::DestroyIcon($icon[0])
}
# Windows protects the user's own choice per type. Setup must not touch it.
function Get-UserChoices {
    foreach ($ext in $types.Keys) {
        $choice = Get-Item -LiteralPath "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\$ext\UserChoice" -ErrorAction SilentlyContinue
        if ($choice) { "$ext $($choice.GetValue('ProgId')) $($choice.GetValue('Hash'))" } else { "$ext none" }
    }
}
$choices = (Get-UserChoices) -join "`n"
$zipDefault = (Get-Item 'Registry::HKEY_CLASSES_ROOT\.zip').GetValue('')
function Assert-Viewer([bool]$Installed) {
    if ((Get-Item 'Registry::HKEY_CLASSES_ROOT\.zip').GetValue('') -ne $zipDefault) { throw 'ZIP default changed' }
    if (((Get-UserChoices) -join "`n") -ne $choices) { throw 'A default app choice changed' }
    $registered = Get-Item -LiteralPath $apps -ErrorAction SilentlyContinue
    $registration = if ($registered) { $registered.GetValue('QuarkFold') }
    if ($Installed) {
        if ($registration -ne $caps) { throw 'Missing Default Apps registration' }
        foreach ($progId in @($prog) + @($groups.Keys | ForEach-Object { "QuarkFold.$_" })) {
            $command = (Get-Item -LiteralPath "$classes\$progId\shell\open\command").GetValue('')
            if ($command -ne ('"{0}\quarkfold-desktop.exe" "%1"' -f $dir)) { throw "Invalid viewer command for $progId" }
        }
        Assert-Icon $prog 0
        foreach ($group in $groups.Keys) { Assert-Icon "QuarkFold.$group" (-$groups[$group]) }
        $advertised = Get-Item -LiteralPath "HKCU:\$caps\FileAssociations"
    } elseif ($registration) { throw 'Stale Default Apps registration' }
    foreach ($ext in $types.Keys) {
        $progId = "QuarkFold.$($types[$ext])"
        $key = Get-Item -LiteralPath "$classes\$ext\OpenWithProgids" -ErrorAction SilentlyContinue
        # Exactly one entry, also after replacing the shared one.
        $entries = @(if ($key) { $key.GetValueNames() -like 'QuarkFold.*' }) -join ' '
        if ($entries -ne $(if ($Installed) { $progId } else { '' })) { throw "Wrong Open with entry for $ext $entries" }
        if ($Installed -and (($advertised.GetValue($ext) -eq $progId) -ne ($ext -notin '.gz','.xz'))) { throw "Wrong capability for $ext" }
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
# 0.6.0 predates Open with. Add the shared entry that 0.15.1 left for every type.
foreach ($ext in $types.Keys) {
    $key = "$classes\$ext\OpenWithProgids"
    # Forcing an existing key would empty it.
    if (-not (Test-Path -LiteralPath $key)) { [void](New-Item -Path $key -Force) }
    [void](New-ItemProperty -LiteralPath $key -Name $prog -Value '' -PropertyType String)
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
