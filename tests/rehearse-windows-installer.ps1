$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:RUNNER_OS -ne 'Windows' -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'The installer rehearsal requires a fresh GitHub-hosted Windows x64 runner.'
}

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$desktop = Join-Path $root 'desktop'
$runtimePaths = @(
    (Join-Path ${env:ProgramFiles(x86)} 'Microsoft\EdgeWebView\Application'),
    (Join-Path $env:LOCALAPPDATA 'Microsoft\EdgeWebView\Application')
)
$runtime = $runtimePaths | Where-Object { Test-Path -LiteralPath $_ } |
    ForEach-Object { Get-ChildItem -LiteralPath $_ -Directory } |
    Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'msedgewebview2.exe') } |
    Select-Object -First 1
if (!$runtime) { throw 'The fixture requires a preinstalled WebView2 Runtime.' }

function Get-TelluriumRegistration([string]$Hive) {
    $keys = Join-Path $Hive 'Software\Microsoft\Windows\CurrentVersion\Uninstall'
    if (!(Test-Path -LiteralPath $keys)) { return }
    Get-ChildItem -LiteralPath $keys |
        ForEach-Object { Get-ItemProperty -LiteralPath $_.PSPath } |
        Where-Object DisplayName -eq Tellurium
}

$programs = [Environment]::GetFolderPath('Programs', 'DoNotVerify')
function Get-TelluriumShortcuts {
    if ($programs -and (Test-Path -LiteralPath $programs)) {
        Get-ChildItem -LiteralPath $programs -Filter 'Tellurium.lnk' -File -Recurse
    }
}

if ((Get-TelluriumRegistration 'HKCU:\') -or (Get-TelluriumRegistration 'HKLM:\') -or (Get-TelluriumShortcuts)) {
    throw 'The runner already has a Tellurium installation.'
}

$runnerTemp = (Resolve-Path -LiteralPath $env:RUNNER_TEMP).Path
$work = New-Item -ItemType Directory -Path (Join-Path $runnerTemp ('tellurium-nsis-' + [Guid]::NewGuid().ToString('N')))
$work = (Resolve-Path -LiteralPath $work.FullName).Path
if ((Split-Path -Parent $work) -ne $runnerTemp -or (Split-Path -Leaf $work) -notmatch '^tellurium-nsis-[a-f0-9]{32}$') {
    throw 'Unexpected installer rehearsal directory.'
}
$appDir = Join-Path $work 'application'
$installed = Join-Path $appDir 'tellurium-desktop.exe'
$uninstaller = Join-Path $appDir 'uninstall.exe'
$bundlePath = Join-Path $desktop 'src-tauri\target\release\bundle\nsis'

function Assert-Checksum([string]$File, [string]$Expected) {
    if ((Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash -ne $Expected) {
        throw 'Installer checksum mismatch.'
    }
}

function Install-Package([string]$File, [string]$Hash, [string]$Version) {
    Assert-Checksum $File $Hash
    # NSIS expects the install directory as the final unquoted argument.
    $process = Start-Process -FilePath $File -ArgumentList "/S /D=$appDir" -Wait -PassThru -WindowStyle Hidden
    $registered = @(Get-TelluriumRegistration 'HKCU:\')
    if ($process.ExitCode -ne 0 -or $registered.Count -ne 1 -or $registered[0].DisplayVersion -ne $Version -or
        (Get-TelluriumRegistration 'HKLM:\') -or !(Test-Path -LiteralPath $installed)) {
        throw "The current-user install did not verify for $Version."
    }
    $shortcuts = @(Get-TelluriumShortcuts)
    if ($shortcuts.Count -ne 1) { throw 'Expected one Tellurium Start menu shortcut.' }
    $shell = New-Object -ComObject WScript.Shell
    $target = $shell.CreateShortcut($shortcuts[0].FullName).TargetPath
    if ((Resolve-Path -LiteralPath $target).Path -ne (Resolve-Path -LiteralPath $installed).Path) {
        throw 'The Start menu shortcut points outside the installed application.'
    }
    foreach ($server in @('api.exe', 'worker.exe', 'postgres.exe')) {
        if (Test-Path -LiteralPath (Join-Path $appDir $server)) {
            throw 'The installer included a server executable.'
        }
    }
    Write-Output "Verified current-user version $Version and its Start menu shortcut."
}

try {
    $tauri = Get-Content -Raw (Join-Path $desktop 'src-tauri\tauri.conf.json') | ConvertFrom-Json
    $baseline = [version]$tauri.version
    $candidate = '{0}.{1}.{2}' -f $baseline.Major, $baseline.Minor, ($baseline.Build + 1)
    $baselineFile = Join-Path $bundlePath "Tellurium_${baseline}_x64-setup.exe"
    $candidateFile = Join-Path $bundlePath "Tellurium_${candidate}_x64-setup.exe"
    $baselineHash = (Get-FileHash -LiteralPath $baselineFile -Algorithm SHA256).Hash
    $candidateConfig = Join-Path $work 'rehearsal-version.json'
    [IO.File]::WriteAllText($candidateConfig, (@{ version = $candidate } | ConvertTo-Json -Compress))
    Push-Location $desktop
    try {
        npm.cmd run tauri -- build --config $candidateConfig --bundles nsis -- --locked
        if ($LASTEXITCODE) { throw 'Candidate packaging failed.' }
    } finally { Pop-Location }

    $candidateHash = (Get-FileHash -LiteralPath $candidateFile -Algorithm SHA256).Hash
    $mismatch = $false
    try { Assert-Checksum $candidateFile $baselineHash } catch { $mismatch = $true }
    if (!$mismatch) { throw 'The baseline digest accepted the candidate installer.' }
    Write-Output "Runner Windows $([Environment]::OSVersion.Version), x64, WebView2 $($runtime.Name)."
    Write-Output "Baseline $baseline SHA256 $baselineHash. Candidate $candidate SHA256 $candidateHash."
    Write-Output "Signature status baseline $((Get-AuthenticodeSignature -LiteralPath $baselineFile).Status), candidate $((Get-AuthenticodeSignature -LiteralPath $candidateFile).Status)."

    Install-Package $baselineFile $baselineHash ($baseline.ToString())
    Install-Package $candidateFile $candidateHash $candidate

    # The pinned fixture archive contains Windows PostgreSQL binaries and no
    # symlinks. Verify its registry digest before extracting just the native tools.
    $npmArchive = 'embedded-postgres-windows-x64-18.7.0-beta.19.tgz'
    $archive = Join-Path $work $npmArchive
    npm.cmd pack '@embedded-postgres/windows-x64@18.7.0-beta.19' --ignore-scripts --pack-destination $work
    if ($LASTEXITCODE) { throw 'Could not obtain the pinned PostgreSQL tool archive.' }
    $digest = 'kDpdkqevQukNc6SLj4X0C97RaDFz2OM5JhxDiDXoAv5R9+AdYZjdNED56aZPuE0z46cCTchna++RBnQph5i7gQ=='
    $expected = [BitConverter]::ToString([Convert]::FromBase64String($digest)).Replace('-', '')
    if ((Get-FileHash -LiteralPath $archive -Algorithm SHA512).Hash -ne $expected) {
        throw 'PostgreSQL tool archive integrity check failed.'
    }
    tar.exe -xzf $archive -C $work package/native
    if ($LASTEXITCODE) { throw 'Could not extract the fixture database tools.' }
    $env:PG_BIN = Join-Path $work 'package\native\bin'
    $env:TELLURIUM_TEST_INSTALLED_EXE = $installed
    Push-Location $root
    try {
        npm.cmd ci --prefix contracts
        if ($LASTEXITCODE) { throw 'Could not install contract checks.' }
        npm.cmd ci --prefix tests
        if ($LASTEXITCODE) { throw 'Could not install integration checks.' }
        node tests/node_modules/@playwright/test/cli.js install chromium
        if ($LASTEXITCODE) { throw 'Could not install the fixture browser.' }
        cargo build --locked --manifest-path backend/Cargo.toml --bins
        if ($LASTEXITCODE) { throw 'Could not build the fixture API and worker.' }
        npm.cmd test --prefix tests -- --local-db --skip-build --desktop
        if ($LASTEXITCODE) { throw 'Installed reader verification failed.' }
    } finally { Pop-Location }
} finally {
    if ((Test-Path -LiteralPath $uninstaller) -and (Resolve-Path -LiteralPath $uninstaller).Path -eq $uninstaller) {
        $process = Start-Process -FilePath $uninstaller -ArgumentList '/S' -Wait -PassThru -WindowStyle Hidden
        if ($process.ExitCode -ne 0) { throw 'The fixture uninstaller failed.' }
    }
    for ($attempt = 0; $attempt -lt 30 -and (Test-Path -LiteralPath $installed); $attempt++) {
        Start-Sleep -Milliseconds 500
    }
    if ((Test-Path -LiteralPath $installed) -or (Get-TelluriumRegistration 'HKCU:\') -or (Get-TelluriumShortcuts)) {
        throw 'The disposable installer left its application or registration behind.'
    }
    $item = Get-Item -LiteralPath $work -Force
    if ((Resolve-Path -LiteralPath $work).Path -ne $work -or (Split-Path -Parent $work) -ne $runnerTemp -or
        ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'The installer rehearsal cleanup path changed.'
    }
    Remove-Item -LiteralPath $work -Recurse
    Write-Output 'Verified removal of the fixture executable, user registration and Start menu shortcut.'
}
