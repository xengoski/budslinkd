# budslinkd

ultralight rust d-bus daemon for bluetooth earbud battery, anc, and pipewire audio profiles.

replaces the 145 mb gtk4/gjs service with a 1.5 mb static-lto rust binary (~4 mb rss, ~1.9 mb pss, 0% idle cpu).

## features

- **nothing / cmf** — per-ear & case battery, charging state, anc modes & levels
- **google fast pair** (`df21fe2c`) — per-ear & case battery, hearable anc
- **apple airpods / beats** (`74ec2172` / l2cap `0x1001`) — per-ear & case battery, anc, conversation awareness
- **pipewire profile toggle** — switch `ldac` / `aptx` / `aac` / `sbc-xq` ↔ `headset-head-unit` inline
- **event-driven** — reacts to bluez d-bus signals, zero polling, auto-exits when idle

## build

```sh
cargo build --release
install -Dm755 target/release/budslinkd ~/.local/bin/budslinkd
```

## d-bus activation

`~/.local/share/dbus-1/services/io.github.maniacx.BudsLink.service`:

```ini
[D-BUS Service]
Name=io.github.maniacx.BudsLink
Exec=/home/$USER/.local/bin/budslinkd
```

## license

gpl-3.0-or-later
