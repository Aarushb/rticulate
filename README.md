# stataccess

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust: 2021 Edition](https://img.shields.io/badge/Rust-2021-orange.svg?logo=rust&logoColor=white)](Cargo.toml)
[![UI: wxWidgets & wxDragon](https://img.shields.io/badge/UI-wxWidgets%20%2F%20wxDragon-brightgreen.svg)](crates/app/Cargo.toml)
[![Backend: R 4.6+](https://img.shields.io/badge/Engine-R%204.6%2B-blue.svg?logo=r&logoColor=white)](crates/engine)
[![Accessibility: UIA & Live Region](https://img.shields.io/badge/A11y-UIA%20%26%20Live%20Region-purple.svg)](crates/app/src/main.rs)

<p align="center">
  <img src="docs/images/screenshot_main.png" alt="stataccess desktop main window showing accessible data grid, results pane with HTML tables, and R syntax editor" width="760">
</p>

Accessible statistical analysis software for blind and sighted students, built so we can work through the same stats course in the same program.

## Why?

I'm a visually impaired computing science student. In my first stats course the prescribed tool was R Commander, and its interface doesn't work with a screen reader at all. So I fell back to raw R in the terminal, which works, but has a ceiling: command-line output has no automatic reading, I end up reviewing objects one by one to figure out what I'm even looking at, and `BrailleR`'s linearized output gets overwhelming the moment a table has any real structure. Reading a 6x4 ANOVA table as one uninterrupted speech stream is not reading it.

Point-and-click statistics software solves the structure problem with dialogs, tables, and spatial layout, but every package in that category I've tried (R Commander, SPSS, PSPP) has serious screen reader gaps, each failing in its own instructive way. So I'm building the thing I wish I had back then: a desktop statistics application where accessibility is the core requirement, not an afterthought, and where the GUI and the command line are two doors into the same room instead of a choice between them.

## What it does today (v0.1 development)

- **Open data** from CSV, TSV, Excel (`.xlsx`/`.xls`), or SPSS (`.sav`) into an editable grid whose cells announce row and column headers under NVDA and JAWS.
- **Analyses**: descriptives (optionally by group), frequencies, independent-samples t-test, correlation (Pearson/Spearman), chi-square with Cramér's V, one-way ANOVA with Levene and Shapiro-Wilk checks, and linear regression with multiple predictors.
- **Data management**: sort, filter, compute variable, and recode, each generating the exact R code it runs.
- **Results that read well**: every result is a real HTML table in an embedded browser pane (captions, header cells, full screen reader table navigation), preceded by a one-sentence spoken summary, with numbers formatted to course conventions.
- **Syntax you can take with you**: every dialog shows the R code it generated, in a syntax editor you can edit and rerun. The code shown is byte-identical to the code that ran, because the R engine generates it and the interface never rewrites it.
- **Keyboard first**: mnemonics everywhere, direct pane jumps (Ctrl+1 through Ctrl+4), a shortcut reference under F1, Enter to run and Escape to close in every dialog.

Under the hood it is a native wxWidgets interface (via the wxDragon Rust binding, statically linked into a single ~10 MB executable with no runtime dependencies beyond R itself) talking to a persistent R process, with speech going through a live region rather than stealing focus. The analysis layer is verified against canonical textbook datasets in automated tests: the sleep-data t-test, ANOVA, and regression values you find in R's own documentation.

## Architecture

```mermaid
flowchart TD
    subgraph UI [stataccess wxShell - Rust & wxDragon]
        DataGrid[Accessible Data Grid<br/>wx.ListCtrl & UIA Cells]
        Menus[Statistical Menus & Dialogs<br/>Descriptives, t-test, ANOVA]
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
    Pump --> WorkerHost
    WorkerHost <--> REngine
    WorkerHost -->|Formatted HTML Tables| ResultsPane
    WorkerHost -->|Exact R Syntax| SyntaxEditor
    WorkerHost -->|Spoken Output Summaries| LiveRegion
```

stataccess couples a high-speed native wxWidgets frontend with a background worker thread executing R commands, streaming structured HTML tables and live speech feedback into the UI without GUI freezing.

## Status

v0.1 is feature-complete and in validation. What's deliberately not in yet, queued for the next phase: an interactive R console pane, multiple datasets per session, and user-feedback-driven iterations after first release. Design docs live in `docs/` (the [PRD](docs/PRD.md) and [technical spec](docs/TECHNICAL_SPEC.md)); the research behind them is in `docs/research/`.

## Building

Windows first (macOS and Linux are scoped, not yet validated). You need Rust (MSVC toolchain), CMake and Ninja, and R 4.6+ with the `jsonlite` package; the app finds R through the `STA_RSCRIPT` environment variable, the registry, or your PATH.

```bash
cargo build --release
```

## Feedback & Contributing

Issues, feedback, and contributions are warmly welcome. If you are a screen reader user, student, or educator working through statistics coursework and encounter rough edges, please file an issue with the dataset format or analysis type.

If stataccess makes working with data and statistics more accessible for you or your students, consider leaving a star on GitHub. It helps more students, educators, and blind researchers discover the project.

## License

[MIT](LICENSE)
