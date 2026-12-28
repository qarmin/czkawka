
![krokiet_logo](https://github.com/user-attachments/assets/f5e4b290-d001-4cf4-9f52-dab65a30e441)

Krokiet is a new Czkawka frontend written in Rust on [zelazo](https://github.com/qarmin/zelazo).

![Krokiet](https://github.com/user-attachments/assets/720e98c3-598a-41aa-a04b-0c0c1d8a28e6)

It aims to provide a more consistent experience across all platforms (Linux, Windows, macOS).

## How to install?
Prebuilt binaries are available for Windows 10/11, Mac and Linux with glibc 2.17 or newer (x86_64 and arm64) - almost every Linux distribution released after 2014 is supported.

You can download them from https://github.com/qarmin/czkawka/releases/, which contains recommendations, which variant to use depending on your needs.

## Requirements

Prebuilt binaries have no mandatory runtime dependencies.

The similar videos tool requires **ffmpeg** at runtime.

### Linux (Ubuntu / Debian)

```shell
# Runtime: similar videos
sudo apt install ffmpeg
```

### macOS

```shell
brew install ffmpeg
```

On macOS Krokiet is also available as `mac_krokiet_arm64.dmg` - open it and drag `Krokiet.app` to `Applications`. The app is not signed with an Apple Developer certificate, so the first start must be allowed in System Settings -> Privacy & Security -> "Open Anyway". The app finds `ffmpeg` installed by Homebrew in `/opt/homebrew/bin` or `/usr/local/bin`. To scan protected locations (e.g. the Photos library), add `Krokiet.app` in System Settings -> Privacy & Security -> Full Disk Access. Pre-built macOS builds are Apple Silicon only - on Intel Macs use `brew install czkawka` or `cargo install krokiet --locked`.

### Windows

- ffmpeg: `choco install ffmpeg` or download from [ffmpeg.org](https://ffmpeg.org/download.html#build-windows) and place `ffmpeg.exe` in your `PATH`.

## Compilation

Another option is to compile it yourself.

The easiest way is to compile newest Krokiet, is to run
```
cargo install krokiet --locked
```

which will install, the latest and optimized version of Krokiet.

Compilation with `cargo build --release` should produce a working binary, that without any additional dependencies should run on user os.

If you have installed new `cargo`, you can easily compile and install it via `cargo install krokiet`

## Renderers

The window is drawn on the GPU with wgpu (Vulkan, Metal, DirectX 12) or with glow (OpenGL, Linux), and with a CPU renderer as the last resort. Both GPU renderers are compiled into the default build and the first one that works is used (wgpu, then glow, then the CPU).

To force one, set `ZELAZO_RENDERER`:

```
ZELAZO_RENDERER=wgpu ./krokiet
ZELAZO_RENDERER=glow ./krokiet
ZELAZO_RENDERER=cpu ./krokiet
```

The releases also have builds with one renderer only (`krokiet_wgpu`, `krokiet_glow`), which are smaller, and can be compiled with:

```
cargo build --release --no-default-features --features wgpu
cargo build --release --no-default-features --features glow
```

The start-up log (terminal and the log file) says which renderer and which GPU are used.
