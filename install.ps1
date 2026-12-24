# Install the released `astra-plugin` CLI on Windows x64:
#
#   irm https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.ps1 | iex
#
# It takes the highest stable `cli-v*` release (this repository releases other
# things too, so GitHub's "Latest" is not the CLI), checks the archive against
# that release's SHA256SUMS.txt, and installs to
# %LOCALAPPDATA%\Programs\astra-plugin. No administrator rights.
# $env:ASTRA_PLUGIN_VERSION = '0.5.2' installs that version instead.
#
# Everything runs from a function called on the last line, and nothing calls
# `exit`: under `iex` that would close the reader's own shell.

function Install-AstraPlugin {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $repo = 'mihailinl/AstraPlugins'
    # The two overrides are for tools/test_install.py.
    $api = if ($env:ASTRA_INSTALL_API) { $env:ASTRA_INSTALL_API } else { "https://api.github.com/repos/$repo/releases?per_page=100&page=" }
    $downloads = if ($env:ASTRA_INSTALL_DOWNLOADS) { $env:ASTRA_INSTALL_DOWNLOADS } else { "https://github.com/$repo/releases/download" }

    $cargo = 'With Rust and protoc installed: cargo install astra-plugin-cli --locked'
    # An x64 PowerShell on Windows arm64 runs this build under emulation too.
    $arch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
    if ($env:OS -ne 'Windows_NT' -or "$arch" -notin @('X64', 'Arm64')) {
        throw "install.ps1 installs the Windows x64 binary; this is $arch. On Linux or macOS use install.sh. $cargo"
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $version = "$env:ASTRA_PLUGIN_VERSION" -replace '^cli-v', ''
    if (-not $version) {
        $found = @()
        foreach ($page in 1..10) {
            # Assigned first: Windows PowerShell passes a JSON array down a
            # pipeline as one object.
            $answer = Invoke-RestMethod -Uri "$api$page" -UseBasicParsing
            $releases = @($answer | ForEach-Object { $_ })
            if ($releases.Count -eq 0) { break }
            $found += $releases |
                Where-Object { -not $_.draft -and -not $_.prerelease -and $_.tag_name -match '^cli-v\d+\.\d+\.\d+$' } |
                ForEach-Object { [version]($_.tag_name.Substring(5)) }
        }
        if ($found.Count -eq 0) { throw 'found no cli-v release' }
        $version = "$($found | Sort-Object | Select-Object -Last 1)"
    }
    if ($version -notmatch '^[0-9A-Za-z.+-]+$') { throw "'$version' is not a version" }

    $name = "astra-plugin-$version-windows-x64"
    $asset = "$name.zip"
    $base = "$downloads/cli-v$version"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $sums = Join-Path $tmp 'SHA256SUMS.txt'
        Invoke-WebRequest -Uri "$base/SHA256SUMS.txt" -OutFile $sums -UseBasicParsing
        $want = @(Get-Content $sums | ForEach-Object {
                $digest, $file = $_ -split '\s+', 2
                if ($file.TrimStart('*') -eq $asset) { $digest }
            })
        if ($want.Count -ne 1) { throw "cli-v$version lists no $asset in SHA256SUMS.txt. $cargo" }

        $zip = Join-Path $tmp $asset
        Invoke-WebRequest -Uri "$base/$asset" -OutFile $zip -UseBasicParsing
        $got = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash
        if ($got -ne $want[0]) {
            throw "checksum mismatch for ${asset}: SHA256SUMS.txt says $($want[0]), the download is $got. Nothing was installed."
        }

        Expand-Archive -Path $zip -DestinationPath $tmp
        $bin = Join-Path (Join-Path $env:LOCALAPPDATA 'Programs') 'astra-plugin'
        New-Item -ItemType Directory -Force -Path $bin | Out-Null
        Copy-Item -Force (Join-Path (Join-Path $tmp $name) 'astra-plugin.exe') (Join-Path $bin 'astra-plugin.exe')
        Write-Host "Installed astra-plugin $version to $bin"
        if (($env:Path -split ';') -notcontains $bin) {
            Write-Host "$bin is not on your PATH. Add it once, then open a new terminal:"
            Write-Host "    [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path','User') + ';$bin', 'User')"
        }
    }
    finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
}

Install-AstraPlugin
