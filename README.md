# budslinkd — Native Wireless Audio & Earbud Control for Linux (GNOME)

**The native Android Pixel Buds, Apple AirPods, and macOS Control Center Bluetooth experience—built directly into GNOME Quick Settings.**

Stop settling for generic Bluetooth battery percentages and terminal workarounds on Linux. `budslinkd` brings real-time **Left / Right / Charging Case battery rings**, **Active Noise Cancellation (ANC) & Transparency controls**, **Custom 3-Band EQ & Ultra Bass**, **Live PipeWire Audio Codec Switching (LDAC / aptX / AAC / SBC-XQ)**, **Multipoint Device Switching**, **Ear Tip Fit Tests**, **Find My Buds**, and **Tap/Hold Gesture Remapping** straight into your GNOME Shell Quick Settings menu—styled for frosted-glass desktop themes (**Blur My Shell**) with zero top-bar clutter and fluid macOS-inspired spring transitions.

All backed by an ultra-lean **~4.3 MB RAM pure-Rust daemon** (`0.58 MB` private dirty memory, `0%` idle CPU) and an on-demand GTK4 / Libadwaita Settings app that consumes **0 MB when closed**.

---

## Why budslinkd?

| Experience | Stock Linux / BlueZ | `budslinkd` on GNOME |
| :--- | :--- | :--- |
| **Quick Settings Menu** | Plain name & connect toggle | Native frosted-glass card with Left / Right / Case circular rings & device artwork |
| **Noise Control** | Not available | Instant **Off / Transparency / ANC** + depth levels (**Low / Mid / High / Adaptive**) |
| **Audio Codecs (PipeWire)** | Buried in `pavucontrol` or CLI | One-click **High Fidelity (AAC / LDAC / aptX / SBC-XQ)** vs **Headset Mic (mSBC)** toggle |
| **Equalizer & Bass** | None | Hardware **EQ Presets**, **Custom 3-Band EQ (-6 to +6 dB)** & real-time **Ultra Bass** |
| **Earbud Setup & Calibration** | Mobile app required | **Ear Tip Fit Test**, **Ring Left/Right Buds**, **Tap & Hold Gesture Remapping** |
| **Multipoint Bluetooth** | Manual reconnect dance | Built-in **Dual Connection** manager to switch or drop paired laptops & phones |
| **Memory & Battery Impact** | — | **~4.3 MB RSS** (`~2.0 MB PSS`) Rust daemon · **0% idle CPU** · **0 MB UI when closed** |

---

## One Repository, Two Tiers

Choose the exact footprint your setup needs from a single monorepo:

| Tier | Memory Footprint (Live Measured) | Binary Size | Capabilities |
| :--- | :--- | :--- | :--- |
| **`expanded/` (Default)** | **~4.3 MB RSS** / **~2.0 MB PSS** (`0.58 MB` private) | **1.6 MB** + on-demand Libadwaita UI | Full Android/macOS experience: ANC, PipeWire codecs, EQ presets + 3-band Custom EQ, Ultra Bass, Spatial Audio, Game Mode, Fit Test, Multipoint manager, Gesture remapping, Ring My Buds, CLI (`budslinkd ctl`) |
| **`ultralight/`** | **~4.1 MB RSS** / **~1.9 MB PSS** | **1.5 MB** static Rust | Pure Quick Settings daemon: L/R/Case battery rings, ANC/Transparency modes, PipeWire A2DP/HFP profile toggle |
| **`extension/`** | Runs inside GNOME Shell (`46–51`) | **~713 KB** packed bundle | Self-contained GNOME Shell Quick Settings extension with Blur My Shell frosted glass integration, transparent device art icons, macOS-style spring easing, and clean tray defaults |

---

## Quick Install (60 Seconds)

### Option 1: One-Line Installer (Prebuilt x86_64 + GNOME Extension)

Install the full **`expanded`** suite (Rust daemon + Libadwaita Settings UI + GNOME Shell Extension):

```bash
curl -fsSL https://raw.githubusercontent.com/xengoski/budslinkd/main/install.sh | bash
```

Or install only the ultra-minimal **`ultralight`** daemon + GNOME Shell Extension:

```bash
curl -fsSL https://raw.githubusercontent.com/xengoski/budslinkd/main/install.sh | bash -s -- --ultralight
```

### Option 2: Build from Source (`cargo` + `make`)

**Requirements:** Rust toolchain (`cargo`), `glib-compile-schemas` / `gnome-extensions`, and `gjs` + `libadwaita` + `gtk4` (for `budslinkd-prefs`).

```bash
git clone https://github.com/xengoski/budslinkd.git
cd budslinkd

# Install full expanded daemon + Libadwaita Settings UI + GNOME Shell extension
make install

# Or install only ultralight daemon + extension
make install-ultralight install-extension
```

Start the background daemon immediately (and optionally autostart it):

```bash
~/.local/bin/budslinkd --daemon &
```

> If you installed the GNOME Shell extension for the first time on Wayland, log out and log back in once so GNOME Shell loads the new extension modules.

---

## Features Inside GNOME Quick Settings & Settings App

### 1. Native GNOME Quick Settings Integration (`extension/`)
- **Blur My Shell Glass Aesthetics:** Automatically inherits Blur My Shell dark, light, and transparent surfaces with translucent frosted borders and depth pills.
- **Clean Transparent Device Artwork:** Transparent RGBA cutouts for earbuds, headphones, and charging cases—no opaque boxes on dark or glass panels.
- **macOS-Inspired Micro-Interactions:** Hardware-composited `EASE_OUT_EXPO` & `EASE_OUT_BACK` drawer expansions, mode toggles, and pill animations at 0% idle cost.
- **Zero Panel Clutter:** Defaults to clean system-tray/Quick Settings placement with inline percentage & circular ring indicators right where your Bluetooth menu already lives.

### 2. Full Hardware Companion Suite (`expanded/` + `budslinkd-prefs`)
Click the gear icon in GNOME Quick Settings (or launch **BudsLink Settings** from your app grid) to open the on-demand GTK4 / Libadwaita control center:
- **Live Artwork & Telemetry Header:** Displays earbud/case visuals, individual Left / Right / Case percentages + charging bolts, MAC address, firmware version, and serial number.
- **PipeWire Codec Switcher:** Switch seamlessly between **LDAC**, **AAC**, **SBC-XQ**, **SBC**, and **Headset (mSBC)** without touching PulseAudio/WirePlumber commands.
- **Sound Signature & Custom 3-Band Equalizer:** Switch presets (**Dirac Opteo**, **Rock**, **Electronic**, **Pop**, **Enhance Vocals**, **Classical**, **Custom**, or **Balanced / Voice / Treble / Bass**) and sculpt **Bass / Mid / Treble (`-6 dB` to `+6 dB`)** live on-device.
- **Ultra Bass, Spatial Audio & Game Mode:** Toggle hardware bass boost (`Level 1–5`), Spatial Audio depth, In-Ear Detection, and Low-Latency Game Mode.
- **Acoustic Ear Tip Fit Test:** Run an in-ear seal test with real-time per-earbud feedback (`Good Fit` / `Adjust Position`).
- **Find My Buds:** Independently ring Left or Right earbuds (automatically stops playback when closed).
- **Multipoint Connection Management:** Toggle Dual Connection and connect/disconnect paired laptops or phones directly from your earbuds' onboard paired device table.
- **Gesture & Button Customizer:** Remap Double Tap, Triple Tap, Tap & Hold, Double Tap & Hold, Case Dial, and Noise Control Cycle combinations (`Off` / `Transparency` / `Noise Cancellation`).

### 3. Scriptable CLI & D-Bus Control

Automate your earbuds from scripts, keybindings, or Waybar/Polybar via `budslinkd ctl`:

```bash
budslinkd ctl status                  # Print live JSON telemetry (battery, ANC, EQ, multipoint, gestures, codecs)
budslinkd ctl codec LDAC              # Switch PipeWire A2DP codec cleanly
budslinkd ctl eq-preset 6             # Switch EQ preset index (e.g. Custom)
budslinkd ctl bass-enable 1           # Enable Ultra Bass
budslinkd ctl bass-level 4            # Set Ultra Bass level (1..5)
budslinkd ctl spatial 1               # Toggle Spatial Audio
budslinkd ctl low-latency 1           # Toggle Game Mode / Low Latency
budslinkd ctl dual-conn 1             # Toggle Dual Connection
budslinkd ctl ring-left 1             # Ring left earbud
```

---

## Supported Hardware

| Ecosystem / Protocol | Supported Devices | Available Controls & Telemetry |
| :--- | :--- | :--- |
| **Nothing & CMF Audio** *(expanded + ultralight)* | **CMF Buds 2**, **CMF Buds 2 Plus**, **CMF Buds 2a**, **CMF Buds Pro 2**, **CMF Buds**, **CMF Buds Neo**, **CMF Headphone Pro**, **Nothing Ear**, **Nothing Ear (1/2/3/3a/a/open/Stick)**, **Neckband Pro**, **Nothing Headphone (1/a)** | L/R/Case Battery, ANC Off/Transparency/ANC + Levels (Low/Mid/High/Adaptive), EQ Presets, Custom 3-Band EQ, Ultra Bass, Spatial Audio, Game Mode, In-Ear Detection, Ear Tip Fit Test, Multipoint Device List, Tap/Hold/Dial Gestures, Ring L/R |
| **Apple AirPods & Beats** *(expanded + ultralight)* | **AirPods (1–4)**, **AirPods Pro (1–3)**, **AirPods Max**, **Beats Fit Pro / Studio Buds / Powerbeats** | L/R/Case Battery, Noise Control modes, Conversational Awareness, Spatial / Ear Detection |
| **Google Fast Pair (GFPS)** *(expanded + ultralight)* | Any **Google Fast Pair** compatible earbuds & headphones | Left / Right / Case battery notifications + Find My Device ringing |
| **Anker Soundcore** *(expanded)* | Supported Soundcore earbuds & over-ear headphones | Battery levels, ANC / Ambient / Normal modes, EQ & Gaming Mode |
| **Samsung Galaxy Buds** *(expanded)* | Galaxy Buds series (Buds / Buds+ / Live / Pro / Buds2 / Buds2 Pro / FE) | L/R/Case battery, ANC / Ambient Sound, EQ, Touchpad lock |
| **Standard HID / GATT / UPower** *(extension)* | Logitech, ZMK split keyboards, mice, controllers, standard BlueZ battery | Inline Quick Settings & circular battery indicators |

---

## Architecture

```text
┌─────────────────────────────────────────────────────────────────────────┐
│  GNOME Shell (Quick Settings + Blur My Shell + macOS Spring Animations) │
│   └── Bluetooth-Battery-Meter@maniacx.github.com (extension/)           │
└───────────────────────────────▲─────────────────────────────────────────┘
                                │ Session D-Bus (io.github.maniacx.BudsLink)
┌───────────────────────────────▼─────────────────────────────────────────┐
│  budslinkd (~4.3 MB RSS pure Rust async daemon)                         │
│   ├── BlueZ D-Bus Profile1 RFCOMM & L2CAP sockets (zero polling)        │
│   ├── Device Backends: Nothing/CMF · AirPods · Soundcore · Galaxy · GFPS│
│   └── WirePlumber / pactl live PipeWire codec switcher                  │
└───────────────────────────────▲─────────────────────────────────────────┘
                                │ On-Demand (0 MB when closed)
┌───────────────────────────────▼─────────────────────────────────────────┐
│  budslinkd-prefs (GTK4 / Libadwaita Settings UI + budslinkd ctl)        │
└─────────────────────────────────────────────────────────────────────────┘
```

- **Zero Idle CPU:** Event-driven `tokio` current-thread runtime woken solely by kernel RFCOMM socket reads and D-Bus signals—no background polling loops.
- **No Flatpak / Electron Bloat:** Single native binary replaces multi-hundred-megabyte GJS/Electron companion daemons while exposing 100% compatible `io.github.maniacx.BudsLink` D-Bus interfaces plus extended configuration endpoints.

---

## Troubleshooting

- **Bluetooth battery not showing for standard devices?** Ensure BlueZ experimental features are enabled in `/etc/bluetooth/main.conf` (`Experimental = true`) and restart `bluetooth.service`.
- **GNOME Shell extension not visible after install?** Run `gnome-extensions enable Bluetooth-Battery-Meter@maniacx.github.com` and log out / log back in once under Wayland so Mutter/GJS picks up the newly installed JS files.
- **Custom EQ / Gestures missing for your Nothing model?** Check `budslinkd ctl status` to inspect your detected device JSON and model capability flags.

---

## Credits & License

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE).

Protocol reverse-engineering specs and the GNOME Shell extension foundation in `extension/` build upon the open-source **Bluetooth Battery Meter** and **BudsLink** projects by `maniacx`, re-engineered with a minimal Rust runtime (`ultralight/` & `expanded/`), Blur My Shell glass styling, transparent icon assets, and an on-demand Libadwaita Settings suite.
