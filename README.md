# stataccess

Accessible statistical analysis software, built so blind and sighted students can work through the same stats course in the same program. Early development builds exist: a native wxWidgets GUI over an R engine, with accessibility and syntax learning as core features rather than afterthoughts.

## Why?

I'm a visually impaired computing science student. In my first stats course we were supposed to use R Commander, and its interface didn't work with a screen reader. So I fell back to raw R in the terminal, which works but is a different kind of exhausting: command-line output has no automatic reading, you end up reviewing objects one by one to figure out what you're even looking at, and tools like `BrailleR` that linearize output get overwhelming fast once a table has any actual structure to it.

Point-and-click statistics software solves the structure problem with dialogs, tables, and spatial layout, but every package in that category I've tried (R Commander, SPSS, PSPP) has serious screen reader gaps. So the plan is to build the thing I wish I had back then: a modern statistics application that treats accessibility as the core requirement instead of an afterthought, and bridges the two worlds instead of forcing a choice between them.

## What it will do

- A full GUI covering standard undergraduate and graduate workflows: data management, descriptive statistics, t-tests, ANOVA, regression, cross-tabs, and charts, with every control built to screen reader standards from the start.
- A syntax mode alongside the GUI, so the same analysis can be run by opening a dialog or by typing a command, and the GUI can show you the exact code it runs. If you want to learn to code while you learn statistics, the app teaches both instead of hiding one behind the other.
- First-class assistive tech support: properly labeled native widgets, logical focus order, real keyboard shortcuts with a cheat sheet, and spoken announcements only for things native controls can't announce on their own.

The design docs live in `docs/`, starting with the [product requirements document](docs/PRD.md) and the [technical specification](docs/TECHNICAL_SPEC.md). The research behind them (existing tools, GUI frameworks, stats engines, screen reader integration) is in `docs/research/`.

## Current state (v0.1 development)

Implemented so far:

- Open CSV data files into an editable grid with row/column header announcements under NVDA and JAWS.
- Analyses: independent-samples t-test, one-way ANOVA (with Levene and Shapiro-Wilk checks), Pearson and Spearman correlation, linear regression (multiple predictors), chi-square test of independence with Cramer's V.
- Data management: sort, filter, and compute-variable, each generating the exact R code it runs.
- Results as accessible HTML tables in an embedded web view, with a spoken summary of every result and the generated R code attached.
- Syntax pane with the generated code for every result; the code shown is byte-identical to the code that runs.

The engine is a persistent R process speaking JSON to the GUI, verified against canonical textbook datasets (the sleep-data t-test, ANOVA, and regression values) in automated golden-file tests. Windows first; macOS and Linux follow the Windows release. Setup requires R (4.6+) and the WebView2 runtime (present on current Windows); the app detects both.

## License

[MIT](LICENSE)
