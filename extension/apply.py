#!/usr/bin/env python3
import os
import subprocess
import sys

EXT_UUID = "Bluetooth-Battery-Meter@maniacx.github.com"
EXT_DIR = os.path.expanduser(f"~/.local/share/gnome-shell/extensions/{EXT_UUID}")
HERE = os.path.dirname(os.path.abspath(__file__))

if not os.path.isdir(EXT_DIR):
    print(f"extension not installed at {EXT_DIR}", file=sys.stderr)
    sys.exit(1)

css_path = os.path.join(EXT_DIR, "stylesheet.css")
with open(css_path, "r") as f:
    css = f.read()

marker = "/* Blur My Shell Quick Settings glass"
if marker not in css:
    with open(os.path.join(HERE, "blur-my-shell.css"), "r") as f:
        addon = f.read()
    with open(css_path, "w") as f:
        f.write(css.rstrip() + "\n\n" + addon)
    print("patched stylesheet.css")

subprocess.run([sys.executable, os.path.join(HERE, "strip-icon-bg.py"), EXT_DIR], check=True)

sub_js = os.path.join(EXT_DIR, "lib", "widgets", "bluetoothPopupSubMenu.js")
if os.path.isfile(sub_js):
    with open(sub_js, "r") as f:
        src = f.read()
    old_open = """                this._popupItemBox.opacity = 0;
                this._popupItemBox.visible = true;
                const [, naturalHeight] = this._popupItemBox.get_preferred_height(-1);
                this._popupItemBox.height = 0;
                const duration = animate ? 200 : 0;
                this.set_track_hover(false);

                this._popupItemBox.ease({
                    height: naturalHeight,
                    opacity: 255,
                    duration,
                    mode: Clutter.AnimationMode.EASE_OUT_QUAD,"""
    new_open = """                this._popupItemBox.opacity = 0;
                this._popupItemBox.translation_y = -6;
                this._popupItemBox.visible = true;
                const [, naturalHeight] = this._popupItemBox.get_preferred_height(-1);
                this._popupItemBox.height = 0;
                const duration = animate ? 240 : 0;
                this.set_track_hover(false);

                this._popupItemBox.ease({
                    height: naturalHeight,
                    opacity: 255,
                    translation_y: 0,
                    duration,
                    mode: Clutter.AnimationMode.EASE_OUT_CUBIC,"""
    old_close = """        const duration = animate ? 100 : 0;
        this._hBox.show();
        this.set_track_hover(false);

        this._popupItemBox.ease({
            height: 0,
            opacity: 0,
            duration,
            mode: Clutter.AnimationMode.EASE_OUT_QUAD,"""
    new_close = """        const duration = animate ? 170 : 0;
        this._hBox.show();
        this.set_track_hover(false);

        this._popupItemBox.ease({
            height: 0,
            opacity: 0,
            translation_y: -4,
            duration,
            mode: Clutter.AnimationMode.EASE_OUT_CUBIC,"""
    changed = False
    if old_open in src:
        src = src.replace(old_open, new_open)
        changed = True
    if old_close in src:
        src = src.replace(old_close, new_close)
        changed = True
    if changed:
        with open(sub_js, "w") as f:
            f.write(src)
        print("patched bluetoothPopupSubMenu.js animations")

toggle_js = os.path.join(EXT_DIR, "lib", "widgets", "toggleButtonsSet.js")
if os.path.isfile(toggle_js):
    with open(toggle_js, "r") as f:
        tsrc = f.read()
    old_btn = """        const icon = new St.Icon({
            style_class: 'popup-menu-icon',
            gicon: gIcon(`${iconName}.svg`),
        });
        this.child = icon;"""
    new_btn = """        this.set_pivot_point(0.5, 0.5);
        const icon = new St.Icon({
            style_class: 'popup-menu-icon',
            gicon: gIcon(`${iconName}.svg`),
        });
        this.child = icon;
        this.connect('clicked', () => {
            this.scale_x = 0.92;
            this.scale_y = 0.92;
            this.ease({
                scale_x: 1.0,
                scale_y: 1.0,
                duration: 180,
                mode: Clutter.AnimationMode.EASE_OUT_BACK,
            });
        });"""
    if old_btn in tsrc and "EASE_OUT_BACK" not in tsrc:
        tsrc = tsrc.replace(old_btn, new_btn)
        with open(toggle_js, "w") as f:
            f.write(tsrc)
        print("patched toggleButtonsSet.js animations")

gsettings_cmds = [
    ("indicator-type", "0"),
    ("popup-in-quick-settings", "true"),
    ("enable-companion", "true"),
    ("enable-gfps-device", "true"),
    ("enable-battery-level-icon", "true"),
    ("enable-battery-level-text", "true"),
    ("hide-budslink-background-apps", "true"),
    ("circle-widget-color", "0"),
    ("swap-icon-text", "true"),
]
for k, v in gsettings_cmds:
    subprocess.run(["gsettings", "set", "org.gnome.shell.extensions.Bluetooth-Battery-Meter", k, v], check=False)

print("applied clean quick-settings defaults")
