<div align="center">

<img src="gui/assets/wl-screenrec-gui.png" alt="WL ScreenRec Logo" width="112" height="112" />

# WL ScreenRec

**Hardware-accelerated Wayland screen recorder with a native Rust GPUI studio interface.**

Zero-copy DMA-BUF screen capture and GPU VAAPI encoding paired with a pure-Rust desktop GUI.

[![CI](https://github.com/rry0ku/wl-screenrec/actions/workflows/rust.yml/badge.svg)](https://github.com/rry0ku/wl-screenrec/actions/workflows/rust.yml)
[![Release Packages](https://github.com/rry0ku/wl-screenrec/actions/workflows/release.yml/badge.svg)](https://github.com/rry0ku/wl-screenrec/actions/workflows/release.yml)
[![GitHub Release](https://img.shields.io/github/v/release/rry0ku/wl-screenrec?include_prereleases&label=release)](https://github.com/rry0ku/wl-screenrec/releases)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

[Screenshots](#screenshots) · [GUI Features](#wl-screenrec-gui) · [Core Engine](#core-engine-wl-screenrec) · [Compositor Support](#system-requirements) · [Installation](#installation) · [Usage](#usage) · [CLI Reference](#cli-reference)

<br />

<img src="screenshots/1.png" alt="WL ScreenRec Record Studio with live Wayland preview, audio routing, and save folder controls" width="100%" />

</div>

---

## WL ScreenRec GUI

`wl-screenrec-gui` is a native desktop frontend built with [GPUI](https://www.gpui.rs/) (`0.3`) in pure Rust. It wraps every flag and signal of the underlying `wl-screenrec` CLI without modifying the core recorder binary.

### Studio Capture & Live Preview
- **Dual-Protocol Live Viewfinder:** Real-time `zwlr-screencopy-unstable-v1` and `ext-image-copy-capture-v1` preview directly inside the app window (8-bit and 10-bit pixel formats, `YInvert`, and region crop or bounding-box preview), with configurable preview refresh rate (`5 / 15 / 30 fps`), `Space` pause for 0% preview CPU, and a Display Topology fallback on compositors without capture protocols.
- **Cross-DE Native Integration:** Uses native compositor decorations on KDE Plasma, Hyprland, Sway, Labwc, Wayfire, niri, and X11, and automatically activates native client-side window controls (draggable header, system-ordered minimize/maximize/close buttons, and 8-way resize handles) on GNOME and COSMIC.
- **In-Canvas Webcam Overlay:** Picture-in-picture V4L2 webcam feed rendered strictly inside the app preview canvas (never spawning a floating desktop window). Drag anywhere to reposition, drag the corner handle to resize, snap to any corner, mirror horizontally, choose `16:9` rounded or `1:1` circular alpha cutout, and let the GUI automatically composite the overlay into the final video via `ffmpeg`.
- **Native Refresh-Rate Capture:** Probes each Wayland display's active mode (`Mode::Current`) and defaults to capturing up to the monitor's full native Hz (60, 120, 144, 165, 240, 360 Hz). Custom `--max-fps` caps remain configurable via presets or direct input and are automatically bounded to the active display's refresh rate.
- **Display, Region & Virtual Camera:** One-click switching across multi-monitor setups, interactive `slurp` region selection (`-g`), cursor toggle (`--no-cursor`), and one-click `v4l2loopback` virtual camera streaming (`--ffmpeg-muxer v4l2`).

### Audio Routing & Per-App Capture
- **4-Mode Audio Switcher:** Clear routing between **Off**, **Desktop**, **Mic**, and **Desktop + Mic** (automatic virtual null-sink mixing via PipeWire/PulseAudio, torn down cleanly on stop).
- **Per-App Audio Filtering:** Multi-select which active playing applications are recorded (via `pw-link` / `pactl` sink-input routing) while your speakers continue playing all applications normally.

### Output, Timers & Daily Workflow
- **Dynamic Save Folder & Smart Naming:** Defaults to your system XDG Videos directory (never hardcoded) with a native desktop folder picker, live free disk space readout, and automatic `wlscreenrec_<timestamp>.<ext>` naming.
- **Instant Replay Buffer:** Rolling in-memory `--history` recording (`10s / 30s / 60s / 120s` or custom seconds) flushed to disk on demand via `SIGUSR1` (`F10` / `Ctrl+S`).
- **Countdown, Auto-Stop & Library:** Optional pre-recording countdown (`0 / 3 / 5s`), custom Auto-Stop timer (`1` to `1440` minutes), desktop notifications (`notify-send`), and a persisted **Recent Recordings** library with Play, Open Folder, Copy Path, and 2-click Delete.
- **Themes, Accent Palette & Scaling:** **OLED Black** (`#000000`), **Dark**, and **Light** themes, 12 accent swatches, a draggable continuous hue spectrum bar, and custom `#RRGGBB` hex input with automatic WCAG AA contrast calibration. Includes UI scaling (`90% / 100% / 110% / 125%`) and Comfortable/Compact density.
- **Full CLI Parity & Diagnostics:** Built-in and custom saved profiles (`~/.config/wl-screenrec-gui/config.toml`), live stderr console, exact generated CLI command preview/copy, and shell completion export (`bash`, `zsh`, `fish`, `elvish`, `powershell`).

### Screenshots

<p align="center">
  <img src="screenshots/3.png" alt="Settings Appearance tab with OLED Black, Dark, and Light themes, draggable accent spectrum, scaling, and timers" width="100%" />
  <br />
  <em>Appearance &amp; Controls: OLED Black / Dark / Light themes, WCAG AA draggable accent spectrum, UI scaling, preview rate, countdown, and custom auto-stop timer.</em>
</p>

| Presets &amp; Profiles | Console &amp; Diagnostics |
| :---: | :---: |
| <img src="screenshots/2.png" alt="Presets and Profiles view with built-in one-tap configurations and saved user profiles" width="100%" /> | <img src="screenshots/4.png" alt="Console and Diagnostics view with generated CLI command, live process logs, and shell completion export" width="100%" /> |
| *One-tap built-in presets (4:4:4 HEVC, Replay 30s, v4l2 Webcam, Low-Power) and custom TOML profiles.* | *Exact generated CLI command preview, live stderr/stdout logs, verbosity controls, and shell completions.* |

---

## Core Engine (`wl-screenrec`)

The `wl-screenrec` backend captures Wayland surfaces over DMA-BUF and performs pixel-format conversion and video encoding directly on the GPU through VAAPI (or optional experimental Vulkan). Raw frames stay in GPU memory instead of copying back to the CPU, keeping CPU load near idle during high-resolution capture.

### Core Capabilities
- **Zero-Copy DMA-BUF Pipeline:** Uses `wlr-screencopy-unstable-v1` or `ext-image-copy-capture-v1` with `linux-dmabuf-v1` and damage-aware copying (`--no-damage` available when constant frame pacing is needed).
- **Hardware & Software Codecs:** Supports `avc` (H.264), `hevc` (H.265), `vp8`, `vp9`, and `av1`, custom `--ffmpeg-encoder` / `--ffmpeg-encoder-options`, `--low-power` (Intel fixed-function), `--dri-device` selection, `--encode-resolution` scaling, and `--encode-pixfmt` (including 4:4:4 `vuyx` and 10-bit `x2rgb10`).
- **Audio & Muxing:** Captures PulseAudio/PipeWire or ALSA/OSS audio (`aac`, `mp3`, `flac`, `opus`), custom bitrates, arbitrary libavformat muxers (`mp4`, `mkv`, `webm`, `v4l2`), and `--ffmpeg-muxer-options`.
- **Signal-Driven Control:** Clean finalization on `SIGINT`, rolling memory replay flush on `SIGUSR1`, and `--generate-completions` for five shells.

### Performance

Benchmark setup:
- 4Kp60 display on an Intel i9-11900H CPU/iGPU
- `vkcube` running on screen (both `wf-recorder` and `wl-screenrec` skip unchanged frames)

| Command | CPU Usage | GPU 3D Delta | GPU Video Delta |
| --- | --- | --- | --- |
| `wf-recorder` | ~500% | +44% | 0% |
| `wf-recorder -c h264_vaapi -d /dev/dri/card0` | ~75% | +88% | +23% |
| `wl-screenrec` | ~2.5% | +91% | +30% |

Both `wf-recorder` runs showed visible stuttering in `vkcube`; `wl-screenrec` recorded without stutter.

---

## System Requirements

### Wayland Compositor Protocols
Your Wayland compositor must expose:
- [`wlr-screencopy-unstable-v1`](https://wayland.app/protocols/wlr-screencopy-unstable-v1) **or** [`ext-image-copy-capture-v1`](https://wayland.app/protocols/ext-image-copy-capture-v1)
- [`linux-dmabuf-v1`](https://wayland.app/protocols/linux-dmabuf-v1)
- [`xdg-output-unstable-v1`](https://wayland.app/protocols/xdg-output-unstable-v1)

<!-- Generated using ./compatible-compositors.nu -->
| Compositor | Minimum Version |
| --- | --- |
| [Cage](https://www.hjdskes.nl/projects/cage/) | `0.2.0` |
| [COSMIC](https://system76.com/cosmic/) | `...` |
| [Hyprland](https://hyprland.org/) | `0.48` |
| [Jay](https://github.com/mahkoh/jay) | `1.11.0` |
| [Labwc](https://labwc.github.io/) | `0.9.0` |
| [Louvre](https://github.com/CuarzoSoftware/Louvre) | `2.14.1` |
| [Mir](https://github.com/canonical/mir) | `2.19` |
| [niri](https://github.com/YaLTeR/niri) | `25.08` |
| [Sway](https://swaywm.org/) | `1.11` |
| [Treeland](https://github.com/linuxdeepin/treeland) | `0.6.1` |
| [Wayfire](https://wayfire.org/) | `0.9.0` |

### GPU & Runtime Dependencies
- **VAAPI Encode Support:** Tested on Intel iGPUs and AMD Radeon GPUs.[^1] (Software encoding via `--no-hw` is available as a fallback.)
- **FFmpeg 6 or newer** (`libavcodec`, `libavformat`, `libavutil`, `libavfilter`, `libavdevice`, `libswscale`).
- **GUI Runtime Essentials (auto-installed by all distro packages):** `slurp` (region selection), `ffmpeg` / `ffprobe` (webcam overlay & compositing), `pactl` (audio routing), `notify-send` (desktop notifications), and `xdg-open` (play/open recordings). Optional extras: `pw-link` (PipeWire native per-app audio linking) and `v4l2loopback` (virtual camera streaming).

[^1]: Mesa VAAPI (used by Radeon GPUs) does not support rotated/transformed outputs, so hardware capture will not work on displays with a Wayland transform applied.

---

## Installation

### Prebuilt Release Packages (Recommended)

Every tagged release (`v0.1.0` and onward) builds and publishes installable packages (bundling both `wl-screenrec-gui` and the `wl-screenrec` CLI backend, plus the `.desktop` entry, transparent HD PNG icons, shell completions, and `SHA256SUMS.txt`) via GitHub Actions on the [Releases page](https://github.com/rry0ku/wl-screenrec/releases). All native packages automatically pull `slurp`, `ffmpeg`/`ffprobe`, `pactl`, `notify-send`, `xdg-open`, and required Wayland/Vulkan libraries:

| Distro | Package Format | Install Command |
| --- | --- | --- |
| **Arch Linux** (CachyOS, EndeavourOS, Manjaro) | `.pkg.tar.zst` | `sudo pacman -U wl-screenrec-studio-*.pkg.tar.zst` |
| **Debian Trixie (13+)** | `.deb` | `sudo apt install ./wl-screenrec_*_debian-trixie.deb` |
| **Ubuntu 24.04 LTS+** (Pop!_OS, Mint) | `.deb` | `sudo apt install ./wl-screenrec_*_ubuntu-24.04.deb` |
| **Fedora** | `.rpm` | `sudo dnf install ./wl-screenrec-*.fedora.rpm` |
| **openSUSE Tumbleweed** | `.rpm` | `sudo zypper install ./wl-screenrec-*.opensuse-tumbleweed.rpm` |
| **Any Other Linux Distro** | `.tar.gz` | Extract and run `sudo ./install.sh` (or `./install.sh --user`) |

> **Fedora multimedia codecs:** For hardware H.264/HEVC encoding, enable [RPM Fusion](https://rpmfusion.org/Howto/Multimedia) and install full FFmpeg/VAAPI drivers.
> **Debian/Ubuntu VAAPI drivers:** Install `intel-media-va-driver` (or `intel-media-va-driver-non-free` for AVC) and `mesa-vulkan-drivers`.

### Build from Source

Requires Rust `1.85+` (Edition 2024) and FFmpeg `6+`.

#### 1. Install build dependencies for your distro

<details>
<summary><strong>Arch Linux</strong></summary>

```bash
sudo pacman -S --needed \
  ffmpeg libdrm clang pkgconf vulkan-headers \
  libxkbcommon libxkbcommon-x11 libxcb wayland fontconfig
```

You can also build a local Arch package directly using the included [`packaging/arch/PKGBUILD`](packaging/arch/PKGBUILD):

```bash
cd packaging/arch && makepkg -si
```

</details>

<details>
<summary><strong>Debian (Trixie+) & Ubuntu (24.04+)</strong></summary>

```bash
sudo apt install \
  build-essential clang libclang-dev pkg-config \
  libavutil-dev libavformat-dev libavcodec-dev libavfilter-dev libavdevice-dev libswscale-dev \
  libdrm-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-xkb-dev \
  libwayland-dev libfontconfig1-dev libvulkan-dev
```

</details>

<details>
<summary><strong>Fedora</strong></summary>

```bash
sudo dnf install \
  gcc gcc-c++ clang clang-devel pkgconf-pkg-config \
  ffmpeg-free-devel libdrm-devel libxkbcommon-devel libxkbcommon-x11-devel \
  libxcb-devel wayland-devel fontconfig-devel vulkan-headers vulkan-loader-devel
```

</details>

<details>
<summary><strong>openSUSE Tumbleweed</strong></summary>

```bash
sudo zypper install \
  gcc gcc-c++ clang clang-devel pkg-config \
  'pkgconfig(libavcodec)' 'pkgconfig(libavformat)' 'pkgconfig(libavutil)' \
  'pkgconfig(libavfilter)' 'pkgconfig(libavdevice)' 'pkgconfig(libswscale)' \
  libdrm-devel libxkbcommon-devel libxkbcommon-x11-devel \
  libxcb-devel wayland-devel fontconfig-devel vulkan-headers vulkan-devel
```

</details>

<details>
<summary><strong>FreeBSD (CLI only)</strong></summary>

```bash
pkg install wl-screenrec
```

</details>

#### 2. Compile & install

```bash
git clone https://github.com/rry0ku/wl-screenrec.git
cd wl-screenrec

# Build both the CLI backend and the GPUI studio GUI
cargo build --release --locked --workspace

# Run the GUI directly
./target/release/wl-screenrec-gui
```

To install system-wide from a source build:

```bash
sudo install -Dm755 target/release/wl-screenrec /usr/bin/wl-screenrec
sudo install -Dm755 target/release/wl-screenrec-gui /usr/bin/wl-screenrec-gui
sudo install -Dm644 gui/assets/wl-screenrec-gui.desktop /usr/share/applications/wl-screenrec-gui.desktop
sudo cp -r gui/assets/hicolor/* /usr/share/icons/hicolor/
```

CLI-only install from crates.io:

```bash
cargo install wl-screenrec
```

---

## Usage

### Launching the GUI

Start `wl-screenrec-gui` from your app launcher (**WL ScreenRec**) or terminal. On local runs, the binary automatically installs its transparent HD PNG icon and desktop entry into `$XDG_DATA_HOME`.

#### GUI Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `F9` or `Ctrl+R` | Start or Stop Recording |
| `F10` or `Ctrl+S` | Save Replay Buffer (`SIGUSR1`) |
| `Space` | Pause or Resume Live Screen Preview |
| `Ctrl+K` | Toggle In-Canvas Webcam Overlay |
| `Ctrl+M` | Cycle Audio Capture Mode (Off / Desktop / Mic / Desktop + Mic) |
| `Ctrl+T` | Cycle Theme (OLED Black / Dark / Light) |
| `1` - `4` | Switch Views (Record / Presets / Settings / Console) |
| `?` | Toggle Keyboard Shortcuts Sheet |
| `Tab` / `Esc` | Next Input Field / Cancel or Dismiss |

### CLI Examples

Capture a display:

```bash
wl-screenrec         # works automatically with a single output
wl-screenrec -o DP-1 # specify output on multi-monitor setups
```

Capture a region:

```bash
wl-screenrec -g "$(slurp)"    # interactive selection via slurp
wl-screenrec -g "0,0 1280x720"
```

Capture 4:4:4 chroma without subsampling (check `vainfo -a` for formats supported by your GPU):

```bash
wl-screenrec --codec hevc --encode-pixfmt vuyx    # 8-bit 4:4:4
wl-screenrec --codec hevc --encode-pixfmt x2rgb10 # 10-bit 4:4:4
```

Capture with audio (list sources via `pactl list short sources`):

```bash
wl-screenrec --audio
wl-screenrec --audio --audio-device alsa_output.pci-0000_00_1f.3.hdmi-stereo.monitor
```

Instant replay buffer in RAM:

```bash
wl-screenrec --history 30 & # buffer the last 30 seconds in memory
killall -USR1 wl-screenrec  # flush buffer to disk and continue recording
```

Stream screen to a `v4l2loopback` virtual camera:

```bash
sudo modprobe v4l2loopback
v4l2-ctl --list-devices
wl-screenrec --ffmpeg-muxer v4l2 -f /dev/video6
```

---

## CLI Reference

<details>
<summary><strong>All <code>wl-screenrec</code> CLI options</strong></summary>

```text
High performance screen/audio recorder for wlroots

Usage: wl-screenrec [OPTIONS]

Options:
      --no-hw
          don't use the GPU encoder, download the frames onto the CPU and use a software encoder. Ignored if `encoder` is supplied
      --no-cursor
          don't capture the cursor
  -f, --filename <FILENAME>
          filename to write to. container type is detected from extension [default: screenrecord.mp4]
  -g, --geometry <GEOMETRY>
          geometry to capture, format x,y WxH. Compatible with the output of `slurp`. Mutually exclusive with --output
  -o, --output <OUTPUT>
          Which output (display) to record. Mutually exclusive with --geometry. Defaults to your only display if you only have one [default: ]
  -m, --max-fps <MAX_FPS>
          limit maximum framerate into the encoder. Note that by default, wl-screenrec only copies frames when the contents have changed, so it can drop below this
  -v, --verbose...
          add very loud logging. can be specified multiple times
      --dri-device <DRI_DEVICE>
          which dri device to use for vaapi. by default, this is obtained from the linux-dmabuf-v1 protocol when using wlr-screencopy, and from ext-image-copy-capture-session if using ext-image-copy-capture, if present. if not present, /dev/dri/renderD128 is guessed
      --low-power <LOW_POWER>
          [default: auto] [possible values: auto, on, off]
      --codec <CODEC>
          which video codec to use. Ignored if `--ffmpeg-encoder` is supplied [default: auto] [possible values: auto, avc, hevc, vp8, vp9, av1]
      --ffmpeg-muxer <FFMPEG_MUXER>
          Which ffmpeg muxer to use. Guessed from output filename by default
      --ffmpeg-muxer-options <FFMPEG_MUXER_OPTIONS>
          Options to pass to the muxer. Format looks like key=val,key2=val2
      --ffmpeg-encoder <FFMPEG_ENCODER>
          Use this to force a particular ffmpeg encoder. Generally, this is not necessary and the combo of --codec and --hw can get you to where you need to be
      --ffmpeg-encoder-options <FFMPEG_ENCODER_OPTIONS>
          Options to pass to the encoder. Format looks like key=val,key2=val2
      --audio-codec <AUDIO_CODEC>
          Which audio codec to use. Ignored if `--ffmpeg-audio-encoder` is supplied [default: auto] [possible values: auto, aac, mp3, flac, opus]
      --audio-bitrate <AUDIO_BITRATE>
          audio bitrate to encode at. Unit is bytes per second, 16 kB is 128 kbps
      --ffmpeg-audio-encoder <FFMPEG_AUDIO_ENCODER>
          Use this to force a particular audio ffmpeg encoder. By default, this is guessed from the muxer (which is guess by the file extension if --ffmpeg-muxer isn't passed)
      --encode-pixfmt <ENCODE_PIXFMT>
          which pixel format to encode with. not all codecs will support all pixel formats. This should be a ffmpeg pixel format string, like nv12 or x2rgb10. If the encoder supports vaapi memory, it will use this pixel format type but in vaapi memory
      --encode-resolution <ENCODE_RESOLUTION>
          what resolution to encode at. example: 1920x1080. Default is the resolution of the captured region. If your goal is reducing filesize, it's suggested to try --bitrate/-b first
  -b, --bitrate <BITRATE>
          bitrate to encode at. Unit is bytes per second, so 5 MB is 40 Mbps [default: "5 MB"]
      --history <HISTORY>
          run in a mode where the screen is recorded, but nothing is written to the output file until SIGUSR1 is sent to the process. Then, it writes the most recent N seconds to a file and continues recording
      --audio
          record audio with the stream. Defaults to the default audio capture device
      --audio-device <AUDIO_DEVICE>
          which audio device to record from. list devices with `pactl list short sources` [default: default]
      --audio-backend <AUDIO_BACKEND>
          which ffmpeg audio capture backend (see https://ffmpeg.org/ffmpeg-devices.html) to use. you almost certainly want to specify --audio-device if you use this, as the values depend on the backend used [default: pulse]
      --no-damage
          copy every frame, not just unique frames. This can be helpful to get a non-variable framerate video, but is generally discouraged as it uses much more resources. Useful for testing
      --gop-size <GOP_SIZE>
          GOP (group of pictures) size
      --generate-completions <COMPLETIONS_GENERATOR>
          print completions for the specified shell to stdout [possible values: bash, elvish, fish, powershell, zsh]
      --capture-backend <CAPTURE_BACKEND>
          which capture backend to use [default: auto] [possible values: auto, wlr-screencopy, ext-image-copy-capture]
      --experimental-vulkan
          use experimental Vulkan encoding (requires building with --features experimental-vulkan)
  -h, --help
          Print help
  -V, --version
          Print version
```

</details>

---

## Known Limitations

- Capturing a single region spanning multiple displays simultaneously is not supported by the core recorder due to independent monitor buffers and refresh rates.

## License & Credits

Licensed under the [Apache License 2.0](LICENSE).

- **WL ScreenRec GUI, Packaging & Fork Maintainer:** [rry0ku](https://github.com/rry0ku/wl-screenrec)
- **Original `wl-screenrec` CLI Backend:** [russelltg/wl-screenrec](https://github.com/russelltg/wl-screenrec)
