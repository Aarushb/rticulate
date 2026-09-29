# Native (wxWidgets) vs Bridge (Qt) accessibility on Windows: research report

Date: 2026-09-29. Researcher: automated subagent. Method: primary-source verification via GitHub APIs (wxWidgets/wxWidgets, qt/qtbase, nvaccess/nvda, telegramdesktop/tdesktop, musescore/MuseScore, jasp-stats/jasp-desktop), official documentation (docs.wxwidgets.org, doc.qt.io, learn.microsoft.com, scintilla.org, manual.audacityteam.org), and targeted web searches. Every claim below is marked **[V]** (verified against a primary source, linked), **[S]** (secondary source / search-level evidence, not independently opened), or **[I]** (inference, reasoning stated).

---

## Executive summary

1. wxWidgets on Windows is two different worlds. Its native widgets (button, checkbox, radio, text, combo/choice, listbox, slider, spin, tree, list, notebook, gauge, toolbar, menus, static text) are real Win32/common controls whose accessibility is implemented by Microsoft's own code (MSAA, and UIA proxy mapping). Its custom widgets (wxGrid, wxStyledTextCtrl/Scintilla, wxDataViewCtrl on MSW, wxRichTextCtrl, wxAUI) are served by wxWidgets' own `wxAccessible` layer, which is **MSAA/IAccessible only**: wxWidgets ships no UIA provider and no IAccessible2 [V].
2. Qt Widgets are **not** native controls: child widgets are "alien" windows with no HWND; Qt renders them itself. Screen reader support flows entirely through Qt's `QAccessible` bridge into the `uiautomation` platform plugin in qtbase, a full UIA provider suite written by Qt (toggle, value, selection, grid, table, text, invoke, range, expand-collapse, window providers; WM_GETOBJECT handled by Qt). The modern Qt Windows backend is UIA-only; no MSAA provider directory remains in 5.15/6.x [V].
3. The owner's claim is **partly true, partly overstated**. True: a native-widget UI gets OS-maintained accessibility for free for standard controls, and the only work left for a speech layer ("Prism") is non-focus/background announcements. Overstated: Qt does **not** need "a lot more Prism" for ordinary state changes. Qt's bridge raises UIA events (focus, toggle-state, value, selection, window open/close) automatically for standard widgets with no app code, as its source and the merged JASP PR #6173 demonstrate. The labeling burden is materially **equal**: neither toolkit auto-associates an external static label with a control; both require explicit per-control work (NVDA's `guiHelper.addLabeledControl` exists precisely because wx needs it; Qt's `QLabel::setBuddy` is documented as a mnemonic-focus mechanism, not a naming mechanism, so Qt apps use `accessibleName`).
4. The real asymmetry is elsewhere, and it partly cuts **against** wx: for the custom widgets a statistics app actually needs (grids, code/data editors), wx offers MSAA-only support that matured only in 2025-2026 (wxGrid in 3.3.0, June 2025; wxStyledTextCtrl via the "Scintilla classname trick" in 3.3.2), with no UIA Table/Grid patterns, while Qt's item views get UIA Grid/Table providers from its bridge today. UIA-first clients (Narrator is UIA-first) are the weak spot of the wx custom-widget story; an NVDA contributor explicitly asked wxWidgets for a "wxUIA server" in 2019 [S].
5. Verdict in one sentence: the owner's architecture (native UI + Prism only for non-focus events) is sound **for wx**, but the claimed wx-over-Qt advantage ("Qt needs a lot more Prism") is not supported by the evidence; the Prism set is essentially identical for standard widgets in both stacks, and for grids/editors Qt's story is currently more modern (UIA patterns) though with a buggier toolkit-level track record (MuseScore 4, Qt event regressions), while wx's is MSAA-only and only recently usable.

---

## 1. wxWidgets on Windows, control by control

Architecture first [V]: wxWidgets' accessibility support is `wxAccessible` (include/wx/access.h), implemented on Windows as `wxIAccessible` in `src/msw/ole/access.cpp`, which implements **only** `IUnknown`, `IAccessible` (MSAA) and `IDispatch` (the `BEGIN_IID_TABLE` lists exactly those three; there is no `IID_IAccessible2`, no UIA `IRawElementProviderSimple` anywhere in the tree; a code search for "UIA" hits only the unrelated `wxUIActionSimulator`). `src/msw/window.cpp` (lines ~3844-3852) answers `WM_GETOBJECT` with `LresultFromObject(IID_IAccessible, ...)`. For standard controls wx delegates to Microsoft's own MSAA object via `CreateStdAccessibleObject` (`GetChildStdAccessible` in access.cpp); the official tutorial states this design explicitly: "the behaviour is handled instead by a standard IAccessible object obtained using CreateStdAccessibleObject" for standard Win32 controls, while custom windows "require developers to provide their own wxAccessible-derived class" (https://wxwidgets.org/docs/tutorials/accessibility/, Julian Smart, 2003) [V].

Note `wxWindow::CreateAccessible()` returns null by default since 3.1.1 so that native controls use the OS-provided accessibility (wxWidgets docs/changes_32.txt) [V].

### Native widgets (window class verified from wxWidgets MSW sources)

| wx class | Win32 window class | Evidence | A11y provider the SR actually talks to |
|---|---|---|---|
| wxButton | `BUTTON` | `CreateControl(wxT("BUTTON"), ...)` in src/msw/button.cpp [V] | Microsoft (MSAA + UIA proxy) |
| wxCheckBox / wxRadioButton | `BUTTON` with BS_AUTOCHECKBOX / radio styles; wx adds MSAA fixups in src/msw/checkbox.cpp, radiobut.cpp, anybutton.cpp (files contain accessible code) [V] | src/msw/checkbox.cpp, radiobut.cpp | Microsoft, plus small wx overrides; note 3.3.x fixes: "Fix regression with wxCheckBox label in screen readers (#26270)" (3.3.3), "fix support for it in wxCheckBox in dark mode" (3.3.2) [V] |
| wxTextCtrl | `EDIT`; `RichEdit20W` (wxTE_RICH); `RICHEDIT50W` (wxTE_RICH2) | src/msw/textctrl.cpp [V] | Microsoft (Edit/RichEdit MSAA+UIA, incl. Text patterns) |
| wxComboBox | `COMBOBOX` | src/msw/combobox.cpp [V] | Microsoft |
| wxChoice | `COMBOBOX` (dropdown-list style) | src/msw/choice.cpp [V] | Microsoft |
| wxListBox | `LISTBOX` | src/msw/listbox.cpp [V] | Microsoft |
| wxCheckListBox | `LISTBOX` with `LBS_OWNERDRAW*` items; src/msw/checklst.cpp contains wx MSAA code for check state [V] | src/msw/checklst.cpp | Microsoft + wx MSAA overrides; check-state a11y added 3.3.2 (#25948) [V] |
| wxSlider | `TRACKBAR_CLASS` (msctls_trackbar32) | src/msw/slider.cpp [V] | Microsoft |
| wxSpinCtrl | `UPDOWN_CLASS` (msctls_updown32) + `EDIT` | src/msw/spinctrl.cpp [V] | Microsoft |
| wxTreeCtrl | `WC_TREEVIEW` (SysTreeView32) | src/msw/treectrl.cpp [V] | Microsoft |
| wxListCtrl | `WC_LISTVIEW` (SysListView32) | src/msw/listctrl.cpp [V] | Microsoft |
| wxNotebook | `WC_TABCONTROL` (SysTabControl32) | src/msw/notebook.cpp [V] | Microsoft |
| wxGauge | `PROGRESS_CLASS` (msctls_progress32) | src/msw/gauge.cpp [V] | Microsoft |
| wxToolBar | `TOOLBARCLASSNAME` (ToolbarWindow32) | src/msw/toolbar.cpp [V] | Microsoft |
| wxMenuBar / menus | native Win32 menus (HMENU) | src/msw/menu.cpp, menuitem.cpp [V] | Microsoft (OS menus are first-class MSAA/UIA citizens) |
| wxStaticText | `STATIC` | src/msw/stattext.cpp [V] | Microsoft |
| wxHeaderCtrl (dataview header) | native header control; wx passes a11y requests straight through: "Under MSW wxHeaderCtrl is a native control so we just need to pass all requests to the accessibility framework" | src/generic/datavgen.cpp, CreateAccessible comment [V] | Microsoft |

### Custom-drawn widgets (wx or Scintilla provides the accessibility, MSAA only)

| wx class | Implementation | A11y provider | Status |
|---|---|---|---|
| wxGrid | Fully generic custom-drawn (src/generic/grid.cpp) | `wxGridAccessible : public wxAccessible` (grid.cpp line 12841: `: wxAccessible(grid)`) => MSAA only [V] | Landed in **3.3.0 (2025-06-06)** per changelog: "Implement accessibility support for wxGrid (Dietmar Schwertberger, #24368)" [V]. PR #24368 itself was closed unmerged ("basic support only... I don't have feedback from actual screen reader users yet") and the work landed via later commits [V]. Fixes continue in 3.3.1-3.3.3. Basic: GetName = row/col info, GetValue = cell text; no UIA Table/Grid provider exists in wx [V]. The report brief's "effective 3.3.1+" is off by one; and "UIA clients reportedly see it as dead" is **unverified**: UIA clients reach MSAA servers through Microsoft's built-in MSAA-to-UIA proxy (learn.microsoft.com winauto docs [V]), and an Accessibility Insights/Inspect session *did* see wx.Accessible-served objects (with naming bugs) in the wxPython regression report [S]. True statement: UIA clients see wxGrid only through the lossy proxy (roles/states/names, no Grid/Table patterns, no header semantics), and its author tuned it against NVDA/JAWS [I] |
| wxStyledTextCtrl (Scintilla) | Scintilla 5.x embedded by wx | **Scintilla's own**, which on Win32 is just system-caret manipulation: "On Win32, the system caret is manipulated to help screen readers" (ScintillaDoc, last edited 2026-07-22) [V]. No MSAA provider, no IA2, no UIA from Scintilla on Windows | wx's contribution (3.3.2, PR #25956, merged 2025-11-09): "Use `Scintilla` as win32 classname for `wxStyledTextCtrl`. This way applications like screen readers know how to interface with it. And forward all win32 messages to the Scintilla control" [V]. I.e. wxSTC a11y works because NVDA and JAWS ship dedicated Scintilla support (NVDA: source/NVDAObjects/window/scintilla.py driving Scintilla messages; source/NVDAObjects/IAccessible/scintilla.py) [V]. The brief's "3.3.x changelog claims full support" is not in the official changelog; the 3.3.2 announcement lists it among "accessibility support improvements" [S]. Net: no structured text interface (no Text pattern) for UIA clients; quality depends on the screen reader's own Scintilla driver |
| wxDataViewCtrl (MSW backend) | **Generic custom-drawn implementation** (src/generic/datavgen.cpp) styled like Explorer via wxSystemThemedControl; NOT a native control on MSW [V]. (On wxGTK it wraps GtkTreeView, on wxOSX NSTableView, so those ports inherit native ATK/NSAccessibility for free [V, docs]) | `wxDataViewCtrlAccessible : wxWindowAccessible` (MSAA) in datavgen.cpp; raises `wxACC_EVENT_OBJECT_FOCUS` via wxAccessible::NotifyEvent [V]; header is native passthrough [V] | So yes: wxDataViewCtrl had wx-written MSAA accessibility before wxGrid did [V that it exists and is MSAA; exact introduction date not pinned]. Same MSAA-only limitation as wxGrid |
| wxRichTextCtrl | Generic custom-drawn (src/richtext) [V, source layout] | Not investigated in this pass | Unknown; likely needs wxAccessible work like other generic classes [I] |
| wxAUI | Generic custom-drawn docking/manager (src/aui) [V, source layout] | Not investigated in this pass | Unknown [I] |

**Why native matters here**: OS-provided controls carry Microsoft-maintained MSAA implementations plus the OS's MSAA-to-UIA proxy mapping, and NVDA/JAWS/Narrator have tuned against them for decades. wxWidgets' own tutorial frames wxAccessible as a fallback for the windows that are *not* standard controls [V].

---

## 2. What "native" actually gets you (and its limits)

- Win32 common controls expose Microsoft-maintained MSAA object models; UIA clients see them through the built-in MSAA-to-UIA client-side proxy ("Proxy is a software component that enables Microsoft UI Automation clients to interact with Microsoft Active Accessibility servers", https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-accessingmsaaservers; see also uiauto-clientsideprovider and "Architecture and Interoperability") [V that the proxy exists and is the interop path].
- Button-as-checkbox exposes UIA Toggle semantics; Edit exposes Value/Text; tree/list expose selection and item navigation through the proxy [I, standard mapping; not item-verified].
- **SysListView32 report mode / Grid-Table question: NOT VERIFIED.** No authoritative Microsoft documentation was found stating that SysListView32 in report view exposes UIA Grid/Table patterns with header items. Secondary search-level evidence suggests the proxy exposes it as a List-style control without synthesized Table/Grid patterns [S]. What is solidly verified: NVDA supports SysListView32 with dedicated, decades-polished code, including an in-process helper DLL (`nvdaHelper/remote/sysListView32.cpp`, `source/NVDAObjects/IAccessible/sysListView32.py`) [V]. So "announced well by NVDA" = yes (via NVDA's own heavy investment, which is a form of ecosystem tuning, not something wx gets for free from Microsoft's UIA), "exposes Grid/Table patterns with headers to UIA clients" = unverified and probably false.
- Practical consequence for the project: the "native controls are announced perfectly by everything" assumption is approximately true for NVDA/JAWS and approximately true for Narrator on simple controls, but table-with-headers semantics in UIA terms are **not** something a plain SysListView32 gives you; if the app needs UIA Table/Grid (e.g. for Narrator or automation), both toolkits require their item-view widgets to provide it (Qt does; wx does not).

---

## 3. Qt Widgets on Windows: how accessibility actually flows

Verified architecture [V]:

1. One top-level window gets the HWND; child widgets are "alien widgets": "Alien widgets are widgets unknown to the windowing system. They do not have a native window handle associated with them" (https://doc.qt.io/qt-6/qwidget.html, "Native Widgets vs Alien Widgets"). Qt paints its own controls.
2. Accessibility is produced by Qt itself: every standard widget supplies a `QAccessibleInterface` ("The ready-made widgets and controls also provide enough metadata to be usable", https://doc.qt.io/qt-6/accessible.html). Nothing third-party (no NVDA/JAWS client code, no speech library) is involved.
3. The qtbase Windows platform plugin contains a complete UIA provider suite written by Qt: `src/plugins/platforms/windows/uiautomation/` with providers for base/window, invoke, toggle, value, rangevalue, selection, selectionitem, grid, griditem, table, tableitem, text, textrange, expandcollapse [V, directory listing].
4. `qwindowscontext.cpp` line ~910: `return QWindowsUiaAccessibility::handleWmGetObject(hwnd, wParam, lParam, result);` — Qt answers WM_GETOBJECT with its UIA providers [V].
5. Events: `qwindowsuiautomation.cpp` wraps `UiaRaiseAutomationEvent`, `UiaRaiseAutomationPropertyChangedEvent` and `UiaRaiseNotificationEvent` from uiautomationcore.dll; `qwindowsuiamainprovider.cpp` maps Qt a11y events to `UIA_AutomationFocusChangedEventId`, property-changed events (including value changes), and `UIA_Window_WindowOpened/ClosedEventId` [V].
6. The Windows backend is **UIA-only** in current releases: the plugin directories for refs 5.15, 6.5 and dev contain the `uiautomation` provider directory and no MSAA-specific provider directory [V; the old IAccessible implementation's last commits in the path query date from 2012, and no `qwindowsaccessibility` file remains in the plugin dir listing].
7. Qt 6.8 added `QAccessibleAnnouncementEvent` (qaccessible.h line 654, "The announcement of a message is requested", since 6.8) and the Windows plugin does call `UiaRaiseNotificationEvent` (one call site in qwindowsuiamainprovider.cpp) [V]; the complete wiring from Announcement event to UIA Notification on Windows was not traced end-to-end in this pass [I: delivery on Windows is implemented or trivially reachable; documented platform files referencing the announcement event are Linux AT-SPI, Cocoa, iOS, WASM, Android].

Evidence that this bridge announces state changes in practice, without any Prism-style speech:

- JASP PR #6173 (merged 2026-04-02) is a performance fix whose root cause **is** Qt firing UIA events: each `setText()` on a QML field "triggered a cross-process UIA notification through the Windows kernel, adding ~65ms overhead per call", visible via ETW in `UIAutomationCore.dll` and intercepted by another application's UIA server (Power Automate). The fix suppresses `QAccessible` updates during bulk form creation [V]. This proves Qt emits UIA events automatically for widget state changes on Windows; no screen-reader SDK is in the loop. (Caveat: the PR concerns Qt Quick/QML; the QAccessible-to-UIA pipeline is the same one the Widgets backend uses [I].)
- NVDA reads Qt apps via UIA: NVDA's UIAHandler is a full UIA client (implements `IUIAutomationNotificationEventHandler` among others) [V], and the testimonial record below (MuseScore, Telegram, JASP) consists of NVDA users consuming Qt UIA output.

Known Qt-side weaknesses (honesty section): accessibility regressions happen inside the bridge (Qt forum thread: QAccessibilityEvent seen by screen readers "worked in Qt 4/5.9, broke in Qt 5.12, then partially recovered" [S]); over-exposed Text patterns make NVDA announce buttons/list items as text in MuseScore 4 (musescore/MuseScore issue #34877) [S]; and apps that draw their own widgets on top of Qt get nothing for free: Telegram Desktop's UI is a custom widget library (Ui:: classes), and its UIA tree shows buttons with empty Name, nested text not exposed, and message action buttons as DATAITEM without InvokePattern (telegramdesktop/tdesktop issue #31129) [V]. Important framing: Telegram is *not* a Qt Widgets app; its problems illustrate the cost of custom-drawn UI in any toolkit, including wx (wxGrid until 2025, Audacity's track view below).

---

## 4. Labeling burden comparison

- **wx**: a control's own label (button text, checkbox text, page title) becomes its accessible name because the OS derives MSAA/UIA names from the window text of native controls [V architecture]. An *external* `wxStaticText` is not automatically associated with the control it labels: wx provides no framework mechanism for this, which is why NVDA (a wxPython app maintained by the NVDA team) ships `guiHelper.addLabeledControl()` and `associateElements()` helpers whose entire purpose is to place a `wx.StaticText` next to a control and pair them (source/gui/guiHelper.py) [V]. When wx's own `wx.Accessible` MSAA server got involved instead, it caused screen readers to announce generic role labels for unnamed controls (wxPython/wxWidgets phoenix issue #1129, Jan 2019) [S].
- **Qt**: a widget's own text likewise becomes the name via `QAccessibleWidget`. For external labels, `QLabel::setBuddy` is documented **only** as a mnemonic/focus mechanism: "keyboard focus is transferred to the label's buddy when the user presses Alt+P"; the QLabel documentation does not claim the buddy gets the label as accessible name [V]. The explicit mechanism is `QWidget::accessibleName`: "the primary name by which assistive technology such as screen readers announce this widget" (qwidget.html) [V].
- **Verdict**: both stacks require explicit per-control labeling work for label-less controls (text entries, lists, sliders). The burden differs negligibly. The owner's phrase "we have to do our own custom labeling" for Qt describes wx equally (NVDA's guiHelper is the existence proof). Neither toolkit magically pairs sibling static text. [V]

---

## 5. The Prism question: what speaks via toolkit vs what needs direct speech

For each stack, classify announcements:

| Event | wx native widgets | wx custom widgets | Qt standard widgets | Qt custom widgets |
|---|---|---|---|---|
| Focus movement | OS MSAA/UIA events [V arch] | wx MSAA via wxAccessible/NotifyEvent [V] | Qt UIA bridge (FocusChanged) [V code] | same, if the widget supplies QAccessible metadata [V arch] |
| State change of focused control (toggle, selection, value, caret) | OS events (Microsoft implementation) [V arch] | wx MSAA events, MSAA only, no UIA patterns [V] | Qt UIA bridge (toggle/value/selection property-changed events) [V code; JASP PR shows events firing] | needs developer-provided QAccessible metadata (Telegram shows the failure mode) [V] |
| Structured text/table semantics to UIA clients | partial, via MSAA proxy; SysListView32 Table/Grid unverified | absent (wx has no UIA) [V] | present: Grid/Table/Text providers in Qt's UIA plugin [V] | manual |
| Background/non-focus events (task finished, results ready, "background terminal updating while unfocused") | nothing automatic; app must act: MSAA events via wxAccessible::NotifyEvent (seen by NVDA/JAWS via MSAA; degraded for UIA-first clients), or direct speech (Prism), or Win32 UIA Notification if the app implements a provider (wx cannot; no UIA support) [V arch + I] | same | nothing automatic from ordinary widgets; app can raise `QAccessibleAnnouncementEvent` (6.8+) which maps to UIA Notification plumbing that NVDA consumes, or use direct speech [V pieces; end-to-end wiring I] | same |

**Answer to the hypothesis**: identical, with one asymmetry. Neither stack announces non-focus/background events by itself; that is exactly the Prism set, and it is the same set in both. The asymmetry: for programmatic "announce this text without focus" wx has only MSAA event hacks or Prism, while Qt offers a sanctioned cross-platform API (announcement event -> UIA Notification, which NVDA's UIAHandler consumes). No evidence was found of any **focused-control** state change that requires Prism in one stack but not the other, for standard widgets. The gap concentrates in **custom widgets**, where both stacks require manual accessibility work (wxGrid took until 2025 and is MSAA-only; Telegram's custom Qt widgets ship unusable UIA without extra work).

---

## 6. Real-world screen reader experience (testimonial evidence; reputation, not proof)

**Qt stack**

- JASP: active accessibility engineering; merged PR #6173 shows the team fixing performance *of the UIA event stream* and treating accessibility events as a normal production concern [V].
- MuseScore 4 (Qt): official handbook: "MuseScore's support for JAWS is not currently as good as it is for Narrator or NVDA on Windows" [S]; issue #34877: NVDA treats buttons, list items and score elements as text (Text pattern overexposure) [S]; community threads report MuseScore 3.6.2 was better for NVDA than 4.x [S]. Recent independent review (Sound Without Sight): "the Windows version works best with NVDA" [S]. Net: usable, improved, but with real toolkit-level rough edges.
- Telegram Desktop: **not** a Qt Widgets app (custom-drawn widget library on Qt). NVDA users report critical UIA issues: unnamed buttons, hidden text, non-invokeable message action buttons (tdesktop #31129) [V]; community projects exist specifically to make Telegram accessible (tdesktop-accessible fork; Zendalona "Accessible Telegram") [S]; r/Blind thread: "Is Telegram unusable with a screen reader?" [S]. Cite honestly: this is evidence against custom-drawn UI and against assuming "Qt" alone fixes anything, not against Qt Widgets' standard controls.

**wx stack**

- Audacity (wxWidgets): official accessibility documentation: "Large parts of Audacity are accessible to users of screen readers on Windows" with "Jaws, NVDA, and on Windows 10, Narrator"; named inaccessible parts are the custom-drawn ones (amplitude envelope editing, time tracks, smart clips); a third-party guide (vip.chowo.co.uk) covers Audacity with screen readers; dedicated audacity4blind mailing list [V page, S details]. This is the best evidence for the owner's thesis: native-widget-heavy wx app, years of real blind use, standard parts fine, custom parts are the gaps.
- NVDA itself is a wxPython application and is the most-used screen reader on Windows; its own GUI must work with NVDA, JAWS and Narrator daily (structural fact [V]; quality implication [I]).
- Counter-evidence within wx: the wx.Accessible MSAA server regression that made screen readers announce generic labels (phoenix #1129) [S], wxCheckBox screen reader label regressions fixed as recently as 3.3.3 (2026) [V], and an NVDA contributor's 2019 request that wxWidgets "build a wxUIA (UI Automation) server, which would especially help Narrator on Windows 10" [S] show the wx ecosystem's a11y is actively maintained but MSAA-limited and occasionally buggy.

---

## 7. Fair verdict on the owner's claim

Claim decomposed:

1. **"If we have a nice native UI, Prism will handle only the dynamic state changes that the UI and the screen reader's native accessibility layers won't tell you (e.g. a background terminal updating while you are not focused on it)."**
   TRUE for wx with standard widgets [V architecture], and the hypothesized Prism set (non-focus/background events) is verified to be the same set in Qt [V code + JASP PR]. One correction: for wx custom widgets, the "native accessibility layer" does not exist (wx has no UIA; wxGrid/wxSTC support is MSAA-only or Scintilla-caret-based), so if the app's centerpiece data grid is wxGrid, announcements for it run through wx's MSAA layer, are basic (name/value per cell only), and are weak for UIA-first clients. For a statistics app, the grid is not an edge case; it is the product.
2. **"Qt needs a lot more Prism usage because it is not native widgets."**
   NOT SUPPORTED for standard Qt Widgets. Qt is indeed not native widgets [V], but its UIA bridge announces focus, toggle, value, selection and window events automatically, with zero app code, through Microsoft's current accessibility API, and NVDA consumes it [V code, V JASP]. Qt needs *more app-side accessibility engineering* only for custom-drawn widgets, exactly like wx does (Telegram vs wxGrid/Audacity symmetries).
3. **"We have to do our own custom labeling and a lot more monkey business figuring out accessibility-consistent labeling."**
   WRONG as a differential claim. Labeling burden is materially identical: neither wx nor Qt auto-associates sibling static text; NVDA's guiHelper exists because wx needs it; QLabel::setBuddy is mnemonic-only and Qt apps must use accessibleName [V all]. wx native controls do get a small freebie (OS-computed names/roles/states), but so do Qt's standard widgets via QAccessibleWidget, with a somewhat higher observed bug rate (MuseScore #34877, Qt 5.12 event regression) [S].
4. **"wx can just interface with the screen reader."**
   TRUE for wx's native widgets (OS does it), FALSE as a blanket statement: wx's own accessibility layer is MSAA-only, has no UIA and no IAccessible2 [V], its grid and editor widgets were usable with screen readers only from wx 3.3.0/3.3.2 (2025-2026) [V], and UIA-first clients (Narrator) are the documented weak spot (2019 request for wxUIA [S]; lossy MSAA proxy [V path, I quality]). Meanwhile Qt's grid/table story exposes real UIA Grid/Table patterns today [V provider files], which for a data-analysis product aimed at screen reader users is a significant point in Qt's favor if UIA clients (Narrator, automation, future NVDA defaults) matter.

**Bottom line**: the owner's mental model is correct about where each stack's announcements come from and correct that Prism is needed only for non-focus events; it is incorrect that Qt shifts substantially more announcement work into Prism, and incorrect that labeling is a Qt-specific burden. The honest trade-off is different: wx gives Microsoft-maintained implementations for standard controls (fewer toolkit bugs, best-in-class NVDA/JAWS behavior, Audacity-style track record) but an MSAA-only, young, and basic implementation for its custom grid/editor widgets; Qt gives a uniform, UIA-native implementation for everything including tables, at the price of trusting Qt's bridge (occasional regressions, per-widget quirks) and doing custom-widget a11y work itself when it draws its own controls. The Prism requirement is equal; the grid-and-editor requirement is where the stacks actually differ.

---

## 8. Sources

Primary source files (GitHub, fetched via API):
- wxWidgets: docs/changes.txt; docs/changes_32.txt; src/msw/ole/access.cpp; src/msw/window.cpp; src/msw/{button,combobox,choice,listbox,checklst,slider,spinctrl,treectrl,listctrl,notebook,gauge,toolbar,stattext,textctrl,checkbox,radiobut,anybutton,menu}.cpp; src/generic/grid.cpp; src/generic/datavgen.cpp; include/wx/generic/grid.h; PRs #24368, #25956. Repository: https://github.com/wxWidgets/wxWidgets
- Qt: src/plugins/platforms/windows/uiautomation/ (full provider suite); qwindowscontext.cpp; qwindowsuiautomation.cpp; qwindowsuiamainprovider.cpp; src/gui/accessible/qaccessible.h/.cpp. Repository: https://github.com/qt/qtbase
- NVDA: source/gui/guiHelper.py; source/UIAHandler/__init__.py; source/NVDAObjects/IAccessible/sysListView32.py; source/NVDAObjects/IAccessible/scintilla.py; source/NVDAObjects/window/scintilla.py; nvdaHelper/remote/sysListView32.cpp. Repository: https://github.com/nvaccess/nvda
- Telegram Desktop issue #31129: https://github.com/telegramdesktop/tdesktop/issues/31129
- JASP PR #6173: https://github.com/jasp-stats/jasp-desktop/pull/6173
- wxPython regression: https://github.com/wxWidgets/phoenix/issues/1129 and https://discuss.wxpython.org/t/possible-regression-wx-accessible-causes-screen-readers-to-announce-generic-labels-if-wx-control-name-kwarg-is-empty/30570
- MuseScore issue #34877: https://github.com/musescore/MuseScore/issues/34877

Documentation and announcements:
- wxWidgets accessibility tutorial: https://wxwidgets.org/docs/tutorials/accessibility/
- wxWidgets 3.3.0 release: https://wxwidgets.org/news/2025/06/wxwidgets-3.3.0-released/
- wxWidgets 3.2.10/3.3.2 release: https://wxwidgets.org/news/2026/03/wxwidgets-3.2.10-and-3.3.2-released/
- wxWidgets class docs: https://docs.wxwidgets.org/trunk/classwx_data_view_ctrl.html
- Scintilla documentation (Accessibility; Win32 = caret manipulation): https://www.scintilla.org/ScintillaDoc.html
- Qt accessibility: https://doc.qt.io/qt-6/accessible.html ; https://doc.qt.io/qt-6/qwidget.html ; https://doc.qt.io/qt-6/qlabel.html
- Microsoft MSAA-to-UIA interop: https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-accessingmsaaservers ; https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-clientsideprovider ; https://learn.microsoft.com/en-us/windows/win32/winauto/architecture-and-interoperability
- Audacity accessibility: https://manual.audacityteam.org/man/accessibility.html
- MuseScore accessibility handbook: https://musescore.org/en/handbook/4/accessibility
- Qt accessibility event regression thread: https://forum.qt.io/topic/110464/qaccessibilityevent-not-being-seen-by-screen-reader-or-accessibility-insights
- Sound Without Sight MuseScore review: https://soundwithoutsight.org/demo-using-musescore-studio-with-a-screen-reader/
- Telegram accessibility projects (secondary): https://github.com/rezabakhshilaktasaraei/tdesktop-accessible ; https://zendalona.com/accessible-telegram-desktop/ ; https://www.reddit.com/r/Blind/comments/1je7ud5/is_telegram_unusable_with_a_screen_reader/

Explicitly unverified / open questions:
- Whether SysListView32 report mode exposes UIA Grid/Table patterns with headers (secondary evidence says List-only; requires hands-on Inspect/Accessibility Insights pass).
- Narrator's concrete behavior on wxGrid today (proxy path exists; quality untested).
- wxRichTextCtrl and wxAUI accessibility status (not investigated).
- End-to-end wiring of Qt 6.8 QAccessibleAnnouncementEvent to UiaRaiseNotificationEvent on Windows (both pieces verified to exist; full path not traced).
