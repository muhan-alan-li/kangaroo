# Kangaroo
#
#   make                 list the targets
#   make run             build and launch the Swift app
#   make dev             watch app sources and rebuild/relaunch on changes
#   make check           format, lint and test everything
#
# This branch builds the SwiftUI dashboard and the Rust engine and menu-bar server.
# The production Python workspace, web client, container and systemd units live on main.
#
# SwiftUI builds require the full Xcode toolchain.

CARGO        ?= cargo
KANGAROO_DB  ?= data/state/kangaroo.db
FIXTURE      ?= fixtures/import_state
DEVELOPER_DIR ?= /Applications/Xcode.app/Contents/Developer
SWIFT        := DEVELOPER_DIR="$(DEVELOPER_DIR)" swift
SWIFT_ARGS   := --package-path macos --scratch-path "$(CURDIR)/target/swift"
# SwiftPM can stamp the deployment target as the SDK version. AppKit uses the
# linked SDK version to select the appearance of system controls.
SWIFT_PLATFORM = -Xlinker -platform_version -Xlinker macos \
	-Xlinker $(shell /usr/bin/plutil -extract LSMinimumSystemVersion raw macos/Info.plist) \
	-Xlinker $(shell DEVELOPER_DIR="$(DEVELOPER_DIR)" xcrun --sdk macosx --show-sdk-version)
APP_BUNDLE   := target/debug/Kangaroo.app
APP          := $(APP_BUNDLE)/Contents/MacOS/Kangaroo
SERVER       := target/debug/kangaroo-server

.DEFAULT_GOAL := help
.PHONY: help run dev run-server build app server legacy-app icons test test-swift fmt fmt-check clippy check import db reset-db clean-rust clean

help: ## List the targets
	@grep -hE '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) \
		| sort | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'

## --- macOS app and Rust server -------------------------------------------

run: build ## Build and launch the desktop app (it starts the server if needed)
	KANGAROO_ROOT="$(CURDIR)" $(APP)

dev: ## Watch Swift and server sources, rebuilding on changes (requires cargo-watch)
	cargo watch -w macos -w crates -s 'make run'

run-server: server ## Run the menu-bar server in the foreground
	$(SERVER)

build: app ## Build the SwiftUI app bundle and the Rust menu-bar server

server: ## Build the Rust menu-bar server
	$(CARGO) build -p kangaroo-server

app: server ## Package the SwiftUI app with the Rust server
	$(SWIFT) build $(SWIFT_ARGS) $(SWIFT_PLATFORM)
	sh macos/package-app.sh "$$($(SWIFT) build $(SWIFT_ARGS) --show-bin-path)" "$(SERVER)" "$(APP_BUNDLE)"

legacy-app: ## Build the GPUI app for comparison during migration
	$(CARGO) build -p kangaroo-app

icons: ## Redraw the menu-bar mark and the dock tile
	python3 assets/make-icons.py

test: ## Run every Rust test
	$(CARGO) test --all

fmt: ## Format every Rust crate using rustfmt.toml
	$(CARGO) fmt --all

fmt-check: ## Check formatting across every Rust crate without rewriting files
	$(CARGO) fmt --all -- --check

clippy: ## Lint the Rust code, warnings are errors
	$(CARGO) clippy --all-targets -- -D warnings

test-swift: server ## Test the Swift app against an isolated Rust server
	KANGAROO_TEST_SERVER="$(CURDIR)/$(SERVER)" $(SWIFT) test $(SWIFT_ARGS) $(SWIFT_PLATFORM)

check: fmt-check clippy test test-swift ## Format, lint and test

import: ## Load the fixture state into the dev database
	$(CARGO) run -q -p kangaroo-cli -- import --from $(FIXTURE) --db $(KANGAROO_DB)

db: ## Show what the dev database holds
	@test -f $(KANGAROO_DB) && sqlite3 $(KANGAROO_DB) \
		"select 'postings', count(*) from postings union all \
		 select 'seen', count(*) from seen union all \
		 select 'scan_runs', count(*) from scan_runs;" \
		|| echo "no database at $(KANGAROO_DB) -- run make import"

reset-db: ## Delete the dev database, so the next start creates an empty one
	rm -f $(KANGAROO_DB) $(KANGAROO_DB)-shm $(KANGAROO_DB)-wal

clean-rust: ## Remove the Rust build directory
	$(CARGO) clean

clean: clean-rust
