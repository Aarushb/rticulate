# M0 bake-off report: wxDragon vs PySide6

Date: 2026-09-30. Method per `TECHNICAL_SPEC.md` section 8: identical prototypes (editable 100,000-row grid with headers, HTML results pane in an embedded web view, code editor pane, labeled dialog), driven and measured over UI Automation, the API NVDA and Narrator consume. Screenshots in [`screens/`](screens/); raw findings in `findings-pyside6.json` (harness directory).

## Verdict up front

**PySide6 wins per the pre-registered kill criteria.** The wxGrid element exposes itself in the UIA tree but provides **no Grid pattern and no Table pattern at any row count**, verified on this machine against wxWidgets 3.3.3 (bundled by wxDragon 0.9.22). Only LegacyIAccessible (legacy MSAA) is present. Requirement A2 mandates Narrator (UIA-first) verification, and the spec's testing contract (pywinauto UIA assertions) structurally cannot pass against a grid without UIA patterns. Per the criteria agreed at the planning gate, wxDragon is eliminated and PySide6 proceeds to M1.

The escape hatch is recorded below: NVDA itself is MSAA-capable and may handle wxGrid tolerably through the 3.3 accessibility work, and the owner may test that personally and override. Everything else about the decision is measured, not assumed.

## Measured results

| Measurement | PySide6 6.11 (Qt 6) | wxDragon 0.9.22 (wx 3.3.3) |
|---|---|---|
| Fill 100,000 x 8 grid | 231 ms (model/view) | 795 ms (default string table via FFI) |
| Process memory | ~519 MB RSS (includes web engine processes) | ~88 MB (static exe) |
| Grid element in UIA tree | Table control type, class QTableView | DataGrid/Table control types present (two elements: an unnamed DataGrid and a Table named "grid") |
| **GridPattern** | **Present.** 100000 x 8; `GetItem(50000, 2)` returns "0.0" | **Absent** |
| **TablePattern headers** | **Present.** GetCurrentColumnHeaders returns all 8 named headers; 100,000 row headers | **Absent** |
| Cell access path for UIA clients | Structured Grid pattern, fast | LegacyIAccessible only. A full-subtree UIA search over the grid did not complete in 5 minutes; child-scope queries are fast (under 6 ms) |
| Tree noise | 100,008 Header elements exposed (one per row header; verbosity/perf risk to watch) | Grid scrollbars exposed as child buttons |
| Web results pane | WebView2 (Qt 6.11 rides the WebView2 runtime on Windows) | WebView2 (Edge backend, explicit availability check passed) |
| Web HTML tables under UIA | Tables found, Grid patterns working, cell names readable | **Identical** (2 tables found in 10 ms; 3x4 and 2x5, cell names readable) |
| Native controls | Menus, buttons, status bar exposed with names | Menus, status bar (msctls_statusbar32), scrollbars exposed natively |
| Build toolchain | uv + wheels, no friction | MSVC + CMake + Ninja + libclang (provided project-scoped in `tools/`; first build compiles wxWidgets from source) |
| Distribution | PyInstaller bundle, 100-200 MB (per research) | Single static exe (Paperback ships ~10 MB on this exact stack) |

## The wxGrid finding in detail

The wxGrid's accessibility reaches UIA through the MSAA-to-UIA proxy (wxWidgets implements `wxAccessible`/MSAA only; there is no UIA provider). On this machine, against wx 3.3.3:

- The element exists and is typed as a grid-ish control, so tree presence looks fine in a casual Inspect pass.
- `GetCurrentPattern(Grid)` and `GetCurrentPattern(Table)` both return null. A screen reader that relies on UIA table semantics (Narrator, and NVDA's UIA path, and any automation) gets **no cell navigation contract, no header relationships, no dimensions**.
- Legacy MSAA remains: `LegacyIAccessible` is present, and NVDA can in principle drive the grid through MSAA with the 3.3 `wxAccessible` tuning (PR #24368 was iterated against JAWS and NVDA behavior). That path was **not** verified with real NVDA speech in this round: NVDA is running on this machine in active use (a remote session was connected during testing), and restarting or reconfiguring it to capture speech logs would have disrupted a live screen reader. The 30-minute owner walkthrough of `spikes/m0/wx-dragon` remains open as a personal data point.
- Scale makes the legacy path worse, not just weaker: UIA subtree operations over the grid's legacy children are pathologically expensive (the automated full-walk probe did not complete in 5 minutes at 100k rows), while Qt answered the same queries in seconds. Screen readers do partial walks rather than full scans, so this is worst-case, but it is the same underlying cause: every cell inquiry is an MSAA round trip into the app instead of a pattern call.

This is precisely what the wx-dragon and native-vs-bridge research predicted, now confirmed by measurement rather than reputation.

## What wxDragon won (kept honest, per the owner's challenge)

The owner pushed wxDragon into this bake-off and was right to: without that push we would have shipped a Qt decision on one-eyed evidence. wxDragon's real wins, measured:

- **Memory and packaging**: 88 MB versus 519 MB in operation; a single static exe versus a frozen Python bundle. For a statistics app on modest hardware this matters.
- **The web results pane is identical**, because both stacks ride WebView2 on Windows. The HTML results decision (owner's suggestion) carries the reading experience and is stack-independent.
- **Native controls expose natively**: menus, status bar, scrollbars all appeared in the UIA tree with correct classes; the labeled dialog pattern works (`set_accessibility_label`).
- **The grid fills fast enough**: 795 ms for 100k rows through 800,000 FFI calls kills the "string table is a disaster" fear on the performance axis. The failure is structural (patterns), not performance.
- The upstream project merges a11y PRs same-day and tracks wxWidgets 3.3.4 accessibility APIs (issue #229). If wxWidgets ever ships real UIA providers for wxGrid, this decision can be revisited in days: the R worker protocol, results JSON, and HTML templates are all GUI-agnostic.

## Owner's live NVDA walkthrough (2026-09-30)

The owner walked both prototypes personally with NVDA (he is the product's target user and its acceptance ear). His testimony, verbatim findings:

- **Both grids are usable**: "honestly I don't even mind editing in this, the table navigation is quite smooth in both wx and qt here." He successfully changed cell values in both.
- **Qt reads better**: "qt does read better than wx. I was able to successfully change values in both tables. I think qt did a better job of reading the headers and all, so a slight winner there."

An automated speech-capture attempt (NVDA log at IO level while the harness drove the grids) was attempted and aborted: NVDA does not log injected synthetic input in this configuration, and further probing of a screen reader in active remote use wasn't worth the disruption risk. The owner's ears are the stronger evidence and are recorded here as the M0 acceptance result for criterion 1's first exercise.

**Final verdict: PySide6, now confirmed twice** — by the pre-registered UIA criteria (structure) and by the owner's live walkthrough (experience). No override exercised. The web results pane stays in the architecture for the reading surface: the owner's observation that native grids read "pretty well" covers tables, but charts cannot be made accessible natively at all, and the HTML pane carries plot descriptions, layered drill-down (the ICCHP 2018 model), and structured HTML export. The data grid stays native for editing on both counts of his testimony.

## Decision and next steps

1. **Stack: PySide6**, per the kill criteria AND the owner's live walkthrough, for M1 onward. The wx prototype stays in-tree as the reference spike and the revisit vehicle.
2. M1 (engine core: R worker, LDJSON protocol, golden-file harness) is GUI-agnostic and starts next.

## Addendum: owner-captured NVDA speech logs (2026-09-30, second walkthrough)

The owner captured NVDA's spoken output for both prototypes (speech viewer text) while navigating and editing cells. Parsed side by side:

| Aspect | wxDragon (wxGrid, MSAA path) | PySide6 (QTableView, UIA path) |
|---|---|---|
| Moving right | "Column dose: 5mg not selected" (header-first, selection state) | "20mg data item dose column 7" (value-first, role, header) |
| Moving down | "Row 2: 1.3 not selected" (row header + value) | "7.8 data item 7 row 7" (value, role, row header) |
| First cell | "Row 1, Column group: g0" (full context) | "0 data item 1 row 1 id column 1" (full context) |
| Editing | Typed "test" -> announced "Column group: test" | Typed "asdf" -> announced "asdf data item" |
| Constant filler | "not selected" on every cell | "data item" role on every cell |
| Repetition artifacts | Present (same cell announced several times in a row) | Present but lighter |
| Entry announcement | "grid table GridWindow" (internal name leaks) | "table" |

Evaluation: **information parity.** Both announce the header that changed plus the value, context-aware (column header when moving horizontally, row header when moving vertically). The differences are phrasing order (header-first versus value-first), the choice of filler word, and wx's extra repeats plus a "GridWindow" name leak at entry. The owner's two ear tests came out in opposite directions (Qt first, then "wx is slightly better"), which is itself the measurement: the audible gap between the two is within personal-noise territory. ("Infinity has left the playroom" in the Qt log is NVDA Remote session chatter, not an application announcement.)

What does not move: wxGrid still exposes no Grid/Table patterns under UIA, so the Narrator leg of requirement A2 and the automated UIA test contract remain unsatisfiable on the wx path regardless of how good NVDA's legacy path sounds. The trade decision therefore belongs to the owner: keep PySide6 (criteria intact, costs: ~5x memory, heavier packaging), or override for wxDragon and amend A2 (gains: lighter memory, single small exe, possible ear preference; costs: Narrator grid access degraded, no automated UIA grid testing possible).

The stack decision after this addendum: owner's call, both options documented honestly.
