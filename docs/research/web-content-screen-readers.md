# Screen reader experience of an HTML results pane in an embedded web view

Research question: should stataccess render the results/output pane (statistical tables, notes, plot descriptions, generated code) as well-marked-up HTML in an embedded web view (wxWebView/WebView2 on Windows) rather than as native widgets? This document evaluates the screen reader side only. Research date: 2026-09-29.

## 1. Executive summary

**Verdict: Yes. An HTML results pane in an embedded web view is a first-class reading experience for NVDA users, and is very likely the best available option for reading statistical output, with four concrete caveats.**

Decisive evidence:

- NVDA's most mature, best-documented navigation surface is its browse mode (virtual buffer) over web content, and its table navigation model (quick keys, cell-by-cell movement with automatic header announcement) works specifically on HTML tables with `th` markup. There is no native-widget equivalent of this navigation model on Windows.
- NVDA explicitly supports WebView2 content: it ships an app module for `msedgewebview2.exe`, and its own developer guide states "By default, apps employing Edge WebView2 such as modern Outlook (olk.exe) are displayed as a webpage", i.e. browse mode is on for WebView2 content without developer work. NVDA also carries a dedicated `WxWebView` handler for exactly our stack (a wxWidgets app hosting a web view), including refocusing logic.
- Two shipping, blind-community-relevant statistics applications already use this exact pattern: jamovi (HTML client in an Electron shell) publishes an accessibility statement covering NVDA and JAWS with VPAT reports; JASP renders its results pane inside a QtWebEngine `WebEngineView`. Neither has abandoned the approach.
- The published blind-statistics literature (Godfrey 2013; Godfrey and Loots 2014; Godfrey, Murrell and Sorge 2018) consistently points blind users toward plain text/HTML output read in a browser or editor, and away from native GUI grid controls.

Caveats (details in sections 3, 4, 8):

1. ARIA live regions are reportedly silent under NVDA in WebView2 content (open NVDA bug, filed December 2025) while working in standalone Edge/Chrome. Do not build result-update announcements on live regions; move focus to a heading instead.
2. The native/web focus boundary needs deliberate handling. NVDA's own source contains workarounds for wxWebView apps because "First focus might fail when the inner window is not yet created" and duplicate focus events occur.
3. JAWS on WebView2 has a history of lagging (Microsoft acknowledged a "known issue with JAWS and NVDA" reading the UIA tree in 2022, since fixed for the WinUI case). JAWS now ships support and training for the WebView2-based new Outlook, but expect slower fixes than for NVDA.
4. NVDA reads embedded Chromium content over UIA ("Use UIA with Microsoft Edge and other Chromium based browsers when available", default "Only when necessary"), a path NVDA's docs describe as less mature than the in-process route used in full browsers. Behavior differences versus standalone Edge are possible and must be tested with real tables.

## 2. NVDA browse mode over HTML tables: the facts

All in this section verified against the official NVDA 2026.2 user guide (nvaccess.org) unless noted.

- Browse mode presents complex read-only documents (web pages) "as if it were a normal text document", flat representation, cursor-key navigable. Documented supported hosts: Mozilla Firefox, Internet Explorer, Thunderbird, HTML messages in Outlook, Google Chrome, Microsoft Edge, Adobe Reader, Foxit Reader, Kindle for PC. NVDA treats WebView2/Electron app content as web pages too (see section 3).
- Focus vs browse mode: NVDA+space toggles. Browse mode automatically switches to focus mode when you reach a control needing it (edit fields, lists, buttons that react), and returns to browse mode on plain content or Escape. Audio indication of mode changes is a setting. This is the model users already know from the web.
- Quick nav single letters (Shift = previous): `t` table, `h` heading (1-9 by level), `k` link, `b` button, `l` list, `d` landmark, `g` graphic, `n` non-linked text, and more. Shift+comma / comma jump to the start of / past the containing element. This gives a "jump straight to the results table, then to the third heading" experience native grids cannot offer.
- Elements List (NVDA+f7) lists all tables (and headings, links, landmarks) in the document for direct selection.
- Table commands (browse mode, system caret): Ctrl+Alt+arrows move one cell in each direction; Ctrl+Alt+Home/End jump to first/last column; Ctrl+Alt+PageUp/PageDown first/last row; NVDA+Ctrl+Alt+arrows read or Say-All an entire row or column with the caret staying put or moving. Plain arrows also work because the table is flattened text.
- Header announcement: this is the decisive feature. With NVDA's Document Formatting setting "Table row/column headers" enabled (choices Off / Rows / Columns / Rows and columns), navigating cells announces the associated column and/or row header before the cell content. Independent expert write-ups confirm the mechanics: Leonie Watson (tink.uk): pressing `t` announces the caption and dimensions ("Average daily tea and coffee consumption... Table with 3 columns and 4 rows"); moving cell to cell announces "Coffee / Column 2 / 5 cups" and "Eisha / Row 3 / 1 cup"; "This ability to navigate the table... is entirely dependent on the proper HTML (or equivalent ARIA roles) being used; especially the th elements that act as row and column headers." The browser computes header association from `<th>`, `scope`, `headers`; NVDA just speaks it.
- Caption: a `<caption>` becomes the table's accessible name and is announced when jumping to the table. This is where "Table 2: ANOVA of yield by treatment" belongs.
- Interactive elements inside table cells (buttons, links): quick nav reaches them; activating one can flip NVDA into focus mode; Escape returns to browse mode. For a read-only results pane we mostly avoid this, but it is standard, well-understood behavior.
- Merged cells (rowspan/colspan): I did not find authoritative NVDA documentation on merged-cell header behavior. Browsers compute header association for spanned cells and quality is generally good but not guaranteed for complex layouts; treat complex colspan tables as a test item, not an assumption. (Uncertain, flagged.)
- Layout tables are excluded by default ("Include layout tables" off), so only real data tables are advertised via the `t` key, as long as we do not use tables for layout.
- Buffer staleness escape hatch: NVDA+f5 refreshes the browse-mode buffer of the current document; NVDA+Ctrl+F find, NVDA+F3 find-next work inside the buffer. Useful if a re-render ever leaves the buffer stale, but the app should not rely on users knowing this.

Community standing: "reading data tables in a browser with NVDA" is the reference experience in accessibility practice; WebAIM's NVDA tutorial dedicates a tables practice page to exactly these keystrokes (webaim.org/articles/nvda/tables.htm), and training curricula (e.g. California Department of Rehabilitation NVDA lessons) teach tables this way. JAWS behaves similarly (its virtual cursor also announces column/row context in marked-up tables), with minor differences Watson documents (JAWS enters the first cell and does not repeat the caption).

## 3. Embedded WebView2 (Chromium) content under the three Windows readers

### Microsoft's contract

- "WebView2 uses UIA for its accessibility tree." (Microsoft engineer, WebView2Feedback issue #2330, 2022). Renderer accessibility is enabled on-demand when a screen reader is detected; the `force-renderer-accessibility` browser flag can force it on instead, and `disable-renderer-accessibility` overrides that (Microsoft Learn, "WebView2 browser flags"). The flags doc warns production apps should not rely on flags; on-demand detection is the supported production path.
- Issue #2330 (WinUI 3 + WebView2, reported as fully inaccessible with NVDA and JAWS, partially Narrator) was closed as fixed: "Looks like this was addressed in WinAppSDK 1.6 and serviced back to 1.5" (Microsoft, in-thread). That issue was specific to WinUI hosting, but it documents both the failure mode and that Microsoft repairs screen reader access to WebView2 when it breaks.

### NVDA

- NVDA ships `source/appModules/msedgewebview2.py` (2024, NV Access/Joseph Lee): maps WebView2 host processes to the parent app so app modules and browser recognition work.
- NVDA developer guide: "By default, apps employing Edge WebView2 such as modern Outlook (olk.exe) are displayed as a webpage." An app module can set `disableBrowseModeByDefault = True` to turn browse mode off for app-like interfaces. For a read-only results pane, browse mode is precisely what we want, so the default works in our favor.
- NVDA `NVDAObjects/IAccessible/wx.py` contains a `WxWebView` class that detects a wxWidgets `wxWebView` client object and handles both the IE-webview case and the "Edge WebView2 control" case, waiting for the inner `Chrome_RenderWidgetHostHWND` window and suppressing duplicate focus events (see section 4). This is direct evidence that wxWidgets-hosted WebView2 under NVDA is a supported, engineered-for scenario, and that NV Access has already fixed the boundary bugs for it.
- Feature request #16705 (closed/implemented): "With Microsoft Edge WebView2 runtime, apps can display their interfaces using web technologies. For NVDA users, this allows interacting with apps with familiar web navigation commands such as first letter navigation, elements list, browse mode find, among others." Recent NVDA release announcements on the nvda mailing list tout "browse mode support for Electron and WebView2-based applications such as Microsoft Teams, Slack, WhatsApp" (the exact version was not pinned in my sources; treat the version claim as uncertain, the capability as verified).
- Ongoing gaps: issue #19329 (open, triaged P3, December 2025): ARIA live region changes are not announced in a WinUI3+WebView2 app under NVDA, while the same page works in Edge/Chrome and Narrator announces it in the WebView2. Practical consequence below (section 8). Issue #19276 tracks mouse-tracking differences in Chromium 142+ via UIA.
- NVDA advanced setting "Use UIA with Microsoft Edge and other Chromium based browsers when available", default "Only when necessary" (settingsDialogs.py): in full browsers NVDA prefers its in-process injection; in embedded content it falls back to UIA. NV Access has stated the UIA path "may not provide the same level of access" as its classic path (wording from their docs/announcements; paraphrase, flagged as such). Expect 95% parity with standalone Edge for standard HTML tables, and verify header announcement behavior in testing.

### Narrator

- Works through the UIA tree WebView2 already exposes; Microsoft's baseline statement in #2330 was "If you try the Narrator screen reader it should work correctly." In issue #19329, Narrator announced live-region changes in WebView2 where NVDA stayed silent, i.e. Narrator is currently the most reliable reader for at least one dynamic-content feature of WebView2.

### JAWS

- JAWS's virtual cursor works over Chromium UIA content; Microsoft documents using it in Chromium-based hosts (Teams virtual cursor guide), and Vispero shipped "An Introduction to the New Outlook with JAWS" training (February 2025) for the WebView2-based Outlook, with support listed for new Outlook 2024.2406.121 or later.
- History: in 2022 Microsoft acknowledged a "known issue with JAWS and NVDA" reading WebView2's UIA tree (issue #2330). JAWS users on mailing lists reported the new Outlook as initially less accessible than classic Outlook. Net: JAWS works with embedded Chromium today, but the WebView2 path has historically been the last to stabilize. (Assessment partly from community reports; flagged.)

### Differences vs a standalone browser that matter for table reading

- Same engine, same renderer accessibility code, same UIA tree shapes, so markup-driven table semantics behave the same. What differs: (a) reader-side transport (NVDA uses UIA fallback rather than in-process injection), (b) focus hand-off across the native/web boundary (section 4), (c) timing of accessibility activation (screen reader detection at runtime), and (d) release cadence: the WebView2 Runtime is evergreen, so fixes arrive without app updates.

## 4. Focus transitions between native widgets and web content

Verified mechanics, from NVDA's own source:

- `NVDAObjects/IAccessible/wx.py` (`WxWebView`): when the wxWebView client object gains focus, NVDA suppresses reporting of it ("redundant since it redirects focus to its inner content") and refocuses into the inner web document. For WebView2 the code comments: "First focus might fail when the inner window is not yet created", and NVDA waits for `Chrome_RenderWidgetHostHWND` to exist, suppressing "duplicate or unwanted focus events of the Web View parent control". Two facts follow: (1) the boundary is engineered to work today; (2) it required nontrivial fixes, so boundary regressions are possible on either side's updates.
- Announcement behavior when crossing: a native button announcing "Run analysis, button" followed by focus landing on the web area announces the focused web element (e.g. "Results, heading level 1") and, because WebView2 content is treated as a web document, browse mode becomes available. There is no "you have entered a browser" announcement; it is designed to be seamless. If the inner window has not finished creating, the first focus can be lost (the bug NVDA works around); an app should set initial focus to a real element inside the document after load, not leave it on the container.

Reported pitfalls in hybrid apps (all from the NVDA tracker):

- Issue #19655 (closed): WhatsApp Desktop (WebView2): NVDA users requested an app module to force focus mode because browse-mode defaults made chat input interaction awkward. Lesson: the browse/focus default must match each pane's role. A read-only results pane wants browse mode; data entry panes want focus mode.
- Issue #17566 (closed): ChatGPT Windows app (WebView2): new responses were not automatically read after opening a new window. Lesson: dynamic content announcements in embedded web content are the fragile part, not static reading.
- Issue #13493 (closed): a CEF-based custom browser app was not recognized as browse-mode-ready. NVDA fixed generic recognition for Chromium-embedded apps; ours is a mainstream case (wxWebView+WebView2) that NVDA explicitly handles.
- General mixed-tree confusion: I found no evidence of current NVDA confusion between the wxWidgets native tree and the WebView2 tree once the boundary fixes landed (the wx.py handler exists precisely to keep the two separated). Flag: no negative reports found is not proof of absence.

## 5. Statistics and data software precedents

| Software | Results/output rendering | Screen reader evidence | Assessment |
|---|---|---|---|
| jamovi | HTML client; desktop app is an Electron (Chromium) shell (verified: `electron/` tree in the jamovi/jamovi repo; server+browser is the primary dev mode). Results are HTML; HTML export carries heading/table structure tags. | Official accessibility statement (jamovi.org/accessibility.html): "Most of jamovi (as of jamovi 2.6.15) has been designed or adapted to work with screen readers such as NVDA and JAWS"; VPATs for WCAG 2.2 A/AA, Section 508, EN 301 549. Known roadmap gaps: plot descriptions absent (tabular alternatives provided; targeted January 2027), partial annotation keyboard access, tagged PDF export pending. | The closest precedent for our plan. HTML-in-embedded-browser is what they ship, with institutional accessibility investment behind it. Their plot-description gap is a warning to copy the "tabular alternative" mitigation. |
| JASP | Results pane rendered inside a QtWebEngine `WebEngineView` QML component with a QWebChannel bridge (`resultsJsInterface`), verified from source: `jasp-stats/jasp-desktop`, `Desktop/components/JASP/Widgets/MainPage.qml` (imports QtWebEngine/QtWebChannel at lines 20-21; `WebEngineView` at line 312; `webChannel.registeredObjects`). Data sheet is a native Qt table; results are web. | No accessibility issues found in the jasp-stats tracker via search (absence of evidence only; JASP publishes no a11y statement that I found). | Confirms the HTML-results pattern is independently chosen by a second major open-source stats app, including on Windows. Their native-grid data editor vs HTML results split matches our proposed architecture. |
| RStudio / Posit | RStudio Desktop is Electron/web front end (since ~v1.0). Positron is VS Code/Code OSS based (Electron), stable mid-2025. | Godfrey 2013 (R Journal 5(1)): RStudio "is not useful to a blind user relying on screen reading software." Godfrey's own catalog (r-resources.massey.ac.nz/statsoftware/), last tested RStudio 1.3: "Not accessible for screen reader users (Windows and Linux have been tested)", while noting "RStudio is putting effort into its accessibility". Posit now publishes a Screen Reader user guide for RStudio (docs.posit.co). Positron: no dedicated blind-user reports found (uncertain/limited evidence). | Consensus has not flipped: blind R users still treat the console (or BrailleR workflows) as the accessible path; the web-UI front ends improved but are not praised. Lesson: an embedded web UI is not automatically accessible; the markup and the interaction design carry the accessibility, not the tech stack. |
| SAS | ODS output to HTML destination. | Godfrey and Loots 2014 (JSS 58:s01, DOI 10.18637/jss.v058.s01) review R, SAS, SPSS, Minitab for blind users. Massey catalog (Godfrey's own text): SAS programs are plain text and fully accessible; output saved as HTML: "Reviewing the output in html reduces this problem a little"; SAS help on the web is "very accessible for blind users". The exact brief phrase "ODS HTML output very easy to navigate" could not be verified against full text (JSS software reviews carry no abstract; PDF not directly retrievable) - flagged unverified, the substance is corroborated by the author's own catalog. | The oldest evidence that blind analysts deliberately route statistical output into HTML and read it in a browser. |
| Minitab Express | Output as PNG graphics. | Massey catalog: "a dog" from an access viewpoint - output was png graphics only. | The canonical failure mode: results as images. |
| DIAGcess (Godfrey, Murrell, Sorge, ICCHP 2018) | "An Accessible Interaction Model for Data Visualisation in Statistics" (Springer LNCS): layered exploration of statistical graphics delivered as accessible HTML+SVG in the browser. | Cited and built upon by later work (MAIDR, arXiv 2024, which adds braille and sonification, also browser-based HTML+SVG). | The research line for accessible statistical graphics converged on browser-delivered HTML+SVG, i.e. the same rendering substrate as our proposed results pane. |

## 6. What the literature's stance means for us

The published blind-statistics literature does not say "HTML" explicitly as a mandate, but its consistent recommendation decomposes into exactly the properties of well-marked HTML output: linear plain-text-plus-structure that a screen reader can navigate non-visually, tables with real header semantics, and graphics with textual/tabular alternatives, all consumable in the user's preferred reader and browser. Godfrey's R-markdown slogan captures it: "we can have our html while the sighted have their pdf, all from the same source file" (Massey catalog). SPSS/Minitab-style native grid output is repeatedly on the wrong side of these reviews, and Minitab Express shows the image-based alternative is worst-in-class. The literature therefore supports an HTML results pane, with the caveat that none of these papers studied embedded web views specifically; they studied HTML output read in browsers and editors. The embedded-view delta is covered by section 3.

## 7. Trade space: native grid vs HTML table for READING

Native wxGrid (or similar):

- Accessibility path: wxWidgets `wxAccessible`, which on Windows wraps Microsoft Active Accessibility (MSAA/IAccessible). wxGrid ships `wxGridAccessible` and `wxGridCellAccessible` (declared in `include/wx/generic/grid.h`, lines 126-127; `CreateAccessible()` at line 2527).
- What the reader gets: per-cell role/name/value announcements while arrowing with focus mode. No browse mode, no quick-nav keys, no Elements List entry, no header-association semantics (MSAA's table support has no header mapping; NVDA cannot announce "column header then value" for an MSAA grid the way it does for HTML), no say-all-in-row/column.
- Reader-engine dependency: none from the browser side, but MSAA grids still depend on each reader's MSAA shims, which NVDA maintains for legacy reasons and which receive the least development attention. For reading large statistical tables this is strictly the weaker experience. (Assessment; the wxGrid classes' existence is verified, the announcement quality characterization is inference from the MSAA API surface.)
- Editing: must stay native regardless; this research only covers the read-only results pane.

Native Qt table (for comparison, since JASP does it for data):

- UIA Grid/Table patterns plus IAccessible2 table interfaces can expose row/column headers properly; this is materially better than wxGrid/MSAA. But there is still no browse mode, no virtual-buffer quick nav, no Ctrl+Alt+arrow header-announcing caret navigation, and no Elements List table jump. JASP chose it for the editable data sheet, and chose web rendering for the results they expect people to read.

HTML table in the embedded view:

- Wins: NVDA's most mature navigation surface (section 2); header announcement from `th`/`scope`; `t` jump plus caption; linear reading order is under our control in markup; find-in-page; cheap textual alternatives for plots adjacent to them; export/copy semantics match what blind users already request (HTML exports with structure tags, per jamovi).
- Costs: behavior is reader-dependent (NVDA strongest, JAWS slightly divergent conventions, Narrator adequate but with its own quirks); users must manage browse/focus mode if we put interactive controls in the pane (keep the pane read-only and the problem mostly disappears); virtual-buffer rebuild on every re-render (section 8); WebView2 Runtime dependency and its evergreen update cycle; NVDA's UIA-for-embedded-Chromium path is slightly less battle-hardened than its full-browser path.

Net for a read-only results pane: HTML is the stronger choice for the reading experience; the native grid remains right for data editing.

## 8. Failure modes to avoid (checklist for our HTML templates)

1. No div soup. Results must be real `<table>` elements with `<caption>`, `<th scope="col">`/row headers. Header announcement is "entirely dependent on the proper HTML" (Watson). If a value grid is built from divs with CSS grid, the `t` key, header announcement, and dimensions announcement all disappear.
2. Never render results (tables or plots) as images only. This is the Minitab Express anti-pattern blind reviewers singled out. Every plot needs a textual description and/or the tabular data behind it (jamovi's interim "tabular alternatives" mitigation; DIAGcess/MAIDR go further with layered HTML+SVG exploration).
3. Do not rely on ARIA live regions for "results are ready" announcements in WebView2: NVDA bug #19329 (open, December 2025) reports live-region changes silent in WebView2 under NVDA while working in Edge/Chrome. Prefer moving keyboard focus to a results heading (e.g. a heading "Results: ANOVA") after computation completes, and/or expose a keyboard "read results" action. Keep live regions as an additive extra for Narrator/JAWS.
4. Avoid focus mode traps: keep the results pane non-interactive read-only HTML (no widgets that flip NVDA to focus mode mid-read). Interactive controls belong in native toolbars. If a control must live in HTML, use elements with correct roles so mode switching is predictable.
5. Handle re-renders without losing the reader's place: prefer in-place DOM updates of a single stable document over `LoadHtml`/navigation that rebuilds the virtual buffer; when new results replace old, move focus deliberately to the new section's heading; do not leave focus on a removed node (NVDA then falls back to unpredictable positions). Provide a "skip to results" heading structure so users can re-find position with `h`/`t` quickly.
6. Set initial focus inside the document after load (not on the wxWebView container), because the first focus can fail while the inner window is created (NVDA's own wxWebView workaround documents this) and a container-focus leaves users stranded in object traversal.
7. Keep browse mode enabled (the WebView2 default per NVDA's developer guide). Do not mimic app-like interfaces that push NVDA toward focus-mode defaults.
8. Test the header announcement path under NVDA with a realistic results table in the actual wxWebView embed, not just in a standalone browser, because NVDA uses its UIA fallback for embedded Chromium and NV Access describes that path as used "only when necessary".
9. Watch merged-cell tables (colspan summary rows): behavior is not authoritatively documented; test or avoid heavy spans in result tables.
10. Remember exported artifacts matter too: jamovi's statement that their HTML exports carry structure tags while their PDFs do not is the same trade we will face; HTML export should be a first-class output, not an afterthought.

## 9. Sources

NVDA:

- NVDA 2026.2 User Guide (browse mode, quick nav, table commands, settings): https://download.nvaccess.org/documentation/userGuide.html
- NVDA source, wxWebView handling: https://github.com/nvaccess/nvda/blob/master/source/NVDAObjects/IAccessible/wx.py
- NVDA source, WebView2 app module: https://github.com/nvaccess/nvda/blob/master/source/appModules/msedgewebview2.py
- NVDA developer guide, hosted apps / WebView2 browse mode default: https://github.com/nvaccess/nvda/blob/master/projectDocs/dev/developerGuide/developerGuide.md
- NVDA issue #19329 (ARIA live in WebView2, open): https://github.com/nvaccess/nvda/issues/19329
- NVDA issue #16705 (WebView2 app modules, closed): https://github.com/nvaccess/nvda/issues/16705
- NVDA issue #19655 (WhatsApp focus mode request): https://github.com/nvaccess/nvda/issues/19655
- NVDA issue #17566 (ChatGPT WebView2 auto-read): https://github.com/nvaccess/nvda/issues/17566
- NVDA issue #13493 (CEF browse mode recognition): https://github.com/nvaccess/nvda/issues/13493
- NVDA issue #19276 (Chromium 142+ UIA mouse tracking): https://github.com/nvaccess/nvda/issues/19276
- NVDA settingsDialogs.py (UIA-with-Chromium setting, default "Only when necessary"): https://github.com/nvaccess/nvda/blob/master/source/gui/settingsDialogs.py

Table navigation practice:

- Leonie Watson, "How screen readers navigate data tables": https://tink.uk/how-screen-readers-navigate-data-tables/
- WebAIM NVDA practice, tables: https://webaim.org/articles/nvda/tables.htm
- California DOR NVDA lesson 8 (tables): https://srt.csb-cde.ca.gov/nvda/nvda-lesson-8.html

WebView2 accessibility:

- MicrosoftEdge/WebView2Feedback #2330 (closed; UIA statement; JAWS/NVDA known issue; fixed in WinAppSDK 1.6): https://github.com/MicrosoftEdge/WebView2Feedback/issues/2330
- Microsoft Learn, WebView2 browser flags (`force-renderer-accessibility`, on-demand screen reader detection): https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/webview-features-flags
- Microsoft Learn, Edge vs WebView2 feature differences: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/browser-features
- JAWS virtual cursor with Chromium-based Teams: https://support.microsoft.com/en-us/accessibility/teams/use-microsoft-teams-with-the-jaws-virtual-cursor
- winaccess groups.io notes (JAWS support for new Outlook, WebView2): https://winaccess.groups.io/g/winaccess/topic/notes_interacting_with/107205074
- NVDA mailing list announcement re browse mode for Electron/WebView2 apps: https://nvda.groups.io/g/nvda/topics (announcement page; exact release version not pinned)

Statistics software:

- jamovi accessibility statement: https://www.jamovi.org/accessibility.html ; jamovi repo (Electron shell): https://github.com/jamovi/jamovi
- JASP source, QtWebEngine results pane: https://github.com/jasp-stats/jasp-desktop/blob/development/Desktop/components/JASP/Widgets/MainPage.qml
- Godfrey 2013, "Statistical Software from a Blind Person's Perspective", R Journal 5(1): https://journal.r-project.org/articles/RJ-2013-007/
- Godfrey and Loots 2014, JSS 58:s01: https://www.jstatsoft.org/article/view/v058s01 (DOI 10.18637/jss.v058.s01)
- Godfrey's statistical software catalog for blind users: https://r-resources.massey.ac.nz/statsoftware/
- Godfrey, Murrell, Sorge 2018, "An Accessible Interaction Model for Data Visualisation in Statistics", ICCHP 2018 (Springer LNCS); successor: MAIDR, https://arxiv.org/abs/2401.10377 (arXiv listing via search)
- RStudio screen reader guide (Posit): https://docs.posit.co/ide/user/ide/guide/accessibility/screen-reader.html
- Positron: https://positron.posit.co/

wxWidgets grid accessibility:

- wxWidgets `include/wx/generic/grid.h` (wxGridAccessible, wxGridCellAccessible, CreateAccessible): https://github.com/wxWidgets/wxWidgets/blob/master/include/wx/generic/grid.h

Uncertain items, consolidated: exact NVDA release that added Electron/WebView2 browse-mode support; the verbatim "ODS HTML ... very easy to navigate" sentence from Godfrey and Loots 2014; merged-cell header behavior under NVDA; Positron blind-user experience; wxGrid announcement quality in practice (inferred from MSAA API surface, not user reports).
