# Tests install.ps1 against fake releases; no network access. Restores the user PATH afterwards.

$ErrorActionPreference = 'Stop'
$script:failures = 0
$repoDir = Split-Path $PSScriptRoot -Parent
$work = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
$releases = Join-Path $work 'releases'

function New-Release([string]$version, [string]$hash) {
    $name = "cgmonitor-$version-x86_64-windows"
    $build = Join-Path $work "build\$name"
    $out = Join-Path $releases $version
    New-Item -ItemType Directory -Force -Path $build, $out | Out-Null
    Set-Content -Path (Join-Path $build 'cgmonitor.exe') -Value $version -NoNewline
    Compress-Archive -Path $build -DestinationPath (Join-Path $out "$name.zip")
    if (-not $hash) { $hash = (Get-FileHash (Join-Path $out "$name.zip") -Algorithm SHA256).Hash.ToLower() }
    Set-Content -Path (Join-Path $out "$name.zip.sha256") -Value "$hash  $name.zip"
}

# Functions take precedence over cmdlets, so the installer downloads from the fixtures.
# The API allows few requests per address, so the installer must not depend on it.
function Invoke-RestMethod { throw 'API rate limit exceeded' }
function Invoke-WebRequest([switch]$UseBasicParsing, [string]$Uri, [string]$OutFile) {
    if ($Uri -like '*/releases/latest') {
        $final = [Uri]($Uri -replace 'latest$', 'tag/v0.5.0')
        return [pscustomobject]@{ BaseResponse = [pscustomobject]@{ ResponseUri = $final } }
    }
    $relative = $Uri -replace '^.*/releases/download/', ''
    Copy-Item (Join-Path $releases $relative) $OutFile
}

function Install-Into([string]$dir, [string]$version) {
    $env:CGMONITOR_INSTALL_DIR = $dir
    $env:CGMONITOR_VERSION = $version
    try {
        & ([scriptblock]::Create((Get-Content (Join-Path $repoDir 'install.ps1') -Raw))) | Out-Null
        return ''
    }
    catch { return "$_" }
}

function Get-Installed([string]$dir) {
    $exe = Join-Path $dir 'cgmonitor.exe'
    if (Test-Path $exe) { Get-Content $exe -Raw } else { 'none' }
}

function Check([string]$name, $actual, $expected) {
    if ($actual -like $expected) { Write-Host "ok   $name" }
    else {
        Write-Host "FAIL $name`: expected '$expected', got '$actual'"
        $script:failures++
    }
}

$savedPath = (Get-Item 'HKCU:\Environment').GetValue('Path', '', 'DoNotExpandEnvironmentNames')
try {
    New-Release 'v0.4.0'
    New-Release 'v0.5.0'
    New-Release 'v0.6.0' ('0' * 64)

    $latest = Join-Path $work 'latest'
    Check 'installs the latest release by default' (Install-Into $latest '') ''
    Check 'installed the latest binary' (Get-Installed $latest) 'v0.5.0'
    $userPath = (Get-Item 'HKCU:\Environment').GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    Check 'adds the directory to the user PATH' (($userPath -split ';') -contains $latest) $true

    Check 'installs a requested version over it' (Install-Into $latest '0.4.0') ''
    Check 'replaced the binary' (Get-Installed $latest) 'v0.4.0'

    $corrupt = Join-Path $work 'corrupt'
    Check 'fails on a checksum mismatch' (Install-Into $corrupt 'v0.6.0') '*checksum mismatch*'
    Check 'installs nothing on a checksum mismatch' (Get-Installed $corrupt) 'none'
    Check 'fails on an unknown version' (Install-Into (Join-Path $work 'absent') 'v9.9.9') '*cannot download*'
    Check 'rejects a malformed version' (Install-Into (Join-Path $work 'bad') '../etc') '*invalid version*'

    # `cgmonitor update` tells the installer which version is running.
    $current = Join-Path $work 'current'
    $env:CGMONITOR_CURRENT = '0.5.0'
    Check 'succeeds when already up to date' (Install-Into $current '') ''
    Check 'downloads nothing when already up to date' (Get-Installed $current) 'none'
    $env:CGMONITOR_CURRENT = '0.4.0'
    Check 'updates an older version' (Install-Into $current '') ''
    Check 'installed the newer binary' (Get-Installed $current) 'v0.5.0'
    $userPath = (Get-Item 'HKCU:\Environment').GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    Check 'an update leaves the user PATH alone' (($userPath -split ';') -contains $current) $false
    $env:CGMONITOR_CURRENT = ''
}
finally {
    Set-ItemProperty -Path 'HKCU:\Environment' -Name 'Path' -Value $savedPath -Type ExpandString
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}

if ($script:failures) { exit 1 }
