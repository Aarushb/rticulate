# stataccess

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust: 2021 Edition](https://img.shields.io/badge/Rust-2021-orange.svg?logo=rust&logoColor=white)](Cargo.toml)
[![UI: wxWidgets & wxDragon](https://img.shields.io/badge/UI-wxWidgets%20%2F%20wxDragon-brightgreen.svg)](crates/app/Cargo.toml)
[![Backend: R 4.6+](https://img.shields.io/badge/Engine-R%204.6%2B-blue.svg?logo=r&logoColor=white)](crates/engine)
[![Accessibility: UIA & Live Region](https://img.shields.io/badge/A11y-UIA%20%26%20Live%20Region-purple.svg)](crates/app/src/main.rs)

<p align="center">
  <img src="docs/images/screenshot_main.png" alt="stataccess main window: an accessible data grid of the sleep dataset on top, the results pane below showing an independent samples t-test table with the generated R code in the syntax editor, and the spoken summary in the status bar" width="760">
</p>

Accessible statistical analysis software for blind and sighted students, built so we can work through the same stats course in the same program.

## Why?

I'm a visually impaired computing science student. In my first stats course the prescribed tool was R Commander, and its interface doesn't work with a screen reader at all. So I fell back to raw R in the terminal, which works, but has a ceiling: command-line output has no automatic reading, I end up reviewing objects one by one to figure out what I'm even looking at, and `BrailleR`'s linearized output gets overwhelming the moment a table has any real structure. Reading a 6x4 ANOVA table as one uninterrupted speech stream is not reading it.

Point-and-click statistics software solves the structure problem with dialogs, tables, and spatial layout, but every package in that category I've tried (R Commander, SPSS, PSPP) has serious screen reader gaps, each failing in its own instructive way. So I'm building the thing I wish I had back then: a desktop statistics application where accessibility is the core requirement, not an afterthought, and where the GUI and the command line are two doors into the same room instead of a choice between them.

## What it does today

- **Open data** from CSV, TSV, Excel (`.xlsx`/`.xls`), or SPSS (`.sav`) into an editable grid whose cells announce row and column headers under NVDA and JAWS.
- **Analyses**: descriptives (optionally by group), frequencies, independent-samples t-test, correlation (Pearson/Spearman), chi-square with Cramér's V, one-way ANOVA with Levene and Shapiro-Wilk checks, and linear regression with multiple predictors.
- **Data management**: sort, filter, compute variable, and recode, each generating the exact R code it runs. Recoding a column to text tells you so, before a later `mean()` quietly turns into `NA`.
- **Multiple datasets in one session**: switch from a dialog or straight to dataset 1 or 2 with Ctrl+Shift+1/2; every announcement names the dataset and its current shape, transforms included.
- **An interactive R console**: type any R code, Enter runs it, and the result is spoken the moment it lands. `df` always means the dataset you are looking at, Up/Down recall previous commands, and errors come back as ordinary console text, not failures.
- **Results that read well**: every result is a real HTML table in an embedded browser pane (captions, header cells, one heading per result, full screen reader table navigation), preceded by a one-sentence spoken summary, with numbers formatted to course conventions.
- **Syntax you can take with you**: every dialog shows the R code it generated, in a syntax editor you can edit and rerun. The code shown is byte-identical to the code that ran, because the R engine generates it and the interface never rewrites it.
- **Keyboard first**: the panes jump with Ctrl+1 through Ctrl+5 in tab order (grid, variables, console, results, syntax) and those jumps work from every pane, results included. Every dialog runs on Enter, closes on Escape, and tells you why when it refuses. A shortcut reference lives under F1, and Shift+F1 speaks a short tip for wherever you are.

<p align="center">
  <img src="docs/images/screenshot_console.png" alt="the console pane: labeled console output showing mean(df$extra) returning 1.54, a df hint naming the active dataset, and the console input line" width="760">
</p>

Under the hood it is a native wxWidgets interface (via the wxDragon Rust binding, statically linked into a single ~10 MB executable with no runtime dependencies beyond R itself) talking to a persistent R process over a line-delimited JSON protocol, with speech going through a live region rather than stealing focus. The analysis layer is verified against canonical textbook datasets: the sleep-data t-test, ANOVA, and regression values you find in R's own documentation, checked end to end by an automated golden-file suite, engine protocol tests, and my own NVDA sessions.

## Architecture

```mermaid
flowchart TD
    subgraph UI [stataccess wxShell - Rust & wxDragon]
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

stataccess couples a native wxWidgets frontend with a background worker thread executing R commands, streaming structured HTML tables and live speech feedback into the UI without ever blocking on R.

## Status and roadmap

v0.1.1 is released: the full analysis, data-management, multi-dataset, and console feature set, kept honest by an automated test suite and daily NVDA use in my own coursework. Windows first (macOS and Linux are scoped, not yet validated). What is queued next: accessible graphs — rendering plots as navigable structures the way the rest of the app renders tables, so a blind student can explore a chart instead of being handed an image — a proper user manual, verbosity options for console announcements, and saving back to Excel and SPSS formats. Design docs live in `docs/` (the [PRD](docs/PRD.md) and [technical spec](docs/TECHNICAL_SPEC.md)); the research behind them is in `docs/research/`.

## Getting started

Windows builds land on the [releases page](https://github.com/Aarushb/stataccess/releases) as a single executable; you need [R](https://cran.r-project.org/) 4.6+ with the `jsonlite` package installed. Building from source needs Rust (MSVC toolchain), CMake and Ninja, and the same R setup; the app finds R through the `STA_RSCRIPT` environment variable, the registry, or your PATH.

```bash
cargo build --release
```

## Contributing & Feedback

If stataccess has been useful in your coursework, research, or workflow, consider starring the repository on GitHub so other students, educators, and screen-reader users can find it. If you're in a position to support ongoing development, [GitHub Sponsors](https://github.com/sponsors/Aarushb) helps fund the time and screen-reader/assistive-tech testing needed to keep this tool maintained and free. Bug reports, feature requests, and pull requests are always welcome in [GitHub Issues](https://github.com/Aarushb/stataccess/issues) — if you use a screen reader and something fights you, that is a bug worth filing even if it seems minor.

[![Sponsor on GitHub Sponsors](https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-5540d6?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/Aarushb)

## License

[MIT](LICENSE)
