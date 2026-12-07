$ErrorActionPreference = 'Stop'
$url = 'https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'
$dlls = @('sl.interposer.dll','sl.common.dll','sl.dlss.dll','sl.dlss_g.dll','sl.reflex.dll','sl.pcl.dll','nvngx_dlss.dll','nvngx_dlssg.dll')
$files = @($dlls | ForEach-Object { "bin/x64/$_" }) + @('license.txt','3rd-party-licenses.md','bin/x64/nvngx_dlss.license.txt','bin/x64/reflex.license.txt')
$temp = Join-Path $PSScriptRoot ('.nvidia-setup-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $temp
try {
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
    Write-Host 'NVIDIA Streamline 2.14.16 installed in streamline/bin/x64.'
} finally {
    $resolved = (Resolve-Path -LiteralPath $temp).Path
    if ((Split-Path -Parent $resolved) -eq $PSScriptRoot -and (Split-Path -Leaf $resolved) -match '^\.nvidia-setup-[0-9a-f]{32}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
