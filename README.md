# stataccess

Accessible statistical analysis software, built so blind and sighted students can work through the same stats course in the same program. This is early: the design docs are being drafted now, and nothing is implemented yet.

## Why?

I'm a visually impaired computing science student. In my first stats course we were supposed to use R Commander, and its interface didn't work with a screen reader. So I fell back to raw R in the terminal, which works but is a different kind of exhausting: command-line output has no automatic reading, you end up reviewing objects one by one to figure out what you're even looking at, and tools like `BrailleR` that linearize output get overwhelming fast once a table has any actual structure to it.

Point-and-click statistics software solves the structure problem with dialogs, tables, and spatial layout, but every package in that category I've tried (R Commander, SPSS, PSPP) has serious screen reader gaps. So the plan is to build the thing I wish I had back then: a modern statistics application that treats accessibility as the core requirement instead of an afterthought, and bridges the two worlds instead of forcing a choice between them.

## What it will do

- A full GUI covering standard undergraduate and graduate workflows: data management, descriptive statistics, t-tests, ANOVA, regression, cross-tabs, and charts, with every control built to screen reader standards from the start.
- A syntax mode alongside the GUI, so the same analysis can be run by opening a dialog or by typing a command, and the GUI can show you the exact code it runs. If you want to learn to code while you learn statistics, the app teaches both instead of hiding one behind the other.
- First-class assistive tech support: properly labeled native widgets, logical focus order, real keyboard shortcuts with a cheat sheet, and spoken announcements only for things native controls can't announce on their own.

The design docs live in `docs/`, starting with the [product requirements document](docs/PRD.md) and the [technical specification](docs/TECHNICAL_SPEC.md), both currently in draft pending review. The research behind them (existing tools, GUI frameworks, stats engines, screen reader integration) is in `docs/research/`.

## Status

Pre-implementation. Research and the product spec are in progress; check back soon.

## License

[MIT](LICENSE)
