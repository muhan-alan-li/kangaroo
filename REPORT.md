# Kangaroo macOS App

**Branch:** `rust-app` · **State:** SwiftUI desktop app with a Rust backend

Kangaroo uses SwiftUI for the macOS desktop app, Rust for the engine and menu-bar agent,
and SQLite for durable state. The YAML files in `data/config/` configure the engine.
The remaining Rust port notes describe the backend and the original GPUI migration reference.

`main` is untouched and still runs production on `home`.

The design is in `docs/rust-app-plan.md`. Where the design and this file disagree, this file
wins, because it describes what runs.

## SwiftUI desktop app

`make build` packages `target/debug/Kangaroo.app` with the SwiftUI client and the Rust
`kangaroo-server` helper. `make run` opens it on the current workspace, using the same profile
and SQLite state as the previous desktop client. `make test-swift` tests the JSON-lines Unix
socket contract against an isolated Rust server. The native app targets macOS 14 or later.
The GPUI code under `crates/kangaroo-app` is a migration reference and can be built with
`make legacy-app`. The Rust scan, scheduling, SQLite and brief engines remain the backend.

### Visual design

- Notion builds its identity with bold headlines, approachable illustration, and the idea
  of a workspace made from simple building blocks. Kangaroo gives posting details a
  document-like hierarchy and uses its own kangaroo mark. [Notion home](https://www.notion.com/)
  · [Notion's campaign design](https://www.notion.com/blog/the-thinking-behind-our-latest-brand-campaign)
- Linear's interface refresh gives the work area priority with muted navigation and
  predictable placement for controls. Kangaroo keeps its stage counts in a quiet sidebar
  and gives search and location a consistent position across the pipeline. [Linear home](https://linear.app/)
  · [Linear's interface refresh](https://linear.app/now/behind-the-latest-design-refresh)
  · [Linear brand guidelines](https://linear.app/brand)
- Vercel's Geist organizes surfaces, borders, text contrast, and numeric typography into
  a consistent system. Kangaroo uses fine table rules, aligned health metrics, and
  tabular figures for counts and dates. [Vercel home](https://vercel.com/home)
  · [Geist color roles](https://vercel.com/geist/colors)
  · [Geist typography](https://vercel.com/geist/typography)

Kangaroo uses cool grays in light mode and graphite in dark mode, with a teal accent
for the mark and primary workflow actions. A single workspace surface contains a compact
toolbar, the posting list and the detail pane. Native system typography gives posting
titles priority and keeps metadata quiet. The same palette carries through Health,
Profile, setup, and Settings.

## Crates

| Crate | Duty | Tests |
|---|---|---|
| `kangaroo-core` | Posting id and dedupe key, apply signatures, filters, score and order, parsing, keywords, config, the profile and the metro catalog | 56 |
| `kangaroo-db` | SQLite pool and migrations | — |
| `kangaroo-protocol` | The command, event and dashboard types shared by both processes | — |
| `kangaroo-scan` | Egress guard, the source trait, and one module per feed | 33 |
| `kangaroo-engine` | Engine thread, scheduler, scan lock, scan pipeline, ledger, board health, brief/apply commands, profile save, snapshot, one-posting detail | 16 |
| `kangaroo-brief` | Three-stage brief chain, validator, SQLite brief rows | 5 |
| `kangaroo-cli` | `import`, `scan`, `sweep`, `retry`, `prune`, `probe-ats`, `harvest` | — |
| `kangaroo-server` | Menu-bar agent: engine owner, SQLite owner, Unix-socket server | — |
| `kangaroo-app` | GPUI desktop client: stages, table, tick column, detail panel, scan controls, appearance setting, first-run setup and the profile page | 27 |

137 tests pass. `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` are clean.

## Run it

```sh
make run        # build both binaries and launch the desktop app
make run-server # run the menu-bar server in the foreground
make check      # format check, clippy, every test
make import     # load fixtures/import_state into data/state/kangaroo.db
make db         # show the contents
make reset-db   # delete the database
```

The server reads and writes `data/state/kangaroo.db` in the current directory. Pass
`--db FILE` to the server to move it and set `KANGAROO_SOCKET_PATH` to move the Unix socket. The app starts a
sibling `kangaroo-server` when none answers, then talks to it over that socket.

## Machine facts

- **Rust 1.98.1** is required, not preferred. `gpui-pre` uses `Result::map_or_default`.
- **Use full Xcode.** GPUI compiles Metal shaders, and `/usr/bin/metal` ships only in Xcode.
  `.cargo/config.toml` sets `DEVELOPER_DIR` and keeps an existing value.
- **macOS 12.0 or later.** Read from the pinned GPUI source.
- Worker cargo runs use `CARGO_NET_OFFLINE=true`. Fetch once with `cargo fetch`.

## Pins

| Crate | Package | Version | Revision |
|---|---|---|---|
| `gpui` | `gpui-pre` | 0.3.12 | zed `d2a4fb6` |
| `gpui_platform` | `gpui-pre-platform` | 0.3.12 | same snapshot |
| `gpui_component` | `gpui-component` | 0.9.1 | `gpui-kit` `39ab849` |
| `gpui_kit_assets` | `gpui-kit-assets` | 0.9.1 | same revision; the icon bundle |

The macOS status item has no GPUI form, so `kangaroo-server` writes it directly against AppKit
through `objc2`. AppKit retains neither the item nor its target, so both live in `thread_local`
storage. The item shows the kangaroo mark, not a word: `assets/kangaroo-menubar.png` as a template
image, which the menu bar tints for the light and dark themes.

## Profile and setup

The search is per user. `data/profile/profile.yaml` holds the candidate, the resume path and
the name of the file it came from, the role kinds and levels, the current city, work
arrangements and relocation answer, the remote country policy, the salary range, and
per-country work authorization and sponsorship. It is gitignored, and the app writes
it.

Ingestion normalizes on-site and hybrid postings to city, province or state, and country.
Remote postings carry a remote flag and their advertised country scope. The parser uses the
bundled GeoNames city catalog (CC-BY 4.0) and structured source fields when available. The
scan uses these fields for location filtering. The SwiftUI Location column and posting
details use the normalized location, and details retain the board's wording. A posting
with multiple locations matches any of its named places and shows a count in the table
with the available names in a tooltip. The scan reads Workday’s posting details for
count-only summaries, within the scan’s request budget. The dashboard can filter the
current stage by normalized city, state or province, country, or remote work.

The scan collapses exact apply signatures and also groups copies by employer, title, publish
day and normalized location. Separate employer requisitions retain their own rows. The
dashboard shows one representative for a matched group, prioritizing an applied or
shortlisted copy, and keeps the original source IDs and application history in SQLite.
Existing active records are normalized and reconciled on the next scan.

`kangaroo-core/src/profile.rs` turns that file into the filter document the scan already
reads. `filters.rs`, `pipeline.rs` and the source modules keep the YAML contract they had, so
there is one implementation of a title match, a tier lookup and a level gate. The profile
supplies the words and the tiers; the matching code is unchanged.

- **Roles are two questions, backed by a catalog.** `kangaroo-core/src/roles.rs` holds
  `ROLE_KINDS`, the 14 single-select cards the Roles step draws, plus `ROLE_FAMILIES`, the
  Q2 areas grouped under them. Both questions draw the same selectable cards and Q2 holds
  any number of areas. Levels use the same cards and hold any number too; the age field
  reads "Ignore postings older than _ days". Q2 and the exact-title field appear only after
  a kind is chosen; changing the kind clears the areas. Data and ML stay inside Software
  engineering, and the level-II gate is software-only. A profile stores only family keys,
  so a new area
  needs no profile rewrite. The old software keys still compile to the same filters.
- **Setup is neutral.** No family, title, level or salary floor is preselected. A candidate
  can finish with a typed title alone, with catalog families alone, or with both. The old
  unconditional title kills (`technician`, `nurse`, and the rest) are gone; `exclude.titles`
  is the candidate's own list, editable on the Pay step.
- **Non-tech families switch off the software level-II gate**, and bring lab, biology,
  research and animal-welfare title and domain words into the filter document.
- **First run** shows a five-step wizard over the whole window: About you, Roles, Places, Pay &
  eligibility, Review. The navigation column and the scan controls are hidden. Finishing
  writes the profile and `resume.md`, and the next dashboard opens Postings. The About you
  step takes the resume as a PDF or DOCX file, not pasted text; it also collects a personal
  site and a LinkedIn URL. There is no skills field. No step or field has caption text.
  Places asks for a current city through a searchable picker backed by the `cities15000`
  gazetteer (a real city, not a metro alias), how the candidate wants to work (Remote /
  Hybrid / In person, multi-select), the Canada-vs-US remote split when Remote is chosen,
  and whether they will relocate. Radius is left to the search flow; relocation sets
  `accept_any_location` so location no longer drops a posting. Pay asks for a salary range
  in CAD or USD and per-country work authorization and sponsorship; company and title
  exclusions are gone.
- **The wizard follows GPUI's layout and event model.** A progress bar and numbered stepper
  sit above the fields at every window width; there is no side rail. The steps are progress
  markers and buttons: visited steps can be reopened, future ones cannot be skipped. Return
  advances a field, Return in a title or city field adds the chip, and Command-Return advances
  from anywhere; `SetupNext` and `SetupFinish` are scoped to a `Setup` key context and share
  those handlers with the buttons. Fields, step buttons and the chip removals carry AccessKit
  roles and labels, and a step change moves focus to the panel so the new question is
  announced. The card and the progress bar keep one fixed width on every step, and the card
  one fixed height; only the card's body scrolls when its fields outgrow it. The footer stays
  beside it, so Back/Next remain visible.
- **Resume files are read on the Mac.** `kangaroo-app/src/resume_file.rs` opens an
  `NSOpenPanel` limited to DOCX and PDF, reads DOCX through AppKit's Office Open XML importer
  and PDFs through PDFKit, and puts the extracted text in the form. The document itself is
  not copied into the profile; briefs keep reading `data/profile/resume.md`. Choosing or
  removing a file marks the form dirty, so the next save writes an empty buffer too.
  The panel is opened from a spawned task, not from the click handler: `runModal` spins a
  nested AppKit loop, which re-enters GPUI while its app is borrowed and aborts the process.
- **After that** the same fields are the Profile page under System, with one Save. Its four
  section boxes fold up from a keyboard-operable header with a chevron and `aria-expanded`;
  the wizard's boxes never collapse. Save is
  disabled while clean and during the write, and shows its status beside the button. The
  server acknowledges the write with `EngineEvent::ProfileSaved`; until then the form stays
  editable and the wizard stays open. A failed write pins its message to a field and focuses
  that control. Only finishing setup runs the wizard's step validation; the Profile page
  saves in place, so an older profile without a "How you want to work" answer cannot block a
  write. Field edits notify the window, which keeps the button's enabled state and the
  "Unsaved changes" status in step with the form. Each hint sits under its label, and
  validation appears under the field it names as an alert. The stepper and chip removals are
  tab stops that answer Enter and Space; future steps are inert status markers. Country and
  currency use a `RadioGroup`.
- **Sizing** lives in `crates/kangaroo-app/src/tokens.rs`: a rem-based scale for the values
  GPUI's own helpers do not name, so the forms zoom with the base font. Raw `px(...)` remains
  only for physical chrome and window bounds.
- **Precedence.** A profile file wins over `data/config/filters.yaml`, even before setup is
  finished, so an unfinished search matches nothing instead of borrowing the old rules. Only
  a workspace with no profile reads the fallback file.
- **Schedule.** The 09:00/13:00/17:00 slot does not scan until the profile is complete.
- **Sources.** `sources_document` rewrites the `jobbank` location and search strings, and
  the query words for `linkedin` and the `workday`/`jsonboards`/`icims` blocks under
  `ats_boards`, from the profile. The new-grad feeds, Remotive and Work at a Startup still
  carry their own software defaults and are not yet profile-driven.
- **Briefs** read the profile's resume path and name, so the prompt says whose resume it is.

`--setup-step N` opens setup at a step and `--profile` opens the profile page; both exist for
screenshots and manual checks.

## The mark

`assets/make-icons.py` draws both images from one set of shapes, and the two binaries embed the
results at build time. Re-run it after a shape change.

| File | Use |
|---|---|
| `assets/kangaroo-menubar.png` | The status item: 40 pixels, black on transparent, a template image at 22 points |
| `assets/kangaroo-app.png` | The dock tile: 1024 pixels, dark kangaroo on a warm gradient, on the macOS icon grid |

The dock draws the image into a fixed slot, so the tile size sets the size on screen. The tile is
856 of the 1024 pixels, which matches the other icons in the dock pixel for pixel. A full-bleed
tile reads as oversized next to them.
The status item asks for 22 points and falls back to `ScaleProportionallyDown`, so the glyph
fills the button and never clips.

The binaries are plain executables and not an `.app` bundle, so the dock tile comes from
`NSApplication::setApplicationIconImage` in `kangaroo-app` (`src/brand.rs`). It is not a
`CFBundleIconFile`.

## Architecture

Two processes. `kangaroo-server` is a menu-bar agent: it owns the engine, the SQLite pool and the
scheduler. `kangaroo-app` is a GPUI window and never touches the database.

```
kangaroo-app (GPUI) ──Command──► Unix socket ──► kangaroo-server (Tokio engine) ──► SQLite
kangaroo-app (GPUI) ◄──Event──── Unix socket ◄── kangaroo-server (Tokio engine)
```

One JSON object per line in both directions. The server broadcasts every event to every
connected client, so a second window sees the same state. A client asks for `Snapshot` after it
connects; the event stream keeps no retained value.

All commands work: `Scan`, `CancelScan`, `Snapshot`, `RefreshConfig`, `MakeBrief`, `MakeBriefs`,
`PostingDetail`, `Apply`, `Unapply`, `SaveSettings`. Events: `Dashboard`, `PostingDetail`,
`ScanStatus`, `BriefUpdated`, `Error`.

`PostingDetail` answers with one posting: the table's columns, the cached text, the salary and
keyword fields, and the brief's stage-C payload. The dashboard lists stay small, so the drawer
asks for the rest when a row is clicked.

## The window

The window controls sit above the navigation column. Navigation groups the three pipeline stages
under Pipeline and the two system pages under System, with the count at the end of each stage row.

On macOS 26 and later the window follows Apple's *Adopting Liquid Glass* guidance. The sidebar
tabs are buttons, and the active tab's capsule uses `.glassEffect` with interactivity; the rest of
the sidebar stays plain. Older systems use a flat tint for the active tab.

The table fills an inset pane from the top to the bottom of the dashboard. The pane includes a search
field for titles, companies and locations, a location selector and Scan Now. Dates appear as Today,
Yesterday or an abbreviated calendar date. The rows use spacing and plain-text location labels.
Selecting a row opens a second pane on the right.
`Esc` or the close button dismisses the detail pane and returns the full width to the table.

The page size follows the window height and accounts for the taller posting rows. Page navigation
appears when the stage has more rows than the window holds.

The SwiftUI Profile page uses four tabs for About you, Roles, Places, and Pay & eligibility.
The tabs share one draft and Save button. Validation selects the tab with the first invalid field.

In the Open stage a column of ticks marks rows for a batch brief. `Brief` sends one `MakeBriefs`
for the ticked rows and clears the marks. A tick is drawn by the app, not by the table: the
table's own selection is one row, which is the row the panel shows. A finished brief moves the
posting to Shortlisted, so the mark goes with it.

The drawer puts the posting's title and its chips at the top, the facts and the posting text in
a scrolling body, and the three actions in a footer that stays in view: `Open`, `Brief` and
`Mark applied`. A brief sits above the facts: the verdict first, then the skills it names, the
proposed resume edits, and the gaps.

The Health page shows the scan state, the board counts, the database path and the posting
counts. Kangaroo → Settings… (Command-comma) opens a separate window with Light and Dark appearance, DeepSeek API-key setup through macOS Keychain, and an editable Scan shortcut. The legacy Filter shortcut remains in the saved preferences for wire compatibility.

`--settings` opens the Settings window, `--health` opens the dashboard on Health, and `--open-first` opens the drawer on
the top posting once the first snapshot arrives. The three exist for screenshots and manual
checks.

### The palette, in two tints

The window is Slate: `#F7F7F7` page, `#FFFFFF` card, `#E4E4E4` hairline, `#171717` text,
`#6B6B6B` muted text, and `#3F7D73` teal for actions, with `#B4793A` amber as the second voice.
`src/theme.rs` holds the same six colours twice, once for a light page and once for a dark one, and
derives every other token by mixing two of them.

| | Light | Dark |
|---|---|---|
| Page | `#F7F7F7` | `#141414` |
| Card | `#FFFFFF` | `#1C1C1C` |
| Hairline | `#E4E4E4` | `#2E2E2E` |
| Text | `#171717` | `#EDEDED` |
| Muted text | `#6B6B6B` | `#9A9A9A` |
| Accent | `#3F7D73` | `#4F9A8E` |
| Second accent | `#B4793A` | `#C98F4E` |
| On the accent | `#FFFFFF` | `#0B1412` |

The dark tint is not the light one inverted. The teal is lifted, because the light value loses
contrast on near-black; the accent's label turns near-black, because white on the lifted teal
would not read; and every mix weight gains a third, because a hairline that reads on white
disappears on black. A test holds both tints to the same floors: body text at AAA, muted text and
the accent's label at AA.

The same derivation gives both: the table header is the card pulled 35% toward the hairline, the
row a reader picked is the card pulled 12% toward the accent, the sidebar is the page pulled 35%
toward the hairline. Two places needed a rule of their own, because they are surfaces rather than
tints: an unticked checkbox takes the muted text colour on a dark ground, and the active
navigation row takes the accent tint there instead of the white card it uses in the light.

#### Where each accent goes

The first accent marks what the reader can press and where they are, and nothing else:

- The primary buttons: `Scan` in the title bar, `Brief` in the table header.
- The active navigation row: a two-point mark at its left edge, its icon, and its count.
- A ticked row's checkbox, and the border of the row the table has selected.
- An empty state's icon, at 55% opacity.
- Focus rings, the text caret and links.

Headings take the text colour, not the accent, so the window does not read as a brand exercise.
The second accent has two jobs and no more: the Shortlist row in the navigation, and the brief it
holds — the word `BRIEF` and the skills it names. The four status colours carry meaning rather
than taste, so each tint states them rather than deriving them.

The tint is chosen in Settings, under Appearance: two buttons, the current one filled. The choice
is written to the `settings` table through `SaveSettings`, and the dashboard snapshot carries the
stored settings back, so the next launch opens in the same tint. `--tint light|dark` overrides the
stored value for one run, which keeps screenshots and manual checks predictable.

## Sources

| Source | Kind | Status |
|---|---|---|
| Simplify JSON | `simplify_json` | Ported |
| Simplify README | `simplify` | Ported |
| Job Bank | `jobbank` | Ported, including detail pages |
| Greenhouse, Ashby, Lever | `ats` | Ported |
| Workable, SmartRecruiters, Rippling, BambooHR, Recruitee, Breezy, Teamtailor | `ats` | Ported |
| Workday | `ats` | Ported, including the sweep cache |
| startups.gallery | `startups_gallery` | Ported; reads `<time datetime>` and harvests boards |
| Work at a Startup | `workatastartup` | Ported; `date_missing` |
| LinkedIn guest search | `linkedin` | Ported, read-only |
| Remotive | `remotive` | Ported, disabled by default |
| iCIMS | `ats` | Not ported; needs browser TLS impersonation |

Every parser has a test against `fixtures/http/`. Three of those bodies are 4 MiB prefixes cut
mid-token; the Rust parser salvages the complete array elements.

## Parity rules

Break one of these and postings re-report or applications orphan.

- **Id.** `sha1(key)[:16]`, lowercase hex.
- **Key order.** `dedupe_key`, else `source|raw_id`, else lowercase `company|title|location`.
- **Signature.** Match the Python rules in `server/scan/posting.py` on `main`. Greenhouse, Ashby and
  Lever key on `ats|{id}`. The JSON vendors and iCIMS put the board in the key, because their
  ids are scoped to one board.
- **Order.** Tier rank, then score high to low, then age, undated last.
- **Health key.** Workday is `tenant|wd|site`. A JSON vendor is `vendor|slug`.
- **Dates.** ISO 8601, UTC, seconds.

`fixtures/python/` holds the golden cases used by the Rust tests. Reproduce the checked-in cases
from the Python modules and filter configuration at commit
`7b207a329e2bc4677acf22e914ef0f796ab19e81`, using Python with PyYAML installed.

```sh
reference=$(mktemp -d)
git archive 7b207a329e2bc4677acf22e914ef0f796ab19e81 archive/server data/config/filters.yaml | tar -x -C "$reference"
python3 fixtures/python/generate.py "$reference" --output "$reference/generated"
```

The generator also accepts a separate `main` checkout for comparison against current production.

## Briefs

The brief is the three-stage chain: requirements, evidence match, finished brief. `validate`
drops a `before` that is not verbatim in the resume and flags a notable term that appears in
neither the resume nor the posting. The key is read from `DEEPSEEK_API_KEY`, the Keychain item
`com.muhanli.kangaroo.deepseek`, or `~/.hermes/auth.json`, in that order. With no key the brief
buttons are gated and a run records `status: failed` rather than calling the model.

## Decisions

| Area | Decision |
|---|---|
| Processes | Menu-bar server owns the engine; the GPUI app is a socket client |
| Scan host | The Mac. The docker timer on `home` retires after parity |
| Production | The Python dashboard stays live until the Rust scan matches it |
| Commits | Local only. No push, and no merge to `main`, without approval |
| State | SQLite `data/state/kangaroo.db`. YAML stays the config |
| Briefs | DeepSeek-compatible chat, key in Keychain, off when absent |
| Platform | Apple Silicon macOS only |

## Known issues

| Symptom | Cause | Status |
|---|---|---|
| A capture shows the first frame after a change | macOS defers drawing while the window is occluded | Not a defect. Activate the app first |
| `Scan now` ignores synthetic keys | The app needs Accessibility permission | Not a defect. Click it |
| A full scan hits ~2,000 boards | That is the real Workday and JSON-vendor fleet | Expected; the sweep cache removes Workday from the daily path |
| `kangaroo-server` has no login item yet | Packaging is not started | Open, S9 |

## Roadmap

| Slice | Work | Done when |
|---|---|---|
| S4 | Sources behind one trait | Done: every parser matches its saved response, and live runs write postings |
| S5 | JSON vendors, Workday plus sweep, gallery, Work at a Startup | Done: cache, board health and retry schedule work |
| S6 | Pipeline, ledger, health, retry, prune, probe, harvest | Done in Rust; a same-day id/field diff against Python is still worth running |
| S8 | Dashboard: stages, table, drawer, health, settings | Stages, table, ticks and drawer are in; health and settings are not |
| S9 | Brief engine, bundle, signing, CI | Brief engine is in; bundle, signing and CI are not |

Pipeline order: collapse requisitions, filter and tier, sort, split the ledger, write state. The
per-tier cap shortens a printed list only. It does not touch the dashboard.

## Where things are

| Path | Contents |
|---|---|
| `Makefile` | `run`, `run-server`, `check`, `import`, `db`, and `reset-db` |
| `crates/` | The nine crates |
| `migrations/` | `0001_init.sql`, `0002_board_cursor.sql` |
| `fixtures/python/` | Parity cases and their generator |
| `fixtures/http/` | One saved response per source family, with provenance in its README |
| `fixtures/import_state/` | A state directory for the import command |
| `docs/rust-app-plan.md` | The design: schema, sources, UI, packaging, risks |
