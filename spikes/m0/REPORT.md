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

## Decision and next steps

1. **Stack: PySide6**, per the kill criteria, for M1 onward. The wx prototype stays in-tree as the reference spike and the revisit vehicle.
2. **Owner acceptance step (M0 close-out)**: walk the PySide6 prototype with NVDA (`spikes/m0/pyside6`, run `app.py`): arrow through the grid and confirm header-announced cell navigation; press Ctrl+Shift+A and read the appended results table in the web pane; press F1. This is acceptance criterion 1's first exercise and needs the owner's ears.
3. M1 (engine core: R worker, LDJSON protocol, golden-file harness) is GUI-agnostic and can start immediately in parallel with the owner's walkthrough.
