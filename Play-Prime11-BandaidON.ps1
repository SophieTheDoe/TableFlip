# SPDX-License-Identifier: GPL-3.0-or-later
[CmdletBinding(DefaultParameterSetName='Play')]
param(
    [Parameter(Mandatory)][string]$SourceDirectory,
    [Parameter(Mandatory,ParameterSetName='Play')][string]$GameExe,
    [Parameter(Mandatory,ParameterSetName='Verify')][switch]$Verify,
    [string]$StreamlineDirectory,
    [string]$CargoTargetDirectory
)
$ErrorActionPreference='Stop'
$source=(Resolve-Path -LiteralPath $SourceDirectory).Path
$target=if($CargoTargetDirectory){(Resolve-Path -LiteralPath $CargoTargetDirectory).Path}else{Join-Path $source 'target'}
$runtime=Join-Path $target 'release\victory.exe'
if(!(Test-Path -LiteralPath $runtime -PathType Leaf)){throw 'Build the release executable first.'}
$vendor=if($StreamlineDirectory){
    (Resolve-Path -LiteralPath $StreamlineDirectory).Path
}else{
    $candidate=Join-Path $source 'streamline\bin\x64'
    if(Test-Path -LiteralPath $candidate -PathType Container){$candidate}
}
if($vendor -and !(Test-Path -LiteralPath (Join-Path $vendor 'sl.interposer.dll') -PathType Leaf)){
    throw 'The selected Streamline directory is incomplete.'
}
$options=@{
    VICTORY_LOG='off'
    RUST_LOG='off'
    VICTORY_STALL_S='0'
    VICTORY_CARD_TIMES='0'
    # D3D12 debug and Aftermath are opt-in; leave both variables absent.
    VICTORY_DLSS_LOG='0'
    VICTORY_NATIVE_PSO_JOB_HOOK='0'
    VICTORY_NATIVE_STREAM_DRAIN_HOOK='0'
}
if($vendor){$options.VICTORY_STREAMLINE_DIR=$vendor}
$previous=@{}
Get-ChildItem Env: | Where-Object {$_.Name -like 'VICTORY_*' -or $_.Name -eq 'RUST_LOG'} | ForEach-Object {$previous[$_.Name]=$_.Value}
try{
    foreach($name in $previous.Keys){Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue}
    foreach($name in $options.Keys){[Environment]::SetEnvironmentVariable($name,$options[$name],'Process')}
    if($Verify){
        & $runtime --help
        if($LASTEXITCODE){throw "Runtime self-check failed: $LASTEXITCODE."}
        return
    }
    $game=(Resolve-Path -LiteralPath $GameExe).Path
    if(!(Test-Path -LiteralPath $game -PathType Leaf) -or [IO.Path]::GetExtension($game) -ne '.exe'){throw 'Choose your own compatible game executable.'}
    $p=Start-Process -FilePath $runtime -ArgumentList @('run',('"' + $game + '"'),'--console','series-s','--execute') -WorkingDirectory (Split-Path -Parent $runtime) -WindowStyle Hidden -PassThru
    $p.WaitForExit()
    if($p.ExitCode){throw "OceanDrive exited with code $($p.ExitCode)."}
}finally{
    foreach($name in $options.Keys){Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue}
    foreach($name in $previous.Keys){[Environment]::SetEnvironmentVariable($name,$previous[$name],'Process')}
}