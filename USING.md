# Using RTiculate

A walkthrough for keyboard and screen reader users. Everything here is
also reachable from the menus, and every dialog runs with Enter and
closes with Escape. The screen reader guide assumes NVDA or JAWS on
Windows; RTiculate speaks through native widget accessibility plus a
live region, so keep your screen reader running before you start.

## The five panes

The window has five panes. Jump between them with Ctrl+1 through
Ctrl+5; the jumps work from anywhere, including inside the results
pane.

- **Ctrl+1** Data grid: your dataset, editable, cells announce their
  row and column headers.
- **Ctrl+2** Variables view: every column with its type and missing
  count.
- **Ctrl+3** Console: type any R code, press Enter, the result is
  announced.
- **Ctrl+4** Results: analyses as HTML tables with headings.
- **Ctrl+5** Syntax editor: the generated R code for the last result,
  editable and rerunnable.

Tab moves between controls inside a pane. Escape leaves a pane and
returns to the grid. F1 lists every shortcut; Shift+F1 speaks a short
tip for the pane you are in.

## Opening and saving data

Ctrl+O opens CSV, TSV, Excel (`.xlsx`/`.xls`), or SPSS (`.sav`) files.
You can open several datasets in one session and switch between them
with Ctrl+Shift+1 and Ctrl+Shift+2, or through Data > Switch active
dataset. Every announcement names the dataset and its current row and
column counts.

**Your files are safe:** opening a file gives the app a working copy.
Everything you do — sorting, filtering, computing, recoding — changes
only that copy. The first load tells you so. When you want the changes
in your file, press **Ctrl+S** (File > Save); the working copy is
written back to the file it came from. File > Export dataset as...
(Ctrl+E) writes the active dataset to a new CSV, Excel, or SPSS file
without touching the original.

## Running analyses

Everything lives in the Statistics menu: descriptives (optionally by
group), frequencies, independent-samples t-test, correlation
(Pearson or Spearman), chi-square with Cramér's V, one-way ANOVA with
Levene and Shapiro-Wilk checks, and linear regression with multiple
predictors.

Each dialog has variable pickers and runs with Enter. When a dialog
cannot run, it says why — an empty picker, a missing column type — and
stays open so you can fix it. The result arrives three ways: a
one-sentence summary spoken aloud, a real table in the results pane
(captions, header cells, one heading per result — press H in the
results pane to jump between results), and the exact R code in the
syntax editor.

## Data management

Data menu: sort cases, filter cases (an R condition such as
`group == 1`), compute variable (an R expression, for example
`abs(extra)`), and recode into values (one `old = new` mapping per
line; quoted text values say so in the summary, because recoding a
numeric column to text changes how later code reads it). Each one
generates the exact R code it runs.

## The console

Ctrl+3 lands you in the console input. Type R code and press Enter:
the answer is announced when it lands, the full output stays in the
read-only console output above, and `df` always refers to the active
dataset named just above the input. Up and Down arrows recall previous
commands. Errors come back as ordinary console text.

Three console tools live in the View menu: **Ctrl+F** finds text in
the output (case-insensitive, forward from the last position,
wrapping), **Ctrl+G** jumps to a line number, and **Ctrl+L** cycles
how much of each result is spoken — full output, first line only, or
off. The status bar always carries the latest result either way.

## Graphs

Statistics > Plots has histogram, boxplot, and bar plot. Pick a
column and press Plot: the result lands as a table first — bins and
counts for a histogram, the five-number summary for a boxplot,
category counts for a bar plot — then the figure itself, embedded in
the results pane with the spoken summary as its description. The PNG
is saved next to your working copy, and the syntax pane shows the
`hist()`, `boxplot()`, or `barplot()` call that made it, ready to
rerun or restyle. Scatter plots are planned; they need a different
rendering approach.

## Getting help

- **F1** every keyboard shortcut.
- **Shift+F1** a short tip for the current pane.
- **Ctrl+L** cycles how much of console results is spoken.

Found something that fights your screen reader? Please file it — see
the Contributing section in the README.
