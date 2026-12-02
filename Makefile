PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
EXT_UUID := Bluetooth-Battery-Meter@maniacx.github.com
EXT_DIR := $(DATADIR)/gnome-shell/extensions/$(EXT_UUID)

.PHONY: all build-ultralight build-expanded install-ultralight install-expanded install-extension install pack-extension dist clean

all: build-ultralight build-expanded

build-ultralight:
	cd ultralight && cargo build --release

build-expanded:
	cd expanded && cargo build --release

install-ultralight: build-ultralight
	install -Dm755 ultralight/target/release/budslinkd $(BINDIR)/budslinkd

install-expanded: build-expanded
	install -Dm755 expanded/target/release/budslinkd $(BINDIR)/budslinkd
	install -Dm755 expanded/ui/budslinkd-prefs $(BINDIR)/budslinkd-prefs
	install -Dm644 expanded/ui/io.github.maniacx.BudsLinkPrefs.desktop $(DATADIR)/applications/io.github.maniacx.BudsLinkPrefs.desktop
	update-desktop-database $(DATADIR)/applications 2>/dev/null || true

pack-extension:
	rm -rf dist && mkdir -p dist
	gnome-extensions pack --force --out-dir=dist \
		--extra-source=lib \
		--extra-source=icons \
		--extra-source=ui \
		--extra-source=preferences \
		--extra-source=locale \
		--schema=schemas/org.gnome.shell.extensions.Bluetooth-Battery-Meter.gschema.xml \
		extension
	cp dist/$(EXT_UUID).shell-extension.zip dist/budslinkd-gnome-extension.shell-extension.zip

install-extension: pack-extension
	gnome-extensions install --force dist/$(EXT_UUID).shell-extension.zip
	gnome-extensions enable $(EXT_UUID) 2>/dev/null || true
	@if [ -d "$(EXT_DIR)/schemas" ]; then \
		dconf write /org/gnome/shell/extensions/Bluetooth-Battery-Meter/popup-in-quick-settings true; \
		dconf write /org/gnome/shell/extensions/Bluetooth-Battery-Meter/indicator-type 0; \
		dconf write /org/gnome/shell/extensions/Bluetooth-Battery-Meter/enable-companion true; \
		dconf write /org/gnome/shell/extensions/Bluetooth-Battery-Meter/enable-battery-level-text true; \
		dconf write /org/gnome/shell/extensions/Bluetooth-Battery-Meter/swap-icon-text true; \
		dconf write /org/gnome/shell/extensions/Bluetooth-Battery-Meter/circle-widget-color 0; \
		dconf write /org/gnome/shell/extensions/Bluetooth-Battery-Meter/hide-budslink-background-apps true; \
	fi

install: install-expanded install-extension

dist: all pack-extension
	tar -czf dist/budslinkd-ultralight-x86_64.tar.gz -C ultralight/target/release budslinkd
	mkdir -p dist/expanded-stage/bin dist/expanded-stage/share/applications
	cp expanded/target/release/budslinkd dist/expanded-stage/bin/
	cp expanded/ui/budslinkd-prefs dist/expanded-stage/bin/
	cp expanded/ui/io.github.maniacx.BudsLinkPrefs.desktop dist/expanded-stage/share/applications/
	tar -czf dist/budslinkd-expanded-x86_64.tar.gz -C dist/expanded-stage .
	rm -rf dist/expanded-stage

clean:
	cd ultralight && cargo clean
	cd expanded && cargo clean
	rm -rf dist
