# Kangaroo
#
#   make                 list the targets
#   make run             build and launch the Rust app
#   make dev             watch app sources and rebuild/relaunch on changes
#   make check           format, lint and test everything
#
# This branch builds the Rust app: the engine, the menubar server and the GPUI dashboard.
# The Python workspace, the web client, the container and the systemd units are archived
# under `archive/`; they still run production on `main`.
#
# The Rust build needs the full Xcode toolchain for its Metal shader step. `.cargo/config.toml`
# sets DEVELOPER_DIR for you; the Command Line Tools alone are not enough.

CARGO        ?= cargo
KANGAROO_DB  ?= data/state/kangaroo.db
FIXTURE      ?= fixtures/import_state
APP          := target/debug/kangaroo-app
SERVER       := target/debug/kangaroo-server

.DEFAULT_GOAL := help
.PHONY: help run dev run-server build app icons test fmt fmt-check clippy check import db reset-db clean-rust clean

help: ## List the targets
	@grep -hE '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) \
		| sort | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'

## --- the Rust app ----------------------------------------------------------

run: build ## Build and launch the desktop app (it starts the server if needed)
	$(APP)

dev: ## Watch app sources and rebuild/relaunch on changes (requires cargo-watch)
	cargo watch -w crates/kangaroo-app/src -x 'run -p kangaroo-app'

run-server: build ## Run the menu-bar server in the foreground
	$(SERVER)

build: ## Build the menu-bar server and the desktop app
	$(CARGO) build -p kangaroo-server -p kangaroo-app

icons: ## Redraw the menu-bar mark and the dock tile
	python3 assets/make-icons.py

test: ## Run every Rust test
	$(CARGO) test --all

fmt: ## Format the Rust code
	$(CARGO) fmt --all

fmt-check: ## Fail if the Rust code is not formatted
	$(CARGO) fmt --all -- --check

clippy: ## Lint the Rust code, warnings are errors
	$(CARGO) clippy --all-targets -- -D warnings

check: fmt-check clippy test ## Format, lint and test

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
