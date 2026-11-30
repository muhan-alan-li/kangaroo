# Kangaroo

A local job-search workspace for junior and new-grad software engineering roles in Vancouver,
BC. It scans public feeds and employer ATS boards, filters and ranks the results, serves a small
dashboard, and writes a fit brief for any posting on demand.

It is read-only about applications. It never fills a form, submits, signs in, or sends mail.

Owner: Muhan Li. The agent's map and standing rules are in `AGENTS.md`. The app's state is
in `REPORT.md`.

## Quick start

### The macOS app (this branch)

The SwiftUI desktop app runs on macOS 14 or later. Building it requires full Xcode and Rust 1.98.1.
Set `DEVELOPER_DIR` if Xcode is installed outside `/Applications/Xcode.app`.

```sh
make run        # build the menu-bar server and the app, then launch the app
make run-server # run the menu-bar server in the foreground
make check      # Rust formatting, Clippy and tests, plus the Swift integration test
make import     # load the fixture state into data/state/kangaroo.db
make db         # show what the database holds
```

The Rust menu-bar server owns the engine and the database. The Swift app connects over a Unix
socket and starts the bundled Rust helper when needed. `make run` uses this workspace's
`data/state/kangaroo.sock` and existing data. A copy of the built app opened from Finder uses
`~/Library/Application Support/Kangaroo` by default and seeds it with the bundled source configuration.
The local build is at `target/debug/Kangaroo.app`.
The bundled Canada and US city catalog uses GeoNames data under CC BY 4.0.
Regenerate the bundled role and city catalogs with `python3 macos/sync-profile-catalogs.py`.

The status item and the dock tile show the kangaroo mark. `assets/make-icons.py` draws both files;
`python3 assets/make-icons.py` writes them again after a shape change.

The sidebar groups Postings, Shortlist and Applied alongside Health and Profile. Select a posting
to see its brief, facts and cached description. In Postings, tick rows to generate briefs in a
batch. Choose **Kangaroo → Settings…** (⌘,) for appearance, the DeepSeek API key and shortcuts.

### The production Python workspace

The production Python server, Preact web client, scan container and user timers live on `main`.

## Commands

`make help` lists every target.

| Command | Does |
|---|---|
| `make run` | Build both binaries and launch the desktop app |
| `make run-server` | Run the menu-bar server in the foreground |
| `make check` | Format check, clippy, every test |
| `make import` | Load `fixtures/import_state` into the dev database |
| `make db` | Show what the dev database holds |
| `make reset-db` | Delete the dev database |

The CLI does the same work without the app:

| Command | Does |
|---|---|
| `jh scan --db FILE [--source ID] [--json]` | Run one scan |
| `jh sweep --db FILE [--limit N] [--dry-run]` | Sweep Workday into the cache |
| `jh retry --db FILE [--force] [--dry-run]` | Re-check the boards that failed |
| `jh prune --db FILE [--dry-run]` | Remove dead Workday boards |
| `jh probe-ats --db FILE [--report]` | Probe ATS slugs, rewrite `ats_boards.yaml` |
| `jh harvest workday\|jsonboards --db FILE [--report]` | Rebuild a board list from the feed |
| `jh import --from DIR --db FILE` | Import a Python state directory |

Build `target/debug/jh` with `cargo build -p kangaroo-cli`.

## Layout

```
macos/           SwiftUI desktop app, Swift/Rust integration test and app bundle packaging
crates/          Rust backend and the GPUI migration reference: kangaroo-core, kangaroo-db, kangaroo-protocol, kangaroo-scan,
                 kangaroo-engine, kangaroo-brief, kangaroo-cli, kangaroo-server, kangaroo-app
migrations/      The SQLite schema, embedded by kangaroo-db at startup
fixtures/        Saved source responses, the Python parity cases and the import state
docs/            The design, in rust-app-plan.md
data/config/     Sources, filters, board lists, prompt templates
data/candidate/  Personal inputs, gitignored; the source of truth for answers
data/state/      The database, the scan lock and logs, gitignored
```

`AGENTS.md` holds the full list of files in each directory.

## How data flows

A scan reads `data/config/` and the network, then writes SQLite:

```
sources ──► collapse requisitions ──► filter and tier ──► score and sort ──► postings
                                                                              │
                                       seen ledger, scan_runs, source_runs ◄──┤
                                       descriptions, board health ◄──────────┘
```

Sources do network work only. Filtering, ranking and storage live in shared modules, so every
source behaves the same way.

The desktop app reads nothing itself. It asks `kangaroo-server` for a `Snapshot` over the Unix
socket, then applies the events that follow.

## The brief engine

`kangaroo-brief` runs a three-stage chain and validates each edit before it saves. A brief lives in
SQLite, next to the posting. The key is read from `DEEPSEEK_API_KEY`, or from the pool that
Hermes keeps in `~/.hermes/auth.json`. The key is never printed.

`REPORT.md` describes the chain, the validator and the cache.

## Configuration and state

`data/config/` holds `sources.yaml`, `filters.yaml`, the board lists, the Workday tombstones,
`source_candidates.md` and the prompt templates. `AGENTS.md` describes each file.

`data/state/kangaroo.db` holds the postings, the `seen` ledger, the run rows, descriptions, board
health and briefs. `data/state/.scan.lock` keeps server scans apart. `data/state/` is generated.
`data/candidate/` is personal. Neither is committed.

## Scheduled jobs

`kangaroo-server` runs the scan at 09:00, 13:00 and 17:00 on weekdays, under an exclusive `flock` on
`data/state/.scan.lock`. A missed slot waits for the next one. The app shows the next slot and
lets you run one by hand.

## Tests

```sh
make fmt      # format every Rust crate with the pinned rustfmt
make fmt-check # check formatting without editing files
make test     # every crate
make check    # format check, clippy, every test
```

`rustfmt.toml` defines the workspace style. The pinned toolchain installs `rustfmt`.

The parity cases in `fixtures/python` pin the Rust port to the Python behaviour it replaced.

## Gotchas

- **Age.** Always use the publish field. Rippling, BambooHR and Work at a Startup publish no
  date, so their rows carry `date_missing` and sort last.
- **Workday.** It throttles by IP. Keep the worker pool at 16.
- **Brief.** The command answer arrives before the brief exists. Wait for `BriefUpdated`.
- **Toolchain.** Rust 1.98.1 and full Xcode. The Command Line Tools alone cannot build GPUI.

## Related

- `AGENTS.md`: the operational map, the schedule and the rules.
- `REPORT.md`: the Rust app, its state and its plan.
- `data/config/source_candidates.md`: every source considered, with the evidence.
