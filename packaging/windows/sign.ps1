# Shared by the application and Explorer packaging scripts. Private keys stay in the store.
function Get-QuarkFoldSigningCertificate {
    param([string]$Thumbprint)
    $Thumbprint = $Thumbprint.Replace(' ', '')
    if ($Thumbprint -cnotmatch '\A[0-9a-fA-F]{40}\z') { throw 'Invalid signing certificate thumbprint' }
    $certificate = Get-Item -LiteralPath "Cert:\CurrentUser\My\$Thumbprint" -ErrorAction Stop
    if ($certificate.EnhancedKeyUsageList.ObjectId -notcontains '1.3.6.1.5.5.7.3.3' -or
        -not $certificate.HasPrivateKey -or -not $certificate.Verify()) {
        throw 'Expected a trusted, valid code-signing certificate with a private key'
    }
    return $certificate
}

function Get-QuarkFoldMenuIdentity {
    param([Parameter(Mandatory)][string]$Publisher)
    if ($Publisher -match '2\.25\.311729368913984317654407730594956997722') {
        throw 'The unsigned preview publisher cannot be used for a signed MSIX'
    }
    # Ask Windows for the family name. A renewed certificate with the same
    # publisher keeps the same family, even though its thumbprint changes.
    if (-not ('QuarkFold.WindowsIdentity' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
namespace QuarkFold {
    public static class WindowsIdentity {
        [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
        struct PackageId {
            public uint reserved, architecture;
            public ulong version;
            public string name, publisher, resourceId, publisherId;
        }
        [DllImport("kernel32.dll", ExactSpelling=true, CharSet=CharSet.Unicode)]
        static extern int PackageFamilyNameFromId(ref PackageId id, ref uint size, StringBuilder family);
        public static string Family(string name, string publisher) {
            var id = new PackageId { name = name, publisher = publisher };
            uint size = 128;
            var family = new StringBuilder((int)size);
            int error = PackageFamilyNameFromId(ref id, ref size, family);
            if (error != 0) throw new System.ComponentModel.Win32Exception(error);
            return family.ToString();
        }
    }
}
'@
    }
    $name = 'La2o.QuarkFold.Explorer'
    $family = [QuarkFold.WindowsIdentity]::Family($name, $Publisher)
    if ($family -cnotmatch '\ALa2o\.QuarkFold\.Explorer_[a-z0-9]{13}\z') {
        throw 'Invalid signed Explorer package family'
    }
    return [pscustomobject]@{ Name = $name; Family = $family; Publisher = $Publisher }
}

function Get-QuarkFoldSigningDefines {
    param($Identity, [string]$Thumbprint)
    $pwsh = (Get-Command pwsh.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
    return @("/DSIGNED_MENU_FAMILY=$($Identity.Family)", "/DSIGNING_THUMBPRINT=$Thumbprint", "/DSIGNING_HOST=$pwsh")
}

function New-QuarkFoldMenuManifest {
    param([string]$Template, [string]$Version, $Identity)
    $content = $Template.Replace('@VERSION@', $Version)
    if (-not $Identity) { return $content }
    [xml]$manifest = $content
    $manifest.Package.Identity.SetAttribute('Name', $Identity.Name)
    $manifest.Package.Identity.SetAttribute('Publisher', $Identity.Publisher)
    $manifest.Package.Properties.DisplayName = 'QuarkFold Explorer'
    $manifest.Package.Applications.Application.VisualElements.SetAttribute('DisplayName', 'QuarkFold Explorer')
    return $manifest.OuterXml
}

function Assert-QuarkFoldAuthenticode {
    param([string]$Path, [string]$Thumbprint)
    $signature = Get-AuthenticodeSignature -LiteralPath $Path -ErrorAction Stop
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $Thumbprint -or
        -not $signature.TimeStamperCertificate) {
        throw "Expected a trusted, timestamped signature from the configured publisher on $Path"
    }
}

function Invoke-QuarkFoldSigning {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Thumbprint,
        [Parameter(Mandatory)][string[]]$Files,
        [string]$TimestampUrl = 'http://timestamp.digicert.com'
    )
    $Thumbprint = (Get-QuarkFoldSigningCertificate -Thumbprint $Thumbprint).Thumbprint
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
        if ([IO.Path]::GetExtension($path) -ne '.msix') {
            Assert-QuarkFoldAuthenticode -Path $path -Thumbprint $Thumbprint
        }
    }
}
