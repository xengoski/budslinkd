# budslinkd

native android-style bluetooth earbud telemetry and controls inside gnome quick settings.

pair your earbuds and get per-ear & case battery rings, active noise cancellation, audio codecs, equalizer presets, and blur my shell glass integration directly in the gnome bluetooth menu.

## projects

- **`ultralight/`** — minimal core daemon (~4 mb rss, 0% idle cpu) for per-ear/case battery, anc, and pipewire codec switching (`nothing/cmf`, `google fast pair`, `apple airpods/beats`).
- **`expanded/`** — full vendor suite (`nothing/cmf`, `soundcore`, `samsung galaxy buds`, `google fast pair`, `apple airpods/beats`), pipewire codecs, cli (`budslinkd ctl`), and on-demand gtk4/libadwaita settings sheet (`budslinkd-prefs`, 0 mb when closed).
- **`extension/`** — blur my shell glass styling, transparent device icons, and smooth macos-style transitions for gnome's bluetooth quick settings dropdown.

## supported devices

- **nothing / cmf** — ear (1/2/3/a/open), ear (stick), headphone (1/a), cmf buds / 2 / 2a / 2 plus / pro 2 / headphone pro
- **google fast pair** — `df21fe2c` hearables (battery + anc)
- **apple** — airpods, airpods pro, airpods max, beats, powerbeats
- **soundcore** — liberty 4 nc, liberty 5 pro
- **samsung** — galaxy buds series (buds / buds+ / live / pro / buds2 / buds2 pro / fe / buds3 / buds4)
- **pipewire** — inline `ldac` / `aptx` / `aac` / `sbc-xq` ↔ `headset-head-unit` toggle

## install

### prebuilt binary (no rust required)

```sh
curl -fsSL https://raw.githubusercontent.com/xengoski/budslinkd/main/install.sh | bash -s -- expanded --from-release
```

swap `expanded` for `ultralight` for the minimal build.

### build from source

```sh
git clone https://github.com/xengoski/budslinkd.git
cd budslinkd
make install-expanded   # or: make install-ultralight
make install-extension  # blur my shell glass + transparent icons + animations
```

## cli (`expanded`)

```sh
budslinkd ctl status
budslinkd ctl codec AAC
budslinkd ctl eq 0
budslinkd ctl bass 1 4
budslinkd ctl spatial 1
budslinkd ctl low-latency 1
budslinkd ctl ring left 1
```

## license

gpl-3.0-or-later
