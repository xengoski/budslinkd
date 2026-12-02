PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
DBUS_DIR ?= $(DATADIR)/dbus-1/services
APPS_DIR ?= $(DATADIR)/applications

.PHONY: all ultralight expanded install-ultralight install-expanded install-extension uninstall clean

all: ultralight expanded

ultralight:
	cd ultralight && cargo build --release

expanded:
	cd expanded && cargo build --release

install-ultralight: ultralight
	install -Dm755 ultralight/target/release/budslinkd $(BINDIR)/budslinkd
	$(MAKE) _install-service

install-expanded: expanded
	install -Dm755 expanded/target/release/budslinkd $(BINDIR)/budslinkd
	install -Dm755 expanded/ui/budslinkd-prefs $(BINDIR)/budslinkd-prefs
	$(MAKE) _install-service

install-extension:
	python3 extension/apply.py

_install-service:
	mkdir -p $(DBUS_DIR) $(APPS_DIR)
	printf '[D-BUS Service]\nName=io.github.maniacx.BudsLink\nExec=%s/budslinkd\n' "$(BINDIR)" > $(DBUS_DIR)/io.github.maniacx.BudsLink.service
	printf '[Desktop Entry]\nName=BudsLink\nComment=Bluetooth earbud battery, ANC, and codec controls\nIcon=bluetooth-active\nExec=%s/budslinkd --daemon\nType=Application\nDBusActivatable=true\nCategories=Audio;Utility;\n' "$(BINDIR)" > $(APPS_DIR)/io.github.maniacx.BudsLink.desktop

uninstall:
	rm -f $(BINDIR)/budslinkd $(BINDIR)/budslinkd-prefs
	rm -f $(DBUS_DIR)/io.github.maniacx.BudsLink.service
	rm -f $(APPS_DIR)/io.github.maniacx.BudsLink.desktop

clean:
	rm -rf ultralight/target expanded/target
