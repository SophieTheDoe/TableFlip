# SPDX-License-Identifier: GPL-3.0-or-later
# Compile the public LARP 8474bdc shader locally; no shader binary is shipped.
[CmdletBinding()]
param(
    [string]$CargoTargetDirectory = (Join-Path $PSScriptRoot 'target'),
    [string]$DxcPath
)
$ErrorActionPreference = 'Stop'
$target = (Resolve-Path -LiteralPath $CargoTargetDirectory).Path
$runtime = Join-Path $target 'release'
if (!(Test-Path -LiteralPath (Join-Path $runtime 'victory.exe') -PathType Leaf)) {
    throw 'Build the release executable before installing the shoreline fix.'
}

if (!$DxcPath) {
    $command = Get-Command dxc.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($command) {
        $DxcPath = $command.Source
    } elseif (${env:ProgramFiles(x86)}) {
        $sdk = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
        $DxcPath = Get-ChildItem -LiteralPath $sdk -Directory -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -as [version] } |
            Sort-Object { [version]$_.Name } -Descending |
            ForEach-Object { Join-Path $_.FullName 'x64\dxc.exe' } |
            Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
            Select-Object -First 1
    }
}
if (!$DxcPath) { throw 'Install the Windows SDK with DXC, or pass -DxcPath.' }
$DxcPath = (Resolve-Path -LiteralPath $DxcPath).Path

# Use the first default folder the runtime actually loads, preserving an existing pack.
$folders = @(
    (Join-Path $runtime 'shader-replace'),
    (Join-Path $runtime 'D3D12\shader-replace'),
    (Join-Path $target 'shader-replace'),
    (Join-Path (Split-Path -Parent $target) 'shader-replace')
)
$dest = $folders | Where-Object { Test-Path -LiteralPath $_ -PathType Container } | Select-Object -First 1
if (!$dest) { $dest = $folders[0] }
$pixel = '7c649c422f6208e4.pixel'
$inputs = @{
    ($pixel + '.hlsl') = '6addcb2eed3c6b8be85724ae308be5a53d5b081ef022e5e3b9c9e25afbed4986'
    'view_heap_layout.hlsli' = 'c8ce2a708043a71674e141b669468fc117f5e6a9119922fcd3a390a394d10b3f'
}
$base = 'https://raw.githubusercontent.com/buzzzed6oh3cypher-star/larp/8474bdc38c87f8dd73f0771b971204f63e5b80c8/shaders/replace'
$temp = Join-Path ([IO.Path]::GetTempPath()) ('tableflip-lut-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $temp | Out-Null
try {
    foreach ($name in $inputs.Keys) {
        $inputFile = Join-Path $temp $name
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$name" -OutFile $inputFile -TimeoutSec 30
        if ((Get-FileHash -LiteralPath $inputFile -Algorithm SHA256).Hash -ne $inputs[$name]) {
            throw "Unexpected shader source hash for $name. Nothing installed."
        }
    }
    $compiled = Join-Path $temp ($pixel + '.dxil')
    & $DxcPath -T ps_6_6 -E main -O3 -Qstrip_reflect -D LARP_VIEW_HEAP_SIZE=1000000u -Fo $compiled (Join-Path $temp ($pixel + '.hlsl'))
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $compiled -PathType Leaf)) { throw 'DXC did not compile the shoreline fix.' }

    New-Item -ItemType Directory -Path $dest -Force | Out-Null
    $installed = Join-Path $dest ($pixel + '.dxil')
    if (Test-Path -LiteralPath $installed -PathType Leaf) {
        if ((Get-FileHash -LiteralPath $installed).Hash -eq (Get-FileHash -LiteralPath $compiled).Hash) {
            "Shoreline fix already installed: $installed"
            return
        }
        $backup = $installed + '.before-shoreline'
        if (!(Test-Path -LiteralPath $backup)) {
            Copy-Item -LiteralPath $installed -Destination $backup
        }
    }
    Copy-Item -LiteralPath $compiled -Destination $installed -Force
    "Shoreline fix installed for normal launches: $installed"
} finally {
    if ($temp -and (Test-Path -LiteralPath $temp -PathType Container)) { Remove-Item -LiteralPath $temp -Recurse -Force }
}
