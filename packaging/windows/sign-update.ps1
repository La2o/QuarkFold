# Run in PowerShell 7 on the Windows release machine. Never commit private material.
[CmdletBinding(DefaultParameterSetName='Sign')]
param(
    [Parameter(ParameterSetName='Init', Mandatory)][switch]$Initialize,
    [Parameter(ParameterSetName='Sign', Mandatory)][string]$Installer,
    [Parameter(ParameterSetName='Sign', Mandatory)][string]$Version
)
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'QuarkFold\Signing'
$private = Join-Path $dir 'updates-p256.dpapi'
$public = Join-Path $PSScriptRoot 'updates-p256.hex'
$key = [Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
function Get-UpdatePublicKey {
    $point = $key.ExportParameters($false).Q
    return '04' + [Convert]::ToHexString($point.X) + [Convert]::ToHexString($point.Y)
}
try {
    if ($Initialize) {
        if ((Test-Path -LiteralPath $private) -or (Test-Path -LiteralPath $public)) {
            throw 'Signing material already exists. Do not rotate the key implicitly.'
        }
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        $bytes = $key.ExportPkcs8PrivateKey()
        $sealed = [Security.Cryptography.ProtectedData]::Protect($bytes, $null, 'CurrentUser')
        $stream = [IO.File]::Open($private, 'CreateNew', 'Write', 'None')
        try { $stream.Write($sealed) } finally { $stream.Dispose() }
        [IO.File]::WriteAllText($public, (Get-UpdatePublicKey) + [char]10)
        return
    }
    $path = (Resolve-Path -LiteralPath $Installer).Path
    if ($Version -notmatch '^\d+\.\d+\.\d+$' -or (Get-Item -LiteralPath $path).VersionInfo.ProductVersion -ne $Version) {
        throw 'The expected release version must match the installer.'
    }
    $bytes = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($private), $null, 'CurrentUser')
    $used = 0
    $key.ImportPkcs8PrivateKey($bytes, [ref]$used)
    if ((Get-UpdatePublicKey) -cne [IO.File]::ReadAllText($public).Trim()) {
        throw 'The update key does not match the public key in this build.'
    }
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    $data = [Text.Encoding]::ASCII.GetBytes("QuarkFold Windows x64 v$Version" + [char]10 + $hash + [char]10)
    $sig = $key.SignData($data, [Security.Cryptography.HashAlgorithmName]::SHA256)
    if ($sig.Length -ne 64 -or !$key.VerifyData($data, $sig, [Security.Cryptography.HashAlgorithmName]::SHA256)) {
        throw 'Invalid P-256 signature'
    }
    [IO.File]::WriteAllBytes("$path.sig", $sig)
    Write-Output "$path.sig"
} finally {
    if ($bytes) { [Array]::Clear($bytes, 0, $bytes.Length) }
    $key.Dispose()
}