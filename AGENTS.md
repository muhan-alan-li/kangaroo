# Kangaroo

Job search workspace for junior and new-grad software engineering roles in Vancouver, BC.
Owner: Muhan Li. Agent: Hermes.

This file is the map: what the files are, how a day runs, and the rules that always apply.
The full procedure is in the `job-application-run` skill.

The app is read-only about applications. It marks a posting applied. It never fills a form,
submits, signs in, or sends mail. The candidate applies from the posting's own link.

**This branch is `rust-app`.** It adds a native macOS app under `crates/`. Read `REPORT.md`
for its state. The Python server, the Preact client, the container and the systemd units live
under `archive/`; they are out of the build here and still run production on `main`.

## Layout

| Path | Contents |
|---|---|
| `data/candidate/` | Source of truth for every application field: `candidate_profile.yaml` (resume plus `answers_bank`), `resume-text.md`, `resume/`, `documents/`, `outreach-voice/`, `outreach-samples/` |
| `data/config/` | `sources.yaml`, `filters.yaml` (fallback only), `ats_boards.yaml`, `workday_boards.yaml`, `json_boards.yaml`, `icims_boards.yaml`, `workday_tombstones.yaml`, `source_candidates.md`, and the prompt templates |
| `data/profile/` | Gitignored. The user's search: `profile.yaml` (candidate, targets, places, comp, eligibility) and `resume.md`. Written by setup, read on every scan |
| `data/state/` | Gitignored. The Rust app keeps `kangaroo.db` (postings, the `seen` ledger, runs, descriptions, board health, briefs), `.scan.lock`, and the archived Python files: `last_scan.json`, `portal_feed.jsonl`, `descriptions.json`, `seen.jsonl`, `board_health.json`, `workday_sweep.json`, `sg_boards.json`, `applied.json`, `briefs/`, `scan.log`, `retry.log` |
| `archive/` | The Python workspace, kept for reference: `server/` (API, scan, brief, jobs, tests), `client/` (Preact dashboard), `docker/` (scan and retry image), `systemd/` (the two user timers). Nothing on this branch reads it |
| `crates/` | The Rust app: `kangaroo-core`, `kangaroo-db`, `kangaroo-protocol`, `kangaroo-scan`, `kangaroo-engine`, `kangaroo-brief`, `kangaroo-cli`, `kangaroo-server` (the menu-bar agent that owns the engine and SQLite), `kangaroo-app` (the GPUI client) |
| `assets/` | The kangaroo mark: `make-icons.py` draws it, and the two PNGs are the menu-bar glyph and the dock tile |

## How a day runs

1. **Scan, Monday to Friday at 09:00, 13:00 and 17:00.** `kangaroo-server` owns the scheduler and
   runs the scan: sweep if stale, scan five per tier, then mark reported. Each slot takes an
   exclusive `flock` on `data/state/.scan.lock`, so a manual run and a scheduled run never
   overlap. A missed slot waits for the next one.
2. **Retry and prune, by hand.** `kangaroo retry` re-checks only the Workday boards whose backoff
   has come up, then `kangaroo prune` after a clean run. Prune removes boards that are structurally
   dead, that is a Workday 404 or 422 from a wrong career-site name. Prune appends each removed key to
   `workday_tombstones.yaml`, so the next harvest does not add it again. Delete a tombstone line
   by hand to let a board back in.
3. **Apply, by the candidate.** The agent reads the posting, rules on the fit, and returns the
   answers and the gaps. It does not submit.

There is no agent in the scan loop. A scan cannot score postings or draft text. The app shows
the deterministic keyword score from `kangaroo-core`.

## Profile and setup

The search belongs to the user, not to the repository. `data/profile/profile.yaml` is the
source of truth: the candidate and resume, the role kinds and levels, the current city,
work arrangements and relocation answer, the remote country policy, the salary range and
per-country work authorization and sponsorship. The core crate
turns it into the filter document the scan already reads
(`kangaroo_core::profile::Profile::to_filters`), so titles, tiers, level rules and the entry
score bonus have one implementation and one YAML shape.

- **First run shows the wizard.** With no completed profile the window is a five-step setup:
  You, Roles, Places, Pay & eligibility, Review. It covers the navigation column and hides the
  scan controls. Finishing writes the profile and the resume, then opens Postings. The progress
  bar and numbered stepper sit above the fields at every width; visited steps are clickable but
  future steps cannot be skipped. Return advances a field (or adds a title/city chip), and
  Command-Return advances from anywhere; both share one handler with the Back/Next/Finish
  buttons. The footer stays below the scrolling card, and the panel holds focus after a step
  change so the new question is announced. The About you step takes a PDF or DOCX file and
  extracts its text on the Mac, and collects a personal site and LinkedIn URL; it has no skills
  field and no paste box. No step has a subheading, and no field has a caption below its label;
  only an error is drawn under a control. The card and the progress bar keep one fixed width
  (and the card one fixed height) on every step; only the card's body scrolls when its fields
  overflow. Places asks the current city through a searchable text picker: the candidate types
  a city and matches one real row from the bundled `cities15000` gazetteer, never a metro alias
  like "Greater Vancouver". The other three answers use the same cards: how they want to work
  (Remote / Hybrid / In person, multi-select), the Canada-vs-US remote split when Remote is
  chosen, and whether they will relocate. Radius is not asked here — it
  belongs to the search and filtering flow. Relocation sets `accept_any_location` in the filter
  document, so location stops being a reason to drop a posting. Pay asks for a salary range
  (minimum and optional ceiling in CAD or USD) and per-country answers: authorized to work in
  Canada and/or the US, sponsorship needed in Canada and/or the US, and TN eligibility. There
  are no company or title exclusion fields. The scan still filters on the range's minimum;
  the ceiling is carried into the filter document for the brief.
- **After that the same fields are a page.** Profile sits under System and saves in place.
  Its four section boxes are collapsible via a keyboard-operable header with a chevron and
  `aria-expanded`; the wizard's boxes never collapse. The two views share one form, so they
  cannot drift. Save is disabled until a field changes
  and while a write is in flight; its own status sits beside it. The write is acknowledged by
  `EngineEvent::ProfileSaved`, so nothing is reported as saved before the server confirms it.
- **Errors live with the field.** Validation names the field it belongs to; the message is
  drawn under that control, announced as an alert, and focus moves to it. Hints sit under their
  label rather than after the control, where they would read as the next field's caption.
- **Custom button-role controls are keyboard-operable.** Step markers and chip removals are
  tab stops and answer Enter and Space; future steps are plain status markers, not buttons that
  ignore a press. Short visible choices (country, currency) use `RadioGroup` rather than
  primary-coloured toggles.
- **Size and spacing come from one rem scale.** `kangaroo-app/src/tokens.rs` holds the few
  dimensions GPUI's own helpers do not name; raw `px(...)` is left only for physical chrome
  (hairlines, window bounds, traffic-light inset).
- **A profile file beats `filters.yaml`, complete or not.** An unfinished profile has no
  places and therefore matches nothing; it never quietly borrows the old rules. Only a
  workspace with no profile at all reads `filters.yaml`, and that path is for the command
  line on old data.
- **The scheduler waits for setup.** A scheduled slot does not scan while the profile is
  incomplete, so the table cannot fill with another search's postings.
- **Places come from a catalog plus free text.** `kangaroo_core::places::METROS` holds the
  metro areas with their suburbs and their lookalike names (Richmond BC, London ON). A custom
  city matches that name only. The profile copies the resolved place, so a catalog edit does
  not move a user's criteria.
- **The place logic is North American.** The catalog, the metro provinces and states, and
  the remote country rules cover Canada and the United States. A custom city picks one of
  those two countries. A posting outside both is dropped. Ingestion now normalizes each
  posting's raw location into city, region, country, coordinates and a remote flag, using
  the bundled GeoNames `cities15000` subset in `crates/kangaroo-core/src/gazetteer.rs`
  (data © GeoNames, CC-BY 4.0). The parse lives in `locations.rs`; no network call is made.
- **Roles are two questions.** The Roles step first asks for one broad kind from
  `kangaroo_core::roles::ROLE_KINDS` (Software engineering, Lab, Healthcare, Engineering,
  Animal welfare, Finance, Sales, Marketing & comms, Operations, Policy, Education, Legal, HR,
  Creative, or "Other — I'll type titles"), then for the areas inside that kind from
  `ROLE_FAMILIES`. Both questions use the same selectable cards; Q2 is multi-select and
  shows every area of the chosen kind. Q2 and the exact-title field do not exist until Q1
  is answered; changing the kind clears the areas. Levels use the same cards and are also
  multi-select; the age field reads "Ignore postings older than _ days". Data and ML stay
  inside Software engineering. The level gate is software-only. A profile still stores only
  family keys, and typed titles alone can finish setup; no kind, area, title, level or salary
  floor is preselected. The old unconditional title kills (`technician`, `nurse`) are gone;
  `exclude.titles` is the candidate's own list.
- **The job boards follow the profile.** `sources_document` replaces the `jobbank` location
  and search strings, plus the `linkedin` keywords and the `workday`/`jsonboards`/`icims`
  query words under `ats_boards`, with strings derived from the chosen roles. The new-grad
  feeds, Remotive and Work at a Startup still carry their own software defaults.
- **A finished setup is a timestamp.** `onboarding.completed_at` marks the profile as in use;
  remove it (or press "Walk through setup") to see setup again.

## Sources

Seven sources are on in `data/config/sources.yaml`: `jobbank`, `newgrad_list`, `newgrad_json`,
`ats_boards`, `startups_gallery`, `workatastartup`, and `linkedin`.

- **Age comes from the publish field, never `updated_at`.** A board touches `updated_at` at
  every rescore, so an old posting can read as fresh. Use Job Bank's posted date, Greenhouse
  `first_published`, Lever `createdAt`, or Ashby `publishedAt`. `max_age_days` is 7.
- **`newgrad_list` reads a derived file, so it cannot see a close.** The Simplify repo builds
  its `README.md` from `listings.json` and moves closed postings into collapsed blocks that
  still hold a full table. `newgrad_json` carries `active`, `is_visible` and `date_posted`, so it
  is authoritative. Keep both, and collapse the overlap once, at the merge point, by the ATS
  signature of the apply URL.
- **Never filter the new-grad feed on `category`.** The strings are inconsistent, so an
  allow-list drops roles without a message.
- **Workday is the largest source.** It lives in `workday_boards.yaml` as tenant, `wd` number
  and career site. The scan reads the first page only, because the board API is date-sorted and
  carries a real publish field. The source applies its own basic filter first: engineering
  titles, Canada or US, posted within 7 days.
- **Seven JSON vendors share one shape** in `json_boards.yaml`: Workable, SmartRecruiters,
  Rippling, BambooHR, Recruitee, Breezy and Teamtailor. Rippling and BambooHR publish no date
  anywhere, so their rows carry `age_days: None` and `date_missing: True`. Never present such a
  row as fresh. Each board leaves a health row keyed `vendor|slug`.
- **A vendor's country field beats the location text.** SmartRecruiters returns a bare ISO
  code, and those codes collide with US state abbreviations. Use the structured field.
- **Workday throttles by IP.** Keep the worker pool at 16. Retry a failed board page three
  times, and print the count of boards that still failed.
- **`startups_gallery` reveals employer boards.** Each card deep-links to the employer ATS, so
  the scan harvests the slug into `sg_boards.json`. Run `probe-ats` to add those boards to
  `ats_boards.yaml`. The probe drops a board only after two consecutive failures.
- **A level-II title is gated, not excluded.** Report one only with a strong, named fit, that is
  the two or three main requirements and the past work that meets each. Otherwise write one line
  under "Left out". Level III and L4 sit above level II. A range that includes level I counts as
  level I.
- **Location tiers set the order:** vancouver, seattle, toronto, sf_bay_area, remote_canada,
  remote (US or anywhere), rest_of_canada. A Canada posting that matches no metro and is not
  remote lands in rest_of_canada; anything else unmatched is dropped. Keep a US posting and flag
  it. `--per-tier N` caps each tier in the printed list only. The scheduled scan uses 5.

## Commands

Do not run the archived Python workspace from this branch. `make` targets build the Rust app.

`kangaroo-server` is a menu-bar agent. It owns the engine, `data/state/kangaroo.db` and the
scheduler. Its status item shows the kangaroo mark, not a word.
`kangaroo-app` is the GPUI window; it talks to the server over `data/state/kangaroo.sock` and
never opens the database. The app starts a sibling server when none answers. The backend port has
every source except iCIMS, the scan pipeline, board health, sweep, retry, prune, probe, harvest and
the brief engine. Read `REPORT.md` for the state.

| Command | Does |
|---|---|
| `make run-server` | Run the menu-bar server in the foreground |
| `make run` | Build both binaries and launch the desktop app |
| `target/debug/kangaroo scan --db FILE [--source ID] [--json]` | Run one scan |
| `target/debug/kangaroo sweep --db FILE [--limit N] [--dry-run]` | Sweep Workday into the cache |
| `target/debug/kangaroo retry --db FILE [--force] [--dry-run]` | Re-check the boards that failed |
| `target/debug/kangaroo prune --db FILE [--dry-run]` | Remove structurally dead Workday boards |
| `target/debug/kangaroo probe-ats --db FILE [--report]` | Probe ATS slugs, rewrite `ats_boards.yaml` |
| `target/debug/kangaroo harvest workday\|jsonboards --db FILE [--report]` | Rebuild a board list from the feed |
| `target/debug/kangaroo import --from DIR --db FILE` | Import a Python state directory |

`--source` takes an id from `sources.yaml`: `jobbank`, `newgrad_list`, `newgrad_json`,
`ats_boards`, `startups_gallery`, `workatastartup`, `linkedin`, `remotive`. A wrong id matches
nothing and exits clean, which looks like a quiet day. `--source ats` is wrong and
`--source ats_boards` is right.

## Dashboard

`kangaroo-app` is the desktop window. It holds no state and opens no database. Each window asks
`kangaroo-server` for a `Snapshot` after it connects, then applies the events that follow, so two
windows agree. The server broadcasts every event to every client.

The window is a pipeline in three stages, in the navigation column, grouped under Pipeline with
the count at the end of each row. A posting with a brief leaves Open for Shortlisted. An applied
posting moves to Applied. No row is in two tabs. A failed brief stays in Open, so the next press
retries it.

The title bar is drawn by the app: the wordmark, the current section, the scan state and the
scan button. AppKit keeps only the traffic lights, placed at the left of that bar.

The navigation has Pipeline (Postings, Shortlist, Applied) and System (Health, Profile,
Settings). Profile edits the same search that setup asked for.

The table draws date, location, company and title. The location is the tier label from
`filters.yaml`, so every row reads as one of the seven ranked locations, and the filter offers
only those seven; the panel shows the posting's own location text. A row click opens the detail
panel on the right, and `Esc` closes it. The panel asks for `PostingDetail`, which carries the
cached text, the salary and keyword fields, and the brief. In the Open tab a column of ticks
marks rows for one batch brief.

The page size follows the window height, not a fixed count: the app divides the space left by
the chrome by the row height, so the table never ends in blank space.

The window is Slate: `#F7F7F7` page, `#FFFFFF` card, `#E4E4E4` hairline, `#171717` text,
`#6B6B6B` muted text, `#3F7D73` teal for actions, `#B4793A` amber as the second voice.
`crates/kangaroo-app/src/theme.rs` holds those six colours twice — once for the light page, once
for the dark — and mixes every other token from two of them. The dark tint lifts the teal and
makes the accent's label near-black, because both would otherwise lose contrast.

The tint is chosen in Settings under Appearance. The choice is saved through `SaveSettings`, and
the dashboard snapshot carries the stored settings back, so the next launch opens in the same
tint; `--tint light|dark` overrides it for one run.

The primary accent marks only what the reader can press and where they are: the primary buttons,
the active navigation row's mark, icon and count, a ticked checkbox, a selected row's border, an
empty state's icon, and focus. Headings take the text colour. The second accent is spent on the
Shortlist row and the brief it holds. Status colours carry meaning, so each tint states them
instead of deriving them.

## Rules

- Never submit an application without explicit approval for that batch.
- Never invent a fact about the candidate. A missing answer becomes a question, marked UNKNOWN.
- Never answer a voluntary self-identification survey unless the candidate asks. Record his
  words exactly when he does.
- Never defeat a bot check. Hand the CAPTCHA or the code to the candidate.
- Never type a password. Account creation and sign-in belong to the candidate.
- Never automate LinkedIn or Indeed as the candidate. The scan may read the public guest list.
- For US and out-of-town applications use the confirmed values: work authorization Yes,
  TN-eligible, no sponsorship needed, willing to relocate Yes. Outside Metro Vancouver use
  `located_in_listed_city_other`.
- Outreach is complete. The candidate said: "i've completed outreach and any drafts will remain
  unsent". Write no draft and send nothing unless he asks for one message.
- Outreach is email only. Use only an address that the posting, the employer board, or a public
  source gives verbatim. Never guess a pattern. Keep the volume cap.
- Log every outbound message in `data/state/outreach.jsonl`.
- Look for new sources, and adopt each one for the long term. Adoption takes four steps: a
  module in `crates/kangaroo-scan/src/sources/`, a row in `sources::build`, a block in
  `sources.yaml`, and a row in `source_candidates.md`. If the source reveals employer boards, run
  `probe-ats` too. A feed that hands over boards is half-used until that probe runs.
