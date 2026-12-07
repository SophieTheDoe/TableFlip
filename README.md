#  Build and launch your own copy

This ZIP is the **source code**, not a ready-to-run game package. It does not include the game, `victory.exe`, NVIDIA files, or prebuilt shader files. You need your own legally obtained game installation. Nothing from the game should be uploaded or sent with this ZIP.

## 1. Install the build tools

On a 64-bit Windows 10 or Windows 11 PC:

1. Install Rust using the official Rustup installer from [rustup.rs](https://rustup.rs/). This project pins the Rust version in `rust-toolchain.toml`; Rustup downloads that version when you build.
2. Install **Visual Studio Build Tools** with **Desktop development with C++** and a Windows 10 or 11 SDK. These provide the C++ compiler and Windows libraries the build needs.
3. Restart PowerShell after installation so the tools are available.

Git is not needed when you already have this ZIP. Internet access is needed for the first build because the project restores pinned upstream build inputs and Cargo downloads Rust dependencies.

## 2. Extract and build

Extract the ZIP to a normal folder, such as `C:\Games\OceanDrive-PrimeQuiet`. Do not extract it inside the game folder. Open PowerShell in the extracted folder (the one containing `Cargo.toml`) and run:

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\scripts\Get-UpstreamDependencies.ps1 -IncludeShaderSources
cargo build --release --locked -p victory
```

The first command only changes PowerShell’s script policy for this window. The dependency script downloads the exact pinned source files and verifies their hashes. The build creates `target\release\victory.exe` locally.

## 3. Optional: install NVIDIA DLSS files

DLSS requires a supported NVIDIA GPU and NVIDIA’s separately licensed Streamline files. To install those files into this extracted project folder, run:

```powershell
.\Install-NVIDIA.ps1
$env:VICTORY_STREAMLINE_DIR = Join-Path (Get-Location) 'streamline\bin\x64'
```

The script downloads Streamline from NVIDIA and verifies the DLL signatures. Skip this section for AMD/Intel graphics or if you do not want DLSS; use `-Dlss off` below. Do not redistribute the NVIDIA files unless NVIDIA’s license permits it.

## 4. Launch your own game copy

Find the game executable in your own installed game folder. In PowerShell, run the launch helper from the extracted project folder. Replace the sample path with the path to your own `game_scarlett_master.exe`:

```powershell
.\scripts\play-ocean-drive.ps1 -Exe 'D:\YourGameFolder\game_scarlett_master.exe' -Build release -Res 1440 -Dlss quality -Fps 60
```

This uses the Series X profile, 1440p output, DLSS Quality when NVIDIA Streamline is installed, and a 60 FPS frame interval. Without NVIDIA Streamline, the helper reports that DLSS is unavailable; choose `-Dlss off` explicitly to use the game’s own upscaling instead:

```powershell
.\scripts\play-ocean-drive.ps1 -Exe 'D:\YourGameFolder\game_scarlett_master.exe' -Build release -Res 1440 -Dlss off -Fps 60
```

For the lighter Series S profile, add `-SeriesS`. The helper’s `-FrameGen` option is not enabled by default; leave it off for the initial run.

Run PowerShell normally, **not as Administrator**. On the first run, shader translation and pipeline preparation can take several minutes. Let those steps finish; the helper then starts the game. Later runs reuse local caches. Keep the extracted project folder together while using it.

## What is and is not included

- Included: source, launch/build scripts, documentation, licenses, credits, and the pinned dependency manifest.
- Downloaded during setup: pinned upstream build inputs; optionally NVIDIA Streamline from NVIDIA.
- Built on your PC: the runtime and shader/pipeline caches.
- Not included: the game, game saves, private paths, runtime DLL bundles, or a prebuilt release.

Keep your game files and saves private. Share only this source ZIP and its instructions.
