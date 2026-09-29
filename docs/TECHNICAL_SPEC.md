# stataccess Technical Specification

Status: **DRAFT v0.1**, prepared for the planning gate review on 2026-09-29, companion to [`PRD.md`](PRD.md). Research backing: [`docs/research/`](research/). Nothing here is final until approved at the gate.

---

## 1. Stack decision

| Layer | Choice | Why this and not the alternatives |
|---|---|---|
| GUI framework | **Qt 6 via PySide6** | Only cross-platform toolkit with a verified native UIA implementation on Windows exposing Grid, Table, GridItem, and TableItem providers (read from qtbase source, `src/plugins/platforms/windows/uiautomation/`), which is the exact contract NVDA and JAWS use for cell-by-cell grid navigation with headers. First-class mnemonics and accelerators, model/view `QTableView` for the data grid, `QScintilla` for the syntax editor, `QAccessibleAnnouncementEvent` (Qt 6.8+) for in-app announcements. License LGPLv3, workable for an open MIT app with compliance duties (section 9). |
| Language | **Python 3.12+** | Follows from the framework (PySide6 is its idiomatic binding) and is explicitly justified against the owner's performance concerns in section 1.1. Managed with `uv` per project convention. |
| Statistics engine | **R 4.x as an external persistent worker process** | Only option covering the full procedure list without gaps (two-way repeated-measures and mixed ANOVA with sphericity corrections, Games-Howell, logistic diagnostics, reliability), verified package by package in research/stats-engine.md section 10. Generated syntax is real R, which transfers to coursework. User-installed R over stdin/stdout is mere aggregation per the FSF GPL FAQ, so the app stays MIT. |
| Engine protocol | **Line-delimited JSON over the worker's stdin/stdout**; Arrow IPC (Feather) files for data + JSON metadata sidecar; CSV fallback during early development | No socket server or client library in the critical path (Rserve stays an upgrade path; the message schema is transport-agnostic). Stateless Rscript mode remains available so the whole analysis layer is CI-testable without a GUI. |
| Screen reader speech | **Prism via the `prismatoid` PyPI package** (official Python binding, wheels for Win/mac/Linux), UIA Notification and NVDA controller client paths preserved as independent fallbacks | The directives' default, and the research confirms it fits: C++23 core with a plain C API, MPL-2.0, active (v0.18.2, August 2026), 20+ backends. Wrapped behind one internal module because it is 0.x software. |
| Plots | **ggplot2 to SVG (svglite) + PNG** in the worker; every plot also returns a structured description object and its plotted values as a table | Same pipeline JASP standardized on; SVG keeps text as text for tactile/embossing export (Godfrey and Murrell 2016). |
| Testing | **pytest** (engine golden files, protocol, speech policy), **pywinauto in UIA mode** (live accessibility-tree assertions against the running app), Accessibility Insights for manual verification | Matches the directives' testing requirements: drive the platform accessibility tree directly rather than reasoning about it. |
| Packaging | **PyInstaller** (onedir), Windows installer via Inno Setup or WiX; R detection via registry + first-run wizard | section 9. |

### 1.1 Why Python, given the owner's stated concerns

The owner flagged Python for slow runtime, weak binary packaging, and low-level interactions needing workarounds, and asked for strong justification if chosen. Here it is:

1. **The app's numerics are not in Python.** All computation happens in the R worker. Python is UI plumbing and protocol marshaling; its interpreter speed is irrelevant to analysis performance, and the UI thread does event handling, which Qt does in C++ regardless.
2. **Screen reader interop is not Python code.** Native widget announcements come from Qt's UIA provider layer, written in C++ and talking to the OS directly. The Python-level a11y work is labeling and structure, which is toolkit work in any language. The one direct-IPC dependency, Prism, ships official Python wheels, so no FFI workaround is needed.
3. **Packaging weight is the real cost and it is bounded.** PyInstaller + PySide6 produces a 100 to 200 MB onedir bundle with slower startup than a Rust binary. For a desktop statistics application this is an acceptable trade; it is the price of the strongest cross-platform UIA story. If a future rewrite ever wants Rust, the protocol boundary is the seam: the R worker contract and message schema survive a GUI rewrite intact.
4. **The testing stack aligns.** pywinauto (Python, UIA) is the directives' named tool for driving Windows accessibility trees; testing the app with the ecosystem it is written in removes a whole class of harness friction.

The owner's original instinct, Rust plus wxWidgets, was checked seriously and does not survive contact with the evidence: wxWidgets' entire Windows accessibility path is legacy MSAA (a maintainer confirmed in the wxGrid PR that UIA was never implemented; a UIA client sees wxGrid as completely dead), there is no maintained wxRust binding, iced has zero merged accessibility, egui lacks Windows mnemonics entirely (open issue #429) and its table widget is read-only with no proven screen reader story, and Slint carries license friction plus open NVDA focus and latency bugs. Go is roles-only (Fyne 2.8) or nothing (Gio) on Windows. Details and scores: research/gui-frameworks.md.

### 1.2 Rejected, with reasons preserved

- **wxPython 4.3 / wxWidgets 3.3**: runner-up. wxGrid a11y was genuinely tuned against JAWS and NVDA behavior, and NVDA itself is wxPython. Lost on the MSAA-only path (Narrator's UIA view sees nothing), the weeks-old 4.3.x bindings, and no native announcement API. Revisited if the Qt spike fails.
- **.NET 8 WPF**: objectively the strongest Windows grid a11y (UIA-native `DataGridAutomationPeer` with `ITableProvider`). Lost on being Windows-only; the PRD's macOS/Linux commitment is real. Becomes the fallback GUI if both cross-platform options fail their spikes.
- **Tauri v2 + ARIA web UI**: web-class a11y and the best raw grid UX, but two shell-level NVDA-breaking regressions in its tracker (one fixed with feature flags in 2026, one open) and JS-only menus with no native mnemonics. The web path's structural advantage (NVDA's web table support) does not outweigh shell risk for an app whose product promise is reliability under screen readers.
- **Electron**: same content-layer story as Tauri with a heavier shell; no advantage over Tauri on a11y, worse on resources.
- **Python in-process stats (numpy/scipy/pandas/statsmodels/Pingouin)** as the engine: verified gaps land exactly on the graduate surface (Pingouin mixed ANOVA is one within x one between factor only; statsmodels `AnovaRM` lacks sphericity corrections and between effects; logistic diagnostics need hand assembly), and statsmodels/Pingouin idiom does not transfer to R-taught coursework. research/stats-engine.md section 5.
- **Pure Rust engine (statrs)**: distributions and a few tests only; ANOVA, regression, post hoc, reliability all hand-built. Reimplementing statistics is the correctness risk this project exists to avoid.
- **PSPP as engine**: no stable embedding API, structured output limited to document formats. Revisited only as an SPSS-syntax exporter.

## 2. Architecture

### 2.1 Process model

```
+------------------------------------------------------------+
|  stataccess GUI process (Python + PySide6)                  |
|                                                             |
|  Main window                                                |
|   Data view      Analyses        Output view    Syntax view |
|   (QTableView +  (menu bar +     (result tree +  (QScintilla|
|    variable       dialogs via     result blocks   + console) |
|    model)         DialogBuilder)  + code panes)               |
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

Python environment is uv-managed (`uv venv`, `uv pip install`); R package versions pinned in `r/worker/DESCRIPTION`-style renv lockfile. No global installs, per project directives.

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

- **DialogBuilder** (Python class, the guiHelper translation): every control is created with an explicit label association (`QLabel` + `setBuddy`, or in-widget text for checkboxes/radio buttons); reading-order construction so creation order equals tab order equals visual order; standard dismissal row (OK default, Cancel, plus Apply and Reset where meaningful) in the same place every dialog; list/tree/table views get a heading label above and absorb the dialog's resize space; no control is ever created without a name, enforced by the UIA walk test.
- **The data grid**: `QTableView` + `QAbstractTableModel` with header data set for both axes, so Qt's UIA Table/Grid providers expose real header relationships. Editable cells use Qt's in-place editors. This is the M0 spike's subject (section 8).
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

### 5.3 Results reading model

1. On completion, the spoken summary arrives (table above).
2. The Output pane's result tree gains the new result; focus does not move. A keyboard shortcut (e.g., Ctrl+R) jumps to the newest result for review.
3. Each result renders summary line first (a real focusable text element), then its tables as native grids with labeled headers, then plots as image plus description text plus data table, then its R code pane.
4. Drill-down within a plot's description follows the ICCHP 2018 layering in v1.0 form: whole-chart sentence, then per-component lines (each boxplot, each bar group), then element detail, navigated with arrows, verbosity configurable in settings.
5. Re-speak shortcut repeats the current result's summary.

## 6. Syntax mode

- QScintilla editor pane: run line or selection (Ctrl+R convention inherited from R Commander), send as `eval`, output captured into the Output pane flagged as user code.
- Per-result code panes show the worker-generated call for that result, copyable, and "send to syntax pane" as an editable starting point (the SPSS Paste affordance, where R Commander's always-on script meets a modern results view).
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

- **M0, spike (gates everything)**: PySide6 app with a 100k-row QTableView (editable, headers, frozen row), a QScintilla pane, and one dialog built via DialogBuilder. Walk it with NVDA, Narrator, and JAWS demo: header announcements, editing, caret behavior, event traffic under Accessibility Insights. Also spike `prismatoid` (import, backend selection, speak/braille, thread rules). Decision gate: proceed with Qt, or fall back to wxPython/WPF per section 1.2. Timeboxed one week.
- **M1, engine core**: R worker skeleton, protocol loop, `init`/`load_data`/`eval`, golden-file harness, crash-restart supervision.
- **M2, data**: CSV/TSV import, data grid UI, variable view, transform operations with syntax emission.
- **M3, first analyses end to end**: descriptives, t-tests, one-way ANOVA, correlation, chi-square; Output pane with result blocks, accessible tables, spoken summaries, progress and completion announcements.
- **M4, syntax mode**: editor, run, history, per-result code panes.
- **M5, regression family + charts**: linear regression with diagnostics, histogram/boxplot/bar/scatter/Q-Q with structured descriptions.
- **M6, packaging and release**: PyInstaller build, R detection wizard, installer, LGPL compliance checklist, docs, VPAT-style self-assessment published.
- **v1.0 line**: the PRD's v1.0 scope, phased after v0.1 feedback.

## 9. Packaging, install, licensing

- **R detection order**: HKLM/HKCU `Software\R-core\R` registry keys (documented in the R for Windows FAQ), then PATH, then standard install paths. Absent R: the first-run wizard offers to download and run the official CRAN installer, then installs our pinned package set from a CRAN snapshot (poset compiled binaries). We never redistribute R ourselves, keeping the MIT license clean (mere aggregation).
- **LGPLv3 compliance checklist for Qt/PySide6** (owned from day one, executed at M6): include Qt license text and notices; offer corresponding Qt source (point to official sources with version pins); document relinking instructions; keep the app's own code MIT; no static linking of Qt.
- **Prism**: pin `prismatoid` versions; vendored fallback path documented (UIA Notification via comtypes, NVDA controller client) so a Prism breakage never removes announcements.
- **Installer budget**: 100 to 200 MB app bundle accepted; R installed separately by wizard (about 80 MB plus packages). Documented in-system requirements.

## 10. Open implementation questions (non-blocking; resolved during M0/M1)

1. QScintilla vs QPlainTextEdit for the syntax editor, decided by the M0 a11y comparison.
2. Transform codegen target: base R (maximal transferability) vs dplyr (readability); decided when M2 starts, recorded in the analysis registry.
3. Arrow IPC dependency for v0.1 vs CSV-only start; decided at M1 benchmark time.
4. `afex` license confirmation (expected GPL family, fine for aggregation but recorded) before the package set pins.
5. Cancellation granularity for long model fits (cooperative checks between statements, per the protocol sketch).
