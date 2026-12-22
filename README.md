# RTiculate

[![License: MPL 2.0](https://img.shields.io/badge/License-MPL_2.0-brightgreen.svg)](LICENSE)
[![Rust: 2021 Edition](https://img.shields.io/badge/Rust-2021-orange.svg?logo=rust&logoColor=white)](Cargo.toml)
[![UI: wxWidgets & wxDragon](https://img.shields.io/badge/UI-wxWidgets%20%2F%20wxDragon-brightgreen.svg)](crates/app/Cargo.toml)
[![Backend: R 4.6+](https://img.shields.io/badge/Engine-R%204.6%2B-blue.svg?logo=r&logoColor=white)](crates/engine)
[![Accessibility: UIA & Live Region](https://img.shields.io/badge/A11y-UIA%20%26%20Live%20Region-purple.svg)](crates/app/src/main.rs)

<p align="center">
  <img src="docs/images/screenshot_main.png" alt="RTiculate main window: the data grid of the sleep dataset on top, the results pane below showing an independent samples t-test table, the generated R code in the syntax editor, and the summary in the status bar" width="760">
</p>

<p align="center">
  <img src="docs/images/screenshot_console.png" alt="the console pane: labeled console output showing mean(df$extra) returning 1.54, a df hint naming the active dataset, and the console input line" width="760">
</p>

Accessible statistical analysis software for blind and sighted students, built so we can work through the same stats course in the same program.

## Why?

I'm a visually impaired computing science student. Naturally, my program requires credits in statistics. Also naturally, the prescribed tool was R Commander, whose interface doesn't work with a screen reader at all. So I fell back to raw R in the terminal, which works, but hits its UX ceiling because command-line output has no automatic reading, so I end up reviewing objects one by one to figure out what I'm even looking at, and `BrailleR`'s linearized output gets overwhelming the moment you need to review things not meant to be linear, such as tables. Reading a 6x4 ANOVA table as one uninterrupted speech stream is not reading it.

Other point-and-click statistics software I tried, like SPSS (and its open source alternative PSPP), have serious screen reader gaps. So this is the thing I wish I had back then: a desktop statistics application where accessibility is the core requirement, with both an accessible GUI and shell.

## Features

- File formats: CSV, TSV, Excel (`.xlsx`/`.xls`), or SPSS (`.sav`)
- Accessible rendering: produces an editable and navigable grid with standard screen reader table row and column announcements
  - Note: screen readers work slightly differently with native tables than web tables, but the core (cell announcement, reading headers) remains the same
  - Web tables and webview in general are also supported; more on that below
- Analyses:
  - Descriptives (optionally by group)
  - Frequencies
  - Independent-samples t-test
  - Correlation (Pearson/Spearman)
  - Chi-square with Cramér's V
  - One-way ANOVA with Levene and Shapiro-Wilk checks
  - Linear regression with multiple predictors
- Data management: sort, filter, compute variable, and recode, each also generating the R code it runs
- Support for multiple datasets in one session
- An interactive, intuitive R console with automatic output reading
- Results rendered in an embedded HTML view for better screen reader readability of nonlinear content
- Exposes the R syntax for each dialog for reference and reuse
- Keyboard first: Ctrl+1 through Ctrl+5 jump to the grid, variables, console, results, and syntax panes from anywhere in the app. F1 lists every keyboard shortcut, and Shift+F1 provides contextual help for the current pane

## Architecture

### Under the hood

- UI: built with the native wxWidgets interface, via the [wxDragon](https://crates.io/crates/wxdragon) Rust binding, statically linked
- Speech: dynamic events announced through the [live-region](https://github.com/accessware/live-region) crate, a dedicated live region for native UI, not web ARIA ([NVDA #19329](https://github.com/nvaccess/nvda/issues/19329): silent in WebView2)
- Optimised: the release binary is a single ~10 MB executable with no runtime dependencies beyond R itself. It talks to a persistent R process over a line-delimited JSON protocol
- Testing: 17 engine and application tests plus a golden harness verifying 26 end-to-end responses against textbook datasets

### Diagram

```mermaid
flowchart TD
    subgraph UI [RTiculate wxShell - Rust & wxDragon]
        DataGrid[Accessible Data Grid<br/>wx.ListCtrl & UIA Cells]
        Menus[Statistical Menus & Dialogs<br/>Descriptives, t-test, ANOVA]
        Console[Interactive R Console<br/>History & Spoken Results]
        ResultsPane[Accessible Results Pane<br/>Embedded HTML WebView]
        SyntaxEditor[R Syntax Editor<br/>wx.StyledTextCtrl]
    end

    subgraph Host [Worker Host & IPC]
        Pump[Timer Pump & Event Loop]
        LiveRegion[live-region Crate<br/>Non-Intrusive Speech Dispatch]
    end

    subgraph Engine [Statistical Engine - crates/engine]
        WorkerHost[Background Worker Host]
        REngine[Persistent R Process<br/>jsonlite & R Runtime]
    end

    DataGrid --> Pump
    Menus --> Pump
    Console --> Pump
    Pump --> WorkerHost
    WorkerHost <--> REngine
    WorkerHost -->|Formatted HTML Tables| ResultsPane
    WorkerHost -->|Exact R Syntax| SyntaxEditor
    WorkerHost -->|Spoken Output Summaries| LiveRegion
```

## Status and roadmap

Current release: v0.1.1 (Windows only)

- [x] Analyses: descriptives, frequencies, t-test, correlation, chi-square, ANOVA, regression
- [x] Data management: sort, filter, compute, recode
- [x] Import from CSV, TSV, Excel, and SPSS
- [x] Multiple datasets per session
- [x] Console with command history and spoken results
- [x] Session copies: your file changes only when you save
- [x] Results as navigable HTML tables
- [ ] Graphs: plots rendered as navigable grids
- [ ] User manual
- [ ] Console output: find, go to line, verbosity settings
- [ ] Save back to Excel and SPSS

## Getting started

If you want to build it yourself rather than get it from the [releases page](https://github.com/Aarushb/rticulate/releases), you need:

- [R](https://cran.r-project.org/) 4.6+ with the `jsonlite` package installed
- Rust (MSVC toolchain), CMake and Ninja, and the same R setup; the app finds R through the `STA_RSCRIPT` environment variable, the registry, or your PATH

```bash
cargo build --release
```

## Contributing & Feedback

If RTiculate has been useful in your coursework, research, or workflow, consider starring the repository on GitHub so other students, educators, and screen-reader users can find it. If you're in a position to support ongoing development, [GitHub Sponsors](https://github.com/sponsors/Aarushb) helps fund the time and screen-reader/assistive-tech testing needed to keep this tool maintained and free. Bug reports, feature requests, and pull requests are always welcome in [GitHub Issues](https://github.com/Aarushb/rticulate/issues) — if you use a screen reader and something fights you, that is a bug worth filing even if it seems minor.

[![Sponsor on GitHub Sponsors](https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-5540d6?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/Aarushb)

## License

Released under the [Mozilla Public License 2.0](LICENSE). Versions published before the change to MPL-2.0 were released under the MIT License, and those copies stay under it.
