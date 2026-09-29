# Statistical Engine Evaluation and Syntax-Generation Architecture

Research document, stataccess project. Research date: 2026-09-29. Package versions are as reported by the sources on that date; verify before implementation.

Scope of this document: choose the statistical engine (the thing that actually computes results) and the protocol between the GUI and that engine, including how user-visible syntax is generated. Companion topics (GUI toolkit, data model) are out of scope.

Contents:

1. Executive summary
2. Evaluation criteria
3. Option A: R as an external engine
4. Option B: R package coverage for the required procedure list
5. Option C: Python in-process stack
6. Option D: Pure Rust
7. Precedents (jamovi, JASP, R Commander, SPSS, PSPP)
8. Licensing analysis
9. Recommended architecture with protocol sketch
10. Coverage tables
11. Open questions
12. Sources

---

## 1. Executive summary

**Recommendation: R as an external engine, driven by the GUI over a line-delimited JSON protocol on a persistent R subprocess, with the R side generating and returning the exact R code for every analysis (the R Commander model).** Data crosses the boundary as Arrow IPC (Feather) files with a CSV fallback; results return as structured JSON (tables, plots, notes, spoken-summary fragments); plots render through ggplot2 to SVG/PNG files plus a machine-readable description for screen readers.

Justification in one paragraph: R is the only option that covers the full required procedure list (including two-way repeated-measures and mixed ANOVA with sphericity corrections, Games-Howell post hoc, logistic-regression diagnostics, reliability) without gaps that we would have to fill ourselves; the two large accessible-friendly precedents (jamovi, JASP) both settled on R behind a structured-results bridge, which validates the approach at scale; and generated R code is directly transferable to undergraduate statistics coursework, which is a core product goal (the syntax the user learns in the app is the syntax their course uses). Python (numpy/scipy/pandas/statsmodels/Pingouin) is the strongest runner and fully viable if the GUI itself is Python, but it has verified gaps in exactly the graduate-level ANOVA territory (mixed designs beyond one within and one between factor, sphericity corrections outside Pingouin, logistic-regression diagnostics), and generated Python syntax transfers to coursework much more weakly. Pure Rust (statrs) covers only distributions and a handful of tests; using it as the sole engine means writing a statistics package from scratch, which is a correctness risk this project should not take. PSPP is attractive for SPSS-syntax compatibility but is a weaker fit as the primary engine (see section 7.5).

**Key licensing caveat:** R is GPL. If the user installs R separately and the app talks to it over pipes/sockets/subprocess, that is a "mere aggregation" under the FSF's own guidance and an MIT app stays MIT (section 8.1). If the app bundles R and GPL-licensed packages in its own installer, the bundle must satisfy GPL source-availability obligations for those components; this is exactly what jamovi (AGPL3 core, GPL2+ engine) and JASP (AGPL3 GUI, GPL2 engine, the latter forced partly by GPL2-only R packages) do. Bundling is legal but adds real obligations; separate installation is the clean default for an MIT project. This is analysis, not legal advice.

---

## 2. Evaluation criteria

From the product brief and AGENT-CORE-DIRECTIVES:

1. **Coverage**: full procedure list (data management incl. CSV/Excel/SPSS .sav import, variable labels/levels, recode/compute/sort/filter/missing values; descriptives and frequencies; t-tests with effect sizes and CIs; one/two-way ANOVA: between, within, mixed, with Levene/Shapiro-Wilk/Mauchly and Tukey/Bonferroni/Games-Howell; Pearson/Spearman/Kendall; linear regression with diagnostics; logistic regression; chi-square/Fisher/cross-tabs with effect sizes; Mann-Whitney, Wilcoxon, Kruskal-Wallis, Friedman; Cronbach's alpha; histogram, boxplot, bar, scatter, Q-Q, interaction plots).
2. **Machine-readable output**: every result must be structured (typed columns, rows, notes) so the UI can render accessible tables and generate concise spoken summaries. Console text scraping is disqualifying.
3. **User-visible syntax**: every GUI action maps to real, editable code the user can carry into coursework (R or SPSS syntax ecosystems).
4. **Windows-first install story**: the app runs on Windows (screen-reader population is heaviest there); engine setup must be detectable and preferably painless.
5. **Licensing**: the project is MIT; engine choice must not silently turn it into a GPL distribution project unless we choose that knowingly.
6. **Correctness**: numbers must be textbook-grade; reimplementing statistics is a last resort.

---

## 3. Option A: R as an external engine

### 3.1 Process models

**Rscript subprocess.** Each analysis (or batch) spawns `Rscript script.R`. Simple, stateless, no daemon to manage. Cost: every spawn pays R startup plus package loading (section 3.2). Error handling across the boundary is via exit codes and stderr, which is workable but crude.

**Persistent R process (recommended).** Keep one R process alive per open project; the GUI writes newline-delimited JSON requests to its stdin and reads newline-delimited JSON responses from stdout. Advantages: startup cost paid once; R can lazily `require()` packages on first use per analysis and keep them loaded; state (loaded dataset) stays resident so analyses are fast; cancellation and progress messages become ordinary protocol messages. Risks to manage: crash detection and restart, request queueing (R is single-threaded: run one request at a time), idle shutdown, memory growth over a long session.

**Rserve.** A mature TCP/WebSocket server for R speaking the binary QAP1 protocol; results return as serialized R SEXP objects (XT_ARRAY_DOUBLE etc.), converted to the client language by a client library. Rserve 1.8 supports sessions and child instances; TLS and WebSocket transports exist since 1.7 [S7]. It is GPL-licensed (GPL-2 | file LICENSE, per its CRAN DESCRIPTION, verified) [S6]. Rserve is the right choice if we later need multiple concurrent R sessions or a language-agnostic client; for a single-user desktop app it adds a moving part (a socket server, a client library) that a stdin/stdout protocol avoids. Recommendation: start with stdio LDJSON; keep Rserve as an upgrade path. The protocol sketch in section 9 is deliberately transport-agnostic.

**callr.** The R package `callr` (r-lib) launches child R processes with reliable stdio plumbing and error propagation; useful if we choose per-request Rscript but want better wiring than raw `system()`. (Standard r-lib tooling; not separately verified in this research.) With a persistent worker we do not need it.

### 3.2 Startup latency

- Bare `Rscript -e 1` spawn is commonly on the order of 0.2 to 0.7 seconds on modern Windows hardware; loading a heavy stack (tidyverse/ggplot2) adds roughly 0.5 to 2 seconds. **These figures are approximate and unverified; no R installation was available on the research machine to benchmark.** Treat them as order-of-magnitude only.
- What is certain: the cost is per-spawn and dominated by package loading, so per-analysis Rscript spawning is a noticeable tax on every dialog click, and a persistent process eliminates it.
- Mitigations if we stay with Rscript: lazy namespaced calls (`stats::t.test`), load only the packages an analysis needs, `--vanilla` semantics for reproducibility, and warm nothing. Mitigations for the persistent model: launch the worker at app startup (hidden), warm common packages in the background while the user loads data, report per-analysis timing in the log.

### 3.3 Getting structured results back

- **jsonlite** (2.0.0, MIT, verified) [S6]: `toJSON()` serializes nested lists and data.frames (with `dataframe = "rows"` or `"columns"`) to JSON; this is the standard bridge and is what jamovi-style architectures are built around at some layer.
- **broom** (1.0.13, MIT, verified) [S6]: `tidy()`, `glance()`, `augment()` turn model objects (lm, glm, aov, many others) into tidy tibbles; this collapses a large part of the "make every model machine-readable" work into one package.
- **Pattern**: each analysis returns a list of typed result blocks (see section 9.3). Tables are column specs plus row lists; effect sizes and CIs live in the same rows; notes are structured (level, text) rather than stringly. The engine also returns the deparsed R call so the GUI can show the exact code (section 9.4).

### 3.4 Passing data in and out

- **CSV via temp files**: simplest; works today with zero dependencies. Costs: type fidelity (dates, labelled vectors, user-defined missings from .sav need a sidecar), quoting edge cases, and speed on large files.
- **Arrow IPC (Feather) via the arrow package** (Apache-2.0; R package binds the Arrow C++ library) [S8]: fast, typed, cross-language by design; the arrow R package reads/writes Feather and Parquet and supports "zero-copy data sharing between R and Python" [S8]. Windows CRAN binaries are published so users normally need no compiler toolchain (commonly reported; treat as an install-time check, not a guarantee). Downside: arrow is a large binary dependency to manage.
- **RDS**: R-native, preserves attributes (labels, tagged missings) perfectly, but is R-only; fine as an internal cache format, not as the boundary format.
- **Recommendation**: Arrow IPC as the boundary format for data the GUI owns, with a JSON metadata sidecar carrying variable labels, factor level orders, measure roles, and user-defined missings; CSV fallback for early development and debugging. Note that haven's labelled vectors preserve SPSS variable labels and user-defined missings (tagged NA) on the R side (haven documentation; standard behavior, not re-verified here) [S6].

### 3.5 Windows install story and detection

Verified from the R for Windows FAQ [S5]:

- The R installer can write registry entries: "HKEY_LOCAL_MACHINE\Software\R-core\R\Current Version" holds the version number and "HKEY_LOCAL_MACHINE\Software\R-core\R\[version]\InstallPath" holds the R home directory; without admin rights entries go under HKEY_CURRENT_USER, and 64-bit builds also appear under "Software\R-core\R64".
- Outside R, the home directory can be found by invoking `R RHOME`.

So app-side detection is: (1) query HKLM/HKCU R-core keys, (2) check PATH, (3) scan standard paths (`C:\Program Files\R\R-4*`), (4) if nothing found, offer a guided flow: download link to CRAN, or (later) a checked "install R for me" path. After install, the app should locate `Rscript.exe` under `<InstallPath>\bin\x64`. This is a well-trodden path (RStudio/Posit does the same detection; not verified in this research, but the registry keys above are the mechanism).

### 3.6 Plots and accessibility

- Render with ggplot2 (4.0.3, MIT, verified) [S6] to **SVG via svglite** (2.2.2, GPL >= 2, verified) and PNG fallback; write to a temp/plot directory and reference the file path in the JSON response. Note JASP explicitly restricts analyses to ggplot2 for exactly this kind of pipeline consistency ("JASP does not support any other plotting method than ggplot", JASP developer docs, verified) [S12].
- Accessibility: SVG supports `<title>`/`<desc>` text, and the engine should additionally emit a **structured plot description** in the JSON result: axis labels and breaks, layer types (histogram bin counts, boxplot five-number summaries per group, scatter correlation annotation), so the UI can speak a concise description and offer a data table of the plotted values. This is the app's answer to the console-text and BrailleR-overload problems described in the project README.

### 3.7 Licensing (summary; details in section 8)

R is "available as Free Software under the terms of the Free Software Foundation's GNU General Public License" (r-project.org, verified) [S4]. Talking to a user-installed R over a subprocess or socket is a mere aggregate per the FSF FAQ; bundling R is lawful but brings GPL compliance obligations for the bundled components (jamovi and JASP both bundle R and are AGPL/GPL-licensed).

---

## 4. Option B: R package coverage of the required list

All licenses/versions below verified from CRAN DESCRIPTION records on 2026-09-29 [S6]. Function-level claims are standard documented behavior of these packages; the two spots I verified function-by-function are flagged.

| Area | Packages | Notes |
|---|---|---|
| Import CSV / Excel / SPSS .sav | `utils::read.csv`, `readxl` (1.5.0.1, MIT), `haven` (2.5.5, MIT) | haven preserves SPSS variable labels and user-defined missings (labelled vectors, tagged NA). Also reads Stata/SAS. |
| Labels, levels, recode, compute, sort, filter, missing | base R + `dplyr` (optional) | factors carry levels; `attr(x, "label")` carries labels; recode/compute trivial; NA handling built in. |
| Descriptives, frequencies | base (`summary`, `table`) + `psych::describe` (psych 2.6.5, GPL >= 2) | skewness/kurtosis and per-variable detail from psych. |
| t-tests (1/2/paired) + effect sizes + CIs | `stats::t.test` + `effectsize` (1.0.3, MIT) | effectsize: Cohen's d, Hedge's g, CIs. |
| One/two-way between ANOVA, Type II/III | `stats::aov` + `car::Anova` (car 3.1-5, GPL >= 2) | Type II/III with contrasts; `emmeans` (2.0.4, GPL-2 | GPL-3) for estimated marginal means. |
| Within / repeated measures, mixed | `stats::aov` with `Error()` + `car::Anova(idata=)`; **`afex` recommended** (not in the brief's list) | afex::aov_ez/aov_car is the practical front door for mixed designs with sphericity corrections; add it. License: GPL family (not verified in this research). |
| Levene, Shapiro-Wilk, Mauchly | `car::leveneTest`, `stats::shapiro.test` (n <= 5000), `nortest` (1.0-4, GPL >= 2) for larger n / Anderson-Darling, Mauchly inside aov/car | |
| Post hoc: Tukey, Bonferroni, Games-Howell | `stats::TukeyHSD`, `emmeans` (+ p.adjust), `PMCMRplus::gamesHowellTest` (PMCMRplus 1.9.12, GPL >= 3), `rstatix` wrappers (1.1.0, GPL-2) | PMCMRplus CRAN page confirms Games-Howell, Tukey-Kramer, and Kruskal/Friedman post hoc families (Dunn, Conover, Nemenyi, DSCF, Nemenyi/Siegel/Miller/Conover for Friedman) (verified) [S10]. rstatix CRAN page confirms pipe-friendly t/Wilcoxon/ANOVA/KW with effect sizes across between/RM/mixed designs (verified) [S11]. |
| Correlations | `stats::cor.test` + `effectsize` | all three flavors native. |
| Linear regression + diagnostics | `stats::lm`, `broom` (1.0.13, MIT), `lmtest` (0.9-40, GPL-2 | GPL-3) for Breusch-Pagan/DW, `car::vif`, `influence.measures` (base) | |
| Logistic regression + diagnostics | `stats::glm(binomial)`, `broom::tidy/glance`, `car::Anova`, `car::vif`, odds ratios via `effectsize`/broom exponentiation | Pseudo-R2 via `performance` (add; not in list) or effectsize-style helpers; Hosmer-Lemeshow needs `generalhoslem` (add if required). |
| Chi-square, Fisher, cross-tabs, effect sizes | `stats::chisq.test`, `stats::fisher.test`, `effectsize::cramers_v` etc. | residuals (base) for cell inspection. |
| Nonparametrics | `stats::wilcox.test`, `stats::kruskal.test`, `stats::friedman.test` + PMCMRplus post hocs | full coverage incl. DSCF for KW and Nemenyi/Conover for Friedman. |
| Reliability | `psych::alpha`, `psych::ICC` | alpha plus item-total statistics. |
| Charts | `ggplot2` (4.0.3, MIT) + `svglite` | all six chart types one-liners; interaction plots via emmeans or grouped lines. |
| Serialization to UI | `jsonlite` (2.0.0, MIT), `broom` | section 3.3. |
| Optional bridge/server | `Rserve` (1.8-19.1, GPL-2 | file LICENSE) | only if we outgrow stdio. |

**Missing from the brief's list, worth adding**: `afex` (repeated/mixed ANOVA done right), `performance` (unified model diagnostics, normality checks, pseudo-R2), `generalhoslem` (Hosmer-Lemeshow) if logistic diagnostics are in scope, and a p-value-adjustment helper is already inside emmeans/rstatix. Nothing else material is missing: the list is fully covered by base R plus the named packages.

**Verdict**: complete coverage with well-maintained packages, most MIT or GPL, several with decades of track record (MASS 7.3-66, GPL-2 | GPL-3, verified).

---

## 5. Option C: Python in-process stack (numpy / scipy / pandas / statsmodels / Pingouin)

If the GUI is Python, this runs in-process: no process model, no serialization boundary, matplotlib figures in memory, and Python has first-class accessibility-ecosystem tools (pyatspi/UIA bridges are still per-toolkit work, but the GUI toolkit question is separate).

Coverage against the list (verified against the Pingouin API index [S9] and function docs as noted):

| Area | Python | Status |
|---|---|---|
| Import CSV/Excel/.sav | pandas `read_csv`/`read_excel`/`read_spss` (pyreadstat backend) | Covered. |
| Descriptives, frequencies | pandas describe / scipy stats | Covered. |
| t-tests + effect sizes + CIs | `pingouin.ttest`, `mwu`, `wilcoxon`; `compute_effsize`, `compute_esci` | Covered [S9]. |
| One-way / N-way between ANOVA | `pingouin.anova`, `welch_anova`, `ancova`; Type II on unbalanced (documented) | Covered with caveats (Type III needs care) [S9]. |
| Two-way repeated measures | `pingouin.rm_anova` (API lists one-way and two-way) + `sphericity` (Mauchly and JNS) + Greenhouse-Geisser epsilon | Covered [S9]. |
| Mixed ANOVA | `pingouin.mixed_anova`: **one within factor and one between factor only** (signature takes single `within` and `between` strings; verified) [S13] | **Gap**: two between factors, or two within plus one between, are not directly supported; would need statsmodels MixedLM or manual Type III machinery. Documented caveats: strict listwise deletion; unbalanced designs fall back to Type II (verified) [S13]. |
| Levene / Shapiro / Mauchly | `pingouin.homoscedasticity` (Levene), `normality` (Shapiro-Wilk), `sphericity` (Mauchly) | Covered [S9]. |
| Post hoc Tukey / Bonferroni / Games-Howell | `pingouin.pairwise_tukey`, `pairwise_gameshowell`, `multicomp` (p adjustments); `scikit-posthocs` (0.17.0, MIT, verified on PyPI) adds DSCF, Nemenyi, Conover, Friedman follow-ups [S14][S15] | Covered. |
| Correlations | `pingouin.corr` / `pairwise_corr` / `rcorr` (Pearson/Spearman/Kendall + partial) | Covered, arguably better than R here [S9]. |
| Linear regression + diagnostics | `pingouin.linear_regression` (bootstrapped CIs, coefficients); diagnostics (Durbin-Watson, Breusch-Pagan, VIF, influence) need statsmodels + scipy assembled by hand | Partial; assembly work required. |
| Logistic regression + diagnostics | `pingouin.logistic_regression` exists [S9]; influence/pseudo-R2/Hosmer-Lemeshow need statsmodels/manual work | Partial gap on diagnostics. |
| Chi-square / Fisher / cross-tabs | `pingouin.chi2_independence`, `chi2_mcnemar`, scipy `fisher_exact`/`chi2_contingency`; Cramér's V via pingouin effect-size helpers | Covered. |
| Nonparametrics | `mwu`, `wilcoxon`, `kruskal`, `friedman`, `cochran` (all pingouin) + scikit-posthocs follow-ups | Covered [S9][S14]. |
| Reliability | `pingouin.cronbach_alpha`, `intraclass_corr` | Covered [S9]. |
| Charts | matplotlib/seaborn | Covered. |
| Structured output | everything is pandas DataFrames natively | Best-in-class; no serialization boundary at all. |

**The deciding weaknesses** (all verified above): mixed designs beyond 1x1, sphericity-aware Type III workflows generally, and regression diagnostics require assembling statsmodels pieces by hand; that is exactly the graduate-level surface the brief includes. This is manageable but it means we own glue code that R already ships, and every glue line is a chance to be quietly wrong.

**Syntax transferability**: statsmodels/Pingouin formula syntax is R-flavored but the surrounding idioms (`smf.ols(...).fit()`, pingouin function calls) are not what a stats course teaches; students in R-based courses would have to translate. If the GUI were Python for other reasons, Python is defensible; given the goal that "syntax the user learns inside the app" transfers to coursework, Python is a real cost.

---

## 6. Option D: Pure Rust (statrs + ndarray + nalgebra)

Verified from docs.rs: **statrs 0.19.1, MIT**, self-described as "a functional port of the Math.NET Numerics Distribution package", providing distributions (Normal, Gamma, Student's T, Exponential, Weibull, FisherSnedecor/F, more), special functions, moment/skewness traits, KDE, and a small `statistics::statistics_tests` module [S16].

- **Covered**: probability distributions and quantiles, basic moments, some classic tests (t and KS and G-test families are the typical statrs surface; the docs do not enumerate them and I did not verify each).
- **Missing for the brief**: ANOVA of any flavor, post hoc procedures, repeated measures, regression and its diagnostics, logistic regression, cross-tab effect sizes, reliability, missing-value management, labelled data. All of that would be hand-implemented on ndarray/nalgebra.
- **Verdict**: not viable as the sole engine on any honest timeline. Validating a hand-rolled statistics package against textbook results is a multi-year correctness project; this app's value is accessibility, not numerics. Rust could later accelerate narrow hot paths (descriptives on huge files) behind the same protocol, which is precisely how the protocol should be designed (engine-agnostic messages).

---

## 7. Precedents

### 7.1 jamovi

- Architecture (verified from repository and docs): a browser/Electron client talks to an embedded local web server (dev instructions say jamovi is served at `http://127.0.0.1:41337`) [S17][S18]; analyses are R packages built on `jmv`/`jmvcore`; the developer docs define a **Results Model with typed elements: Table, Image, Group, Array, Text, Html, Notice**, plus YAML-declared options and UI controls, i.e. the UI is generated from declarative option definitions and results flow back as structured objects [S19]. jamovi "can provide R syntax for each analysis that is run" (README, verified) [S18], which is directly relevant to our syntax mode. Data I/O uses its own readstat-based library for SPSS/SAS/Stata files (jamovi-readstat repo, verified in org listing) [S17].
- Licensing: main source AGPL3; the `common` and `engine` directories and the `jmv` analyses are GPL2+ (LICENSE.md, verified) [S20]. jamovi bundles its own R runtime in its installers (well known; the Docker-based build in the README is consistent with this, though the exact bundling mechanics were not independently verified here).

### 7.2 JASP

- Architecture (verified from the developer docs): the frontend is Qt/QML; each analysis is a `.qml` options file plus an R file whose main function receives `(jaspResults, dataset, options)`; results are produced by filling `createJaspTable()` / `createJaspPlot()` objects which "automatically send updates of partial results as it receives them", enabling incremental recomputation and caching keyed on declared option dependencies; data is preloaded into the R session automatically; plots are ggplot2-only [S12]. The exact wire format between the C++ engine and R is not described in the pages fetched (uncertain; commonly described as JSON serialization, which I could not confirm from primary sources).
- Licensing (verified from `jasp-licensing.md`): "As an executable binary, the JASP graphical user interface is released under the GNU Affero General Public License, version 3" and the engine binary is GPL2 because "it cannot be released under the GPL3 because, at present, it has a number of R package dependencies which are GPL2 only" [S21]. This is a live, practical demonstration that R-package licensing constrains the whole stack once you bundle.
- Repo also contains `Docs/development/jasp-syntax-guide.md` and a `SyntaxInterface` directory (verified file names) [S22]; JASP appears to be building a user-facing syntax mode (inference from file names and repo layout).

### 7.3 R Commander (the model for our syntax mode)

Verified from John Fox's JSS article: "Menu and dialog-box selections generate R commands, which are recorded in a script window and are echoed, along with output, to an output window... The script window also provides the ability to edit, enter, and re-execute commands." A design objective was "to render visible the relationship between choices made in the GUI and the R commands that they generate" [S23]. Rcmdr is GPL (>= 2), version 2.15.0, built on tcltk, with a large plugin ecosystem (CRAN page, verified) [S24]. This is exactly the GUI-to-syntax relationship stataccess wants; what R Commander lacks (accessible widgets, structured output) is the gap this project exists to fill.

### 7.4 SPSS "Paste to syntax"

Every SPSS dialog carries a Paste button that writes the equivalent SPSS command syntax into a syntax window for inspection, editing, and re-running. This is standard SPSS behavior documented across IBM's documentation and countless course materials; I could not fetch the IBM page content (JS-rendered portal), so this stands as common knowledge rather than a verified quote. SPSS syntax remains the lingua franca of some social-science courses, which is the one argument for PSPP-style syntax generation.

### 7.5 PSPP as an alternative engine

Verified from gnu.org: PSPP is "a free program for statistical analysis of sampled data" intended as a free replacement for proprietary SPSS; "Syntax and data files which are those of SPSS" are compatible; output can be written as text, PostScript, PDF, OpenDocument, and HTML; it has both a GUI and terminal/batch operation; license GPLv3 or later [S25]. As an engine for us: run the `pspp` binary on generated `.sps` syntax files and parse structured output; the SPSS-syntax learning transfer is genuine. Problems: coverage of the graduate ANOVA surface (repeated/mixed via PSPP's GLM) and, critically, output as *structured data* is limited to document formats (HTML/CSV-ish text), not a typed results API; I found no evidence of a stable public embedding API for libpspp (the project presents itself as a program, not a library; inference, not verified). PSPP makes a better *secondary* import/export target (SPSS syntax compatibility for students whose course uses SPSS) than the primary engine. Revisit only if SPSS-syntax transfer becomes a hard requirement.

---

## 8. Licensing analysis

R's license: "R is available as Free Software under the terms of the Free Software Foundation's GNU General Public License" (r-project.org, verified) [S4]; the R sources are GPL-2-or-later. Most CRAN packages are GPL or MIT (verified licenses for our list in section 4); note rstatix is GPL-2 (verified) and JASP reports "R package dependencies which are GPL2 only" still exist in practice (verified quote) [S21].

### 8.1 Scenario (a): user installs R separately; app talks via subprocess/socket

The FSF GPL FAQ on mere aggregation: pipes, sockets and command-line arguments are communication mechanisms "normally" used between separate programs, so when they are used, "the modules normally are separate programs", with the caveat that exchanging "complex internal data structures" intimately could support treating the parts as combined (verified paraphrase-quote) [S3]. Our boundary carries analysis requests and finished result tables over a JSON pipe: program-level data exchange, not shared internal structures. Conclusion: the app and R remain separate works; the MIT app stays MIT; we distribute no GPL code and take on no GPL obligations beyond honesty about what computes the numbers. This is the clean default. (Analysis, not legal advice.)

### 8.2 Scenario (b): bundling R in the installer

Distributing R plus GPL packages alongside our app is permitted as an aggregate provided the aggregate's terms do not strip rights the GPL grants; practically that means the installer must include (or offer) corresponding sources for R and each GPL package, keep license notices, and not impose further restrictions. Our own code need not become GPL if it is genuinely an aggregate, but the closer we integrate, the weaker that position gets. Precedents: **jamovi** bundles R and licenses its core AGPL3 with GPL2+ components (verified) [S20]; **JASP** bundles R, releases the GUI binary AGPL3 and the engine binary GPL2 partly because of GPL2-only R dependencies (verified) [S21]. Both are GPL-family projects, so bundling is uncomplicated for them; an MIT project that bundles takes on the compliance mechanics without the philosophical alignment, and some reviewers will still read the bundle as one work.

### 8.3 Middle path (recommended to pursue later)

Ship the MIT app alone; offer a first-run "Set up R" wizard that (i) detects existing R via the registry (section 3.5) and installs our pinned R package set from a CRAN snapshot (jamovi maintains package snapshots for exactly this reproducibility purpose; `r-package-snapshot` repo exists in the org, verified) [S17], or (ii) downloads and runs the official CRAN R installer for the user. The app never redistributes GPL binaries itself, users get a one-click experience, and obligations stay minimal. Revisit full bundling only if user testing shows setup is a real barrier.

---

## 9. Recommended architecture

### 9.1 Decision

- **Engine**: R 4.x (user-installed or wizard-installed), our R package set (section 4).
- **Process model**: one persistent R worker per app instance; LDJSON over stdin/stdout; request queue in the GUI; restart-on-crash with re-priming. Rserve upgrade path preserved (same message schema over QAP1/WS).
- **Syntax**: the R worker is the single source of truth for code generation. The GUI sends an analysis id plus typed parameters; the worker builds the R call, deparses it, and returns the exact code with the results. The GUI renders it read-only-or-editable (R Commander model, section 7.3). This guarantees the code shown is the code run, and it cannot drift from the GUI's parametrization.
- **Data**: Arrow IPC file per dataset + JSON metadata sidecar (labels, levels, measure roles, user-defined missings); CSV fallback flag for debugging. Dataset lives in the worker; analyses reference it by handle.
- **Plots**: ggplot2 to SVG (+ PNG fallback) via svglite; every plot also returns a structured description object (axes, breaks, per-layer summaries) for spoken rendering and an accessible data table.
- **Accessibility of results**: every table row/column is typed and labeled; the worker also returns a short `spoken_summary` string per analysis computed from the numbers (effect size, CI, p, direction), so the UI has both a table and a sentence, addressing the two screen-reader failure modes in the project README (unstructured console text, and structure-dumps that overwhelm).

### 9.2 Why this beats the alternatives

- vs **Python in-process**: R has verified full coverage including the hard ANOVA corner (afex/car/PMCMRplus) and model diagnostics; Python's verified gaps (mixed designs beyond 1 within x 1 between; sphericity outside pingouin; logistic diagnostics) would become our glue code. Generated R syntax transfers to real coursework; generated statsmodels/pingouin calls mostly do not. Two of the three major open statistics frontends (jamovi, JASP) independently chose R behind a structured-results layer, which de-risks the architecture choice. Python remains the fallback if the GUI toolkit decision lands on something Python-only.
- vs **Rscript per request**: latency per dialog click (section 3.2) and weaker error/progress channel. Keep the message schema such that a stateless Rscript mode still works (useful for CI tests of the engine).
- vs **Rust sole engine**: reimplementation risk; statrs verified thin (section 6).
- vs **PSPP**: SPSS-syntax compatibility is valuable but structured output and modern procedure coverage are weak; better as an export/import feature.

### 9.3 Protocol sketch

Transport: newline-delimited JSON, one object per line, over the worker's stdin/stdout. All strings UTF-8. Field names stable; `v` field for protocol version.

Handshake:

```
--> {"v":1,"op":"init","client":"stataccess 0.1"}
<-- {"v":1,"op":"init_ok","engine":{"r":"4.5.1","packages":{"car":"3.1-5","PMCMRplus":"1.9.12",...},"capabilities":["t_test","anova",...]}}
```

Data load (GUI wrote `session/42.arrow` + `session/42.meta.json`):

```
--> {"id":7,"op":"load_data","path":"C:/.../session/42.arrow","meta_path":".../42.meta.json"}
<-- {"id":7,"done":true,"dataset":{"n_rows":120,"n_vars":8,"variables":[{"name":"score","label":"Exam score","type":"numeric","missing":0},...]}}
```

Analysis (note: GUI never writes R code; it sends parameters):

```
--> {"id":8,"op":"analyze","analysis":"t_test.independent",
     "dataset":42,
     "params":{"dv":"score","group":"group","paired":false,"alternative":"two.sided",
               "var_equal":"auto","effect_size":"cohen_d","ci_level":0.95,
               "assumption_checks":["levene","shapiro"],"plots":["boxplot","qq"]}}
<-- {"id":8,"done":false,"progress":{"step":"assumption_checks","pct":30}}
<-- {"id":8,"done":true,
     "syntax":"stats::t.test(formula = score ~ group, data = df, paired = FALSE, alternative = \"two.sided\", var.equal = TRUE)",
     "results":[
       {"kind":"table","title":"Levene's Test for Equality of Variances",
        "columns":[{"name":"statistic","label":"F","type":"number","fmt":".3f"},
                   {"name":"df1","label":"df1","type":"integer"},
                   {"name":"df2","label":"df2","type":"integer"},
                   {"name":"p","label":"p","type":"number","fmt":"p"}],
        "rows":[[0.94,1,58,0.337]]},
       {"kind":"table","title":"Independent Samples T-Test",
        "columns":[{"name":"t","label":"t","type":"number","fmt":".3f"},
                   {"name":"df","label":"df","type":"number"},
                   {"name":"p","label":"p","type":"number","fmt":"p"},
                   {"name":"d","label":"Cohen's d","type":"number","fmt":".2f"},
                   {"name":"ci_low","label":"95% CI lower","type":"number","fmt":".3f"},
                   {"name":"ci_high","label":"95% CI upper","type":"number","fmt":".3f"}],
        "rows":[[2.313,57.8,0.0245,0.599,0.096,0.872]]},
       {"kind":"plot","title":"Boxplot of score by group","format":"svg",
        "path":"plots/8-1.svg",
        "description":{"type":"boxplot","groups":["control","treated"],
                       "medians":[71.2,76.9],"n":[30,30]}},
       {"kind":"note","level":"info","text":"Welch's correction applied: variances unequal per Levene (p = .337) is normal; var.equal=TRUE retained because Levene p > .05."}],
     "spoken_summary":"Independent samples t-test: t(57.8) = 2.31, p = .025; Cohen's d = 0.60, 95% CI [0.10, 0.87]. The treated group scored significantly higher than the control group."}
```

Error and control:

```
<-- {"id":8,"done":true,"error":{"code":"E_VAR_TYPE","message":"Variable 'score' is not numeric.","recoverable":true}}
--> {"id":9,"op":"cancel","target":8}          (best effort; honored between R statements)
--> {"op":"shutdown"}                          (worker flushes and exits)
```

Notes on the design:

- `fmt` lets the UI format consistently and lets the spoken-summary generator read raw numbers with course conventions (p-values without leading zero, etc.).
- Every `kind:table` block carries column labels separately from machine names, so the UI renders real column headers and speaks them properly.
- Assumption checks are first-class result blocks, not console text; a violation can attach a `note` with a suggested alternative test (e.g., switch to Welch or Mann-Whitney), which the GUI can offer as a one-click follow-up.
- Engine tests: because the worker also runs under Rscript (stateless mode), the whole analysis layer can be regression-tested with golden JSON files, no GUI involved.

### 9.4 Syntax-mode semantics

- Every dialog's parameters map deterministically to one R call plus optional pre/post steps (e.g., emmeans post hoc, assumption checks). The worker returns all of it as the `syntax` payload; the GUI shows it in a "Code" pane attached to the result (R Commander's script-window relationship, made accessible).
- A console tab can send user-typed R to the same worker (`op:"eval"`) with results captured; out of scope for MVP but the protocol supports it.
- If SPSS-syntax export matters later, it is an additional generator on the same parameter tree (GUI-side or a PSPP-backed checker), not a fork of the engine.

---

## 10. Coverage tables

### 10.1 Procedure coverage by option

Legend: full = direct support in the stack as shipped; partial = supported but with verified caveats or assembly required; gap = must be hand-built.

| Procedure | R (packages above) | Python (scipy/statsmodels/pingouin + scikit-posthocs) | Rust (statrs/ndarray) |
|---|---|---|---|
| Import CSV / Excel / .sav | full (utils/readxl/haven) | full (pandas + pyreadstat) | gap |
| Labels / levels / recode / compute / sort / filter / missing | full | full (pandas) | gap |
| Descriptives / frequencies | full | full | partial (moments only) |
| t-tests 1/2/paired + ES + CI | full | full (pingouin) | partial (t distribution; test plumbing by hand) |
| Between ANOVA (1/2-way) + Levene + post hoc | full (car/emmeans/PMCMRplus) | full (pingouin anova/welch; tukey/GH) | gap |
| Repeated measures (1 & 2 within) + Mauchly + GG | full (afex/car) | full for 1 and 2 within (pingouin rm_anova + sphericity) | gap |
| Mixed ANOVA | full (afex) | **partial: 1 within x 1 between only (verified)** [S13] | gap |
| Correlations (3 kinds) | full | full | partial |
| Linear regression + diagnostics | full (lm/lmtest/car/broom) | partial (fit yes; diagnostics assembled from statsmodels) | gap |
| Logistic regression + diagnostics | full (glm/car/broom; +performance) | partial (fit yes; diagnostics thin) | gap |
| Chi-square / Fisher / cross-tabs + ES | full | full | partial (chi-square dist) |
| Mann-Whitney / Wilcoxon / KW / Friedman + follow-ups | full (stats + PMCMRplus DSCF/Nemenyi) | full (pingouin + scikit-posthocs DSCF) | gap |
| Cronbach's alpha | full (psych) | full (pingouin) | gap |
| 6 chart types | full (ggplot2) | full (matplotlib) | gap |
| Structured machine-readable results | full via jsonlite/broom protocol | native (DataFrames) | full control, all hand-built |
| User-visible coursework-transferable syntax | full (R) | weak (statsmodels idioms) | n/a |

### 10.2 Verified package/license table (CRAN records, 2026-09-29) [S6]

| Package | Version | License |
|---|---|---|
| rstatix | 1.1.0 | GPL-2 |
| effectsize | 1.0.3 | MIT + file LICENSE |
| PMCMRplus | 1.9.12 | GPL (>= 3) |
| car | 3.1-5 | GPL (>= 2) |
| emmeans | 2.0.4 | GPL-2 \| GPL-3 |
| MASS | 7.3-66 | GPL-2 \| GPL-3 |
| psych | 2.6.5 | GPL (>= 2) |
| nortest | 1.0-4 | GPL (>= 2) |
| lmtest | 0.9-40 | GPL-2 \| GPL-3 |
| svglite | 2.2.2 | GPL (>= 2) |
| Rserve | 1.8-19.1 | GPL-2 \| file LICENSE |
| jsonlite | 2.0.0 | MIT + file LICENSE |
| broom | 1.0.13 | MIT + file LICENSE |
| haven | 2.5.5 | MIT + file LICENSE |
| readxl | 1.5.0.1 | MIT + file LICENSE |
| ggplot2 | 4.0.3 | MIT + file LICENSE |
| Rcmdr | 2.15.0 | GPL (>= 2) |

scikit-posthocs 0.17.0, MIT, released 2026-09-10 (PyPI, verified) [S15]. statrs 0.19.1, MIT (docs.rs, verified) [S16]. Rserve license note: bundling Rserve would make that GPL binary part of our distribution in scenario (b); not needed under the stdio design.

---

## 11. Open questions

1. **GUI language/toolkit**: this decision interacts with the engine choice only via the protocol, which is deliberately language-agnostic; but if the GUI lands on Python, the in-process Python stack becomes a live alternative and should be re-weighed against the verified gaps in section 5.
2. **afex licensing and dependency weight**: confirm license (expected GPL family) and size before pinning the package set.
3. **Benchmark startup latency** on a reference Windows laptop with the pinned package set (the figures in 3.2 are unverified approximations): bare spawn vs warmed worker vs package load times.
4. **Arrow dependency**: confirm CRAN binary availability for the pinned R version on Windows, and whether CSV-only MVP is acceptable while Arrow lands later.
5. **SPSS-syntax export**: is PSPP-syntax generation a real requirement (some social-science courses) or an optional exporter? Affects only the generator layer if we keep the R engine.
6. **Bundling decision**: confirm the "wizard installs R + pinned snapshot" middle path (section 8.3) satisfies the accessibility-onboarding goal, or whether full bundling is needed for locked-down school machines (install rights on school lab machines may decide this more than licensing does).
7. **Cancellation granularity**: R executes a request to completion between statements; decide whether long analyses need cooperative cancellation checks in our worker loop (recommended) or whether canceling means killing the worker and losing warm state.

---

## 12. Sources

All fetched and verified on 2026-09-29 unless marked otherwise. Claims marked "approximate", "uncertain", "inference", or "common knowledge" in the text are not backed by a fetched quote.

- [S1] jamovi repository (architecture components, client/server/engine, browser client port): https://github.com/jamovi/jamovi
- [S2] jamovi developer hub (Results Model: Table/Image/Group/Array/Text/Html/Notice; YAML options/UI): https://dev.jamovi.org/
- [S3] GNU GPL FAQ, mere aggregation (pipes/sockets/command-line arguments): https://www.gnu.org/licenses/gpl-faq.en.html#MereAggregation
- [S4] R Project, about R (GPL statement): https://www.r-project.org/about.html
- [S5] R for Windows FAQ (registry keys R-core\R, InstallPath, R RHOME, RSetReg.exe): https://cran.r-project.org/bin/windows/base/rw-FAQ.html
- [S6] CRAN package DESCRIPTION records (versions/licenses in section 10.2), fetched via the CRAN GitHub mirror: https://raw.githubusercontent.com/cran/<package>/master/DESCRIPTION (packages: rstatix, effectsize, PMCMRplus, car, emmeans, MASS, psych, nortest, lmtest, svglite, Rserve, jsonlite, broom, haven, readxl, ggplot2, Rcmdr)
- [S7] Rserve developer page (QAP1 protocol, TCP/Unix sockets/WebSocket, sessions, TLS): https://www.rforge.net/Rserve/dev.html
- [S8] Apache Arrow R package (Feather/Parquet, zero-copy R-Python sharing, Apache-2.0): https://arrow.apache.org/docs/r/
- [S9] Pingouin API index (full function coverage list): https://pingouin-stats.org/api.html
- [S10] PMCMRplus CRAN page (Games-Howell, Tukey-Kramer, KW/Friedman post hoc families): https://cran.r-project.org/web/packages/PMCMRplus/index.html
- [S11] rstatix CRAN page (pipe-friendly tests, effect sizes, between/RM/mixed factorial ANOVA support): https://cran.r-project.org/web/packages/rstatix/index.html
- [S12] JASP r-analyses guide (jaspResults, createJaspTable/createJaspPlot, partial-result updates, ggplot2-only, dataset preloading): https://raw.githubusercontent.com/jasp-stats/jasp-desktop/master/Docs/development/r-analyses-guide.md
- [S13] Pingouin mixed_anova documentation (one within and one between factor; listwise deletion; Type II on unbalanced; GG + Mauchly outputs): https://pingouin-stats.org/generated/pingouin.mixed_anova.html
- [S14] scikit-posthocs README (parametric/nonparametric post hoc families incl. Games-Howell, DSCF, Nemenyi, Conover): https://github.com/maximtrp/scikit-posthocs
- [S15] scikit-posthocs PyPI metadata (MIT, 0.17.0, 2026-09-10): https://pypi.org/pypi/scikit-posthocs/json
- [S16] statrs crate documentation (0.19.1, MIT, distributions, tests module): https://docs.rs/statrs/latest/statrs/
- [S17] jamovi GitHub org repository listing (jmv, jmvbaseR, jmvtools, jamovi-readstat, jmvconnect, r-package-snapshot): https://api.github.com/orgs/jamovi/repos
- [S18] jamovi README (embedded web server, R syntax per analysis, modules in R): https://raw.githubusercontent.com/jamovi/jamovi/main/README.md
- [S19] Same as [S2].
- [S20] jamovi LICENSE (AGPL3 main source; GPL2+ common/engine/jmv): https://raw.githubusercontent.com/jamovi/jamovi/main/LICENSE.md
- [S21] JASP licensing document (GUI binary AGPL3; engine binary GPL2 due to GPL2-only R dependencies): https://raw.githubusercontent.com/jasp-stats/jasp-desktop/master/Docs/development/jasp-licensing.md
- [S22] JASP desktop Docs/development listing (jasp-syntax-guide.md, r-analyses-guide.md; SyntaxInterface directory in repo): https://github.com/jasp-stats/jasp-desktop and https://api.github.com/repos/jasp-stats/jasp-desktop/contents/Docs/development
- [S23] Fox, J. (2005). "The R Commander: A Basic-Statistics Graphical User Interface to R", Journal of Statistical Software 14(9) (script window quotes): https://www.jstatsoft.org/article/view/v014i09
- [S24] Rcmdr CRAN page (tcltk, GPL >= 2, plugins): https://cran.r-project.org/web/packages/Rcmdr/index.html
- [S25] GNU PSPP (GPLv3+, SPSS-compatible syntax and data files, output formats, GUI/terminal): https://www.gnu.org/software/pspp/
- [S26] statsmodels AnovaRM (multiple within factors; between not implemented; balanced designs only; no sphericity corrections): https://www.statsmodels.org/stable/generated/statsmodels.stats.anova.AnovaRM.html
