# Existing statistical tools and their accessibility: research findings

Date: 2026-09-29. Scope: landscape review of GUI statistics packages and blind-accessibility tooling, to inform the design of an accessible statistics application (stataccess). Sources were fetched and verified where possible; claims that rest on inference rather than a fetched source are marked as such. Accessibility here means real usability with assistive technology (screen readers via UI Automation on Windows, AX API on macOS, AT-SPI on Linux), not WCAG paperwork alone.

---

## 1. Executive summary

Every mainstream GUI statistics package today fails blind users at some layer, and each fails for a different, instructive reason:

- **R Commander** proves the dialog-generates-code model is pedagogically strong (every dialog writes the equivalent R command into a visible script pane, which is then submitted), but it is built on Tcl/Tk, whose Windows widget layer does not talk to screen readers. Godfrey (2013): Tcl/Tk "does not communicate with the screen reading software," making R Commander inaccessible "from the front end."
- **IBM SPSS** has the best-developed code-generation pattern in the industry: every dialog has a Paste button that writes the equivalent syntax into a syntax editor instead of running. IBM's own v32 documentation states the product "has been tested only with the JAWS screen reader software on Windows and VoiceOver on the Mac," and blind users report SPSS is "utterly unusable" without the Java Access Bridge, with icon-only graph dialogs and inaccessible PDF help (Godfrey and Loots 2014).
- **GNU PSPP** replicates SPSS syntax and much of its menu set, but PSPPIRE is a GTK 3 application; GTK 3 has no UI Automation backend, and the widely announced "GTK accessibility now works on Windows and macOS" applies only to the GTK 4 accessibility rewrite. PSPPIRE on Windows is therefore effectively opaque to NVDA/JAWS (inference from toolkit facts; no direct PSPP+NVDA user reports were found).
- **jamovi** is the only mainstream tool with a sustained, multi-year accessibility engineering effort (8+ merged accessibility PRs since 2022, a VPAT, HTML client). It exposes equivalent R code for every analysis (syntax mode) and runs raw R via the Rj editor module. But there is almost no public evidence of actual blind users: a forum search for "screen reader" returns zero posts.
- **JASP** (Qt/QML + R) recently added an R syntax mode (2022-2025) and publishes a VPAT that acknowledges current limits; a merged 2026 PR had to suppress UI Automation events because Windows automation servers froze the app for tens of seconds. Its accessibility page admits JASP "is not yet fully accessible."
- **BrailleR** (Godfrey) is the only substantial body of work on blind users' statistics workflows. It demonstrates text-first output wrappers (VI()), accessible graph descriptions, layered drill-down exploration of graphics (ICCHP 2018 model), and linear-text limits: when tables get complex, one long speech stream overwhelms. Critically, BrailleR was removed from CRAN on 2025-09-09 (depends on the archived `extrafont` package): solo-maintainer accessibility tooling is fragile.

The single most transferable pattern across all of these: **dialogs that write code, and code whose output is plain text**. The new application should treat that pattern as its backbone, plus BrailleR's layered, navigable (rather than linear) output model.

---

## 2. R Commander (Rcmdr)

### 2.1 Architecture
- R package on CRAN: "a platform-independent basic-statistics GUI (graphical user interface) for R, based on the tcltk package" (https://cran.r-project.org/web/packages/Rcmdr/index.html). Current version 2.15.0, released 2026-09-25; requires R >= 3.5.0; imports tcltk/tcltk2 and car for model tools.
- Created and led by John Fox (McMaster) from 2003 (first release 0.8-2, May 2003) until his death in November 2025; the project README documents that version 2.12.2 "marks the transition to a new maintainer and development team"; the current maintainer is Manuel Munoz-Marquez (University of Cadiz) (https://raw.githubusercontent.com/RCmdr-Project/rcmdr/master/README.md). Note: r-commander.com currently serves a registrar parking page ("Site en construction"), so the project's canonical home is CRAN plus the GitHub org (https://github.com/RCmdr-Project/rcmdr).
- Design goals per Fox's JSS paper: support teaching of basic statistics, make it hard to misuse, and "render visible the relationship between choices made in the GUI and the R commands" (https://www.jstatsoft.org/article/view/v014i09, DOI 10.18637/jss.v014.i09).

### 2.2 Dialog-to-code model (script window / submit)
- The main window is, top to bottom: menu bar; toolbar naming the active data set and active model; an editable **R Script** tab (plus an **R Markdown** tab) with a Submit button; a large **Output** pane; and a gray **Messages** pane (errors red, warnings green, notes blue).
- Menu and dialog selections generate R commands that are "recorded in a script window and are echoed, along with output, to an output window" (JSS paper). The user may edit the script, type their own commands, and re-execute; Submit (or Ctrl-r) runs the cursor line or the selection.
- Dialogs carry **Help, Reset, OK, Cancel, Apply** buttons. OK closes and generates the command; Apply generates the command and reopens the dialog (for repeated variants); Reset restores defaults; errors reopen the dialog with a message. Rcmdr has no separate "Paste" button because the script record is automatic and always on.
- Data sets are ordinary R data frames; exactly one is active; one active model (lm, glm, ...) at a time; the toolbar keeps both visible.

### 2.3 Plugin system
- Plugins are ordinary R packages named `RcmdrPlugin.*` that contribute menus and dialogs; over 30 packages depend on or import Rcmdr (e.g., RcmdrPlugin.EZR, RcmdrPlugin.survival, RcmdrPlugin.KMggplot2, RcmdrPlugin.FactoMineR, RcmdrPlugin.DoE; BiodiversityR builds on it) (CRAN page). Plugins are loaded at startup or via Tools > "Load Rcmdr plug-in(s)...". This is the same shape stataccess will likely want: extensions are code packages that register dialogs which also emit code.

### 2.4 Menu taxonomy (verified against the "Getting Started with the R Commander" vignette source, v2.8-0)
Source: https://raw.githubusercontent.com/RCmdr-Project/rcmdr/master/pkg/vignettes/Getting-Started-with-the-Rcmdr.Rnw

- **File**: change working directory; open/save script; open/save R Markdown; save output; save/load R workspace; Exit (From Commander / From Commander and R / Restart).
- **Edit**: edit R Markdown / knitr documents; remove last command block; cut/copy/paste/delete/find/select all/undo/redo/clear window.
- **Data**: New data set; Load data set; Merge data sets; Import data (text file, clipboard, URL; SPSS; SAS xport; SAS b7dat; Minitab; Stata; Excel); Data in packages (list, read from attached package); Active data set (View; select; refresh; variables; set case names; subset; sort; aggregate; select/remove rows; stack variables; remove cases with missing data; reshape long<->wide; convert characters to factors; save; export); Manage variables (recode; compute new variable; add observation numbers; standardize; numeric->factor; character->factor; bin numeric; reorder factor levels; drop unused levels; define contrasts; rename; delete).
- **Statistics**: Summaries (active data set; numerical summaries; frequency distributions; count missing; table of statistics; correlation matrix; correlation test; test of normality; transform toward normality); Contingency tables (two-way; multi-way; enter and analyze two-way table); Means (single-sample t-test; independent-samples t-test; paired t-test; one-way ANOVA; multi-way ANOVA; repeated-measures ANOVA/ANCOVA); Proportions (single-sample; two-sample); Variances (two-variances F-test; Bartlett; Levene); Nonparametric tests (Wilcoxon single-sample/two-sample/paired; Kruskal-Wallis; Friedman); Dimensional analysis (scale reliability; PCA; factor analysis; CFA; k-means; hierarchical clustering + summaries + add clusters to data set); Fit models (linear regression; linear model; generalized linear model; multinomial logit; ordinal regression; linear mixed model; GLMM).
- **Graphs**: color palette; index plot; dot plot; histogram; discrete numeric plot; density estimate; stem-and-leaf; boxplot; quantile-comparison; symmetry boxplot; scatterplot; scatterplot matrix; line graph; XY conditioning plot; plot of means; strip chart; bar graph; pie chart; 3D graph (3D scatterplot, identify with mouse); save graph (bitmap / PDF-Postscript / RGL).
- **Models**: select active model; summarize; compare coefficients; add observation statistics to data; AIC; BIC; stepwise selection; subset selection; confidence intervals; bootstrap CIs; delta-method CI; hypothesis tests (ANOVA table; compare two models; linear hypothesis); numerical diagnostics (VIFs; Breusch-Pagan; Durbin-Watson; RESET; Bonferroni outlier test; response transformation); graphs (basic diagnostic plots; residual QQ; component+residual; 3D component+residual; added-variable; 3D added-variable; influence plot; influence index plot; effect plots; predictor effect plots).
- **Distributions**: set RNG seed; continuous (normal, t, chi-squared, F, exponential, uniform, beta, Cauchy, logistic, lognormal, gamma, Weibull, Gumbel) each with quantiles / probabilities / plot / sample; discrete (binomial, Poisson, geometric, hypergeometric, negative binomial) each likewise.
- **Tools**: load packages; load plug-ins; options; save options; misc platform items.
- **Help**: commander help; introduction; website; about; start R help; R website; using R Markdown.
- Menu items ending in "..." open dialogs; items gray out when inapplicable (e.g., contingency tables with no factors).

### 2.5 Accessibility status
- Primary evidence, Godfrey (2013), "Statistical Software from a Blind Person's Perspective," R Journal 5(1), DOI 10.32614/RJ-2013-007 (https://journal.r-project.org/articles/RJ-2013-007/; HTML version https://r-resources.massey.ac.nz/papers/rjournal.v5.n1/): on Windows he recommends the terminal over the GUI; the Tcl/Tk toolkit "does not communicate with the screen reading software," so the R Commander front end is inaccessible; he contrasts wxWidgets as a toolkit that does expose accessibility; RStudio "is not useful to a blind user relying on screen reading software."
- Mechanism (inference from platform facts, stated as such): NVDA, JAWS, and Narrator consume UI Automation (plus legacy MSAA) on Windows. The Tk widget layer on Windows has historically not exposed a full UIA tree; individual widgets (comboboxes, scrolled lists, text areas) commonly come through unnamed or as generic roles, so even where text is voiced, form fields and menus are unreliable. I did not find a definitive primary document on Tk's current MSAA/UIA status; treat "Tk has no complete UIA backend" as well-supported consensus but not formally verified here.
- Consequence: the community's advice to blind students is to skip R Commander entirely and use the R console directly with BrailleR (Godfrey 2013; Godfrey and Loots 2014). No evidence was found of any accessibility work inside the Rcmdr project itself.

### 2.6 What to copy / what to avoid
- Copy: the dialog-writes-script model (zero-cost code visibility); Apply-vs-OK distinction; one active data set and one active model made explicit in the toolbar; graying out inapplicable menu items; per-dialog Help; the full menu taxonomy as a completeness checklist.
- Avoid: building the UI on a toolkit with no real UIA backend (Tcl/Tk); a script pane that is only a passive record (make it first-class); red/green/gray color-only message coding (messages pane encodes severity by color alone).

---

## 3. IBM SPSS Statistics

### 3.1 The dialog-to-syntax "Paste" pattern
- Every SPSS dialog offers OK, and usually Paste, Reset, Cancel, Help. Per a standard university guide: "Paste: Click this button to generate command syntax from your selections. The command syntax is pasted into a syntax window, where it can be modified for future use" (https://www.csub.edu/~jwang/overview_page.htm). Pasted syntax can be edited, saved as .sps files, and re-run (batch-style), which is the canonical reproducibility path.
- Syntax is a real command language, not a log: commands end with a period, subcommands are slash-separated, keywords are case-insensitive (uppercase by convention). Illustrative example (from general knowledge of the language, not a fetched source):

```
T-TEST GROUPS=gender(1 2)
  /VARIABLES=score
  /CRITERIA=CI(.95).
```

- Syntax coverage is broader than the dialogs; users routinely hand-write transformations (COMPUTE, RECODE, IF, SELECT IF) and procedures. The syntax engine, not the GUI, is the product's stable interface.

### 3.2 Output Viewer structure
- Results open in an **Output Viewer**: a left-hand outline pane listing every output object in tree form (by command, expandable to individual tables/charts), and a right-hand content pane where results are **pivot tables** and charts. Tables can be double-clicked and pivoted/restructured (layers, rows, columns) or opened via "Edit Content > In Separate Window" (see e.g. https://www.spss-tutorials.com guidance on pivoting tables for APA format). Output can be exported (PDF, Word, HTML, Excel, text). The .spv output format (SPSS 16+) is documented and reproduced by GNU PSPP.
- For blind users this structure is double-edged: the outline is a genuine navigation aid, but pivot tables arrive as deeply nested GUI objects whose cell reading order is up to the screen reader; IBM has a recorded defect for JAWS 19 reading output viewer tables (https://www.ibm.com/mysupport/s/defect/aCI3p00000009EtGAI/dt137463?language=en_US, from search result; not fetched directly).

### 3.3 IBM's own accessibility documentation
- IBM SPSS Statistics 32.0.0, "Accessibility" and "Special considerations" topics (https://www.ibm.com/docs/en/spss-statistics/32.0.0?topic=accessibility-special-considerations): "Although we are working to make IBM SPSS Statistics accessible to all assistive technologies, IBM SPSS Statistics has been tested only with the JAWS screen reader software on Windows and VoiceOver on the Mac." The page carries special considerations for the Data Editor, the Text Wizard, the Database Wizard, and the Output Viewer, and warns that a standard JAWS keystroke conflicts with the app (using Insert+O to open the JAWS Script Manager "may cause a change in data in the cell that has focus").
- IBM publishes Accessibility Conformance Reports (VPAT 2.x) per product via the IBM Accessibility Center (https://www.ibm.com/able/product_accessibility/); the SPSS ACR is behind a product-table UI and was not retrievable as a static document in this pass.
- SPSS Modeler documentation goes further and instructs copying a JAWS dictionary file (Awt.JDF) from the installation's accessibility subdirectory (https://www.ibm.com/docs/da/spss-modeler/saas?topic=support-using-screen-reader), illustrating the era of per-screen-reader tuning.

### 3.4 Blind users' reports
- Godfrey and Loots (2014), "Statistical Software (R, SAS, SPSS, and Minitab) for Blind Students and Practitioners," JSS 58 (software), DOI 10.18637/jss.v058.s01 (HTML version: https://r-resources.massey.ac.nz/papers/JSS.v58.s1/; journal page: https://www.jstatsoft.org/article/view/v058s01). Tested with JAWS 14 (Windows 7), NVDA also used:
  - Installation: SPSS was the most difficult to install; it depends on Java, requiring the Java Access Bridge; without it "this application is utterly unusable."
  - Vendor lock-in to one reader: SPSS is unique in explicitly asking which screen reader (JAWS) is in use; the authors criticize developers for being "so closely tied to just one screen reader."
  - Dialogs: import wizards and graph menus were inaccessible; graph type selection used icon-only buttons with no text.
  - The syntax window is the workaround that makes SPSS usable at all, but the authors could not complete some tasks via syntax (they "did not find out how to make the predictions using commands") within a set time.
  - Help is a 2,500+ page inaccessible PDF.
- A Reddit r/Blind thread around 2020 ("Using JAWS with SPSS") characterized SPSS as "quite new to being somewhat JAWS friendly" (surfaced via search snippet; the thread itself could not be fetched from old.reddit.com in this pass; treat the wording as approximate).

### 3.5 What to copy / what to avoid
- Copy: the Paste button as a first-class affordance (equivalent code on demand for every dialog); the outline-pane concept for output navigation (as a real, screen-reader-visible tree); a persistent, file-saveable syntax language that is more powerful than the dialogs.
- Avoid: Java dependency for UI accessibility; icon-only buttons in dialogs; single-vendor screen-reader tuning; PDF-only help; pivot tables as the only tabular output representation (provide a linear text rendering and a cell-addressable model).

---

## 4. GNU PSPP

### 4.1 Architecture and SPSS compatibility
- GNU PSPP 2.1.2: free-software statistical analysis; CLI program `pspp` plus GUI `psppire`, which "can perform all functionality of the command line interface" (manual: https://www.gnu.org/software/pspp/manual/pspp.html).
- Compatibility posture: an `--syntax=compatible` mode rejects PSPP extensions beyond SPSS syntax; `--algorithm=compatible` "will in some cases use inferior algorithms to produce the same results as the proprietary program SPSS." Reads/writes `.sav`; produces `.spv` output files (SPSS 16+ format). TableLook styles (.stt/.tlo) supported.
- The manual states 2.1.2 "is incomplete in terms of its statistical procedure support."
- Procedures implemented: DESCRIPTIVES, FREQUENCIES, EXAMINE, MEANS, CTABLES, CROSSTABS; GRAPH (scatterplot, histogram, bar chart); CORRELATIONS, REGRESSION, LOGISTIC REGRESSION; T-TEST (one-sample, independent, paired); ONEWAY, GLM; NPAR TESTS (binomial, chi-square, Cochran Q, Friedman, Kendall's W, K-S, Kruskal-Wallis, Mann-Whitney U, McNemar, median, runs, sign, Wilcoxon); FACTOR, RELIABILITY, ROC, QUICK CLUSTER, RANK; plus a MATRIX command language.
- The GUI supports File > New > Syntax and a Run menu, i.e., the same dialog/syntax duality as SPSS.

### 4.2 Accessibility status
- Toolkit: PSPPIRE requires GTK 3 >= 3.22.0 and gtksourceview 4 (fallback 3.4.2); there is no GTK 4 dependency anywhere in configure.ac (https://cgit.git.savannah.gnu.org/cgit/pspp.git/plain/configure.ac).
- Platform reality: GTK's accessibility stack (ATK/AT-SPI2) is built for the Linux desktop (AT-SPI over D-Bus). Windows screen readers (NVDA, JAWS, Narrator) consume UI Automation. The GTK 4 accessibility rewrite (AccessKit-based, developed 2023-2024 with Sovereign Tech Fund support) is what made the recent claim possible: "As a side effect, GTK accessibility now works on Windows and macOS!" (Tobias Bernard, GNOME STF 2024 report, https://blogs.gnome.org/tbernard/2025/04/11/gnome-stf-2024/). This applies to GTK 4 applications, not GTK 3 applications.
- Inference (clearly marked): PSPPIRE, being GTK 3, has no UIA exposure on Windows; NVDA/JAWS users therefore get at best partial MSAA leftovers and at worst silence. I found no primary PSPP accessibility documentation and no documented blind-user testing; the PSPP manual contains no accessibility mention at all. Practical blind-user guidance in the community is to use the `pspp` CLI/syntax engine instead of the GUI (community consensus; consistent with GTK facts above).

### 4.3 What to copy / what to avoid
- Copy: SPSS-syntax compatibility discipline (a precise, testable compatibility target for a syntax language); CLI/GUI parity ("GUI can perform all functionality of the command line"); output format breadth including plain UTF-8 text.
- Avoid: shipping a GUI whose toolkit has no Windows accessibility backend; leaving accessibility undocumented (the manual's silence is itself a finding).

---

## 5. jamovi

### 5.1 Architecture
- "A free and open statistical spreadsheet... powered by the R statistical language"; current version 2.7; built by Jonathon Love, Damian Dropmann, and Ravi Selker (https://www.jamovi.org/about.html). README: "designed to be familiar to users of SPSS"; "jamovi can provide R syntax for each analysis that is run" (https://raw.githubusercontent.com/jamovi/jamovi/main/README.md).
- Client/server split: running from source "launches an embedded web-server" and the client is reached at http://127.0.0.1:41337; the client is web technology (HTML/JS); the desktop product wraps this client (widely reported as an Electron shell; not re-verified in this pass). Results are structured declaratively: analyses are R packages plus YAML UI/results definitions; result elements are Table, Image, Array, Group, Notice, Html (https://dev.jamovi.org/).
- Spreadsheet data model: an editable grid with variable metadata (measure type, levels), computed variables and filters; results update live when data changes.

### 5.2 Syntax exposure
- **Syntax mode**: enable via the application menu (three dots) checkbox; "in this mode, jamovi produces equivalent R code for each analysis"; analyses keep working and additionally emit the `jmv::` call; syntax can be copied and re-run in plain R with the `jmv` package installed. Syntax does not cover data import (jmvconnect/jmvReadWrite fill that gap) (https://docs.jamovi.org/usermanual/um_6_jamovi_and_R.html).
- **Rj editor** module: run arbitrary R code against the open data set (available as the data frame `data`), with the bundled R or system R (via jmvconnect); run with a green-triangle button or Ctrl/Cmd+Shift+Enter.
- This is the same conceptual layering as SPSS's Paste (dialog emits code) taken further: the code is the real API, and the whole analysis library is simultaneously an R package.

### 5.3 Accessibility status
- Formal artifacts: a VPAT is published at https://www.jamovi.org/VPAT.pdf (referenced in the forum and by instructors; PDF could not be parsed in this pass). Forum thread "Is jamovi accessible to the visually impaired?" (https://forum.jamovi.org/viewtopic.php?t=1157) runs 2020-2023: opened over Section 508 lab bans; developer jonathon replied "this is next on our to-do list" (2020), posted the VPAT (2021), restored the link and stated "we've recently made some big improvements to accessibility" (March 2023).
- Engineering evidence (GitHub, https://api.github.com/search/issues?q=repo:jamovi/jamovi+accessibility): a sustained series of merged PRs, mostly by Damian Dropmann: #1180 "Added Stage 1 Accessibility Support" (Jul 2022); #1229 "Improvements to accessibility support" (Aug 2022); #1252 menu keyboard-focus fix (Oct 2022); #1307 and #1316 improvements (Feb 2023); #1378 filters (Jul 2023); #1513 "Some fixes to accessibility and screen readers" (Jul 2024); #1626 "Improvements to A11y and security" including filters and computed variables (Apr 2025).
- User-facing gap still open: issue #1235 "some buttons missing alt text" asks that the variable-transfer buttons be labelled for screen reader users and requests shortcuts for moving variables into target boxes (closed; the labelling approach was the point).
- Notably, a forum search for "screen reader" returns zero posts (https://forum.jamovi.org/search.php?keywords=screen%2Breader&sr=posts): there is very little public evidence of blind users actually using jamovi, so the real-world screen reader experience is undocumented. Low-vision requests (UI zoom, dark mode) exist in the forum; zoom to 200% is claimed in the VPAT per the "visual accessibility" thread (Sep 2022).

### 5.4 What to copy / what to avoid
- Copy: HTML-first UI (screen readers are browsers' strongest area); syntax mode as a toggle that annotates results with equivalent code; analyses-as-R-packages with declarative UI definitions; a published VPAT plus visible a11y commit history; module library.
- Avoid: unlabelled icon buttons for core actions (variable transfer); treating a VPAT as the finish line (jamovi's VPAT predates most of its a11y work); no evidence of blind-user testing loop.

---

## 6. JASP

### 6.1 Architecture
- Cross-platform desktop app for "both Bayesian and Frequentist statistical methods," "easy to use and familiar to users of SPSS," letting users work "without having to learn programming" (https://raw.githubusercontent.com/jasp-stats/jasp-desktop/master/README.md).
- Front end is C++/Qt with QML interfaces (QML guide in the developer docs); statistical functionality is written in R and shipped as modules (analyses call R through RInside-class embedding). Analyses render as HTML-ish result blocks.

### 6.2 Syntax mode (correction to common assumption)
- The research brief assumed JASP lacks a syntax mode; the merged-PR record shows JASP has been shipping one since roughly late 2022 and hardened it through 2025: #4933 "Add version to R Syntax" (merged Dec 2022), #5102 "Implement R code highlight" (Jun 2023), #5815 "Make R Syntax work" (Apr 2025; "a new library SyntaxInterface is added: it has an C interface, so that it can be called from R"), #6079 "Build JASP with Qt Static libs" (Jan 2026; "The SyntaxBridge is built as a shared library so that it can be used directly by the jaspSyntax R package"), #5993 syntax highlighting for whitelisted functions (Sep 2025). So JASP now exposes generated R code for analyses, and that code is runnable outside JASP via the jaspSyntax R package. (Issue-search evidence: https://api.github.com/search/issues?q=repo:jasp-stats/jasp-desktop+syntax+mode.)

### 6.3 Accessibility status
- JASP publishes an accessibility page that admits the gap: it documents "current limitations when used with accessibility tools" and states the team is "in the process of substantially enhancing the accessibility options within JASP"; a VPAT 2.5R dated March 2026 is linked (https://jasp-stats.org/accessibility/).
- A merged April 2026 PR (#6173, "fix: suppress UI Automation events during form creation to prevent slowdown") is a cautionary tale: on some Windows 11 machines the pre-installed Power Automate Desktop UIA server intercepted every text-change event, adding about 65 ms per text field and freezing JASP for 10-30+ seconds when opening analyses; the fix installs a temporary no-op QAccessible handler during bulk form construction, and the PR's own testing note is to "verify JASP remains accessible with a screen reader after form creation completes." Two implications: Qt apps do get UIA exposure (through Qt's accessibility bridge), but that layer is load-bearing and fragile under real-world Windows automation software.
- No first-person blind-user reports of JASP surfaced in GitHub issues in this pass.

### 6.4 What to copy / what to avoid
- Copy: the R-syntax mode with an out-of-app execution story (jaspSyntax); acknowledging limitations publicly with a maintained VPAT.
- Avoid: dense forms with hundreds of live controls (form construction cost, automation-server interactions); treating assistive-tech event traffic as an afterthought in UI architecture.

---

## 7. BrailleR and the Godfrey corpus (the blind-statistics canon)

### 7.1 The BrailleR package
- GitHub: https://github.com/ajrgodfrey/BrailleR; docs site: https://ajrgodfrey.github.io/BrailleR/. Stated objectives: "Make accessing output simpler." / "Gain access to the content depicted in a graph." / "Make it easier for blind users to create their own R markdown documents." / "Replace the tasks other users can do quickly using the RStudio IDE." The README is explicit that blind users cannot use RStudio and that R is the most blind-friendly system because its scripts are plain text.
- Key functions: `VI()` (Visual Interpretation / "View Image") returns a text interpretation of graph objects ("a text interpretation of graph objects"; for histograms it "will detail the total number of items, the midpoints of bars, and the counts" and is "not meant as any form of expert system"); text wrappers that turn common R output (summary, model fits) into more concise linear text; `SVGThis()`/tactile SVG generation; `WTF()` ("What's This Figure?") describes the current plot; `WhereXY()` tabulates point locations; WriteR, a self-contained accessible Python editor for R Markdown, ships with the package (Godfrey and Curtis 2016).
- Structural limits (the lesson for stataccess): VI() output is one linear speech/braille stream; there is no notion of navigation, layers, or re-reading a single piece. The package's own wish list shows the ceiling: VI coverage is incomplete ("Functions for the VI method to be completed include: VI.prcomp(), VI.factanal(), VI.glm(), VI.htest()?"), scatter plots remain the open hard case, and planned work links plots to the `sonify` package.
- Sustainability risk: BrailleR "was removed from the CRAN repository" and "Archived on 2025-09-09 as requires archived package 'extrafont'" (https://cran.r-project.org/web/packages/BrailleR/index.html). A single-maintainer accessibility stack can silently fall out of the ecosystem. John Fox's death in 2025 similarly orphaned R Commander. Redundancy and institutional ownership matter.

### 7.2 Godfrey, "Statistical Software from a Blind Person's Perspective" (R Journal 5(1), 2013, DOI 10.32614/RJ-2013-007)
- https://journal.r-project.org/articles/RJ-2013-007/ (HTML version: https://r-resources.massey.ac.nz/papers/rjournal.v5.n1/). Key points:
  - R is the most accessible mainstream package because of "WYRIWYG (what you request is what you get)" text output, HTML help that browsers and screen readers handle natively, free price, and script files; his headline claim is "R is the best, but we can make it better."
  - Speech limits reading speed: users "seldom surpass 500 words per minute," so minimizing spoken text is a design requirement.
  - GUI toolkits are the failure point: Tcl/Tk "does not communicate with the screen reading software"; RStudio "is not useful to a blind user"; wxWidgets is the positive example. R's own data editor window "has proven to be of little value to the blind user under Windows."
  - Screen readers cannot extract text from graphics windows; blind users work by re-printing the underlying objects, `sink()` to text files, and batch mode. PDF documentation is an anti-pattern (inaccessible equations; ligatures like "fi" trip up speech); HTML/XML documents preferred.
- Addendum in R Journal 6(1), 2014: https://r-resources.massey.ac.nz/papers/RJournal.v6.n1/

### 7.3 Godfrey and Loots, JSS 58 (2014), comparative study
- URL set in section 3.4 above. Findings by package: R is "the benchmark for statistical software from a blind user's perspective" (installation identical for blind and sighted; all commands plain text; weaknesses: inaccessible data window and pager, console output not retrievable once scrolled); SAS is a strong second (batch mode + ODS HTML output "very easy to navigate", but installation dialogs "provide no feedback with any of the available screen reading cursors"); SPSS as summarized in section 3.4; Minitab is the decline story (accessible under DOS and versions 12-13; worksheet inaccessible from v14; menus read poorly from v15; command prompt off by default; verdict "usable if absolutely necessary, but rather impractical").
- Meta-lessons: users "need to have more than one screen reader option available" (NVDA 2011.3 failed on Minitab's session window; NVDA 2013.2 worked); test with more than one reader and more than one version; "good design for accessibility usually means good design for all users"; developers have Section 508 obligations.

### 7.4 Tactile graphics: "Statistical Graphs Made Tactile" (Godfrey and Murrell, DEIMS 2016)
- https://r-resources.massey.ac.nz/papers/deims16tactile/. SVG with embedded text is the carrier (R's default `svg()` loses text; gridSVG preserves it, enabling braille substitution for embossing, tested on ViewPlus embossers and IVEO touchpads). "Minimal human engagement in the process of tactile image creation" is the goal. Blind students should be exposed to every medium (speech, tactile, braille) to learn which works for them.

### 7.5 The interaction model: "An accessible interaction model for data visualisation in statistics" (Godfrey, Murrell, Sorge, ICCHP 2018)
- https://r-resources.massey.ac.nz/papers/icchp18/. This is the most directly reusable design in the literature for stataccess:
  - Accessible SVG in the browser (DIAGcess) replaces R's inaccessible graphics device; XML annotations carry semantics and speech strings.
  - "A hierarchical navigation model... breaks down the data exploration over multiple layers of abstraction": (1) whole-plot summary; (2) major components (e.g., one boxplot: "Boxplot for month 5. Quartiles 1, 11, 18, 32, 45. 1 outlier."); (3) drill into single components (median, whiskers, outliers one by one). Arrow keys navigate: down expands, left/right siblings, up abstracts; verbosity is user-configurable; visual highlighting and magnification ride along for low-vision users and sighted collaborators.
  - Discrete graphs are navigated element-wise; continuous ones must be discretized (point-by-point reading is "absolutely useless").
  - Users requested braille-display output and sonification; "provision of braille via a refreshable display is a high priority."
- Note on the brief's title "Towards Statistical Journals for Blind Readers": I could not verify a publication with that exact title (searches across the web, Semantic Scholar and OpenAlex failed to surface it; Godfrey's own papers page does not list it). The closest verified works are the ICCHP 2018 paper above and "Advice from blind teachers on how to teach statistics to blind students," Journal of Statistics Education 23(3), 2015 (https://r-resources.massey.ac.nz/papers/JSE.v23.n3/). Treat the exact title as unverified.

### 7.6 Authoring: WriteR (Godfrey and Curtis, DEIMS 2016)
- https://r-resources.massey.ac.nz/papers/deims16writeR/. RStudio is "a wonderful tool for sighted users" but "the main tool being promoted for use of R markdown is inaccessible to screen reader users"; WriteR is a small accessible Python editor shipping with BrailleR that makes the full R Markdown pipeline usable with JAWS and NVDA; output HTML with headings, tables and lists is "highly accessible"; math via MathML is possible but heavy. 6-dot braille input struggles with brackets; 8-dot computer braille works.

---

## 8. Other attempts and adjacent facts

- **BlindRUG**: Godfrey's email list for blind R users, hosted by the NFB (subscription address BlindRUG-request@nfbnet.org; listed at https://r-resources.massey.ac.nz/BrailleR/). Community hub rather than software.
- **Godfrey's NFB 2017 tutorials** for learning R without sight: https://r-resources.massey.ac.nz/tutorials/nfb2017/.
- **LURN** ("Let's Use R Now") tutorial series by Godfrey for blind R learners; surfaced via search results (Massey Research Online); URL not verified in this pass.
- **Minitab**: cautionary tale documented in Godfrey and Loots 2014 (see 7.3). Accessibility regressed over successive GUI releases; nobody at the vendor noticed or prioritized it.
- **SAS**: the strongest large-vendor story per Godfrey and Loots 2014 (batch + ODS HTML), though GUI components and installation are inaccessible. SAS also ships "SAS Graphics Accelerator" for accessible data exploration of SAS-produced visuals; existence noted from background knowledge, not re-verified here.
- **jamovi VPAT** (https://www.jamovi.org/VPAT.pdf) and **JASP VPAT 2.5R** (March 2026, linked from https://jasp-stats.org/accessibility/): accessibility conformance paperwork is becoming table stakes because US universities ban non-compliant software from teaching labs (jamovi forum thread t=1157).
- **2025 academic work** comparing accessible chart approaches (Highcharts vs BrailleR-style charts for screen reader users) surfaced in search results (ACM, 2025); not fetched; cited only as evidence the research area is active.
- General context from GNOME/Linux discussions: GTK apps "use ATK and AT-SPI2" (GNOME Discourse, GIMP thread: https://discourse.gnome.org/t/gimp-accessibility-for-screen-readers/14631); Linux desktop accessibility is fragile in places, but that is a Linux problem; the Windows problem for GTK3 is absence of UIA entirely.

---

## 9. Consolidated procedure map (the feature universe)

Union of R Commander menus (verified 2026), PSPP procedures (verified manual), and the SPSS/jamovi/JASP menu sets (standard). This defines what a statistics GUI for teaching must cover.

**Data acquisition and management**
- New/enter data; open/save native project; import: CSV/text (delimited, fixed), clipboard, URL; Excel; SPSS .sav; Stata .dta; SAS xport/b7dat; Minitab; databases (SPSS/PSPP era feature, lower priority).
- Data set ops: view; sort; subset/filter rows; select rows/cases; remove cases with missing data; merge data sets; aggregate; stack/unstack variables; reshape long<->wide; set case names; export.
- Variable ops: compute new variable (transformations, recode into same/different variables, bin numeric, standardize, rank); type/measure conversion (numeric<->factor<->character, factor level reorder, drop unused levels, define contrasts); rename; delete; variable labels/value labels; computed variables (jamovi-style, formula-backed); filters.
- Missing data handling: counts of missing; (SPSS adds multiple imputation, out of scope for teaching GUIs).

**Descriptives and summaries**
- Data set browser/summary; numerical summaries (mean, SD, quartiles, skew, kurtosis, by groups); frequency tables (categorical); frequency distributions (numeric bins); stem-and-leaf; contingency/cross tabulations (2-way, multi-way, with counts/percentages/expected); tables of statistics by group; correlation matrix (Pearson, Spearman, Kendall).

**One- and two-sample inference**
- Single-sample t-test; independent-samples t-test (Welch option); paired t-test; single- and two-sample proportion tests; two-variances F-test; Bartlett's test; Levene's test; Shapiro-Wilk / other normality tests; chi-square goodness of fit.

**ANOVA-family**
- One-way ANOVA; multi-way/factorial ANOVA; ANCOVA; repeated-measures (one-factor and two-factor); mixed models (linear mixed, GLMM); MANOVA (SPSS/jamovi); post-hoc tests (Tukey); effect sizes; contrasts; Welch one-way.

**Regression-family**
- Simple and multiple linear regression; linear model (general: factors + covariates, interactions); generalized linear models (logistic, ordinal logit/probit, multinomial logit, Poisson); stepwise/subset model selection; model comparison (AIC, BIC, nested tests).

**Nonparametrics**
- Wilcoxon single-sample / Mann-Whitney two-sample / Wilcoxon signed-rank paired; Kruskal-Wallis; Friedman; sign test; runs test; McNemar; Kolmogorov-Smirnov; Cochran Q; Kendall's W; median test; binomial test; chi-square tests on contingency tables.

**Psychometrics, dimension reduction, clustering**
- Scale reliability (Cronbach's alpha); PCA; exploratory factor analysis; confirmatory factor analysis (Rcmdr plugin era); k-means; hierarchical clustering (with dendrograms and cluster assignment).

**Distributions and probability**
- Quantiles, tail probabilities, density plots, random sampling for: normal, t, chi-squared, F, exponential, uniform, beta, Cauchy, logistic, lognormal, gamma, Weibull, Gumbel; binomial, Poisson, geometric, hypergeometric, negative binomial. (Rcmdr covers exactly this set; jamovi/JASP add Bayesian analogues.)

**Model artifacts and diagnostics**
- Summarize model; confidence intervals (normal, bootstrap, delta method); ANOVA tables; linear hypothesis tests; compare models; add fitted/residual values to data; VIFs; Breusch-Pagan; Durbin-Watson; RESET; outlier tests; response transformations; diagnostic plots (residual-vs-fitted, QQ, scale-location, leverage/influence), effect/predicted-value plots.

**Graphs**
- Histogram; boxplot (grouped); bar graph; pie chart; dot/index/strip plots; density; QQ (quantile-comparison); scatterplot (with groups, fits, identification); scatterplot matrix; line graph; conditioning plots; plot of means; error bars; 3D scatter (Rcmdr; optional).

**Output, reproducibility, syntax**
- Every dialog emits code (SPSS Paste / Rcmdr script / jamovi syntax mode); editable script or syntax editor; output in accessible linear text AND structured form; export (text, HTML, PDF); notebook/report mode (R Markdown analog); save/re-run analyses when data changes.

**jamovi/JASP-specific additions worth noting**
- Bayesian variants of t-tests, correlations, ANOVA, regression, contingency tables (JASP's hallmark); descriptives with plots attached to every analysis; live-updating results tied to the spreadsheet.

---

## 10. Ranked accessibility failures to avoid (observed, with evidence)

1. **Building the GUI on a toolkit without a real UI Automation backend.** Tcl/Tk (R Commander): "does not communicate with the screen reading software" (Godfrey 2013). GTK 3 (PSPPIRE): AT-SPI only, no UIA; the Windows/macOS a11y story exists only for GTK 4 (GNOME STF 2024). A native Windows UIA (and macOS AX) first UI, or an HTML UI, is the foundation; everything else is decoration.
2. **Output that exists only as graphical tables/pivot structures.** Screen readers cannot reliably traverse pivot tables; blind users fall back to re-printing data (Godfrey 2013; IBM JAWS-19 defect on Viewer tables). Every table needs a first-class linear text rendering plus a navigable cell/row/column model.
3. **Linear-only "accessible" output.** BrailleR's VI() proves that dumping a whole table as one speech stream overwhelms when tables grow; the ICCHP 2018 layered model (summary -> component -> element, keyboard drill-down, verbosity control) is the published alternative. Output must be structured and navigable, not just readable.
4. **Icon-only controls and unlabelled widget actions.** SPSS graph dialogs with icon-only buttons left users unable to choose a graph (Godfrey and Loots 2014); jamovi issue #1235 (variable-transfer buttons lack labels). All controls need accessible names and programmatic descriptions, permanently enforced in CI.
5. **Per-screen-reader engineering.** SPSS tuning for JAWS specifically (JAWS question at install; Awt.JDF dictionary copying in Modeler; Insert+O keystroke clash) leaves NVDA and Narrator behind and breaks across reader versions (Godfrey and Loots 2014). Target standard platform APIs (UIA/AX/AT-SPI), not a vendor's scripting layer.
6. **Graphics as an inaccessible dead end.** R's graphics device windows are opaque to screen readers (Godfrey 2013). Provide text descriptions (VI/WTF style), layered interactive SVG, and a tactile/embossing export path from day one (Godfrey and Murrell 2016).
7. **Java-dependent UI accessibility.** SPSS required the Java Access Bridge, without which it was "utterly unusable" (Godfrey and Loots 2014). Avoid UI stacks whose accessibility story runs through Java or similar bridge software on Windows.
8. **Documentation as PDF.** SPSS's 2,500-page PDF help and R's PDF vignettes are inaccessible (equations, ligatures) (Godfrey 2013; Godfrey and Loots 2014). Ship HTML help with real heading structure and MathML/LaTeX-alt for formulas.
9. **Accessibility as paperwork instead of product.** VPATs exist for jamovi and JASP, yet jamovi's forum has zero "screen reader" posts and JASP admits it "is not yet fully accessible" (jasp-stats.org/accessibility). A VPAT plus unlabelled buttons is failure; a blind-user testing loop is the requirement.
10. **Color- and hover-only signaling.** R Commander's messages pane codes severity by text color; error acknowledgment needs non-visual channels (the bell cue is a start). Live regions/announcements for results, not hover tooltips.
11. **Fragile, single-maintainer accessibility tooling.** BrailleR archived off CRAN (2025-09-09) over a transitive dependency; Rcmdr lost John Fox in 2025. Accessibility features must live in the product, owned by the project, with dependency hygiene.
12. **Assistive tech as an afterthought in performance.** JASP froze 10-30+ seconds because a Windows UIA server intercepted per-field events (PR #6173, merged 2026-04-02). Accessibility-tree event volume is an architectural input (batch form construction, event suppression windows, virtualized trees).

---

## 11. Sources

**R Commander**
- CRAN package page: https://cran.r-project.org/web/packages/Rcmdr/index.html
- Project README (history, maintainership transition): https://raw.githubusercontent.com/RCmdr-Project/rcmdr/master/README.md
- Fox (2005), "The R Commander: A Basic-Statistics Graphical User Interface to R," JSS 14(9): https://www.jstatsoft.org/article/view/v014i09 (PDF: https://www.jstatsoft.org/index.php/jss/article/view/v014i09/62)
- "Getting Started with the R Commander" vignette source (menu tree, windows, buttons): https://raw.githubusercontent.com/RCmdr-Project/rcmdr/master/pkg/vignettes/Getting-Started-with-the-Rcmdr.Rnw
- Fox's Rcmdr page (archived): https://web.archive.org/web/2023/https://socialsciences.mcmaster.ca/jfox/Misc/Rcmdr/

**SPSS**
- IBM SPSS Statistics 32.0.0 accessibility, Special considerations: https://www.ibm.com/docs/en/spss-statistics/32.0.0?topic=accessibility-special-considerations
- IBM Accessibility Center (ACR/VPAT portal): https://www.ibm.com/able/product_accessibility/
- IBM defect record, JAWS 19 with output viewer tables: https://www.ibm.com/mysupport/s/defect/aCI3p00000009EtGAI/dt137463?language=en_US
- SPSS Modeler, using a screen reader (Awt.JDF): https://www.ibm.com/docs/da/spss-modeler/saas?topic=support-using-screen-reader
- CSU Bakersfield SPSS overview (Paste button text): https://www.csub.edu/~jwang/overview_page.htm
- SPSS-Tutorials on pivot table editing: https://www.spss-tutorials.com

**PSPP**
- GNU PSPP manual (2.1.2): https://www.gnu.org/software/pspp/manual/pspp.html
- configure.ac (GTK 3 >= 3.22.0, gtksourceview 4): https://cgit.git.savannah.gnu.org/cgit/pspp.git/plain/configure.ac
- GNOME Discourse, GTK apps use ATK/AT-SPI2: https://discourse.gnome.org/t/gimp-accessibility-for-screen-readers/14631
- Tobias Bernard, GNOME STF 2024 project report (GTK accessibility "now works on Windows and macOS" via the GTK 4 rewrite): https://blogs.gnome.org/tbernard/2025/04/11/gnome-stf-2024/

**jamovi**
- About: https://www.jamovi.org/about.html
- README (client/server, R syntax per analysis): https://raw.githubusercontent.com/jamovi/jamovi/main/README.md
- Developer hub (YAML definitions, result elements): https://dev.jamovi.org/
- User manual, "Combining jamovi and R" (syntax mode, Rj, jmvconnect): https://docs.jamovi.org/usermanual/um_6_jamovi_and_R.html
- VPAT: https://www.jamovi.org/VPAT.pdf
- Forum thread t=1157 ("Is jamovi accessible to the visually impaired?"): https://forum.jamovi.org/viewtopic.php?t=1157
- Accessibility PRs/issues: #1180, #1229, #1252, #1307, #1316, #1378, #1513, #1626, #1235 via https://api.github.com/search/issues?q=repo:jamovi/jamovi+accessibility

**JASP**
- README (Qt/QML, R modules, SPSS-familiar goal): https://raw.githubusercontent.com/jasp-stats/jasp-desktop/master/README.md
- Accessibility page and VPAT 2.5R (March 2026): https://jasp-stats.org/accessibility/
- Syntax-mode PRs: #4933, #5102, #5815, #5993, #6079 via https://api.github.com/search/issues?q=repo:jasp-stats/jasp-desktop+syntax+mode
- PR #6173 (UIA event suppression fix): https://api.github.com/search/issues?q=repo:jasp-stats/jasp-desktop+accessibility+OR+screen+reader

**BrailleR and Godfrey corpus**
- GitHub: https://github.com/ajrgodfrey/BrailleR ; docs: https://ajrgodfrey.github.io/BrailleR/ ; CRAN archive notice: https://cran.r-project.org/web/packages/BrailleR/index.html
- Godfrey (2013), R Journal 5(1): https://journal.r-project.org/articles/RJ-2013-007/ (HTML: https://r-resources.massey.ac.nz/papers/rjournal.v5.n1/ ; addendum: https://r-resources.massey.ac.nz/papers/RJournal.v6.n1/)
- Godfrey and Loots (2014), JSS 58: https://www.jstatsoft.org/article/view/v058s01 (HTML: https://r-resources.massey.ac.nz/papers/JSS.v58.s1/)
- Godfrey and Murrell (2016), "Statistical Graphs Made Tactile": https://r-resources.massey.ac.nz/papers/deims16tactile/
- Godfrey and Curtis (2016), "Simple Authoring... (WriteR)": https://r-resources.massey.ac.nz/papers/deims16writeR/
- Godfrey, Murrell, Sorge (2018), ICCHP, accessible interaction model: https://r-resources.massey.ac.nz/papers/icchp18/
- Godfrey and Loots (2015), JSE 23(3), "Advice from blind teachers": https://r-resources.massey.ac.nz/papers/JSE.v23.n3/
- Papers index: https://r-resources.massey.ac.nz/papers/ ; BrailleR Project page: https://r-resources.massey.ac.nz/BrailleR/ ; NFB 2017 tutorials: https://r-resources.massey.ac.nz/tutorials/nfb2017/

**Unverified / flagged**
- Exact title "Towards Statistical Journals for Blind Readers": not found; see 7.5 note.
- Electron packaging of jamovi desktop; SAS Graphics Accelerator; LURN URLs; Reddit r/Blind JAWS-SPSS thread wording: background knowledge or search snippets, not directly fetched.
