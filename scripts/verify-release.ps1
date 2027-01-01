# Checks a downloaded installer against a reviewed release record. It reads the
# file and never installs or runs it. Any failed or impossible check throws.
# See docs/desktop-distribution.md for the record format and its limits.
param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$Record
)
$ErrorActionPreference = 'Stop'

if (!(Test-Path -LiteralPath $Installer -PathType Leaf)) { throw 'Installer is missing.' }
if (!(Test-Path -LiteralPath $Record -PathType Leaf)) { throw 'Release record is missing.' }
try {
    $text = Get-Content -Raw -LiteralPath $Record
    $release = ConvertFrom-Json $text
} catch { throw 'Release record is not valid JSON.' }
if ($text -notmatch '^\s*\{' -or $release -isnot [Management.Automation.PSCustomObject]) {
    throw 'Release record is not valid: expected one JSON object.'
}

$fields = @{
    file             = '^[^\\/]+-setup\.exe$'
    version          = '^\d+\.\d+\.\d+$'
    sourceRevision   = '^[0-9a-fA-F]{40}$'
    buildRun         = '\S'
    sha256           = '^[0-9a-fA-F]{64}$'
    signerThumbprint = '^[0-9a-fA-F]{40}$'
}
foreach ($field in $fields.Keys) {
    if ($release.$field -isnot [string] -or $release.$field -notmatch $fields[$field]) {
        throw "Release record field '$field' is missing or malformed."
    }
}

$item = Get-Item -LiteralPath $Installer
if ($item.Name -ne $release.file) { throw 'Installer name does not match the release record.' }

# Deny writes and replacement while the digest and the signature are read.
$lock = [IO.File]::Open($item.FullName, 'Open', 'Read', 'Read')
try {
    if ((Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash -ne $release.sha256) {
        throw 'SHA256 digest does not match the release record.'
    }
    $signature = Get-AuthenticodeSignature -LiteralPath $item.FullName
} finally { $lock.Dispose() }

if (!$signature.SignerCertificate) { throw 'Installer has no signature.' }
if ([string]$signature.SignatureType -ne 'Authenticode') {
    throw 'The signature is not embedded in the installer.'
}
if ([string]$signature.Status -ne 'Valid') { throw "The signature is not trusted: $($signature.Status)." }
if ($signature.SignerCertificate.Thumbprint -ne $release.signerThumbprint) {
    throw 'The signer is not approved by the release record.'
}
if (!$signature.TimeStamperCertificate) { throw 'The signature has no timestamp.' }

# A timestamp certificate can expire long before the release is withdrawn, so
# require a trusted timestamping chain and ignore only its validity period.
# Revocation is not checked here.
$chain = New-Object Security.Cryptography.X509Certificates.X509Chain
$chain.ChainPolicy.RevocationMode = 'NoCheck'
$chain.ChainPolicy.VerificationFlags = 'IgnoreNotTimeValid'
[void]$chain.ChainPolicy.ApplicationPolicy.Add((New-Object Security.Cryptography.Oid '1.3.6.1.5.5.7.3.8'))
if (!$chain.Build($signature.TimeStamperCertificate)) { throw 'The signature timestamp is not trusted.' }

Write-Output "Verified $($release.file) $($release.version): SHA256, signature, signer and timestamp match the release record."
