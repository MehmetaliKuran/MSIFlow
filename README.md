# MSIFlow

Fan control tool for Linux distributions on MSI laptops.

> **Disclaimer:** This is an unofficial, community-developed open-source tool and is not affiliated with MSI.

## Features

- **Real-time Telemetry (Read-only):**
  - CPU temperature, clock speed (`GHz`), power draw (`W`), and load (`%`)
  - GPU temperature, clock speed (`MHz`), power draw (`W`), and VRAM usage (`GB`)
  - CPU & GPU fan speeds (`RPM`) with mini temperature history charts
- **Hardware Controls (Verified Models Only):**
  - Interactive draggable CPU/GPU fan curve editor with presets (*Quiet, Balanced, Performance, Gaming*)
  - Cooler Boost toggle
  - Battery charge limit (`60%`, `80%`, `100%`)
- **Cross-Hardware Support:**
  - Supports **Intel** & **AMD** CPUs via `/sys` and `intel-rapl`
  - Supports **NVIDIA** (`nvidia-smi`) and **AMD Radeon** (`amdgpu` sysfs) GPUs
- **Zero-Config Persistence:**
  - `.deb` / `.rpm` packages automatically configure `ec_sys` and `udev` rules for `intel-rapl` power reading on install.
- **Built-in Hardware Reporting:**
  - One-click diagnostic report generator inside Settings that pre-fills a GitHub Issue.

## Supported & Verified Models

Hardware-writing controls (fan curve, Cooler Boost, battery limit) are strictly locked to verified models to prevent system instability:

- `Stealth 15M A11UEK` (BIOS: `E1563IMS.11E`)

Other MSI models run safely in **read-only mode**.

> **Note on AMD GPUs:** Read-only `amdgpu` sysfs support is implemented but has not yet been tested on real AMD hardware. If you test MSIFlow on an AMD-based MSI laptop, please use the **Report on GitHub** button in Settings to share your sensor output.

## Installation

Download the latest `.deb`, `.rpm`, or `AppImage` from the [Releases](https://github.com/MehmetaliKuran/MSIFlow/releases) page.

- **Debian / Ubuntu:** `sudo dpkg -i msiflow_*.deb`
- **Fedora / openSUSE:** `sudo rpm -i msiflow-*.rpm`
- **AppImage:** Make it executable and run it. Use the first-run **Auto Setup** button inside the guide to enable persistent `ec_sys` and RAPL permissions.

## Building from Source

```bash
git clone https://github.com/MehmetaliKuran/MSIFlow.git
cd MSIFlow
cargo tauri build
```

## Contributing & Hardware Support

To request support for your MSI model or report missing sensors, open **Settings → Report on GitHub** inside the app.
