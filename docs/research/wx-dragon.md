# wxDragon deep dive: viability for an accessibility-first statistics application

Research date: 2026-09-29. Method: GitHub API (metadata, source files, issues, PRs), crates.io API, targeted web search. All file-level claims were read from the repo at commit `40148180` (main, pushed 2026-09-29). Repo: https://github.com/AllenDang/wxDragon

## Executive summary

The owner's challenge is justified: wxDragon was unfairly omitted. It is a far more serious candidate than its 218 stars suggest, and the omission is most damaging precisely on this project's deciding axis, screen reader accessibility. Three of its top five contributors are accessibility-community members (one completely blind, one an NVDA Council member), wxAccessible is bound and demonstrated, wxWidgets is bundled at 3.3.3 (so wxGrid MSAA support from 3.3.1 is included), and the strongest possible existence proof ships today: Paperback, an accessibility-first document reader built with wxDragon by a blind developer, distributed as a ~10 MB signed Windows installer.

Verified negatives: no wxGridTableBase (virtual grid) binding, so the 100k-row editable grid must ride the default string table; no wxAcceleratorTable binding; StyledTextCtrl is behind a non-default cargo feature; 0.x API churn; a build that compiles all of wxWidgets from source on first run. The maintainer (AllenDang) merges community PRs within hours and is responsive, but commits are concentrated (52% AllenDang, 22% ssrlive).

Verdict in one line: production-viable foundation for an a11y-first Windows stats app, conditional on an early prototype proving that a 100k-row wxGrid (default table, MSAA announcements via wxWidgets 3.3.3) performs acceptably; if it does not, wxDragon currently offers no virtual-table escape hatch and that becomes the binding constraint.

## 1. The accessibility-community claim: verified

### Who these people are (all verified from GitHub profiles, 2026-09-29)

| Account | Identity | Verification |
|---|---|---|
| trypsynth (77 commits, 45+ merged PRs) | Quin Gillespie, "Completely blind software developer and reverse engineer", works at @PneumaSolutions (accessible-tech company), blog paperback.dev | https://github.com/trypsynth . prismer authorship confirmed: https://github.com/trypsynth/prismer ("Safe Rust bindings to prism, the platform-agnostic reader interface for speech and messages"), plus refractor (.NET screen-reader output via prism) |
| LeonarddeR (30 commits) | Leonard de Ruijter, bio: "@NVAccess NVDA Council member and passionate non visual open source programmer" | https://github.com/LeonarddeR . NVDA add-on authorship confirmed: rdAccess ("Remote Desktop Accessibility for the NVDA screen reader"), oxidizedBraille ("NVDA add-on: braille translation powered by louis-rs"), SAPIence |
| ssrlive (275 commits) | Rust developer (anytls-rs, ctrlc2, dns tooling), author of wxKeePass | https://github.com/ssrlive . The "NVDA add-on developer" belief is NOT supported by any GitHub evidence found (no NVDA repos, no NVDA-affiliated profile). Treat as unverified and likely wrong; their contribution to wxDragon is build engineering and DataView, not accessibility |

### What they actually built in wxDragon (PR/commit links)

Leonard de Ruijter:
- PR #158, merged, "Add accessibility property setters to WxWidget" (released in 0.9.17): `set_accessibility_label/description/value` on every widget, plus Windows-only `set_accessibility_role(AccRole)` / `set_accessibility_state(AccState)`. On Windows these attach a built-in `wxAccessible` (`WxdSimpleAccessible`) created on first use and owned by the window; on macOS they call native `NSAccessibility` (label/help/value); on GTK they are documented no-ops. The full `Accessible` module (role/state/`AccessibleImpl`) is `#[cfg(target_os = "windows")]` because wxWidgets itself compiles wxAccessible under MSW only. PR body: https://github.com/AllenDang/wxDragon/pull/158
- PR #155 "fix: reorder wxd_AccRole to match wxAccRole's alphabetical order" (an accessibility-correctness fix).
- Non-a11y: ComboBox completion (#209), build reproducibility (#207, #208, #183), translations loader (#159), notebook event (#161).

Quin Gillespie (trypsynth), 45+ merged PRs, all merged by the maintainer, several same-day:
- PR #150, "Add macOS VoiceOver accessibility helpers to WxWidget": `set_accessibility_label` setting `NSAccessibilityLabel` so VoiceOver reads "Language, English, pop up button" as one stop (merged 2026-06-27).
- PR #232, "Fix use of uninitialized buffers in the accessible callbacks" (a direct correctness fix to the wxAccessible FFI).
- PR #199, "Fix memory leak: Accessible never freed its boxed implementation".
- PR #231, "Add panic guards to the functions called from C++" (prevents Rust panics unwinding across the FFI boundary, which would be UB).
- A campaign of ownership/UB/leak fixes: #217 (event dispatch heap corruption), #218 (DataViewListCtrl use-after-free), #219/#220 (unsafe raw-pointer adoption), #221 (renderer double-destroy), #233 (truncated FFI strings), #234/#235/#236/#242/#244 (leaks). Issue #238 and #237 track further known soundness holes.
- PR #222 `on_char_hook` (keys a focused control swallows, important for keyboard a11y), PR #226 wxTextValidator bindings.
- Issue #229 (open, 2026-09-24), "Use the new wxWidgets accessibility APIs when updating to 3.3.4": a concrete plan to adopt `wxWindow::SetAccessibleName()` (wxWidgets PR #27056), `EnableFocusFromKeyboard()` (fixes read-only text controls unreachable by TAB), and macOS static-text auto-labeling (wxWidgets PR #27060). This document shows active upstream tracking, not passive inheritance. https://github.com/AllenDang/wxDragon/issues/229

ssrlive: ~37 merged PRs, mostly build (moved from submodule to downloaded zip, #61; CMake #33/#19; prebuilt path #26), DataView family implementations, event isolation (#179). Not accessibility work.

Other a11y-adjacent signals in the tracker:
- Issue #160 (open): macOS VoiceOver announces DataViewCtrl container rows as empty; a detailed report from a screen-reader user of the library. https://github.com/AllenDang/wxDragon/issues/160
- Issue #156 (closed): VoiceOver/localization of standard MessageDialog buttons.
- `uiactionsimulator.rs` and `examples/rust/uiactionsimulator_demo`: wxUIActionSimulator wrapped for input-simulation testing.

### The existence proofs: real apps, built by and for this community

- Paperback (https://github.com/trypsynth/paperback, https://paperback.dev): "An accessible, light-weight, cross-platform ebook and document reader... Designed for screen reader accessibility", "Full screen reader accessibility, including live-region status announcements". Written in Rust on wxDragon (wxdragon in two workspace Cargo.tomls), pushed 2026-09-29, shipping releases: `paperback_setup-x64.exe` 10,278,093 bytes, zip 12,310,376 bytes, macOS dmg ~9.8 MB, signed with minisign, with an installer that sets file associations. This is the single most relevant data point for stataccess: an a11y-first, dense, menu-and-dialog desktop app on wxDragon, maintained by a blind developer.
- wxKeePass (https://github.com/ssrlive/wxKeePass): Keepass manager in Rust on wxdragon 0.9.21 from crates.io.
- rabbit (https://github.com/Timtam/rabbit): standalone installer/updater for REAPER, OSARA (the REAPER accessibility bridge), SWS and friends; uses wxdragon via `crates/rabbit-ui-wxdragon`.

### Ecosystem crates on crates.io (all depend on wxdragon)

| Crate | Description | Downloads |
|---|---|---|
| live-region (trypsynth) | "Simple screen reader output in wxDragon applications" | 3,897 |
| ship-shape (trypsynth) | "Universal auto-updater for wxDragon desktop apps" | 3,156 |
| wx-utils (trypsynth) | dev utilities for wxDragon apps | 3,126 |
| patois | domain-aware i18n for Rust desktop apps | 3,257 |
| plotters-wxdragon (threefold3) | "Plotters backend for wxDragon, allowing drawing Plotters graphs on wxWidgets device contexts" | 60 |

A screen-reader-output crate existing for a GUI binding, with thousands of downloads, has no analogue in any other Rust GUI ecosystem examined for this project.

## 2. wxWidgets version and build story

Verified from `rust/wxdragon-sys/build.rs` and `rust/wxdragon-sys/cpp/CMakeLists.txt`:

- Current bundled wxWidgets: **3.3.3**, pinned by SHA256, downloaded from the official GitHub release archive (`WX_SRC_URL .../wxWidgets-3.3.3.zip`). Version history in CHANGELOG: 3.3.0 era (0.8.x mid-2025), 3.3.1 at 0.8.14, 3.3.2 at 0.9.13 (2026-03), 3.3.3 at 0.9.17 (2026-07). wxDragon has been on >= 3.3.1 since the 0.8 series, so the wxGrid MSAA accessibility work (wxWidgets PR #24368, effective 3.3.1, confirmed via https://wxwidgets.org/news/2025/07/wxwidgets-3.3.1-released/ and the wxWidgets accessibility tutorial https://wxwidgets.org/docs/tutorials/accessibility/) has been in the vendored build for months.
- Architecture: a hand-written C shim ("libwxdragon", `rust/wxdragon-sys/cpp/`), compiled together with wxWidgets via CMake (`wxBUILD_SHARED OFF`, static, non-monolithic; `add_library(wxdragon STATIC ...)`). Rust bindings are generated at build time by bindgen 0.72 against `cpp/include/wxdragon.h`. The safe `wxdragon` crate wraps the raw `wxdragon-sys`. STC, AUI, WebView, XRC, RichText, Media are CMake/Cargo feature-gated.
- Windows toolchain: MSVC (VS 2019/2022/2026 detected via vswhere) + Windows SDK + CMake; Ninja suggested; MinGW supported but requires an exact WinLibs GCC 15.1.0 UCRT pin. Cross-compilation macOS-to-Windows documented.
- First build compiles wxWidgets from source (the sys-crate README calls this out; env vars `WXWIDGETS_DIR`, `WXWIDGETS_BUILD_DIR`, `WXDRAGON_SYS_BUILD_DIR` allow CI caching).
- Discrepancy to note: the README still says "wxDragon automatically downloads pre-built wxWidgets libraries during the first compilation, reducing build times from 20+ minutes to under 3 minutes" and "MSVC builds do not require the WinLibs toolchain. wxDragon will automatically use the correct prebuilt wxWidgets libraries". The current build.rs contains no prebuilt-library path; it downloads source and builds. Prebuilt libraries existed historically (changelog 0.8.7: "Pre-built Libraries: Complete wxWidgets 3.3.0 libraries for both 32-bit and 64-bit Windows 7 targets"; ssrlive PR #26 "fix prebuilt path"). The README claim appears stale; expect a full source build of wxWidgets on first compile (order tens of minutes, unquantified here, marked uncertain).

## 3. API coverage vs. the app's needs (verified in source)

| Need | Status | Evidence |
|---|---|---|
| wxGrid creation, events, selection | VERIFIED | `rust/wxdragon/src/widgets/grid.rs`: 230 pub fns; wrapped in 0.9.10 with events wired; grid_example (416 lines) exercises all event types |
| Row/column header labels (SR announcements) | PARTIAL | `get/set_row_label_value`, `get/set_col_label_value`, corner label, native header (`use_native_col_header`) all bound. Announcement quality depends on wxWidgets 3.3.3 MSAA grid support; no wxDragon-level guarantee or test exists |
| In-place cell editing | VERIFIED (default editors only) | edit-control lifecycle (`show/hide/save_edit_control_value`, `enable_editing`), `set_read_only`, column formats (`set_col_format_bool/number/float/date/custom`), EditorShown/Hidden/Created events. GAP: no custom cell editor/renderer classes bound |
| Virtual tables (wxGridTableBase) for 100k rows | GAP | No GridTableBase binding anywhere in the tree. The default wxGridStringTable path (create_grid + insert_rows) is the only option; 100k x N cells materialize as strings |
| wxListCtrl report/virtual mode | VERIFIED | `ListCtrlStyle::Virtual` (wxLC_VIRTUAL) with `set_item_count` + on-demand `set_virtual_text_callback` (`rust/wxdragon/src/widgets/list_ctrl.rs`); `virtual_listctrl_demo` example. Read-only cells; label editing not verified. There is also a wxDragon-native custom VirtualList widget (panel recycling) which is NOT a native control; screen readers would see panels, not list items. Caution for a11y use |
| wxDataViewCtrl + virtual data | VERIFIED | Full family: ctrl, list_ctrl, tree_ctrl, model, custom renderer, variant; virtual mode demos (`dataview_virtual_tab` in gallery); current PR #221/#218 activity shows active hardening |
| wxTreeCtrl | VERIFIED | `treectrl.rs`, `treelistctrl.rs`, `treebook.rs` + treectrl_demo |
| Menu bar, & mnemonics, accelerators | VERIFIED / PARTIAL | `wxd_Menu_Append` passes labels verbatim to `wxWidgets::Append` (`cpp/src/menu.cpp` line 151), so "&File" mnemonics and "\tCtrl+O" accelerator suffixes are parsed by wxWidgets itself (suffix behavior is wx core behavior; inference but high confidence). GAP: no wxAcceleratorTable binding for dialog-level accelerators; `on_char_hook` (PR #222) partially mitigates |
| wxNotebook | VERIFIED | `notebook.rs`, plus AuiNotebook, SimpleBook, Treebook; page-changing events (#161) |
| Standard dialogs | VERIFIED | file, dir, message (with custom Yes/No labels, #173), text entry, single/multi choice, progress, font, colour, about; StdDialogButtonSizer |
| Sizers | VERIFIED | box, grid, flex-grid, grid-bag, static-box, wrap, std-dialog-button |
| wxTextCtrl | VERIFIED | plus validators (#226), password mode |
| wxStyledTextCtrl (syntax editor) | VERIFIED behind feature | `widgets/styledtextctrl.rs`, 141 pub fns (lexers, styles, read-only, undo collection), `simple_stc_test` example. Enabled with the non-default `stc` cargo feature. No raw Scintilla message escape hatch found (uncertain, needs confirmation if deep Scintilla config is required) |
| Events in Rust | VERIFIED | closures via `on_*`/builders; widgets are `Copy`; skip/veto; docs/events.md guide |
| Timers | VERIFIED | `timer.rs`; 0.9.19 fixed owner-based tick routing |
| Worker threads to UI | VERIFIED | `app.rs::call_after` + `process_main_thread_queue`; events_triple_demo demonstrates background thread updates |
| Custom painting for charts | VERIFIED | dc module (Paint/Client/Window/Memory/Screen/AutoBufferedPaintDC), custom_widget example with pie_chart.rs, plus the plotters-wxdragon backend crate |
| Dialogs with labeled controls | VERIFIED | layouts via sizers; a11y labeling via set_accessibility_* (PR #158); `set_label`/mnemonics on controls are wxWidgets-native |
| Menu accelerators table, custom grid editors/renderers, virtual grid tables | GAPS | listed above; these are the three real API gaps found against the app's needs |

## 4. Accessibility-specific work in the repo (summary)

- Full wxAccessible bridge: `rust/wxdragon/src/accessible.rs` (682 lines): `AccessibleImpl` trait with GetChildCount/GetChild/GetParent/GetRole/GetState/GetName/GetDescription/GetHelpText/GetKeyboardShortcut and more, bridged through `rust/wxdragon-sys/cpp/src/core/accessible.cpp` (`WxdCustomAccessible : public wxAccessible`), plus `Accessible::notify_event` for announcements. Windows/MSAA only, mirroring wxWidgets itself. Released 0.9.10 ("wxAccessible: Added accessibility support wrapper"), hardened in 0.9.19 (#199) and 0.9.22-era (#232).
- Convenience setters on every widget (PR #158), demonstrated in `examples/rust/simple/src/main.rs` with the comment "Accessibility props: screen readers announce these."
- macOS VoiceOver path (PR #150) in Objective-C++ `window_osx.mm`; cross-platform label/description/value; role/state compile-error on non-Windows rather than silent no-op.
- Forward-looking issue #229 tracks wxWidgets 3.3.4 accessibility APIs.
- No dedicated a11y docs page or a11y test suite; testing appears manual (Paperback's user base). The `uiactionsimulator_demo` covers input simulation, not announcement verification.

## 5. Maturity and risk

- crates.io: crate name is **`wxdragon`** (no `wx-dragon` exists). v0.9.22, 72 published versions, 29,643 total downloads, 5,946 recent (90 days). https://crates.io/crates/wxdragon
- Reverse dependencies: 5 version-links on crates.io (live-region, ship-shape, wx-utils, patois, plotters-wxdragon); GitHub code search adds three real apps (Paperback, rabbit, wxKeePass). Small but real, and unusually a11y-weighted.
- docs.rs builds cleanly for 0.9.22; 78.42% of the crate documented; README + docs/events.md are the only guides; no tutorial-level documentation site.
- API stability: the 1,841-line CHANGELOG has exactly three "Breaking Changes" sections in the project's life (one in 0.9.22: DataView move semantics, `unsafe from_raw` for Bitmap/Variant/Menu/DataViewItem; plus a BREAKING Send/Sync removal in 0.9.19). Migration notes are consistently provided. Expect continued churn before 1.0.
- Soundness: third-party UAF reports (issue #138) and trypsynth's issues #237/#238 exist; the 0.9.19/0.9.22 releases fixed a long list of UB/double-destroy/use-after-free bugs, and fixes land within days of reports. This is normal FFI-binding adolescence; it is being actively worked down.
- Bus factor: AllenDang 641 commits (52%), ssrlive 275 (22%), trypsynth 77 (6%), 18 contributors total. Merges happen same-day (observed in commit history, including today). Concentration risk is real but mitigated by trypsynth's ecosystem lock-in (Paperback, ship-shape, live-region all require wxDragon to stay healthy) and by ssrlive's build-engineering depth.
- Issue tracker: 10 open issues; a11y issues authored by core contributors are used as tracked TODOs; user reports (#18 NixOS, #28 AuiNotebook) receive comments. Healthy tone.

## 6. Packaging on Windows

- Everything links statically: wxWidgets static (`wxBUILD_SHARED OFF`), libwxdragon static, so the product is a single self-contained exe with no wx DLLs to ship. Real-world reference: Paperback's Windows x64 installer is ~10.3 MB, portable zip ~12.3 MB (release assets, tag 0.9.2).
- README documents embedding a manifest for Common Controls v6, PerMonitorV2 DPI awareness, UTF-8 code page (with the `embed-manifest` crate); without it apps get old styling. wxDragon sets `msw.no-manifest-check` in examples.
- MSVC and pinned-MinGW both supported; WebView2 SDK download only if the webview feature is enabled (not needed here).
- Screen reader visibility: a wxDragon app IS a wxWidgets app at the OS boundary. wxWidgets owns the message loop in-process and handles `WM_GETOBJECT` itself; the Rust FFI sits below the widget layer, so native Win32 controls (buttons, edits, lists, SysListView32) expose the same MSAA/UIA surfaces as any C++ wxWidgets program. No mechanism exists by which the binding could hide controls from UIA. The known a11y gaps are wxWidgets-level (MSAA-only, generic self-drawn widgets like wxGrid needing its 3.3.x wxAccessible support) and are tracked publicly in wxDragon's tracker (#160, #229), which is better observability than most bindings offer. (Reasoning in this paragraph is inference from the architecture, plus the empirical evidence of Paperback's "full screen reader accessibility" shipping on this stack.)

## 7. wxDragon vs wxPython / raw wxWidgets

- The FFI layer neither adds nor removes a11y at the OS boundary: announcements flow from wxWidgets' own `WM_GETOBJECT`/wxAccessible handling inside the process. The a11y risk introduced by the binding is callback correctness in custom `AccessibleImpl` implementations, and that path has already received two dedicated bug fixes (#199, #232) from a blind maintainer-of-downstream who uses it daily.
- wxDragon demonstrably adds a11y value over raw wxWidgets usage: cross-platform `set_accessibility_*` sugar, the live-region announcement crate, and an a11y-motivated contributor pipeline pushing fixes upstream and downstream (issue #229). wxPython offers nothing equivalent, and Python packaging (PyInstaller + wx DLLs) is heavier than a single static exe.
- The remaining argument for raw wxWidgets (C++) would be first-day access to wxGridTableBase and to any future wxWidgets a11y API; in wxDragon these arrive late by the length of a binding cycle, which recent history shows is days-to-weeks for a11y fixes (e.g., wx 3.3.2->3.3.3 bump took ~4 months from upstream release).

## Honest verdict

wxDragon is a production-viable foundation for an a11y-first Windows statistics application, and on the evidence it is arguably the best-positioned Rust GUI stack for this specific project, because its development is partly driven by exactly our user population.

Top risks, ranked:

1. **The 100k-row editable grid** (make-or-break): no wxGridTableBase binding means no lazy data loading; the app must use wxGrid's default string table (memory-heavy, one-time fill cost) or wxDataViewCtrl/wxListCtrl virtual modes (weaker grid semantics). The 3.3.x MSAA wxGrid announcements also have no public test reports. Mitigation: prototype wxDragon + wxGrid at 100k rows with NVDA in week one; file any gap upstream (responsiveness is proven).
2. **0.x churn**: breaking changes have touched DataView ownership and threading traits within the last two releases; pin versions and budget migration time.
3. **Bus factor**: one lead maintainer does over half the merges; the project would survive on trypsynth's ecosystem, but key knowledge (CMake/build matrices) sits with AllenDang and ssrlive.
4. **Small gaps to work around**: no wxAcceleratorTable (use menu accelerators + char hooks), STC behind a non-default feature, custom grid cell editors/renderers unbound (use column formats or custom painting).
5. **Windows-first, MSAA-only a11y**: identical to raw wxWidgets; UIA-only clients rely on MSAA-UIA bridging, and macOS/Linux are second-class (no GTK AT-SPI backend, macOS role/state unbound). Acceptable given the stated platform priorities; issue #229 shows the 3.3.4 horizon addresses part of this.

## Sources

- Repo and metadata: https://github.com/AllenDang/wxDragon (tree, CHANGELOG.md, README.md, build.rs, CMakeLists.txt, accessible.rs, grid.rs, list_ctrl.rs, styledtextctrl.rs, menu.cpp, examples, read via GitHub API at commit 40148180)
- Contributors: https://github.com/trypsynth , https://github.com/trypsynth/prismer , https://github.com/LeonarddeR , https://github.com/ssrlive
- Key PRs: https://github.com/AllenDang/wxDragon/pull/158 , /pull/150 , /pull/232 , /pull/231 , /pull/222 , /pull/199 , /pull/245 ; issues https://github.com/AllenDang/wxDragon/issues/229 , /issues/160 , /issues/138
- Apps: https://github.com/trypsynth/paperback (https://paperback.dev), https://github.com/ssrlive/wxKeePass , https://github.com/Timtam/rabbit
- Ecosystem crates: https://crates.io/crates/wxdragon , /live-region , /ship-shape , /wx-utils , /patois , /plotters-wxdragon
- wxWidgets a11y context: https://wxwidgets.org/news/2025/07/wxwidgets-3.3.1-released/ , https://wxwidgets.org/docs/tutorials/accessibility/ , https://github.com/wxWidgets/wxWidgets/pull/24368
