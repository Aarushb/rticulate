# GUI Framework Evaluation for stataccess (Screen Reader First)

Date: 2026-09-29. Researcher: read-only subagent; primary sources fetched live from vendor docs, GitHub APIs/issues, and Chromium/Microsoft documentation. Evidence labels used throughout:

> **REVISION, same day, after owner challenge.** The project owner flagged that this report omitted **wxDragon** (github.com/AllenDang/wxDragon), a maintained Rust binding to wxWidgets. That omission was a search miss (the brief said "wxRust"; only that dead project name was searched), and the conclusion "no maintained, production-grade wxRust binding" in section 2.6 is wrong as a statement about the Rust-wx ecosystem. Two follow-up reports fix this: [wx-dragon.md](wx-dragon.md) (deep dive: active, bundles wx 3.3.3, wxAccessible bound, built by and for accessibility-community developers, existence proof in Paperback) and [native-vs-bridge-a11y.md](native-vs-bridge-a11y.md) (control-by-control analysis of wx native widgets vs Qt's accessibility bridge). Consequences for this report's ranking: wxDragon enters as a co-finalist with Qt/PySide6, decided by a hands-on bake-off rather than this table; the "wx custom widgets are dead to UIA clients" phrasing is corrected (UIA clients see them through the lossy MSAA-to-UIA proxy, no Grid/Table patterns); wxGrid accessibility landed in 3.3.0 (June 2025), not "3.3.1+"; and the source correction supersedes the per-section verdicts below wherever they conflict.

- **[VERIFIED]**: read this session from a primary source (URL given).
- **[INFERENCE]**: my conclusion from verified facts; labeled as such.
- **[UNCERTAIN]**: prior knowledge or community report that I could not confirm this session.

Search-engine access was heavily rate limited during this session, so mail-list/blog evidence is thinner than intended; GitHub issue evidence (which often contains the same blind-user reports) substitutes for it. Where evidence is thin, I say so.

---

## 1. Evaluation context

**Platform APIs.** Windows screen readers consume UI Automation (UIA) first, with a compatibility bridge to legacy MSAA/IAccessible. NVDA and JAWS support both; Narrator is UIA-centric. macOS uses the AX (Accessibility) API; Linux uses AT-SPI. AccessKit (accesskit.dev) is a Rust abstraction producing one accessibility tree mapped to UIA (Windows), AX (macOS), and AT-SPI (Unix) via platform adapters; its site lists Bevy, egui, Freya, Slint, and Xilem as users. **[VERIFIED: https://accesskit.dev/]**

**What the app needs.** A dense, fully keyboard-operable desktop UI: menus with accelerators and mnemonics, dialogs, a large editable data grid navigable cell-by-cell with row/column header announcements, tabbed output viewer, a syntax/code editor, and charts. The grid is the make-or-break widget for a statistics package: screen reader users must hear "row 3, column Age, 42" style announcements, not have the grid appear as one opaque blob.

**Key generic fact for web-based UIs.** Chromium (hence WebView2/Edge, Electron, Chrome) only builds its full accessibility tree once it detects assistive technology; on Windows it probes via NotifyWinEvent + WM_GETOBJECT, and can be forced with `--force-renderer-accessibility`. **[VERIFIED: https://chromium.org/developers/design-documents/accessibility/]** Note this design doc is dated: it describes Windows UIA support as "very limited", which no longer reflects current Chromium (modern NVDA primarily reads Chromium via UIA). The current-quality claim is **[UNCERTAIN/INFERENCE]**: nobody disputes Chrome/Edge are first-class NVDA targets today, but I did not fetch a current source saying so.

---

## 2. Per-framework findings

### 2.1 Rust + egui (+ AccessKit)

**A11y evidence.** The strongest ongoing AccessKit investment of any Rust GUI. Changelog **[VERIFIED: https://raw.githubusercontent.com/emilk/egui/master/CHANGELOG.md]**: egui 0.34 (2026-03-26) removed the `accesskit` feature gate so AccessKit is always on (#7701), made scrollbars and resize splitters visible to AccessKit (#7804), and bumped accesskit to 0.24; 0.33 (2025-10-09) grouped AccessKit nodes by `Ui` and improved ComboBox accessibility; 0.35 (2026-06-25) announced the pressed state of selectable buttons to screen readers (#8130); 0.30 (2024-12-16) introduced `egui_kittest`, a GUI testing harness built on the AccessKit tree. A blind developer filed issue #2647 requesting live regions so NVDA/Narrator/Orca/VoiceOver can announce output changes; the author reports using all four readers, i.e., real assistive-tech-user engagement with egui exists. **[VERIFIED via GitHub issue search]**

But the same trail shows egui a11y is still young in semantics: live regions are still an open request (#2647), and Windows-style mnemonics are not supported at all: issue #429 "Add mnemonic support" is open, requesting exactly the Alt+letter / underlined-label behavior the app's menu requirement implies. **[VERIFIED]**

**Grid story.** `egui_extras::TableBuilder` (0.36.2 docs **[VERIFIED: https://docs.rs/egui_extras/latest/egui_extras/struct.TableBuilder.html]**) is a virtualized display table with a sticky header row, striping, and drag-resizable columns. It has **no editing state, no cell model, no commit/validate callbacks**; cells are whatever widgets you draw. There is no row-header (leading sticky column) concept. No changelog entry mentions Table accessibility, so whether rows/cells surface as AccessKit table cells at all is unknown. **[INFERENCE: an SPSS-style editable grid would be a from-scratch build, and its screen reader story is unproven.]**

**Keyboard.** Tab navigation and shortcut handling exist; full menu accelerators and mnemonics do not (#429 open). Immediate-mode focus control makes robust Alt-based menu operation awkward. **[INFERENCE]**

**Packaging.** Rust produces small self-contained .exe files (order of 10-20 MB; **[UNCERTAIN]**, not measured this session). License MIT/Apache-2.0: compatible.

**Maturity/risk.** Active, well-maintained, fast-moving. Risk: high for this project. Immediate-mode UIs give the developer total control but no free native-widget semantics; the two features the app cannot ship without (editable grid a11y, mnemonics) are absent or unproven.

### 2.2 Rust + iced

**A11y evidence.** No accessibility support has shipped. The 0.13.0 release notes (2024-09-18) contain no a11y mention. **[VERIFIED: https://github.com/iced-rs/iced/releases/tag/0.13.0]** GitHub issue search **[VERIFIED]**: #552 (2020) "Implement accessibility support" still open; draft PR #3111 (AccessKit via a winit fork, VoiceOver, Button/Text only); draft PR #1849 (RFC 21, milestone 0.15, partial); PR #3281, the most complete attempt (accesskit 0.24, broad widget coverage) was **closed unmerged**, with the author noting keyboard navigation and focus-system work was missing "to make it actually usable" and that only Linux was manually tested. Root cause: iced's custom winit fork is semver-incompatible with upstream `accesskit_winit`.

**Grid/keyboard/packaging.** No advanced grid widget; menu system minimal; Rust packaging fine; MIT license. All **[VERIFIED-adjacent: release notes]**.

**Maturity/risk.** Eliminated for an a11y-first product. Do not bet on #1849/#3281 landing in time.

### 2.3 Rust + Slint

**A11y evidence.** Slint is built on AccessKit (listed at accesskit.dev; initial support PR #2865). It has a sustained a11y effort with a genuine blind-user bug trail on Windows **[VERIFIED via GitHub issue search, https://github.com/slint-ui/slint]**:

- #8732: NVDA misreads text fields (missing braille cursor tracking; whole field value announced on each keystroke).
- #7546: ~200 ms (vs ~20 ms) speech latency navigating ListView items on Windows/winit with NVDA.
- #3867: enabling accessibility has a large performance cost on big ListViews (open).
- #13670: components destroyed during AccessKit tree builds leaked ~2.9 MB per rebuild while a UIA client was attached (fixed).
- #13425: accessible focus breaks in virtualized ListViews after scrolling (open).
- #13356 (merged) fixed a process **abort** when a text field sat inside another text field once a screen reader attached.
- #9921: windows with menu bars did not get keyboard focus on open, so screen readers announced nothing (fixed).

**Grid story.** ListView/ListView-style widgets exist; a dense editable statistical data grid is not a documented strength, and the issues above show virtualized list focus is still being fixed. **[INFERENCE: grid unproven.]**

**Keyboard.** Menu bar support exists (with the now-fixed focus bug); no evidence of full Windows mnemonics. **[UNCERTAIN]**

**Packaging.** Rust binaries, small. **[UNCERTAIN, not measured]**

**License. Not plain MIT.** slint.dev describes three options: GPL (open-source apps), a "royalty-free" license for desktop/mobile/web development, and commercial/support licenses. **[VERIFIED homepage summary]** An MIT-licensed app could use Slint under the royalty-free license, but that license is not OSI-approved and carries its own conditions; distributing the app as MIT while depending on Slint's royalty-free license needs a legal read. Mark as a real friction point.

**Maturity/risk.** The most honest, actively-fixed a11y story in Rust, but the 2024-2026 issue trail shows NVDA-on-Windows basics (text fields, list latency, focus) were broken until recently and some remain open. Medium-high risk.

### 2.4 Rust + gtk4-rs

**A11y evidence.** GTK4's accessibility stack is AT-SPI-centric: GTK4 replaced ATK with its own GtkAccessible interface feeding AT-SPI over DBus (LWN, "Enhancing screen-reader functionality in modern GNOME": https://lwn.net/Articles/1025127/). There is no Windows UIA backend in GTK4; my GitHub search of the GNOME/gtk mirror for UIA returned zero results (weak negative evidence, since GTK development happens on GNOME GitLab). The GNOME community itself discusses GTK apps being effectively inaccessible on Windows where readers rely on UIA/MSAA (GNOME Discourse, GIMP accessibility thread: https://discourse.gnome.org/t/gimp-accessibility-for-screen-readers/14631). Community reports that GTK apps (GIMP, PSPP) are poor with NVDA/JAWS on Windows are persistent and plausible given the missing backend, but I could not fetch mail-list threads this session. **[UNCERTAIN but directionally consistent]**

**Grid/keyboard/packaging/license.** GtkListView/ColumnView are good on Linux with Orca; keyboard/mnemonics native and complete; binaries fine; GTK is LGPL-2.1+ (fine for an MIT app). All **[INFERENCE/prior knowledge]**, but the Windows a11y verdict does not depend on them.

**Maturity/risk.** Eliminated as the primary Windows UI: a screen reader first Windows app on a toolkit with no Windows a11y backend is a non-starter. Would only re-enter if the product ever becomes Linux-first.

### 2.5 Tauri v2 (Rust core + WebView2)

**A11y evidence.** The web content story is Chromium's: full ARIA, detection-based activation, `--force-renderer-accessibility` escape hatch. **[VERIFIED: Chromium design doc]** That means ARIA grids (`role=grid`, `aria-rowcount`, `aria-labelledby` header wiring) get the strongest cell-by-cell + header-announcement story of any option, because NVDA's web-table support is the most refined table UI in existence. NVDA users are, in practice, heavy web-app users. **[INFERENCE, high confidence]**

The risk is the shell. Tauri's own tracker **[VERIFIED via GitHub search]**:

- #207 (2019, still open): tracking issue, "ensure screen readers can read webview content" and keyboard navigation is not broken by Tauri.
- #15624: Windows regression where after Alt+Tab, "screen readers go silent and Tab stops working"; root cause was Chromium's UIA fragment root being orphaned against a provider-less host window. Fixed in PR #15625 by refocusing the last active webview, disabling the UIA provider feature (`--disable-features=UiaProvider`) and using `--force-renderer-accessibility`. Tested against NVDA, JAWS, and Voice Access.
- #12901 (open, high priority): NVDA stops reading text under the cursor in frameless (`decorations: false`) windows; regression between Tauri 2.2.5 and 2.3.1.
- #3037: filed by a screen-reader user; window title not tracking `document.title` (bad for NVDA window announcements).

**Grid story.** Best-in-class *if* built as real DOM/ARIA (e.g., a mature ARIA grid component). Canvas-rendered virtual grids (like most Rust-side grids) are invisible to readers; the grid must live in HTML. **[VERIFIED principle / INFERENCE for component choice]**

**Keyboard.** Full: browser keyboard model plus JS menu implementations. Menus will not be native and will need careful ARIA (`menubar`/`menuitem` with `aria-haspopup`, arrow-key roving focus). **[INFERENCE]**

**Packaging.** Small binaries (5-15 MB) but requires the WebView2 runtime (present on current Windows 10/11). Memory like any Chromium host. **[UNCERTAIN sizes]**

**"Native enough"?** Screen readers do not care about nativeness; they care about the UIA tree. A well-formed ARIA app in WebView2 exposes a better UIA tree than most native toolkits. The counter-evidence is Tauri's windowing-layer regressions above, which broke even reading, twice.

**License.** MIT/Apache: compatible.

**Maturity/risk.** Medium. Excellent when it works; the shell bugs are exactly the class of bug that is invisible until a blind user finds it.

### 2.6 wxWidgets 3.3.x / wxPython 4.3.x / wxRust

**The brief's assumption "wxWidgets 3.3 added UIA" is FALSE. [VERIFIED]** The 3.3.0 release notes (June 2025) and the full changelog contain no UIA work; wxWidgets still communicates with Windows screen readers via MSAA/IAccessible. What 3.3 did add is real and relevant:

- wxGrid accessibility was implemented by Dietmar Schwertberger (PR #24368), listed in the 3.3.0 changelog "major changes"; the PR discussion says the commits are effective from **3.3.1**. It is MSAA-based: cells expose ROLE_SYSTEM_CELL / ROLE_SYSTEM_COLUMNHEADER / ROLE_SYSTEM_ROWHEADER, with accName combining coordinates and cell value. The author tuned the design after JAWS testing ("JAWS seems to take into account only the Name property, not the Value", so coordinate+value were merged into the name) and notes "(NVDA behaves better)". **[VERIFIED: https://github.com/wxWidgets/wxWidgets/pull/24368]**
- wxDataViewCtrl already had screen reader support before wxGrid ("As of now, wxGrid does not support screen readers" ... wxDataView "already had support"). **[VERIFIED, same PR]**
- 3.3.1-3.3.3 continued: wxCheckBox screen-reader fixes, "full support" in wxCheckListBox and **wxStyledTextCtrl** (the Scintilla-based text editor, i.e., the natural syntax-editor widget), basic support in wxRichTextCtrl; 3.3.3 fixes a wxCheckBox label screen-reader regression. **[VERIFIED: docs/changes.txt]**
- A wxWidgets maintainer confirmed UIA itself was never implemented; a tester reported wxGrid appeared "completely dead" to UIA clients. **[VERIFIED, PR discussion]**

**wxPython.** 4.3.1 (2026-07-30) is current and its build config targets **wxWidgets 3.3.3** (version.py: wxVER 3.3.3). **[VERIFIED: https://pypi.org/project/wxPython/ and Phoenix buildtools/version.py]** So the wxGrid and StyledTextCtrl accessibility work is now reachable from Python, but the bindings are only weeks old: expect rough edges in 4.3.x.

**The NVDA dogfood argument.** NVDA's own GUI is wxPython: `source/gui/__init__.py` imports `wx`, `wx.adv`, and builds `MainFrame(wx.Frame)`. **[VERIFIED: https://raw.githubusercontent.com/nvaccess/nvda/master/source/gui/__init__.py]** NVDA's developers know wxPython deeply (the guiHelper layout/labeling helpers are part of that codebase; **[UNCERTAIN: guiHelper not re-verified this session]**). Whatever wx's weaknesses, the world's leading free Windows screen reader is written on it.

**Grid story.** wxGrid is self-drawn (not a native control), so a11y had to be hand-built (now done, MSAA, grid-to-cells hierarchy, header roles). Cell-by-cell navigation with JAWS/NVDA is explicitly the design target of PR #24368. Editing is native wxGrid behavior (in-place editors). Weaknesses: MSAA only (Narrator's modern UIA paths see little; UIA tools see "dead" grids), and the semantics are basic (name-bundled coordinates) versus UIA's structured Grid/Table patterns. **[VERIFIED structure / INFERENCE severity]**

**Keyboard.** Native menus with `&` mnemonics, accelerators, standard dialog navigation: complete, as expected from a mature Windows toolkit. **[Prior knowledge, low risk]**

**Packaging.** Small native binaries; wxPython apps package with PyInstaller in the tens of MB. **[UNCERTAIN sizes]**

**License.** The wxWidgets licence (LGPL-2.1-derived with an explicit static-linking exception) is compatible with an MIT app. **[Prior knowledge, standard; verify before release]**

**wxRust.** Thin evidence: I found no maintained, production-grade wxRust binding in this session's searches. The practical wx path in 2026 is C++ or Python. **[UNCERTAIN: absence of evidence]**

**Maturity/risk.** Medium. The grid a11y is new, MSAA-only, and its author lacks blind-user feedback ("author lacked screen-reader-user feedback" per the PR summary), but it was iterated against actual JAWS/NVDA behavior. Biggest risks: reliance on a legacy protocol that Microsoft keeps deprecating slowly, and the freshness of wxPython 4.3.x.

### 2.7 Qt 6 (C++ or PySide6)

**A11y evidence.** Qt 6 on Windows implements UIA natively: qtbase ships a `uiautomation` platform-plugin directory with providers for Invoke, Selection(+Item), Value, RangeValue, Toggle, ExpandCollapse, Text(+TextRange), and, critically for this project, **Grid, GridItem, Table, TableItem**. **[VERIFIED: https://api.github.com/repos/qt/qtbase/contents/src/plugins/platforms/windows/uiautomation]** That is the structured pattern set screen readers use to announce "row x, column y" and expose header relationships. (Qt 5 used IAccessible2 on Windows; **[UNCERTAIN/prior knowledge]**, consistent with the current UIA code being the Qt 6 implementation.)

QTableView/QAbstractItemModel is the classic statistics-grid architecture (it is essentially what SPSS-like views are built on). Actual NVDA behavior with QTableView (header announcement quality, virtualized-row exposure) is good by reputation but I did not verify specific user reports this session; Qt's bug tracker has had periodic item-view a11y issues over the years. **[UNCERTAIN: needs spike]**

**Grid story.** Strong: model/view, virtualized, in-place editors, frozen rows/columns possible; plus QScintilla (Scintilla port) for the syntax editor and mature charting (Qt Charts) or matplotlib via PySide6. **[Prior knowledge + VERIFIED provider patterns]**

**Keyboard.** Complete native mnemonics (`&`), accelerators, tab-order: first-class. **[Prior knowledge, low risk]**

**Packaging.** C++: static or dynamic, mature installers. PySide6 + PyInstaller: 100-200 MB, slow startup; acceptable but heavy. **[UNCERTAIN sizes]**

**License.** LGPLv3 for the open-source edition. Qt's own obligations page **[VERIFIED: https://www.qt.io/licensing/open-source-lgpl-obligations]**: dynamic linking lets app source stay proprietary, but you must ship (or offer) the library's complete source even unmodified, allow user relinking including reverse engineering, include license text and a prominent notice, and cannot distribute where store/patent terms conflict. For an MIT-licensed, open desktop app this is workable (MIT is one-way compatible with LGPL dependencies) but adds compliance overhead; PySide6 is also LGPLv3.

**Maturity/risk.** Medium-low technically (decades of desktop maturity, real UIA providers), medium legally/administratively (LGPL process discipline), medium for Python packaging weight.

### 2.8 .NET 8+: WinForms, WPF, Avalonia

**WinForms.** DataGridView is built on the AccessibleObject infrastructure: `CreateAccessibilityInstance()`, `GetAccessibilityObjectById()`, and, notably, `AccessibilityNotifyCurrentCellChanged(Point)`, an API that exists specifically to tell assistive clients when the current cell changes, i.e., cell-by-cell announcement is a designed-in scenario. **[VERIFIED: https://learn.microsoft.com/en-us/dotnet/api/system.windows.forms.datagridview]** The brief's claim that JAWS/NVDA "handle WinForms grids superbly" is consistent with this API surface and with long community experience, but I did not fetch direct blind-user testimony this session. **[Structurally VERIFIED; real-world superbness UNCERTAIN]** WinForms is MSAA/IAccessible-first with the OS UIA bridge in front of it; Microsoft has shipped successive "accessibility improvements" converting WinForms/WPF controls toward UIA across .NET Framework 4.7/4.8 and .NET Core (specific pages 404'd this session; **[UNCERTAIN detail]**). Keyboard: `&` mnemonics, accelerators: complete. Packaging: self-contained single-file .exe (70-150 MB) or tiny framework-dependent; MIT license; fastest dev velocity of the whole field. Windows-only is the structural cost.

**WPF.** DataGridAutomationPeer implements `IGridProvider` (RowCount/ColumnCount/GetItem), `ISelectionProvider`, and `ITableProvider` (GetColumnHeaders/GetRowHeaders/RowOrColumnMajor), plus full accelerator/access-key exposure via AutomationPeer. **[VERIFIED: https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.peers.datagridautomationpeer]** That is the exact UIA contract for header-announced grid navigation, native, two decades old, battle-tested by NVDA/JAWS/Narrator. UIA-native, not bridged.

**Avalonia.** Its own UIA implementation (no AccessKit involvement; not on accesskit.dev's users list). **[VERIFIED absence]** The 2023-2026 issue trail **[VERIFIED via GitHub search]** reads as "functional but thin, now being hardened": #10143 (2023, still open) asks for UIA support for more controls including DataGrid; a 2026 bug class where `ISelectionProvider.GetSelection()` never reached UIA clients (SAFEARRAY marshalling) was fixed (#22150/#22151); MenuItemAutomationPeer lacked IExpandCollapse/IInvoke so "menus were unautomatable without mouse-click injection" (fixed #22252; Toggle fix landed 2026-09, #21842); a decimal value crashed the process whenever a UIA client attached (#21634); a TextBox was mislabeled as a hyperlink to NVDA; virtualized-list a11y (#21365) and DataGrid UIA are still open; UIA TextPattern for TextBox was closed unmerged in favor of a structured-text-input rebuild (#22168). Verdict: improving fast, but not yet at the level this project requires.

**Maturity/risk.** WinForms/WPF: lowest technical risk for the core must-haves, at the price of being Windows-bound (macOS/Linux would need a separate Avalonia/MAUI effort, or Avalonia itself, which is not yet ready per above). Avalonia alone: high risk today.

### 2.9 Go: Fyne and Gio

**Fyne.** Accessibility is brand new: v2.8.0 (2026-07-11) merged the first pass (#1093/#6105, umbrella #1285). Status per the tracker **[VERIFIED via GitHub search]**: macOS most complete (validated with VoiceOver/Accessibility Inspector); **Windows/iOS/Android expose roles only**, with action/value patterns like UIA IInvokeProvider explicitly deferred (#6295 open, behind an `accessibility` build tag); Linux unsupported; keyboard gaps remain (#5809 Alt+letter menu access keys open; #1515 "make keyboard controls first-class" open); a v2.8.x blocker (#6491) hides Card content from the AX tree. Verdict: not viable for a Windows screen reader first product; no mnemonics, partial roles only.

**Gio.** Zero accessibility issues found in the gioui/gio GitHub mirror (search total_count 0), and Gio's canonical tracker is off GitHub (Sourcehut), so absence of issues is weak evidence. No evidence of shipped screen reader support was found. **[Thin evidence: treat as "no a11y" pending proof otherwise]** Eliminated.

**License.** Both BSD/MIT-family: compatible, and irrelevant given the a11y verdict.

### 2.10 Electron (baseline comparator)

The strongest web accessibility stack (Chromium ARIA-to-UIA, detection-based activation, same engine as the Tauri section) with the worst resource profile: 100+ MB installers, hundreds of MB RAM. **[Sizes UNCERTAIN, common knowledge]** For the "web-class a11y without Electron weight" question, Tauri/WebView2 is the relevant alternative; a11y-wise there is no difference in the content layer, only in the shell (Tauri's native window layer vs Electron's, which is far more field-proven with NVDA).

---

## 3. Scored comparison

Scale 1-5. Weight: a11y tree (x2) and grid a11y (x2) because they are the product's reason to exist; other criteria x1. Evidence quality varies per row; see sections above. WinForms/WPF and Qt/PySide6 scored as the .NET and Qt options respectively.

| Framework | Native a11y tree (x2) | Editable grid + SR headers (x2) | Keyboard/mnemonics | Windows packaging | Dev velocity | Maturity/risk | License fit | Total (max 40) |
|---|---|---|---|---|---|---|---|---|
| **Qt 6 / PySide6** | 4 (real UIA providers) | 4 (Grid/Table patterns; NVDA quirks unverified) | 5 | 4 | 4 (PySide6) | 4 | 3 (LGPLv3 duties) | **36** |
| **wxWidgets 3.3 / wxPython 4.3** | 3 (MSAA only; UIA-blind) | 3.5 (wxGrid a11y tuned on JAWS/NVDA; basic) | 5 | 5 (small, native) | 4 (Python) | 3 (fresh 4.3.x) | 5 | 35.5 |
| **.NET 8 WinForms** (Windows only) | 3.5 (MSAA+UIA bridge, cell-change events) | 4.5 (DataGridView designed for cell announce) | 5 | 5 | 5 | 5 | 5 | 39.5 (but no cross-platform) |
| **.NET 8 WPF** (Windows only) | 4.5 (UIA-native Table/Grid+headers) | 4.5 (DataGridAutomationPeer) | 5 | 5 | 4.5 | 5 | 5 | 41.5 (but no cross-platform) |
| **Tauri v2 + ARIA web UI** | 4 (Chromium tree; shell regressions) | 4 (ARIA grid, best-in-class if DOM-based) | 4 (JS menus, no native mnemonics) | 4 | 4 (web stack) | 3 (shell SR bugs) | 5 | 36 |
| **egui** | 3 (AccessKit always-on, improving) | 1.5 (Table read-only, grid a11y unproven) | 2 (no mnemonics, #429 open) | 5 | 3 (Rust) | 3 | 5 | 26.5 |
| **Slint** | 3 (AccessKit; recent NVDA fixes) | 2 (list perf/focus issues open) | 3 | 4 | 3 (Rust) | 3 | 2 (GPL/royalty-free/commercial) | 28 |
| **Avalonia 11** | 2.5 (UIA hardening, 2026 bug trail) | 2 (DataGrid UIA requested, open) | 4 | 4 | 3.5 | 3 | 5 (MIT) | 28 |
| **iced** | 0 (nothing merged) | 0 | 2 | 4 | 3 | 2 | 5 | ~16 |
| **gtk4-rs** | 1 (no Windows backend) | 2 (good only on Linux) | 5 | 4 | 3 | 3 | 4 | ~22 |
| **Fyne 2.8** | 1 (roles only on Windows) | 1 | 2 (no Alt+letter) | 3 | 3 | 3 | 5 | ~18 |
| **Gio** | 0 (no evidence of support) | 0 | 3 | 3 | 2 | 2 | 5 | ~15 |
| **Electron** (baseline) | 4.5 | 4 | 4 | 3 (weight) | 4 | 5 | 5 | 37.5 (baseline, heavy) |

Reading: among cross-platform candidates Qt 6 leads (36) with wx close behind (35.5) and Tauri level on paper but riskier; if Windows-only is acceptable, WPF/WinForms are objectively strongest on a11y structure and velocity (41.5/39.5) and only lose points for the missing macOS/Linux story, which the weighted total does not capture. Treat the table as a structured summary of the evidence sections, not as precision.

---

## 4. Ranked recommendation

**#1 Recommendation: Qt 6 via PySide6 (C++ fallback where speed is needed).**
Rationale: it is the only cross-platform option with a verified native UIA implementation exposing Grid/Table/GridItem/TableItem patterns (the exact contract NVDA/JAWS use for cell-by-cell grid navigation with headers), plus first-class mnemonics/accelerators, QTableView/QAbstractItemModel as a proven statistics-grid architecture, QScintilla for the syntax editor, and mature packaging. LGPLv3 is manageable for an open MIT app (dynamic link, ship notices and Qt source offer).
**Biggest risk:** real-world NVDA behavior against QTableView (header announcements, virtualized rows) was not verified with blind-user testimony this session; a one-week NVDA spike must confirm it before commitment.

**#2 Runner-up: wxWidgets 3.3.x via wxPython 4.3.x.**
Rationale: wxGrid accessibility was implemented and iterated against actual JAWS/NVDA behavior (name carries cell coordinates + value; "NVDA behaves better"), wxStyledTextCtrl (the syntax editor) and wxCheckListBox gained screen reader support in the same series, and NVDA itself is written in wxPython, so the toolkit is deeply understood by the very community we must satisfy. Smallest native binaries, permissive license, Python velocity.
**Biggest risk:** the whole a11y path is legacy MSAA with no UIA backend; UIA-only clients see wxGrid as "completely dead", the wxPython 4.3 bindings wrapping wx 3.3.3 shipped in July 2026 and are unproven, and wxGrid's a11y is basic (bundled names, grid-to-cells hierarchy only).

**#3 Runner-up: .NET 8 WinForms (or WPF for the output/reporting panes).**
Rationale: structurally the best grid accessibility in the industry: DataGridView's AccessibilityNotifyCurrentCellChanged and WPF's DataGridAutomationPeer ITableProvider/IGridProvider with row and column headers, plus `&` mnemonics, the fastest development loop, MIT licensing, and trivially signed single-file distribution. If the project accepts Windows-first in practice, this is the lowest-risk path to a working screen reader experience.
**Biggest risk:** it forfeits macOS/Linux entirely (Avalonia, the natural .NET cross-platform move, has a 2025-2026 trail of exactly the UIA bugs we cannot ship); WinForms' MSAA-under-the-hood shares the same legacy-protocol exposure as wx, just with a much larger installed base of working NVDA/JAWS experience.

**Dark horse: Tauri v2 with a strict DOM/ARIA grid.** Web-class a11y for free and the best raw grid UX via ARIA, but two shell-level NVDA-breaking regressions (#15624, #12901) and an open 2019 tracking issue say: only with a dedicated NVDA regression suite on every release.

**Eliminated:** iced (no a11y), gtk4-rs (no Windows a11y backend), egui (no mnemonics, unproven grid a11y), Slint (license + open NVDA performance/focus issues), Avalonia-as-primary (a11y not ready), Fyne/Gio (roles-only or nothing on Windows).

---

## 5. Open questions requiring a hands-on spike

1. **NVDA + QTableView spike (blocks the #1 choice):** does NVDA announce row/column headers when navigating a large (100k row) QTableView via arrow keys, and does Narrator agree? Test Qt 6.8/6.9 PySide6, NVDA current, JAWS demo, Narrator. Include an in-place editor cell and a frozen header row.
2. **wxPython 4.3.1 wxGrid spike (blocks the #2 choice):** install wxPython 4.3.1, open wxGrid with 100k rows, walk cells with NVDA; confirm the coordinate+value announcement, header roles, and that in-place editors are announced; test the same grid under Narrator (expected: dead) to quantify the UIA gap.
3. **Narrator strategy decision:** if wx wins the NVDA/JAWS spike, is a Narrator-visible UIA layer required (custom UIA provider over the wx window, or wxGrid replaced by a native ListView in report mode)? Cost that before choosing.
4. **Tauri shell stability:** replicate #15624 (Alt+Tab cycling with NVDA) and #12901 (frameless windows) against current Tauri 2.x; decide whether `--force-renderer-accessibility` can be hard-coded for all users (battery/perf cost of always-on renderer a11y for sighted users too).
5. **ARIA grid component choice (if web path):** pick and NVDA-test a virtualized ARIA grid (hand-rolled vs AG Grid Community) for 100k+ cell datasets, including editing and screen reader virtual-buffer interaction quirks.
6. **WinForms DataGridView under UIA-only clients:** confirm Narrator's experience via the UIA bridge, and benchmark AccessibilityNotifyCurrentCellChanged on rapid arrow-key navigation (event flooding).
7. **Syntax editor a11y:** compare wxStyledTextCtrl (3.3.x a11y, MSAA), QScintilla (Qt), and Monaco (web) under NVDA for caret/line/column announcement and selection reading.
8. **Charts:** how much do canvas-drawn charts (Qt Charts, matplotlib, web SVG/canvas) expose to NVDA, and is a data-table-alternative pattern (visible accessible table under each chart) needed regardless of framework?
9. **LGPL compliance checklist for Qt** (notices, source offer, relink instructions) if PySide6/Qt is chosen, and a legal read of Slint's royalty-free license only if Slint somehow re-enters.
10. **Missed evidence to collect later:** NVDA mailing-list threads and the Maven/blind-math communities on PSPP (GTK) and SPSS experiences, which were unreachable this session due to search rate limits; wxGrid PR #24368's author has NVDA project affiliations worth consulting directly.

---

## 6. Source index (fetched 2026-09-29)

- AccessKit overview: https://accesskit.dev/
- egui CHANGELOG (AccessKit always-on 0.34; 0.35 a11y fixes): https://raw.githubusercontent.com/emilk/egui/master/CHANGELOG.md
- egui issues #2647 (live regions, blind dev), #429 (mnemonics open): https://github.com/emilk/egui/issues/2647 , https://github.com/emilk/egui/issues/429
- egui_extras TableBuilder docs (read-only display widget): https://docs.rs/egui_extras/latest/egui_extras/struct.TableBuilder.html
- iced 0.13.0 release notes (no a11y): https://github.com/iced-rs/iced/releases/tag/0.13.0
- iced a11y PRs/issues #552/#1849/#3111/#3281 (none merged): GitHub issue search on iced-rs/iced
- Slint issues #2865/#8732/#7546/#3867/#13425/#13670/#9921/#12750/#13356: GitHub issue search on slint-ui/slint
- Slint licensing (GPL / royalty-free / commercial): https://slint.dev/
- LWN, GTK4 accessibility stack: https://lwn.net/Articles/1025127/
- GNOME Discourse, GTK Windows screen reader gap: https://discourse.gnome.org/t/gimp-accessibility-for-screen-readers/14631
- Chromium accessibility design doc (AT detection, force flag): https://chromium.org/developers/design-documents/accessibility/
- Tauri issues #207, #12901, #15624/#15625, #3037: GitHub issue search on tauri-apps/tauri
- wxWidgets 3.3.0 release: https://github.com/wxWidgets/wxWidgets/releases/tag/v3.3.0
- wxWidgets changes.txt (3.3.x a11y entries incl. wxStyledTextCtrl): https://raw.githubusercontent.com/wxWidgets/wxWidgets/master/docs/changes.txt
- wxWidgets PR #24368 (wxGrid MSAA a11y, JAWS/NVDA tuning, UIA "never implemented"): https://github.com/wxWidgets/wxWidgets/pull/24368
- wxPython 4.3.1 (2026-07-30): https://pypi.org/project/wxPython/
- Phoenix targets wx 3.3.3: https://raw.githubusercontent.com/wxWidgets/Phoenix/master/buildtools/version.py
- NVDA GUI is wxPython: https://raw.githubusercontent.com/nvaccess/nvda/master/source/gui/__init__.py
- Qt UIA providers incl. Grid/Table: https://api.github.com/repos/qt/qtbase/contents/src/plugins/platforms/windows/uiautomation
- Qt LGPL obligations: https://www.qt.io/licensing/open-source-lgpl-obligations
- Qt accessibility overview: https://doc.qt.io/qt-6/accessible.html
- WPF DataGridAutomationPeer (IGridProvider/ITableProvider): https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.peers.datagridautomationpeer
- WinForms DataGridView a11y surface: https://learn.microsoft.com/en-us/dotnet/api/system.windows.forms.datagridview
- Avalonia UIA trail #10143/#21365/#21634/#22150/#22151/#22168/#22178/#22252/#21842/#20733: GitHub issue search on AvaloniaUI/Avalonia
- Fyne accessibility #1093/#1285/#6105/#6295/#6491/#5809/#1515; releases v2.8.0/v2.8.1: GitHub API on fyne-io/fyne
- Gio: zero accessibility hits in GitHub mirror https://api.github.com/search/issues?q=repo:gioui/gio+accessibility
