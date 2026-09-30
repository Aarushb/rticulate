# stataccess Product Requirements Document

Status: **APPROVED**, planning gate passed 2026-09-29. The owner approved the plan with these resolutions: stack decided by the M0 bake-off (wxDragon leads, PySide6 runner-up), both R and SPSS syntax committed (R first), Windows-first **with the explicit condition that cross-platform support stays scoped and worked toward, never deferred away**, and the working title "stataccess" staying until a better name shows up. Implementation has begun. Research backing for every claim lives in [`docs/research/`](research/).

---

## Why this exists

I'm a visually impaired computing science student. In my first stats course, the prescribed tool was R Commander, and its interface didn't work with a screen reader. That pushed me to bare R in the terminal, which works, but the experience has a ceiling: command-line output has no automatic reading, I end up reviewing objects one at a time to work out what I'm even looking at, and `BrailleR`'s linearized output gets overwhelming the moment a table has any actual structure. Reading a 6x4 ANOVA table as one uninterrupted speech stream is not reading it.

The research behind this document confirms both halves of that experience are structural, not bad luck. Every mainstream GUI statistics package fails blind users at a different layer: R Commander sits on Tcl/Tk, which "does not communicate with the screen reading software" (Godfrey 2013); PSPP is GTK 3, which has no UI Automation backend on Windows at all; SPSS is tuned for JAWS specifically, needs the Java Access Bridge, and ships icon-only graph dialogs. Meanwhile the tools that ARE accessible are linear text tools, and linear text collapses on complex tables. The published blind-statistics literature (Godfrey, Murrell and Sorge, ICCHP 2018) proposes the fix: layered, navigable output instead of one long stream. Nobody has shipped that inside a modern GUI statistics package.

That's the product.

## The one-sentence pitch

A desktop statistics application, for Windows first, where a blind student and a sighted classmate run the same analyses through the same interface, choosing per-task between point-and-click dialogs and typed syntax in R or SPSS, and where every result arrives as both a navigable, cell-addressable table and a one-sentence spoken summary.

## Product decisions

### Decision 1: one unified application (GUI and syntax in the same process, over the same engine)

I went into the research leaving this open, and the evidence closed it firmly: every tool that got the GUI/syntax relationship right does it inside one app. R Commander records every dialog's R command in a script pane. SPSS dialogs have a Paste button that emits editable syntax. jamovi has a syntax mode that annotates every analysis with its equivalent `jmv::` R call. JASP shipped an R syntax mode too (2022 through 2025, runnable outside JASP via `jaspSyntax`). The pattern has a name in the literature (R Commander's design goal of making visible "the relationship between choices made in the GUI and the R commands") and it is the single most transferable idea across the whole landscape.

Splitting into two applications would break exactly that. The value is walking over: click through a dialog, look at the code it generated, edit the code, re-run it, then go back to the dialog with the model still active. One dataset, one session, two input surfaces. There is no version of that as two programs that isn't strictly worse.

### Decision 2: dialogs always write code, non-optionally

In R Commander the script record is automatic and always on; in SPSS it's on demand via Paste. We take the stronger R Commander position: every dialog generates its exact R code, always visible with the result, because the code shown must be the code that ran (the engine generates and returns the deparsed call itself, so the two cannot drift). This is also the pedagogical bridge: a student who learns statistics in this app is learning R at the same time, in the dialect their course actually uses.

### Decision 3: results are structured objects, not console text

Every analysis returns typed, labeled result blocks: tables (real column headers, typed cells, number formats), notes (severity plus text, never color-coded severity), plots (an image plus a structured description plus the plotted data as a table), and a computed spoken summary. The output pane renders these as native accessible tables the screen reader can navigate cell by cell with row and column headers, with a summary-first reading order and keyboard drill-down (summary, then component, then element, following the ICCHP 2018 model). This is the direct answer to both failure modes in the Why section: unstructured console text, and linear dumps that overwhelm.

### Decision 4: accessibility from the toolkit up, with a strict speech policy

The GUI framework must expose a genuine UI Automation tree on Windows (and AX on macOS, AT-SPI on Linux), because native widgets announcing themselves is the entire foundation; programmatic speech cannot compensate for a toolkit the screen reader can't see. Direct screen reader speech exists in the product for exactly two situations: analysis lifecycle announcements (started, milestones, completion) and result summaries, both delivered without moving focus, through Prism. Native controls are never duplicated by custom speech. The full policy is requirement A6 and the speech section of the technical spec.

## Who it's for

**Primary:** blind and low-vision students taking undergraduate or graduate statistics, on Windows with NVDA or JAWS. This person is me in first year: the product succeeds or fails on whether they can complete a full assignment without sighted assistance.

**Equal citizen:** sighted students in the same course. The app must be a good statistics package by ordinary standards, ambitious and modern, not an accessible-looking compromise. Good accessibility design is good design for everyone (Godfrey and Loots 2014), and the structured output, keyboard speed, and always-visible code benefit sighted users too.

**Also:** instructors who need to prescribe one tool for a mixed class, and researchers who want reproducible syntax regardless of how they work.

## Platform priority

Windows first: the screen reader population and the accessibility failure stories (SPSS, R Commander, PSPP all failing differently on Windows) are concentrated there, and it's the platform I can verify against daily. macOS (VoiceOver, AX API) and Linux (Orca, AT-SPI) are designed-for and actively scoped toward, per the owner's gate condition: Windows gets the head start, not the exclusivity. Practical commitments that keep the port real: every platform-specific choice sits behind a seam (the R worker protocol, the results JSON, and the HTML templates are platform-neutral; the web view maps to WKWebView/WebKitGTK through wxWebView or QWebEngineView; screen reader speech goes through Prism, which covers all three platforms' readers); wxDragon's weaker macOS accessibility depth is recorded as a Qt advantage in the bake-off and weighted there rather than ignored; and the v1.0 line includes a macOS/Linux accessibility audit before the version label lands.

## Feature scope

The full procedure map (union of R Commander's menus, PSPP's procedures, and the SPSS/jamovi/JASP sets) is in [research/existing-tools.md](research/existing-tools.md), section 9. It is large. Scoping honestly:

### v0.1, first usable release

- Data: import CSV and TSV; Excel; SPSS `.sav` (via `haven`). Editable data grid with variable view (names, labels, types, factor levels, missing counts). Sort, filter, compute new variable, recode.
- Descriptives: numerical summaries by group, frequency tables, cross-tabulations with counts/percentages/expected.
- Inference: one-sample, independent-samples (Welch option), and paired t-tests with effect sizes and CIs; one-way ANOVA with Levene and Shapiro-Wilk checks, Tukey post hoc, effect size; Pearson and Spearman correlation with tests.
- Categorical: two-way chi-square with Fisher exact option and Cramer's V.
- Regression: simple and multiple linear regression with full diagnostics (residual plots, VIF, Breusch-Pagan, Durbin-Watson).
- Charts: histogram, boxplot (grouped), bar, scatter, Q-Q. Every chart ships with its structured description and data table from day one, not retrofitted.
- Syntax: editor pane, run selection or line, per-result code panes, command history.
- Output: results tree with keyboard navigation, accessible tables, linear text rendering, export to text and HTML.
- Accessibility: the full requirement set below, no deferrals. Prism announcements, F1 shortcut reference, complete keyboard map.

### v1.0

Two-way, repeated-measures (including two within factors), and mixed ANOVA with sphericity corrections and Games-Howell; ANCOVA; logistic regression with diagnostics; Mann-Whitney, Wilcoxon signed-rank, Kruskal-Wallis and Friedman with post hoc families; Cronbach's alpha; distributions module (quantiles, probabilities, plots, sampling); model comparison (AIC/BIC, nested tests); `.spv`-free report export (Word-ready HTML); project save/load. **SPSS support (owner decision, 2026-09-29: a course in the program uses SPSS, so this is committed scope)**: every dialog generates SPSS syntax alongside R (valid in the course's real SPSS from day one of the feature), and a PSPP-backed engine executes SPSS syntax in-app for the procedures PSPP covers, marking the rest generation-only. R stays first: v0.1 ships R-only, SPSS generation follows immediately after, PSPP execution completes by v1.0.

### Later (tracked, not committed)

PCA and factor analysis, clustering, Bayesian modules, R Markdown authoring, plugin system shaped like `RcmdrPlugin.*` packages, tactile graphics embossing path.

### Explicit non-goals for v1

Bayesian analysis, multiple imputation, scripting languages beyond R and SPSS syntax, mobile platforms, any server or collaboration model, and an AI assistant. Each is a product of its own; none blocks the core promise.

## The interface

Main window, four regions (all simultaneously visible, tabbed or docked):

1. **Data**: the editable grid with a variable view beside it. The grid is the make-or-break widget: cell-by-cell navigation with "row 3, column Age" announcements at 100k rows is a release blocker, not a nice-to-have.
2. **Analyses**: menu bar plus dialogs, taxonomy close to R Commander's (Data, Statistics, Graphs, Models) so course materials transfer.
3. **Output**: a tree of result blocks on the left, the focused result rendered on the right as accessible HTML in an embedded web view: real tables with captions and header cells (so screen reader table navigation, header announcement, and quick-nav work at full strength), plots with descriptions and their data as tables, and each result's generated R code attached. A native rendering fallback exists for machines without the web view runtime.
4. **Syntax**: an editor with run controls and the command history.

Dialog anatomy follows the NVDA guiHelper rules translated in [research/screen-reader-integration.md](research/screen-reader-integration.md): every control explicitly labeled, reading-order construction so tab order equals visual order, standard OK/Apply/Reset/Cancel row in the same place every dialog, no icon-only buttons ever, keyboard alternative for every drag-and-drop interaction (variable selection is list plus buttons, the failure jamovi issue #1235 documents).

Progress is never a modal dialog. A non-modal status area carries a real progress bar (NVDA users hear its beeps per their own settings), a cancel button always reachable by keyboard, and stage milestone text.

## Accessibility requirements (testable; no deferrals)

These are requirements, numbered for reference in tests and reviews.

- **A1** Every interactive control is exposed to the platform accessibility tree with correct role, name, and state, verified by an automated UIA walk in CI (pywinauto against the running app), not by developer assertion.
- **A2** The data grid announces cell coordinates with row and column headers under NVDA and Narrator at 100k rows, and output tables support full screen reader table navigation (jump-to-table, cell-by-cell movement announcing headers before values) in the actual rendered form, verified in the embedded web view rather than a standalone browser.
- **A3** Focus order equals visual order everywhere; dialogs open focus in a predictable place; Escape cancels and Enter activates the default button; the results web pane is entered and exited deliberately (pane cycling), never a silent tab stop.
- **A4** Every flow is completable keyboard-only, including variable selection and plot configuration.
- **A5** No icon-only controls; no state conveyed by color alone; severity in messages is text plus level, never color only.
- **A6** Speech policy: programmatic announcements exist only for analysis lifecycle and result summaries, never duplicating native widget announcements, delivered via Prism, non-interrupting by default, and routed through a channel that works when the app loses focus (NVDA controller client path, verified against NVDA source which drops UIA notifications from background apps).
- **A7** No modal progress dialogs, no per-percent speech, no focus stealing on completion; completion announcements state what finished, the headline outcome, and where to go next.
- **A8** Results read summary-first; full tables are never auto-spoken; a re-speak shortcut exists; small p-values are spoken as "less than 0.001", not floating-point noise.
- **A9** Every plot has a structured description and a data-table alternative; SVG export preserves text elements for tactile/embossing use.
- **A10** Documentation is HTML with real heading structure; help is never PDF-only.
- **A11** The app respects OS-level preferences (dark mode, high contrast) rather than forcing its own toggles.
- **A12** Verified against at least two screen readers (NVDA and Narrator minimum; JAWS best effort), because single-reader tuning is the specific failure SPSS teaches.
- **A13** Accessibility-tree event traffic is budgeted: bulk form construction batches announcements, so automation-software-heavy machines don't freeze the app (the JASP 2026 failure, PR #6173).
- **A14** Result content is real HTML: tables carry captions and header cells, results are never rendered as images only, and the results pane is read-only with interactive controls in native toolbars, so browse-mode navigation never flips into focus mode mid-read.
- **A15** The embedded web view is verified at startup (Edge/WebView2 availability checked explicitly); the app never falls back silently to a legacy engine, and a native results renderer exists for machines without the runtime. Result announcements ride Prism or native accessibility events, never in-page ARIA live regions.

## Acceptance criteria for the first release

1. A blind user, on NVDA, can import a CSV, run an independent-samples t-test with assumption checks, and correctly state the group difference, p-value, and effect size, with no sighted assistance. Verified in the testing phase by a screen-reader-driven walkthrough, not a checklist read to oneself.
2. The same analysis is completable by typing syntax alone, and the code the dialog generated is byte-identical to what the syntax path runs.
3. Engine results match textbook reference datasets exactly (golden-file tests, stateless Rscript mode).
4. The automated UIA audit reports zero unlabeled controls and zero broken focus paths across every dialog in the app.

## Risks

- **The stack is a two-finalist bake-off before commitment.** The original draft recommended Qt/PySide6 outright and dismissed the Rust-plus-wx path on a research error (it looked for the dead "wxRust" project and missed wxDragon, which the owner caught). After a re-investigation (research/wx-dragon.md, research/native-vs-bridge-a11y.md), wxDragon enters as co-finalist: its standard controls get Microsoft-maintained accessibility, its a11y layer is built by blind and NVDA-community developers, it packages as one small static exe, and Paperback proves the stack ships accessible apps. Its specific remaining risk is the editable data grid at scale (custom-drawn wxGrid, MSAA-only announcements, no virtual-table binding yet), softened by the owner's webview suggestion: the read-heavy results tables render as HTML in an embedded web view (research/wxwebview-hybrid.md, research/web-content-screen-readers.md), where NVDA is strongest regardless of toolkit, so the native grid's job shrinks to data entry. Qt's mirror-image risk is trusting one vendor's bridge everywhere plus LGPL duties and heavy packaging. Milestone M0 builds the same grid, results pane, editor, and dialog prototype in both and walks it with NVDA, Narrator, and a JAWS demo; the evidence picks, with preference as tiebreaker if both pass.
- **LGPL obligations** (PySide6/Qt): manageable for an open MIT app (dynamic linking, ship notices and source offer, allow relinking) but it is compliance work with teeth. Tracked in the spec's packaging section.
- **R setup friction**, especially on locked-down school machines: first-run wizard detects R via the registry and installs a pinned CRAN package snapshot; full bundling is deliberately deferred because bundling R drags GPL obligations into the distribution (the jamovi/JASP path, who are AGPL/GPL for exactly this reason).
- **Prism is 0.x software** by a small team: isolated behind one internal speech module, UIA-notification and controller-client fallbacks implemented independently, versions pinned.
- **Single-maintainer ecosystem fragility** is a lesson the research keeps repeating (BrailleR archived off CRAN in September 2025; R Commander orphaned in 2025): dependencies pinned, the accessibility layer owned inside this project, nothing critical borrowed from solo projects without a fallback.

## Open questions for the planning gate

1. **Stack approval.** Revised recommendation after your wxDragon challenge: enter M0 with **wxDragon (Rust + wxWidgets 3.3.x) as the lead candidate and PySide6 (Python + Qt 6) as the runner-up**, everything below the GUI (R worker engine, JSON protocol, Prism speech, testing strategy) fixed and identical either way. Your architectural instinct was substantially vindicated by the evidence: native controls put Microsoft's accessibility implementations underneath the app, wxDragon is literally developed by accessibility-community developers (a blind dev shipping an accessible app on it today), and it solves your packaging concern with one small static exe. Where the evidence corrected the framing: Qt's bridge does announce focused-widget state changes on its own, so Prism's role is the same in both stacks, and the labeling burden is materially equal (NVDA's guiHelper exists because wx needs explicit labeling too). The real contest is the custom-drawn widgets, the grid and the editor, and M0 measures that directly. See the spec's section 1.1 for the full two-sided case.
2. **Windows-first confirm.** macOS and Linux designed-for but unverified until after v0.1. Confirm that's acceptable.
3. **MVP scope sign-off** as listed under v0.1 above.
4. **SPSS support**: resolved by owner decision on 2026-09-29. A course in the program uses SPSS, so both R and SPSS are committed scope; order per the owner is free, and the plan is R first (v0.1), SPSS syntax generation immediately after, PSPP-backed SPSS execution by v1.0 (spec section 1.3).
5. **Name**: resolved for now. Renaming is genuinely cheap until release (a repo setting plus find-and-replace; GitHub redirects old URLs), so "stataccess" stays as the working title and a rename remains a five-minute job whenever inspiration strikes.
