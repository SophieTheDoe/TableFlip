[README.md](https://github.com/user-attachments/files/36010588/README.md)
# Oceandrive Prime 1.0.1 — Quick Start

This ZIP contains the launcher source, not the game. It does not include the game executable or NVIDIA Streamline DLLs. Use it with your own compatible game files.

## 1. Extract the ZIP# Oceandrive Prime 1.0.1 — Quick Start

This ZIP contains the launcher source, not the game. It does not include the game executable or NVIDIA Streamline DLLs. Use it with your own compatible game files.

## 1. Extract the ZIP

Extract `OceanDrive-PrimeQuiet-Source-1.0.1.zip` to a folder you can write to, for example:

```text
C:\Games\Oceandrive-Prime
```

Open PowerShell in the extracted `Oceandrive-Prime` folder.

## 2. Install build prerequisites

Install:

- Git for Windows
- Rust 1.98.1 (the repository's pinned toolchain)
- Visual Studio C++ Build Tools with the Windows SDK
- The .NET Framework C# compiler

Then restore the pinned upstream build inputs and build the release launcher:

```powershell
Set-Location 'C:\Games\Oceandrive-Prime'
.\scripts\Get-UpstreamDependencies.ps1
cargo build --release --locked -p victory
```

The first build can take a while. The resulting launcher is `target\release\victory.exe`.

## 3. Optional: install NVIDIA Streamline for DLSS

Skip this step to run without NVIDIA Streamline. To enable DLSS, run this once from the extracted repository folder:

```powershell
.\Install-NVIDIA.ps1
```

The installer downloads Streamline 2.14.16 from NVIDIA, checks the NVIDIA signatures on its DLLs, and puts the files in this checkout's `streamline\bin\x64` folder. Keep the extracted folder together; the launch script finds these files on later runs.

## 4. Launch your game

Set `$game` to the full path of your own `game_scarlett_master.exe`, then launch:

```powershell
$game = 'D:\YourGameFolder\game_scarlett_master.exe'
.\scripts\play-ocean-drive.ps1 -Exe $game
```

The default profile uses the Series X settings at 2560×1440 output and requests DLSS Quality if Streamline is installed. Without Streamline, it runs without DLSS. To choose a mode explicitly:

```powershell
.\scripts\play-ocean-drive.ps1 -Exe $game -Dlss off
.\scripts\play-ocean-drive.ps1 -Exe $game -Dlss balanced
```

For the Series S profile, add `-SeriesS`:

```powershell
.\scripts\play-ocean-drive.ps1 -Exe $game -SeriesS
```

This selects the Series S console profile (1280×720 internal rendering). The default command above uses the Series X profile.

The script prepares shaders and pipelines before launch. The first preparation for a build or changed settings can take several minutes. Startup logs are written under `%LOCALAPPDATA%\victory\logs`.

## Notes

- This is source software, not a game download. Provide your own game files.
- NVIDIA Streamline is optional. It is downloaded directly from NVIDIA by the installer and is not bundled in this ZIP.
- No performance improvement is guaranteed; sustained gameplay and visual behavior vary by system.
- Diagnostic capture and profiling tools are not started by this launch script.
- See the repository README and license files for full prerequisites, settings, credits, and licensing: https://github.com/lewic03/Oceandrive-Prime


Extract `OceanDrive-PrimeQuiet-Source-1.0.1.zip` to a folder you can write to, for example:

```text
C:\Games\Oceandrive-Prime
```

Open PowerShell in the extracted `Oceandrive-Prime` folder.

## 2. Install build prerequisites

Install:

- Git for Windows
- Rust 1.98.1 (the repository's pinned toolchain)
- Visual Studio C++ Build Tools with the Windows SDK
- The .NET Framework C# compiler

Then restore the pinned upstream build inputs and build the release launcher:

```powershell
Set-Location 'C:\Games\Oceandrive-Prime'
.\scripts\Get-UpstreamDependencies.ps1
cargo build --release --locked -p victory
```

The first build can take a while. The resulting launcher is `target\release\victory.exe`.

## 3. Optional: install NVIDIA Streamline for DLSS

Skip this step to run without NVIDIA Streamline. To enable DLSS, run this once from the extracted repository folder:

```powershell
.\Install-NVIDIA.ps1
```

The installer downloads Streamline 2.14.16 from NVIDIA, checks the NVIDIA signatures on its DLLs, and puts the files in this checkout's `streamline\bin\x64` folder. Keep the extracted folder together; the launch script finds these files on later runs.

## 4. Launch your game

Set `$game` to the full path of your own `game_scarlett_master.exe`, then launch:

```powershell
$game = 'D:\YourGameFolder\game_scarlett_master.exe'
.\scripts\play-ocean-drive.ps1 -Exe $game
```

The default profile uses the Series X settings at 2560×1440 output and requests DLSS Quality if Streamline is installed. Without Streamline, it runs without DLSS. To choose a mode explicitly:

```powershell
.\scripts\play-ocean-drive.ps1 -Exe $game -Dlss off
.\scripts\play-ocean-drive.ps1 -Exe $game -Dlss balanced
```

The script prepares shaders and pipelines before launch. The first preparation for a build or changed settings can take several minutes. Startup logs are written under `%LOCALAPPDATA%\victory\logs`.

## Notes

- This is source software, not a game download. Provide your own game files.
- NVIDIA Streamline is optional. It is downloaded directly from NVIDIA by the installer and is not bundled in this ZIP.
- No performance improvement is guaranteed; sustained gameplay and visual behavior vary by system.
- Diagnostic capture and profiling tools are not started by this launch script.
- See the repository README and license files for full prerequisites, settings, credits, and licensing: https://github.com/lewic03/Oceandrive-Prime
