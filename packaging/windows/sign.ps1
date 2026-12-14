# Shared by the application and Explorer packaging scripts. Private keys stay in the store.
function Invoke-QuarkFoldSigning {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Thumbprint,
        [Parameter(Mandatory)][string[]]$Files,
        [string]$TimestampUrl = 'http://timestamp.digicert.com'
    )
    $Thumbprint = $Thumbprint.Replace(' ', '')
    if ($Thumbprint -notmatch '^[0-9a-fA-F]{40}$') { throw 'Invalid signing certificate thumbprint' }
    $certificate = Get-Item -LiteralPath "Cert:\CurrentUser\My\$Thumbprint" -ErrorAction Stop
    if (-not $certificate.HasPrivateKey -or -not $certificate.Verify()) {
        throw 'Expected a trusted, valid signing certificate with a private key'
    }
    $tool = (Get-Command signtool.exe -ErrorAction SilentlyContinue).Source
    if (-not $tool) {
        $sdk = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Windows Kits\10\bin'
        $tool = Get-ChildItem -Path "$sdk\10.*\x64\signtool.exe" -File |
            Sort-Object -Property FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $tool) { throw 'Install the x64 Windows SDK signing tools' }
    foreach ($item in $Files) {
        $path = (Resolve-Path -LiteralPath $item -ErrorAction Stop).Path
        & $tool sign /sha1 $Thumbprint /fd SHA256 /tr $TimestampUrl /td SHA256 $path
        if ($LASTEXITCODE) { throw "Signing failed for $item" }
        & $tool verify /pa /all /tw $path
        if ($LASTEXITCODE) { throw "Signature verification failed for $item" }
    }
}
