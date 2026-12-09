param([switch]$NisOnly)
$ErrorActionPreference = 'Stop'
$url = 'https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'
$dlls = @('sl.interposer.dll','sl.common.dll','sl.dlss.dll','sl.dlss_g.dll','sl.reflex.dll','sl.pcl.dll','nvngx_dlss.dll','nvngx_dlssg.dll')
$files = @($dlls | ForEach-Object { "bin/x64/$_" }) + @('license.txt','3rd-party-licenses.md','bin/x64/nvngx_dlss.license.txt','bin/x64/reflex.license.txt')
$temp = Join-Path $PSScriptRoot ('.nvidia-setup-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $temp
try {
    if (!$NisOnly) {
    $download = Join-Path $temp 'streamline.zip'
    Invoke-WebRequest -Uri $url -OutFile $download -UseBasicParsing
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($download)
    try {
        foreach ($file in $files) {
            $archivePath = $file.Replace('\', '/')
            $matches = @($archive.Entries | Where-Object {
                $entryPath = $_.FullName.Replace('\', '/')
                [String]::Equals($entryPath, $archivePath, [StringComparison]::OrdinalIgnoreCase) -or
                    $entryPath.EndsWith("/$archivePath", [StringComparison]::OrdinalIgnoreCase)
            })
            if ($matches.Count -eq 0) {
                throw "Required Streamline archive path '$archivePath' was not found."
            }
            $shortestLength = ($matches | ForEach-Object { $_.FullName.Length } | Measure-Object -Minimum).Minimum
            $entries = @($matches | Where-Object { $_.FullName.Length -eq $shortestLength })
            if ($entries.Count -ne 1) {
                throw "Found $($entries.Count) equally specific Streamline archive entries for '$archivePath'; refusing to choose one."
            }
            $staged = Join-Path $temp $file
            $null = New-Item -ItemType Directory -Force -Path (Split-Path -Parent $staged)
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0], $staged)
            if ($file.EndsWith('.dll')) {
                $sig = Get-AuthenticodeSignature -LiteralPath $staged
                if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'NVIDIA') {
                    throw "NVIDIA signature verification failed for $file."
                }
            }
        }
    } finally { $archive.Dispose() }
    foreach ($file in $files) {
        $dest = Join-Path (Join-Path $PSScriptRoot 'streamline') $file
        $null = New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dest)
        Copy-Item -LiteralPath (Join-Path $temp $file) -Destination $dest -Force
    }
    $runtimeBin = Join-Path $PSScriptRoot 'streamline\bin\x64'
    $env:VICTORY_STREAMLINE_DIR = $runtimeBin
    Write-Host "NVIDIA Streamline 2.14.16 installed in $runtimeBin."
    Write-Host 'VICTORY_STREAMLINE_DIR is set for launch commands in this PowerShell session.'
    }
    # Byte-identical to the NIS sources used by the Bandaid ON reference.
    $nisRevision = '35e13ba316c98eeecf16f37eae70ce88019911f6'
    $nisUrl = "https://raw.githubusercontent.com/NVIDIAGameWorks/NVIDIAImageScaling/$nisRevision/NIS"
    $nisFiles = @{
        'NIS_Main.hlsl' = '46402103801007B402AEEB8481D60B1BDA37799BF68B543B32DAEA65F255F301'
        'NIS_Scaler.h'  = '2D3BD5B45D6A0C4169FE36DFE349E7FF5A099DFF6FB6876F8A3286489F74D3BF'
    }
    foreach ($file in $nisFiles.Keys) {
        $staged = Join-Path $temp $file
        Invoke-WebRequest -Uri "$nisUrl/$file" -OutFile $staged -UseBasicParsing
        if ((Get-FileHash -LiteralPath $staged -Algorithm SHA256).Hash -ne $nisFiles[$file]) {
            throw "NVIDIA Image Scaling source hash mismatch: $file."
        }
    }
    $nisDir = Join-Path $PSScriptRoot 'crates/victory-gpu/src/nis'
    $null = New-Item -ItemType Directory -Force -Path $nisDir
    foreach ($file in $nisFiles.Keys) {
        Copy-Item -LiteralPath (Join-Path $temp $file) -Destination (Join-Path $nisDir $file) -Force
    }
    Write-Host "NVIDIA Image Scaling 1.0.3 sources installed in $nisDir."
} finally {
    $resolved = (Resolve-Path -LiteralPath $temp).Path
    if ((Split-Path -Parent $resolved) -eq $PSScriptRoot -and (Split-Path -Leaf $resolved) -match '^\.nvidia-setup-[0-9a-f]{32}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
