# TableFlip 1.1

> [!WARNING]
> **Upgrading from an older Prime release? Build a fresh cache.** Close OceanDrive Prime and delete only the previous release's `cache` folder before launching 1.1. If you used a custom cache path, use that old path. Do not copy or point 1.1 at the old cache.
>
> Leave your `data` folder and saves untouched. Prime 1.1 creates a new cache in the runtime default location. The first launch may take longer; keep the new cache for subsequent launches.

The current source lives directly in this repository. Clone it, or use GitHub's **Code > Download ZIP**. Start in the folder containing Cargo.toml. No game files, shaders, NVIDIA runtime files, prebuilt executables, saves, or caches are included. Older packages are still available under [Releases](https://github.com/lewic03/TableFlip/releases).

## Requirements

- Windows x64 with a Direct3D 12, Shader Model 6.6 capable setup.
- Rust via rustup (the included toolchain file selects 1.98.1), plus Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK.
- Your own compatible game files, outside this source folder.
- The BCPack table is included as a separately permitted build input. No manual table setup is needed.

## Build

Open PowerShell in the checkout or extracted download folder containing Cargo.toml. The build compiles NVIDIA Image Scaling 1.0.3 from local inputs; those inputs are not tracked in Git. Run the separate setup script before Cargo; it downloads the two hash-checked NIS source files into the local build tree. Use -NisOnly to skip optional Streamline runtime files.

    .\Install-NVIDIA.ps1 -NisOnly
    cargo build --release --locked -p victory
    if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
    .\Install-ShorelineFix.ps1
    .\Play-Prime11-BandaidON.ps1 -SourceDirectory . -Verify

The shoreline lighting fix is part of the normal setup. The installer checks the upstream source hashes and compiles the single pixel shader with Windows SDK DXC. The standard launcher then uses it without a flag. No shader binaries are shipped, and existing saves and caches are not deleted. Some affected pipelines may be built on the first launch. Close the game before updating. Credit: [LARP commit 8474bdc](https://github.com/buzzzed6oh3cypher-star/larp/commit/8474bdc38c87f8dd73f0771b971204f63e5b80c8), based on larpcity/larp PR #1418.

Do not add diagnostic, profiler, or crash-capture features to the build command. Cargo writes the executable under target\release.

## NVIDIA: set the 1 GiB shader heap before first launch

Skip this step on AMD or Intel. The optional NVIDIA runtime installer does not change your driver profile.

1. Finish building and close any running copies of OceanDrive. Open [NVIDIA Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector/releases) as administrator.
2. Select or create an application profile for the `target\release\victory.exe` you just built. If `victory.exe` already belongs to a profile, inspect that profile before editing. Do not change the global profile or target the game executable. NVIDIA can match by executable name, so this may also affect other builds named `victory.exe`.
3. Enable the display of unknown settings if needed. Find `0x001ABC0F`, set it to `0x40000000` (**1024 MiB / 1 GiB**), and click **Apply changes**. Reopen the profile and verify that the value persisted before launching. Do not change unrelated settings if you cannot find this ID.

This is a stability workaround for `DXGI_ERROR_DEVICE_REMOVED (0x887A0005)`, not an FPS tweak or a guarantee against every GPU crash. To undo it, restore the prior value in the same application profile.

## Launch

    .\Play-Prime11-BandaidON.ps1 -SourceDirectory . -GameExe 'D:\path\to\your\game.exe'

Series S is the only gameplay setting the launcher selects. Display, resolution, FPS cap, textures, upscaling, frame generation and Reflex follow the game and your own settings. The launcher does not force worker counts or High process priority. The release build also defaults to quiet when invoked directly. Diagnostic tracing, stall reports, detailed crash collection and Streamline logging require explicit opt-in on direct launch; the standard launcher clears inherited diagnostic flags. The release source keeps Bandaid copy clustering on internally; it is not a launch option. Debug/profiling features, frame capture, timing logs, stall logging and test helpers are not enabled by the release launcher.

### Optional tested improvement: dirty-range buffer uploads (#3900)

[PR #3900](https://github.com/larpcity/larp/pull/3900) uploads only the parts of a buffer that changed, instead of uploading the entire buffer every time. In our earlier Bandaid A/B test, buffer-object upload traffic fell from about 16.1 to 0.85 MB per frame. This is a tested improvement to upload traffic, not a guaranteed FPS gain or a fix for long pipeline stalls. It is **off by default** in 1.1.

No rebuild is needed. Open a fresh PowerShell window in the source folder after building. Replace the example game path with your own:

    $game = 'D:\path\to\your\game.exe'
    $env:VICTORY_BUFOBJ_DIRTY_UPLOAD = '1'
    $env:VICTORY_LOG = 'off'
    $env:RUST_LOG = 'off'
    $env:VICTORY_STALL_S = '0'
    if (Test-Path .\streamline\bin\x64\sl.interposer.dll) {
        $env:VICTORY_STREAMLINE_DIR = (Resolve-Path .\streamline\bin\x64).Path
    }
    Push-Location .\target\release
    try { .\victory.exe run $game --console series-s --execute }
    finally { Pop-Location }

Use the direct launch above: the standard launcher clears inherited test flags, including this one. To switch back, use the standard launcher, or run the direct command with VICTORY_BUFOBJ_DIRTY_UPLOAD set to '0' (or unset) before starting the game. The flag is read at startup; restart to change it.

### Optional NVIDIA runtime

Install the supported NVIDIA runtime separately. The launcher can find it under streamline\bin\x64 or at a path you supply with -StreamlineDirectory. Finding the runtime does not select DLSS or a render scale. The 1 GiB NVIDIA profile step above is a manual driver workaround, not a launch setting.

## Credits

OceanDrive by SpaYco and the upstream VIctory contributors; Bandaid copy clustering by talfour (7d96eac via dsvk/bandaid); dirty-range uploads by molodayamama (LARP #3900, 6c92a28c); painted menu by SophieTheDoe (Larpcity 1a56107 and 151bcaf). See LICENSE and CREDITS.txt.



