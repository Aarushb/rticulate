# stataccess Technical Specification

Status: **ACTIVE**, planning gate passed and M0 bake-off closed 2026-09-30. Final stack: **wxDragon (Rust + wxWidgets 3.3.3), R engine, Prism speech** (owner decision, section 1.1). Implementation underway. Research backing: [`docs/research/`](research/); bake-off evidence: [`spikes/m0/REPORT.md`](../spikes/m0/REPORT.md).

---

## 1. Stack decision

**Final (owner decision, 2026-09-30, after the M0 bake-off): wxDragon (Rust + wxWidgets 3.3.3, statically linked) for the GUI, Python nowhere in the product, R 4.x as an external persistent worker process.** The bake-off built the same prototype in both finalists and measured them (full evidence: [`spikes/m0/REPORT.md`](../spikes/m0/REPORT.md)): PySide6 won the structural UIA criteria (native Grid/Table patterns versus none in wxGrid), wxDragon won memory (88 vs 519 MB), packaging (one static exe versus a 100-200 MB bundle), and matched Qt under the owner's NVDA by ear. The owner chose the lightweight stack and accepted the Narrator-on-grid limitation (PRD A2 amendment), with the later-fix plan in section 1.4.

| Layer | Choice | Why |
|---|---|---|
| GUI framework | **wxDragon 0.9.x** (Rust binding, bundles wxWidgets 3.3.3 statically) | Owner-verified NVDA experience parity on the grid; native controls carry Microsoft-maintained accessibility; accessibility layer developed by blind and NVDA-community developers; static single-exe packaging; permissive license (no LGPL program). Known and accepted: wxGrid has no UIA patterns (section 1.4); 0.x churn (versions pinned). |
| Language | **Rust** (stable, MSVC toolchain) | Small self-contained binaries, no runtime to freeze; the owner's preference for lightweight native programs. |
| Statistics engine | **R 4.x as an external persistent worker process** | Only option covering the full procedure list without gaps (two-way repeated-measures and mixed ANOVA with sphericity corrections, Games-Howell, logistic diagnostics, reliability), verified package by package in research/stats-engine.md section 10. Generated syntax is real R, which transfers to coursework. User-installed R over stdin/stdout is mere aggregation per the FSF GPL FAQ, so the app stays MIT. |
| Engine protocol | **Line-delimited JSON over the worker's stdin/stdout**; Arrow IPC (Feather) files for data + JSON metadata sidecar; CSV fallback during early development | No socket server in the critical path (Rserve stays an upgrade path). Stateless Rscript mode remains available so the whole analysis layer is CI-testable without a GUI, and so the protocol stays engine- and language-agnostic (which already absorbed one GUI pivot and the SPSS engine plan). |
| Screen reader speech | **Prism via the `prismer` crate**, wxDragon's `live-region` crate for transient status; UIA Notification and NVDA controller client paths preserved as independent fallbacks | The directives' default, confirmed by research and by Paperback's production use. Wrapped behind one internal module because Prism is 0.x software. |
| Results rendering | **HTML in wxWebView (Edge/WebView2 backend)**, with a native results renderer as fallback | Owner's design, validated in M0: both stacks rendered identical web tables (same engine). Guards (non-negotiable): explicit Edge availability check at startup, never the silent IE fallback; bounded `set_page` shell with incremental `run_script` appends; announcements via Prism/native, never in-page ARIA live regions (NVDA bug #19329); results pane is a single deliberate tab stop (WebView2 eats accelerators while focused, wx #24786). |
| Plots | **ggplot2 to SVG (svglite) + PNG** in the worker; every plot also returns a structured description object and its plotted values as a table | Same pipeline JASP standardized on; SVG keeps text for tactile/embossing export; augmented-SVG exploration (DIAGcess lineage) delivers into the results web view. |
| Testing | **Rust tests** (codec, supervision, golden files), **R golden-file harness** (stateless mode), **pywinauto in UIA mode** (live accessibility-tree assertions), Accessibility Insights for manual verification | Directives' requirement: drive the platform accessibility tree directly. Grid cell semantics under UIA are exempt per the A2 amendment (section 1.4); everything else (roles, names, states, focus, keyboard) is UIA-asserted. |
| Packaging | Rust path: **static single exe** (wxWidgets and libwxdragon link statically; Paperback ships a ~10 MB signed installer on this exact stack). Python path: **PyInstaller** onedir plus installer. R detection via registry + first-run wizard either way | section 9. |

### 1.1 GUI stack decision record: the bake-off

**OUTCOME (2026-09-30): wxDragon selected by owner decision after measurement.** Both finalists were built and measured (evidence: [`spikes/m0/REPORT.md`](../spikes/m0/REPORT.md)): PySide6 won the structural UIA criteria; wxDragon won memory and packaging and matched it under the owner's NVDA by ear. The owner chose the lightweight static-exe stack and accepted the Narrator-on-grid limitation (section 1.4). This section is preserved as the decision record; the reasoning below stands, with the bake-off's measurements appended where they settled open questions.

The project owner challenged the first draft's dismissal of the Rust-plus-wx path, correctly: wxDragon had been missed by a search error, and a fair reading of the evidence promotes it. The decision now rests on a measurable question, and the two finalists' risk profiles are near-perfect mirrors.

**Why wxDragon leads the bake-off:**

1. **Standard controls get Microsoft's own accessibility implementations.** wx's buttons, text controls, combos, list boxes, trees, list views, notebook tabs, and menus are real Win32/common controls (`BUTTON`, `EDIT`, `COMBOBOX`, `LISTBOX`, `SysTreeView32`, `SysListView32`, `SysTabControl32`, native menus; verified in wxWidgets MSW sources). The screen reader talks to code Microsoft maintains, which NVDA, JAWS, and Narrator have tuned against for decades. Audacity is the track record: years of real blind use, native parts fine, gaps concentrated in custom-drawn parts.
2. **The binding is developed by our user population.** wxDragon's accessibility layer was built by Quin Gillespie (trypsynth, completely blind developer at Pneuma Solutions, author of the Prism Rust binding) and Leonard de Ruijter (NVDA Council member): the wxAccessible bridge, per-widget accessibility label/description/value setters, VoiceOver helpers, and correctness fixes to the accessible callbacks. Paperback (paperback.dev), an accessibility-first ebook reader on wxDragon by the same developer, ships as a signed ~10 MB static installer advertising full screen reader accessibility. That is an existence proof no other Rust GUI stack has.
3. **Packaging and licensing fit the owner's requirements directly**: static single-exe distribution with no runtime dependency story, wxWidgets' permissive license (no LGPL compliance program), no Python runtime to freeze.
4. **It bundles wxWidgets 3.3.3**, which includes the wxGrid accessibility work (landed 3.3.0, June 2025, tuned against JAWS and NVDA behavior) and the wxStyledTextCtrl screen reader support (3.3.2).

**wxDragon's specific risks (the bake-off's test list):**

1. **The editable data grid at scale.** wxGrid is custom-drawn, its accessibility is MSAA-only (no UIA Table/Grid patterns; UIA clients see it through the lossy MSAA-to-UIA proxy), and wxDragon does not yet bind wxGridTableBase, so a large virtual grid would ride the default string table. The HTML results decision narrows this risk to the editing surface only: the read-heavy tables, where announcement quality matters most and where users spend their reading time, move to the web view where the toolkit stops mattering. What remains wx-specific is data entry and keyboard navigation at scale, still a real test. If unusable, the mitigations are wxDataViewListCtrl virtual mode (bound, demoed) or contributing the GridTableBase binding upstream (the project merges community PRs same-day).
2. **No wxAcceleratorTable binding** (menu mnemonics and `on_char_hook` cover most of the need; dialog-level accelerators need a workaround).
3. **wxStyledTextCtrl is behind a non-default cargo feature**, and its accessibility works via the Scintilla classname trick: NVDA and JAWS apply their own Scintilla drivers; Narrator is weak there.
4. **0.x churn and bus factor** (breaking changes in recent releases; lead maintainer carries 52% of commits, mitigated by the accessibility community's ecosystem lock-in).

**Why PySide6 is the runner-up and stays fully alive:**

1. **The grid and editor semantics are more modern today.** Qt's Windows UIA plugin (verified in qtbase source) exposes Grid, Table, GridItem, TableItem, and Text providers on standard item views; `QAbstractTableModel` is virtualized by design, so 100k rows is the framework's happy path rather than a stress test.
2. **Mature bindings and tooling**: QScintilla, QAccessibleAnnouncementEvent (6.8+), pywinauto testing symmetry.
3. It remains the fallback if wxDragon's grid fails its test, and the costs that made it the original #1 recommendation are unchanged: LGPLv3 compliance duties, 100 to 200 MB frozen bundles, and an accessibility story that trusts Qt's bridge everywhere rather than the OS for native controls.

**The claim that triggered this re-ranking, resolved with evidence** (full analysis: research/native-vs-bridge-a11y.md): the owner's architecture was right that a native-widget UI leaves Prism nothing to do except non-focus and background events. The correction: Qt's bridge also announces focused-control state changes (toggle, selection, value) automatically with zero app code, proven by JASP's 2026 UIA-event performance fix, so the Prism set is essentially identical in both stacks; and the labeling burden is materially equal, since NVDA's guiHelper exists precisely because wx requires explicit label association too. The real difference concentrates exactly where the product's risk sits: custom-drawn widgets (the data grid, the code editor), where wx is MSAA-only and young while Qt ships UIA Table/Grid patterns today. The bake-off measures that difference directly instead of guessing at it.

**Where the race stands after the HTML results decision.** The web view adoption removes most of what made Qt the original #1. The deciding axis was screen reader experience, and that axis now splits as: standard controls favor wx (Microsoft-maintained implementations versus Qt's bridge); reading results is a tie (the same HTML in a web engine on both paths, and NVDA even ships a dedicated wxWebView handler); the editable grid and code editor favor Qt on paper (UIA Table/Grid and Text patterns versus MSAA-only wxGrid and the Scintilla classname trick), but their usage is editing rather than reading, and the M0 measurements decide whether the paper difference matters in practice. The remaining differentiators are mostly not accessibility: wx wins packaging (single static exe), licensing (no LGPL program), and user-community alignment; Qt wins binding maturity (PySide6 is decade-stable, wxDragon is 0.x), development velocity, and macOS accessibility depth. Honest current read: with the web view adopted, wxDragon is the probable winner if it passes the M0 grid, editor, and accelerator tests; the bake-off now exists to confirm that against reality rather than to keep the runner-up's hopes alive, and the kill criteria are the only thing that can flip it.

### 1.1.1 Historical note: the Python justification (superseded)

Recorded for completeness because the owner explicitly demanded justification if Python were ever chosen. Python is not in the product after the bake-off; the arguments below would have applied only on the Qt path:

1. **The app's numerics are not in Python.** All computation happens in the R worker; Python would have been UI plumbing only.
2. **Screen reader interop is not interpreter code**: Qt's C++ UIA provider layer owns announcements; Prism ships official Python wheels.
3. **Packaging weight is the real cost and it is bounded**: 100 to 200 MB frozen bundles, accepted only if Qt had won the bake-off on a11y evidence. It did not.

### 1.2 Rejected, with reasons preserved

- **wxPython 4.3 / wxWidgets 3.3**: the same wxWidgets foundation as wxDragon but through Python bindings. Lost to wxDragon on packaging (PyInstaller plus wx DLLs versus one static exe), on the freshness of the 4.3.x bindings (first release wrapping wx 3.3.x shipped July 2026), and on the a11y community's center of gravity, which is demonstrably in the wxDragon ecosystem (Paperback, live-region, prismer's author). If the GUI lands on Python, revisit wxPython against PySide6 under the same bake-off checklist.
- **.NET 8 WPF**: objectively the strongest Windows grid a11y (UIA-native `DataGridAutomationPeer` with `ITableProvider`). Lost on being Windows-only; the PRD's macOS/Linux commitment is real. Becomes the deep fallback if both finalists fail their tests.
- **Tauri v2 + ARIA web UI**: web-class a11y and the best raw grid UX, but two shell-level NVDA-breaking regressions in its tracker (one fixed with feature flags in 2026, one open) and JS-only menus with no native mnemonics. The web path's structural advantage (NVDA's web table support) does not outweigh shell risk for an app whose product promise is reliability under screen readers.
- **Electron**: same content-layer story as Tauri with a heavier shell; no advantage over Tauri on a11y, worse on resources.
- **Rust GUI stacks other than wxDragon** (egui, iced, Slint, gtk4-rs) and **Go** (Fyne, Gio): unchanged verdicts from research/gui-frameworks.md. iced has no merged accessibility; egui lacks Windows mnemonics (open issue #429) and has no proven grid story; Slint carries license friction and open NVDA focus/latency bugs; Fyne is roles-only on Windows; Gio shows no evidence of support. None of these has wxDragon's accessibility-community development, native-widget foundation, or shipped a11y existence proof.
- **Python in-process stats (numpy/scipy/pandas/statsmodels/Pingouin)** as the engine: verified gaps land exactly on the graduate surface (Pingouin mixed ANOVA is one within x one between factor only; statsmodels `AnovaRM` lacks sphericity corrections and between effects; logistic diagnostics need hand assembly), and statsmodels/Pingouin idiom does not transfer to R-taught coursework. research/stats-engine.md section 5.
- **Pure Rust engine (statrs)**: distributions and a few tests only; ANOVA, regression, post hoc, reliability all hand-built. Reimplementing statistics is the correctness risk this project exists to avoid.
- **PSPP as engine**: no stable embedding API, structured output limited to document formats. Revisited only as an SPSS-syntax exporter.

### 1.3 SPSS support: second syntax, second engine (owner decision, 2026-09-29)

A course in the owner's program uses SPSS, so both syntax worlds are committed scope, not a someday feature. The architecture already supports this: dialogs emit parameters against an analysis registry, and syntax is a serializer over that parameter tree. The plan, in order:

1. **R first (v0.1)**: the R worker is the primary engine; every dialog generates real, executable R.
2. **SPSS syntax generation next (immediately after v0.1)**: a second serializer over the same parameter tree emits SPSS syntax per dialog, attached to each result beside the R code. Generated SPSS syntax is valid in real SPSS, which is the guaranteed path for coursework: even before anything executes it in-app, a student can paste it into their course's SPSS and run it there. This is the SPSS "Paste" pattern in reverse, and it reuses the same codegen ownership rule (the engine layer owns generation, so shown syntax stays truthful).
3. **PSPP-backed execution by v1.0**: PSPP runs SPSS syntax from the command line and is the only free SPSS-syntax engine. It becomes a second engine behind the same LDJSON protocol (the protocol was deliberately made engine-agnostic; a PSPP worker wraps the `pspp` binary per analysis batch). Known constraint from research/stats-engine.md: PSPP's output is document-shaped (HTML/text) rather than a typed results API, and its procedure coverage is incomplete, so the PSPP engine parses its HTML output into result blocks for the procedures it covers (descriptives through GLM, the common course surface) and reports "generation only, no in-app execution" for the rest. Real SPSS installation is never required or assumed.

`.sav` import needs no new work: it is already v0.1 scope via `haven` on the R side.

### 1.4 Narrator on the data grid: recorded limitation and later-fix plan

Owner decision, 2026-09-30 (PRD A2 amendment). wxGrid exposes no UIA Grid/Table patterns (measured, spikes/m0/REPORT.md), so Narrator cannot navigate the editing grid with cell semantics; NVDA and JAWS can and do, through wxWidgets 3.3's MSAA accessibility, verified by the owner by ear. The owner accepts the Narrator loss in exchange for the lightweight static-exe stack. Scope of the loss: the editing grid only. Menus, dialogs, buttons, and the entire results pane (a WebView2-hosted web document) work under Narrator today.

The later-fix plan, in order of preference, recorded so "later" has a shape:

1. **In-app HTML editing grid** (preferred when the need becomes real): move the editing surface into an ARIA grid inside the same WebView2 pane, virtualized, keyboard-driven, with edits flowing to Rust through the existing script message handlers. Narrator reads web grids excellently; the infrastructure (bounded `set_page`, incremental `run_script`, custom scheme serving) is already validated in M0; the UIA test harness can assert it because it is the Chromium tree. Cost: a serious but fully owned web-component build (100k-row virtualization, focus management, editing semantics).
2. **Upstream wxWidgets UIA provider** (someday contribution, not committed): implement `IRawElementProviderSimple` plus Grid/Table/Value patterns in C++ inside wx's MSW backend, answering `WM_GETOBJECT` directly instead of relying on the MSAA-to-UIA proxy; Qt's qtbase `uiautomation` plugin is the public design reference. Weeks-to-months of expert C++ plus upstream review; benefits every wx application, not just this one. wxDragon would pick it up automatically through its pinned wxWidgets download.

## 2. Architecture

### 2.1 Process model

```
+------------------------------------------------------------+
|  stataccess GUI process                                      |
|  (wxDragon/Rust or PySide6/Python, per the M0 bake-off)      |
|                                                             |
|  Main window                                                |
|   Data view      Analyses        Output view    Syntax view |
|   (editable      (menu bar +     (HTML results   (code      |
|    grid +         dialogs via     pane in an      editor +   |
|    variable       DialogBuilder)  embedded web    console)   |
|    model)                         view + tree)               |
|                                                             |
|  Session state: dataset handles, options, history, projects |
|                                                             |
|  AnalysisClient ----+  SpeechManager  KeyboardMap           |
|  (LDJSON codec,     |  (Prism wrapper,  (F1 cheat sheet,   |
|   request queue,    |   policy table)    accelerators)       |
|   cancellation)     |                                       |
+---------------------+---------------------------------------+
                      | stdin/stdout, newline-delimited JSON
                      | data via Arrow IPC files in session dir
                      v
+------------------------------------------------------------+
|  R worker process (persistent, one per app instance)        |
|                                                             |
|  loop: read request -> dispatch -> emit progress lines      |
|        -> emit result blocks (tables, plots, notes,         |
|           spoken_summary, syntax) -> flush                  |
|                                                             |
|  Packages: jsonlite broom haven readxl car emmeans afex     |
|  effectsize PMCMRplus psych nortest lmtest ggplot2 svglite  |
|                                                             |
|  State: loaded datasets (by handle), fitted models (by id)  |
+------------------------------------------------------------+
```

One R worker per app instance. Requests are queued and executed one at a time (R is single-threaded); progress and results stream back as lines while a request runs. Crash detection: if the worker's stdout closes, the client reports it, restarts the worker, and re-primes loaded datasets from session files. Idle workers shut down after a configurable timeout and relaunch on demand. Cancellation is cooperative: the worker checks a flag between statements inside long-running analyses.

The GUI never writes R code. It sends an analysis id plus typed parameters; the worker builds the call, deparses it, and returns the exact code with the results. That single rule (R side owns code generation) is what guarantees the code shown is the code that ran, and it is the R Commander model verified in the research.

### 2.2 Repository layout

```
stataccess/
  docs/               PRD, this spec, research/
  src/stataccess/
    app/              entry point, main window, workspace state
    ui/               main window regions, dialogs, DialogBuilder,
                      keyboard map, shortcut reference dialog
    engine/           AnalysisClient, LDJSON codec, worker
                      supervision, session data files
    analyses/         typed parameter models per analysis (the
                      GUI half of the analysis registry)
    speech/           SpeechManager: Prism wrapper, policy table,
                      fallbacks (UIA notification, NVDA controller)
    resources/        icons (never icon-only), .rst Qt resources
  r/worker/           the R worker package: protocol loop,
                      analysis registry (R half), codegen, plot
                      description builders
  tests/
    engine/           golden-file tests (stateless Rscript mode)
    protocol/         LDJSON codec and supervision tests
    ui/               pywinauto UIA walk tests, per-dialog
                      role/name/state assertions, keyboard tests
    speech/           speech policy unit tests (what speaks,
                      what must never speak)
```

Python environment is uv-managed (`uv venv`, `uv pip install`); the Rust path is a cargo workspace with the same module boundaries and zero external installs beyond crates. R package versions pinned in `r/worker/DESCRIPTION`-style renv lockfile. No global installs, per project directives. The layout above is drawn for the Python path; the Rust path mirrors it one-to-one (`src/` becomes the workspace crates: `app`, `ui`, `engine`, `analyses`, `speech`).

## 3. Data model

A dataset is a table plus metadata. The GUI owns editing state; the worker owns the resident copy.

- **Variable metadata**: name, label (human-readable, announced instead of the name when present), type (numeric, integer, factor, character, date), factor levels with explicit order, measure role (nominal, ordinal, scale), user-defined missing values (imported from `.sav` via haven's tagged NA).
- **Session files**: one Arrow IPC file per dataset (`session/<id>.arrow`) plus one JSON sidecar (`session/<id>.meta.json`) carrying the metadata above. CSV round-trip is the debugging fallback behind a flag.
- **Handles**: GUI references datasets by integer handle and models by id; the worker keeps them resident so repeated analyses pay no reload cost.
- **Transformations** (sort, filter, compute, recode) are protocol operations, so they are recorded, undoable in v1.0, and emit syntax exactly like analyses do (`dplyr`-style or base R as the codegen target; decided at implementation, recorded in the registry).

## 4. Protocol (v1)

Newline-delimited JSON, UTF-8, one object per line. `v` field for version; every request carries an `id` echoed by responses. Examples condensed from research/stats-engine.md section 9.3, which is the reference.

- `init` / `init_ok`: worker reports R version, pinned package versions, and a capabilities list (the analysis registry). The GUI disables menus for analyses the worker lacks.
- `load_data {path, meta_path}` / `dataset {n_rows, n_vars, variables[]}`.
- `transform {op: "sort"|"filter"|"compute"|"recode", dataset, params}`: same shape as analyze; emits syntax.
- `analyze {analysis: "t_test.independent", dataset, params}` streams back:
  - `{done: false, progress: {step, pct}}` lines (stage milestones only; the GUI maps these to the progress bar and at most coarse spoken milestones),
  - then `{done: true, syntax, results[], spoken_summary}` or `{done: true, error {code, message, recoverable}}`.
- `eval {code}`: user-typed R from the syntax pane, with captured output; results flagged as user code.
- `cancel {target}`, `shutdown`.

Result blocks are one of:

- `table`: title, typed column specs (machine name, display label, type, format hint like `"p"` for APA p-values), rows. Rendered as a native grid; the label is what gets announced.
- `plot`: title, file path (SVG + PNG), plus `description` (chart type, axes, breaks, per-layer summaries like boxplot five-number summaries per group) and `data` (the plotted values as a table). The description drives the spoken/linear rendering and the accessible data table; the image is for sighted users.
- `note`: level (info, warning, error) plus text. A note may carry a suggested follow-up (e.g., Levene violated, one-click switch to Welch), which the GUI offers as a button, never as a modal.
- `spoken_summary`: one sentence per analysis, computed from the numbers by the worker (the same code that fills the tables), so UI and speech can never disagree with the math: "Independent samples t-test: t(57.8) = 2.31, p = .025; Cohen's d = 0.60, 95% CI [0.10, 0.87]. The treated group scored higher."

Error codes are a closed set (`E_VAR_TYPE`, `E_MISSING_PACKAGE`, `E_CONVERGENCE`, ...) so the GUI maps them to specific, human explanations instead of dumping R stack traces; full traces go to a log pane.

## 5. Accessibility architecture

### 5.1 Structure (the native layer; this is 90 percent of the product's accessibility)

- **DialogBuilder** (one class per GUI path; the guiHelper translation): every control is created with an explicit label association. Neither finalist auto-pairs sibling static text with its control (verified in research/native-vs-bridge-a11y.md section 4: NVDA's guiHelper exists because wx requires it, and Qt's `QLabel::setBuddy` is mnemonic-only, so Qt apps use `accessibleName`). On the wxDragon path that means `set_accessibility_label`/`set_accessibility_description` (wxDragon PR #158) plus layout helpers; on the Qt path, `accessibleName`/`accessibleDescription`. Reading-order construction so creation order equals tab order equals visual order; standard dismissal row (OK default, Cancel, plus Apply and Reset where meaningful) in the same place every dialog; list/tree/table views get a heading label above and absorb the dialog's resize space; no control is ever created without a name, enforced by the UIA walk test.
- **The data grid** (editing only; reading moves to the HTML results pane below): editable data lives in wxGrid (wxDragon path) or `QTableView` + `QAbstractTableModel` (Qt path). The webview decision shrinks this widget's blast radius: the read-heavy results tables, where MSAA-only announcements would hurt most, are HTML by default, so the native grid's remaining job is data entry and navigation. It is still tested at 100k rows in M0 (virtual `wxListCtrl` report mode versus `wxGrid` versus `QTableView`, by accessibility evidence).
- **Keyboard map**: menu mnemonics (`&`), accelerators for every frequent action, jump-to-pane shortcuts (e.g., Ctrl+1..4 for the four regions), F1 opens the shortcut reference dialog, which is the single place navigation instructions exist. No spoken or on-screen repeated instructions anywhere.
- **Focus**: dialogs open focus on the first interactive control; results landing never move focus; Escape and Enter behave per platform convention everywhere.
- **Event-traffic budget**: dialog construction batches widget creation (the JASP lesson: per-field UIA events on automation-heavy machines froze the app for tens of seconds); large trees are virtualized; the UIA walk test runs with Accessibility Insights attached to catch event storms.

### 5.2 Announcements (the programmatic layer; small and strict)

One `SpeechManager`, one active channel, chosen at runtime: Prism best backend for the running screen reader, else UIA Notification (in-app, focused only), else the platform native (macOS `NSAccessibility` announcement, Linux Orca `PresentMessage` via D-Bus), else nothing. SAPI/Speech Dispatcher exist only behind an explicit "no screen reader detected" mode, never auto-enabled.

What speaks (complete list; anything not here must not speak):

| Event | Channel | Interrupts? |
|---|---|---|
| Analysis started (e.g., "ANOVA started") | speech | no |
| Stage milestones on long analyses, throttled | speech | no |
| Analysis completed: `spoken_summary` | speech + braille (short) | no |
| Analysis failed: one-line reason | speech | no |
| Result count while focus stays in the dialog ("3 tables, 1 plot ready") | speech | no |
| Background completion while app unfocused | NVDA controller path / platform equivalent | no |

What must never speak (native widgets own these): focus movement, tab/pane switches, checkbox and radio state, combobox and list selection, button activation, progress bar percentages (NVDA reports per its own settings, beeps by default), dialog opening. The `tests/speech/` suite asserts both columns: every allowed event fires once, and none of the forbidden set produces a call into the speech module (the etiquette test is structural, not aspirational).

Completion announcements follow the research format: what finished, headline outcome, where to go next, no focus move, no interrupt. User-data-bearing speech is suppressed while the workstation is locked (NVDA controller client requirement).

### 5.3 Results reading model (the HTML results pane)

The output pane is a read-only HTML document rendered in the embedded web view. The markup carries the accessibility: every result table is a real `<table>` with `<caption>` (the table's accessible name: "Table 2: ANOVA of yield by treatment"), `<th scope="col">` column headers and row headers where applicable. This is what turns on NVDA's strongest navigation surface: `t` jumps between tables announcing caption and dimensions, Ctrl+Alt+arrows move cell by cell announcing the `th`-derived headers before each value, NVDA+F7 lists all tables and headings for direct selection. That header-announcing navigation has no native-grid equivalent on Windows, and it is "entirely dependent on the proper HTML" (Watson). Div-built grids and image-only results are prohibited (the Minitab Express anti-pattern).

Operational rules, each backed by a verified finding:

1. **Announcements never ride in-page ARIA live regions** (they are silent under NVDA in WebView2, open NVDA bug #19329). Completion and status speech goes through Prism or native UIA notifications (the Paperback `live-region` division), per the section 5.2 table.
2. **Focus moves only when the user moves it.** Completion speech does not steal focus (A7); the Ctrl+R-style jump moves keyboard focus to the new result's `<h2>` heading inside the pane, which is the user-initiated alternative to live regions and the reliable way to start browsing new results.
3. **The pane is a single tab stop with explicit enter and exit** (pane-cycling shortcut, e.g. F6), not a stage in the natural tab ring: WebView2 consumes menu accelerators while focused (open wx issue #24786), so app shortcuts are handled via the char hook. Browser accelerator keys are disabled (`enable_browser_accelerator_keys(false)`).
4. **Bounded content, incremental growth**: `set_page` loads a small shell document (CSS/JS inline or via a custom-scheme handler); each new result appends via `run_script`, never by re-loading a growing document (Paperback's documented engine lock-up on huge documents).
5. **Initial focus is set to a real element inside the document** after load, never left on the web view container (first focus can fail while the inner window initializes; NVDA's own `WxWebView` handler documents and works around this).
6. **The Edge backend is explicit and guarded**: `is_backend_available(Edge)` at startup; the silent IE fallback (wx's default when WebView2 is missing) is never accepted. Without WebView2, results render through the native fallback renderer (a simplified list/text rendering of the same results JSON), which doubles as the export/print path.
7. **Keep browse mode enabled and the pane non-interactive**: interactive controls (follow-up buttons like "switch to Welch") live in the native toolbar beside the pane, not inside the HTML, so NVDA never flips to focus mode mid-read. Merged-cell (`colspan`) summary rows are avoided in v0.1 tables until tested.
8. Export mirrors the pane: HTML export is a first-class output carrying the same structure tags (the jamovi lesson: HTML exports with structure, PDFs without).

The result tree beside the pane is native (the navigation outline, SPSS Viewer style); selecting a tree item scrolls the pane to that result's heading and moves focus there. Plot result blocks render the image plus its textual description plus a data table of the plotted values; the DIAGcess-style layered exploration (summary, then component, then element) rides on the same HTML in v1.0, with verbosity configurable in settings. The re-speak shortcut repeats the current result's spoken summary.

## 6. Syntax mode

- Syntax editor pane (QScintilla on the Qt path; wxStyledTextCtrl on the wx path; plain text control as the known-good fallback on either): run line or selection (Ctrl+R convention inherited from R Commander), send as `eval`, output captured into the Output pane flagged as user code.
- Per-result code panes show the worker-generated call for that result, copyable, and "send to syntax pane" as an editable starting point (the SPSS Paste affordance, where R Commander's always-on script meets a modern results view).
- **Syntax family selector: R and SPSS** (section 1.3). R is the default and executes in-app. The SPSS pane receives generated SPSS syntax from the same parameter tree, and executes through the PSPP engine from v1.0 for covered procedures, with a clear "generation only" marker on the rest.
- Command history pane with re-run.
- The editor's a11y (caret and selection announcement) is part of the M0 spike matrix; QScintilla vs wxStyledTextCtrl vs a plain `QPlainTextEdit` fallback is compared under NVDA (plain QPlainTextEdit is the known-good fallback since it is a standard Qt text widget).

## 7. Testing strategy (its own phase, per directives)

1. **Engine golden files**: every analysis runs in stateless Rscript mode against fixture datasets; outputs compared to golden JSON plus hand-verified textbook values (e.g., the classic sleep t-test pair). This is the correctness floor and runs in CI without any GUI.
2. **Protocol tests**: codec round-trips, worker supervision (kill, restart, re-prime), cancellation, error-code mapping.
3. **UIA walk tests (pywinauto)**: for every dialog, walk the live accessibility tree of the running app and assert role/name/state presence for every control, tab order matching spec, and zero unlabeled controls. This is the automated enforcement of PRD requirement A1 and runs in CI on Windows.
4. **Keyboard tests**: drive each dialog's full flow keyboard-only.
5. **Speech policy tests**: unit-level (SpeechManager policy table) plus a live test asserting no speech call occurs during focus/tab/selection events.
6. **Screen reader matrix (manual, documented)**: NVDA and Narrator minimum, per requirement A12, walking the acceptance-criteria flows; results recorded in the repo as a tested-matrix doc, re-run per release. JAWS demo when available.
7. **Performance**: 100k-row grid navigation timing with NVDA attached; event-traffic check with Accessibility Insights.

The testing phase deploys the actual app (installed build, not just dev mode), drives the real flows, and reports what broke, including anything merely suspicious, per directives.

## 8. Milestones

- **M0, bake-off (gates everything)**: build the same small prototype twice, once per finalist, and measure. Each prototype: an editable 100k-row grid with row/column headers (wxGrid on the Rust path, `QTableView` on the Qt path), the results pane as HTML in the embedded web view (wxWebView/Edge versus QWebEngineView) rendering a realistic marked-up results document, a code editor pane (wxStyledTextCtrl with the `stc` feature, versus QScintilla and plain `QPlainTextEdit` as a third option), and one dialog with labeled controls built via DialogBuilder. Walk both with NVDA and Narrator (JAWS demo when available) and Accessibility Insights: header announcements during arrow-key navigation in the editable grid; **NVDA browse-mode table navigation and header announcement in the actual web view embed, not a standalone browser** (NVDA uses its less-mature UIA path for embedded Chromium); focus hand-off at the native/web boundary; app accelerator behavior while the web pane holds focus (the wx #24786 class); cell-edit announcement; editor caret and selection reading; event traffic (the JASP freeze class); memory and fill time at 100k rows; WebView2 cold-start latency. Also smoke-test speech on each path (`prismer` plus wxDragon's `live-region` crate; `prismatoid`). **Kill criteria**: if a finalist's editable grid is unusable at scale or its announcements fail under NVDA, it is eliminated and the other wins by default; if the HTML embed fails its NVDA tests on one path, that path falls back to a native results table (virtual `wxListCtrl` versus `QTableView`), which is also measured so the fallback is known. If both pass, the decision weighs the secondary criteria (packaging, licensing burden, editor behavior, velocity) with the owner's preference as tiebreaker. Timeboxed: one to two weeks, timeboxed hard, because the runner-up is fully specified and not a restart.
- **M1, engine core**: R worker skeleton, protocol loop, `init`/`load_data`/`eval`, golden-file harness, crash-restart supervision.
- **M2, data**: CSV/TSV import, data grid UI, variable view, transform operations with syntax emission.
- **M3, first analyses end to end**: descriptives, t-tests, one-way ANOVA, correlation, chi-square; Output pane with result blocks, accessible tables, spoken summaries, progress and completion announcements.
- **M4, syntax mode**: editor, run, history, per-result code panes; SPSS syntax generation as the second serializer over the same parameter tree (generation only at this stage; execution follows via PSPP).
- **M5, regression family + charts**: linear regression with diagnostics, histogram/boxplot/bar/scatter/Q-Q with structured descriptions.
- **M6, packaging and release**: PyInstaller or static-exe build per the bake-off winner, R detection wizard, installer, LGPL compliance checklist on the Qt path, docs, VPAT-style self-assessment published.
- **v1.0 line**: the PRD's v1.0 scope, including the PSPP-backed SPSS execution engine and a macOS/Linux accessibility audit before the version label lands (the owner's cross-platform condition), phased after v0.1 feedback.

## 9. Packaging, install, licensing

- **R detection order**: HKLM/HKCU `Software\R-core\R` registry keys (documented in the R for Windows FAQ), then PATH, then standard install paths. Absent R: the first-run wizard offers to download and run the official CRAN installer, then installs our pinned package set from a CRAN snapshot (poset compiled binaries). We never redistribute R ourselves, keeping the MIT license clean (mere aggregation).
- **Rust path packaging (wxDragon wins)**: everything links statically (wxWidgets `wxBUILD_SHARED OFF`, libwxdragon static), producing a single self-contained exe with no wx DLLs; embed the Common Controls v6 / PerMonitorV2 / UTF-8 manifest as wxDragon's README documents (Paperback's ~10 MB signed installer is the reference implementation). No LGPL obligations; the wxWidgets license and Apache-2.0 binding are permissive. CI caches the wxWidgets build via `WXWIDGETS_DIR`/`WXWIDGETS_BUILD_DIR`; the first uncompared build compiles wxWidgets from source (the README's "prebuilt libraries" claim is stale).
- **Python path packaging (PySide6 wins)**: PyInstaller onedir, installer via Inno Setup or WiX, 100 to 200 MB accepted at M0 as the price of winning the bake-off. **LGPLv3 compliance checklist** (owned from day one, executed at M6): include Qt license text and notices; offer corresponding Qt source (point to official sources with version pins); document relinking instructions; keep the app's own code MIT; no static linking of Qt.
- **Prism**: pin binding versions (`prismer` or `prismatoid`); vendored fallback path documented (UIA Notification via comtypes, NVDA controller client) so a Prism breakage never removes announcements.
- **WebView2 runtime (web results pane dependency)**: the evergreen runtime ships with Windows 11 and the vast majority of Windows 10 machines, but not all (offline/LTSC images lack it). The app checks `is_backend_available(Edge)` at startup, never accepts wx's silent IE fallback, and falls back to the native results renderer when absent; a first-run prompt can offer the ~2 MB Microsoft bootstrapper as an upgrade path. The Fixed Version runtime (~250 MB) is out of scope.
- **Installer budget**: Rust path targets a single-digit-MB exe plus the R wizard (WebView2 runtime is the OS's, not ours); Python path 100 to 200 MB; R installed separately either way (about 80 MB plus packages). Documented in system requirements.

## 10. Open implementation questions (non-blocking; resolved during M0/M1)

1. QScintilla vs QPlainTextEdit for the syntax editor, decided by the M0 a11y comparison.
2. Transform codegen target: base R (maximal transferability) vs dplyr (readability); decided when M2 starts, recorded in the analysis registry.
3. Arrow IPC dependency for v0.1 vs CSV-only start; decided at M1 benchmark time.
4. `afex` license confirmation (expected GPL family, fine for aggregation but recorded) before the package set pins.
5. Cancellation granularity for long model fits (cooperative checks between statements, per the protocol sketch).
