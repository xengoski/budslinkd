# budslinkd

Native Bluetooth earbud controls and battery indicators for GNOME Quick Settings, written in Rust.

`~4.3 MB RSS` · `0% idle CPU` · `GNOME 46–51` · `GPL-3.0-or-later`

---

## Install

```bash
# Full suite: expanded daemon + settings UI + GNOME Shell extension
curl -fsSL https://raw.githubusercontent.com/xengoski/budslinkd/main/install.sh | bash

# Ultralight daemon + GNOME Shell extension (~4.1 MB RSS, Quick Settings only)
curl -fsSL https://raw.githubusercontent.com/xengoski/budslinkd/main/install.sh | bash -s -- --ultralight
```

Build from source:

```bash
git clone https://github.com/xengoski/budslinkd.git
cd budslinkd
make install
~/.local/bin/budslinkd --daemon &
```

Requires `cargo`, `gnome-extensions`, and `gjs` + `libadwaita` + `gtk4` (for `budslinkd-prefs`). Log out and back in once under Wayland after installing the GNOME Shell extension.

---

## Packages

| Directory | Memory (Live) | Binary | Contents |
| :--- | :--- | :--- | :--- |
| `expanded/` | **4.3 MB RSS** / **2.0 MB PSS** | `1.6 MB` | Rust daemon + on-demand GTK4/Libadwaita settings UI (`budslinkd-prefs`, `0 MB` closed) + `budslinkd ctl` CLI |
| `ultralight/` | **4.1 MB RSS** / **1.9 MB PSS** | `1.5 MB` | Quick Settings L/R/Case battery rings, Noise Control, and PipeWire A2DP/HFP profile toggle |
| `extension/` | GNOME Shell process | `713 KB` | Self-contained GNOME Quick Settings extension (`Bluetooth-Battery-Meter@maniacx.github.com`) with Blur My Shell styling, transparent RGBA icons, and `EASE_OUT_EXPO` transitions |

---

## Capabilities

- **Quick Settings Integration (`extension/`):** Per-earbud Left/Right/Case battery rings, Active Noise Cancellation (Off / Transparency / ANC + Low / Mid / High / Adaptive levels), PipeWire High-Fidelity vs. Headset Mic toggle, transparent device icons, Blur My Shell dark/light/transparent glass surfaces.
- **Sound (`budslinkd-prefs`):** PipeWire Bluetooth codec switching (LDAC, AAC, SBC-XQ, SBC, mSBC), hardware Equalizer presets, 3-band Custom EQ (`-6` to `+6 dB`), Ultra Bass (`Level 1–5`), Spatial Audio.
- **Device:** Low Latency mode, In-Ear Detection, Ear Tip Fit Test, Find My Earbuds (Ring Left / Right).
- **Multipoint Connections:** Toggle Multipoint and connect or disconnect paired laptops and phones from your earbuds' onboard device list.
- **Controls:** Remap Double Tap, Triple Tap, Tap & Hold, Double Tap & Hold, Case Dial, and Noise Control Cycle modes (`Off` / `Transparency` / `ANC`).

---

## Supported Hardware

| Vendor | Devices | Features |
| :--- | :--- | :--- |
| **Nothing / CMF** | CMF Buds 2, CMF Buds 2 Plus, CMF Buds 2a, CMF Buds Pro 2, CMF Buds, CMF Buds Neo, CMF Headphone Pro, Nothing Ear, Ear (1/2/3/3a/a/open/Stick), Neckband Pro, Headphone (1/a) | L/R/Case Battery, ANC + Levels, EQ Presets, Custom 3-Band EQ, Ultra Bass, Spatial Audio, Low Latency, In-Ear Detection, Ear Tip Fit Test, Multipoint Connections, Controls, Find My Earbuds |
| **Apple / Beats** | AirPods (1–4), AirPods Pro (1–3), AirPods Max, Beats Fit Pro, Studio Buds, Powerbeats | L/R/Case Battery, Noise Control, Conversation Awareness, Ear Detection |
| **Google Fast Pair** | Fast Pair compatible earbuds & headphones | Left / Right / Case Battery, Find My Device |
| **Anker Soundcore** | Soundcore earbuds & headphones | Battery, Noise Control, EQ, Gaming Mode |
| **Samsung Galaxy Buds** | Galaxy Buds / Buds+ / Live / Pro / Buds2 / Buds2 Pro / FE | L/R/Case Battery, Noise Control, EQ, Touch Lock |
| **HID / GATT / UPower** | Keyboards, mice, controllers, BlueZ Battery Service | Inline Quick Settings & circular battery indicators |

---

## CLI (`budslinkd ctl`)

```bash
budslinkd ctl status          # JSON state: battery, ANC, EQ, multipoint, controls, codecs
budslinkd ctl codec LDAC      # Switch active PipeWire profile (LDAC / AAC / SBC-XQ / SBC / Headset (mSBC))
budslinkd ctl eq-preset 6     # Set EQ preset index
budslinkd ctl bass-enable 1   # Toggle Ultra Bass
budslinkd ctl spatial 1       # Toggle Spatial Audio
budslinkd ctl low-latency 1   # Toggle Low Latency
budslinkd ctl dual-conn 1     # Toggle Multipoint
```

---

## License & Credits

GNU General Public License v3.0 or later ([LICENSE](LICENSE)).

GNOME Shell extension base and vendor Bluetooth protocols derive from [Bluetooth Battery Meter](https://github.com/maniacx/Bluetooth-Battery-Meter) and [BudsLink](https://github.com/maniacx/BudsLink) by `maniacx`.
