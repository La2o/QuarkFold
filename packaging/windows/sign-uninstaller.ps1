# Called by NSIS before embedding Uninstall.exe in a signed Setup.
param([Parameter(Mandatory)][string]$Thumbprint, [Parameter(Mandatory)][string]$FilePath)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/sign.ps1"
Invoke-QuarkFoldSigning -Thumbprint $Thumbprint -Files $FilePath
