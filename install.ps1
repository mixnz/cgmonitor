# Installs a cgmonitor release on Windows. No administrator rights are needed.
#
#   irm https://raw.githubusercontent.com/mixnz/cgmonitor/master/install.ps1 | iex
#
# $env:CGMONITOR_VERSION selects a release (default: latest, Windows builds start at v0.4.0).
# $env:CGMONITOR_INSTALL_DIR overrides the target directory.
# $env:CGMONITOR_CURRENT is set by "cgmonitor update": nothing is done if it is already that
# version, and the user PATH is left alone.
#
# Errors are thrown, never "exit": with "iex" that would close the user's window.

function Install-Cgmonitor {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    # Windows PowerShell 5.1 may not offer TLS 1.2 by default, which GitHub requires.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'mixnz/cgmonitor'
    $version = $env:CGMONITOR_VERSION
    if (-not $version) { $version = Get-LatestVersion $repo }
    $version = 'v' + ($version -replace '^v', '')
    if ($version -notmatch '^v\d+\.\d+\.\d+$') { throw "cgmonitor install: invalid version: $version" }

    $current = $env:CGMONITOR_CURRENT
    if ($current -and ($version -eq "v$current")) {
        Write-Host "cgmonitor $current is already the latest"
        return
    }

    $dir = $env:CGMONITOR_INSTALL_DIR
    if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA 'Programs\cgmonitor' }

    $name = "cgmonitor-$version-x86_64-windows"
    $temp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $temp | Out-Null
    try {
        foreach ($file in "$name.zip", "$name.zip.sha256") {
            $url = "https://github.com/$repo/releases/download/$version/$file"
            try { Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile (Join-Path $temp $file) }
            catch { throw "cgmonitor install: cannot download $file (does release $version have a Windows build?)" }
        }
        $expected = ((Get-Content (Join-Path $temp "$name.zip.sha256") -Raw) -split '\s+')[0]
        $actual = (Get-FileHash (Join-Path $temp "$name.zip") -Algorithm SHA256).Hash
        if ($expected -ne $actual) { throw "cgmonitor install: checksum mismatch for $name.zip" }

        Expand-Archive -Path (Join-Path $temp "$name.zip") -DestinationPath $temp
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        try { Copy-Item (Join-Path $temp "$name\cgmonitor.exe") (Join-Path $dir 'cgmonitor.exe') -Force }
        catch { throw "cgmonitor install: cannot write to $dir (is cgmonitor running?)" }
    }
    finally {
        Remove-Item -Recurse -Force $temp
    }

    Write-Host "Installed cgmonitor $version to $dir\cgmonitor.exe"
    if (-not $current) { Add-ToUserPath $dir }
}

# The "latest" page redirects to the tag of the newest release. The API would say the same,
# but it allows only 60 requests an hour per address.
function Get-LatestVersion([string]$repo) {
    $url = "https://github.com/$repo/releases/latest"
    try { $response = (Invoke-WebRequest -UseBasicParsing -Uri $url).BaseResponse }
    catch { throw "cgmonitor install: cannot reach $url" }
    # Windows PowerShell and PowerShell 7 name the final address differently.
    $final = $response.ResponseUri
    if (-not $final) { $final = $response.RequestMessage.RequestUri }
    return "$final".Split('/')[-1]
}

function Add-ToUserPath([string]$dir) {
    # Read the raw registry value, so entries such as %USERPROFILE% stay unexpanded.
    $key = Get-Item 'HKCU:\Environment'
    $path = $key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if (($path -split ';') -contains $dir) { return }
    $newPath = (@($path.TrimEnd(';'), $dir) | Where-Object { $_ }) -join ';'
    Set-ItemProperty -Path 'HKCU:\Environment' -Name 'Path' -Value $newPath -Type ExpandString
    # Writing any user variable tells running programs that the environment changed.
    [Environment]::SetEnvironmentVariable('CGMONITOR_PATH_REFRESH', $null, 'User')
    $env:Path = "$env:Path;$dir"
    Write-Host "Added $dir to your PATH. Open a new terminal if 'cgmonitor' is not found."
}

Install-Cgmonitor
