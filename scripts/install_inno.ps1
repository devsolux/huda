# Installs Inno Setup's compiler on a runner of the release workflow, for that run only. Nothing
# else calls this file. The download is pinned by version and SHA-256, and its publisher is checked.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$Version = '7.1.1'
$Sha256 = '8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0'
$Url = "https://github.com/jrsoftware/issrc/releases/download/is-$($Version.Replace('.', '_'))/innosetup-$Version-x64.exe"
$Directory = Join-Path $env:RUNNER_TEMP "inno-setup-$Version"
New-Item -ItemType Directory -Path $Directory | Out-Null
$Installer = Join-Path $Directory 'setup.exe'
Invoke-WebRequest -Uri $Url -OutFile $Installer -MaximumRetryCount 3 -RetryIntervalSec 10
if ((Get-FileHash -Path $Installer -Algorithm SHA256).Hash -ne $Sha256) { throw 'Inno Setup does not have the expected SHA-256.' }
$Signature = Get-AuthenticodeSignature -FilePath $Installer
if ($Signature.Status -ne 'Valid') { throw "The signature of Inno Setup is $($Signature.Status)." }
$Publisher = $Signature.SignerCertificate.GetNameInfo([System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false)
if ($Publisher -ne 'Pyrsys B.V.') { throw "Unexpected publisher of Inno Setup: $Publisher" }
$InstallPath = Join-Path $Directory 'compiler'
$Process = Start-Process -FilePath $Installer -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', "/DIR=`"$InstallPath`"") -Wait -PassThru
if ($Process.ExitCode -ne 0) { throw "The installer of Inno Setup ended with $($Process.ExitCode)." }
$Compiler = Join-Path $InstallPath 'ISCC.exe'
if (-not (Test-Path -LiteralPath $Compiler -PathType Leaf)) { throw 'ISCC.exe is missing after the installation.' }
"HUDA_ISCC=$Compiler" | Out-File -FilePath $env:GITHUB_ENV -Encoding utf8 -Append
Write-Host "Inno Setup $Version is installed for this run."
