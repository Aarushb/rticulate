# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""M0 bake-off prototype: PySide6.

The full M0 checklist in one window: an editable 100,000-row grid with
headers, a QWebEngineView results pane with marked-up HTML tables, a plain
text editor pane, one labeled dialog, menu mnemonics, and an F1 shortcut
reference. The UIA probe harness drives this window from outside.

Measurements the app itself logs to stdout (the harness captures them):
  fill_ms     time to populate the 100k x 8 model
"""

from __future__ import annotations

import sys
import time

from PySide6.QtCore import Qt, QAbstractTableModel, QModelIndex
from PySide6.QtGui import QAction, QKeySequence
from PySide6.QtWidgets import (
    QApplication,
    QCheckBox,
    QComboBox,
    QDialog,
    QDialogButtonBox,
    QFormLayout,
    QHBoxLayout,
    QLabel,
    QListWidget,
    QMainWindow,
    QPushButton,
    QPlainTextEdit,
    QSpinBox,
    QSplitter,
    QTableView,
    QVBoxLayout,
    QWidget,
)

try:
    from PySide6.QtWebEngineWidgets import QWebEngineView

    WEBVIEW_AVAILABLE = True
except ImportError:  # pragma: no cover
    WEBVIEW_AVAILABLE = False

ROWS = 100_000
COLS = 8
COL_HEADERS = ["id", "group", "score", "age", "trial", "site", "dose", "response"]


class BigTableModel(QAbstractTableModel):
    """100k x 8 of deterministic fake data; editable, with header text."""

    def __init__(self, parent=None):
        super().__init__(parent)
        t0 = time.perf_counter()
        self._data = [
            [f"{r}", f"g{r % 3}", f"{(r * 7 % 1000) / 10:.1f}", f"{18 + r % 50}",
             f"t{r % 4}", f"s{r % 5}", f"{(r % 6) * 5}mg", f"{(r * 13 % 997) / 10:.1f}"]
            for r in range(ROWS)
        ]
        self.fill_ms = round((time.perf_counter() - t0) * 1000, 1)

    def rowCount(self, parent=QModelIndex()):
        return 0 if parent.isValid() else len(self._data)

    def columnCount(self, parent=QModelIndex()):
        return 0 if parent.isValid() else COLS

    def data(self, index, role=Qt.DisplayRole):
        if not index.isValid():
            return None
        if role in (Qt.DisplayRole, Qt.EditRole):
            return self._data[index.row()][index.column()]
        return None

    def setData(self, index, value, role=Qt.EditRole):
        if role == Qt.EditRole and value:
            self._data[index.row()][index.column()] = str(value)
            self.dataChanged.emit(index, index)
            return True
        return False

    def flags(self, index):
        return Qt.ItemIsEnabled | Qt.ItemIsSelectable | Qt.ItemIsEditable

    def headerData(self, section, orientation, role=Qt.DisplayRole):
        if role == Qt.DisplayRole:
            if orientation == Qt.Horizontal:
                return COL_HEADERS[section]
            return str(section + 1)
        return None


RESULTS_SHELL = """<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<title>Results</title>
<style>
 body { font-family: sans-serif; margin: 1em; }
 table { border-collapse: collapse; margin: 1em 0; }
 caption { font-weight: bold; text-align: left; padding: 0.3em 0; }
 th, td { border: 1px solid #888; padding: 0.25em 0.6em; text-align: right; }
 th { background: #eee; }
 h1 { font-size: 1.3em; }
 h2:focus { outline: 2px solid #06c; }
</style></head>
<body>
<h1 id="results-top" tabindex="-1">Results</h1>
<div id="results"></div>
</body></html>
"""

T_TEST_RESULT_JS = """
var d = document.getElementById('results');
d.insertAdjacentHTML('beforeend',
 '<h2 id="r1" tabindex="-1">Independent samples t-test<\\/h2>' +
 '<p>t(57.8) = 2.31, p = .025; Cohen\\'s d = 0.60, 95% CI [0.10, 0.87]. The treated group scored higher.<\\/p>' +
 '<table><caption>Group statistics<\\/caption>' +
 '<tr><th scope="col">Group<\\/th><th scope="col">N<\\/th><th scope="col">Mean<\\/th><th scope="col">SD<\\/th><\\/tr>' +
 '<tr><th scope="row">control<\\/th><td>30<\\/td><td>71.2<\\/td><td>4.1<\\/td><\\/tr>' +
 '<tr><th scope="row">treated<\\/th><td>30<\\/td><td>76.9<\\/td><td>4.4<\\/td><\\/tr><\\/table>' +
 '<table><caption>Independent samples t-test<\\/caption>' +
 '<tr><th scope="col">Term<\\/th><th scope="col">t<\\/th><th scope="col">df<\\/th><th scope="col">p<\\/th><th scope="col">Cohen\\'s d<\\/th><\\/tr>' +
 '<tr><th scope="row">score by group<\\/th><td>2.313<\\/td><td>57.8<\\/td><td>.025<\\/td><td>0.599<\\/td><\\/tr><\\/table>');
"""


class VariableDialog(QDialog):
    """The DialogBuilder-pattern dialog: every control labeled, reading
    order construction, standard dismissal row."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setWindowTitle("Independent Samples T-Test")
        form = QFormLayout(self)

        self.available = QListWidget(self)
        self.available.setObjectName("availableVars")
        for name in ["id", "group", "score", "age", "trial", "site", "dose", "response"]:
            self.available.addItem(name)
        available_label = QLabel("&Available variables", self)
        available_label.setBuddy(self.available)
        form.addRow(available_label, self.available)

        buttons = QHBoxLayout()
        self.to_test = QPushButton("&Move to test variables", self)
        self.to_test.setAccessibleDescription("Moves the selected variable into the test variables list")
        self.from_test = QPushButton("Move &back", self)
        buttons.addWidget(self.to_test)
        buttons.addWidget(self.from_test)
        form.addRow(buttons)

        self.test_vars = QListWidget(self)
        self.test_vars.setObjectName("testVars")
        test_label = QLabel("&Test variables", self)
        test_label.setBuddy(self.test_vars)
        form.addRow(test_label, self.test_vars)

        self.grouping = QComboBox(self)
        self.grouping.addItems(["group", "site", "trial"])
        group_label = QLabel("&Grouping variable", self)
        group_label.setBuddy(self.grouping)
        form.addRow(group_label, self.grouping)

        self.paired = QCheckBox("&Paired samples", self)
        form.addRow(self.paired)

        self.ci = QSpinBox(self)
        self.ci.setRange(80, 99)
        self.ci.setValue(95)
        self.ci.setSuffix("%")
        ci_label = QLabel("&Confidence level", self)
        ci_label.setBuddy(self.ci)
        form.addRow(ci_label, self.ci)

        box = QDialogButtonBox(QDialogButtonBox.Ok | QDialogButtonBox.Cancel, self)
        box.accepted.connect(self.accept)
        box.rejected.connect(self.reject)
        form.addRow(box)


class ShortcutsDialog(QDialog):
    def __init__(self, parent=None):
        super().__init__(parent)
        self.setWindowTitle("Keyboard shortcuts")
        lay = QVBoxLayout(self)
        for text in [
            "Ctrl+O  Open data",
            "Ctrl+R  Jump to newest result",
            "Ctrl+Shift+A  Append result",
            "F1  This reference",
        ]:
            lay.addWidget(QLabel(text, self))
        close = QPushButton("Close", self)
        close.clicked.connect(self.close)
        lay.addWidget(close)


class MainWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("stataccess M0 prototype (PySide6)")

        self.model = BigTableModel()
        print(f"MEASURE fill_ms={self.model.fill_ms}", flush=True)

        splitter = QSplitter(Qt.Vertical, self)
        self.setCentralWidget(splitter)

        # 1. The editable grid.
        self.table = QTableView(splitter)
        self.table.setModel(self.model)
        self.table.setObjectName("dataGrid")
        splitter.addWidget(self.table)

        # 2. The results pane (embedded web view).
        self.results = None
        if WEBVIEW_AVAILABLE:
            self.results = QWebEngineView(splitter)
            self.results.setObjectName("resultsPane")
            self.results.page().setHtml(RESULTS_SHELL)
            self.results.page().loadFinished.connect(
                lambda ok: print("MEASURE webview_loaded=1", flush=True)
            )
            splitter.addWidget(self.results)

        # 3. A plain code editor pane (the known-good fallback editor).
        self.editor = QPlainTextEdit(splitter)
        self.editor.setObjectName("syntaxEditor")
        self.editor.setPlainText(
            "# Generated code for the current result\n"
            "stats::t.test(formula = score ~ group, data = df, paired = FALSE,\n"
            "              alternative = \"two.sided\", var.equal = TRUE)\n"
        )
        splitter.addWidget(self.editor)
        splitter.setSizes([500, 300, 120])

        self.shortcuts_dlg = ShortcutsDialog(self)
        self._build_menus()
        self.statusBar().showMessage("Ready.")

    def _build_menus(self):
        menu = self.menuBar()
        m_file = menu.addMenu("&File")
        act_open = QAction("&Open data...", self)
        act_open.setShortcut(QKeySequence("Ctrl+O"))
        m_file.addAction(act_open)
        quit_ = QAction("E&xit", self)
        quit_.triggered.connect(self.close)
        m_file.addAction(quit_)

        m_stats = menu.addMenu("&Statistics")
        act_ttest = QAction("&Independent samples t-test...", self)
        act_ttest.setShortcut(QKeySequence("Ctrl+T"))
        act_ttest.triggered.connect(self.open_dialog)
        m_stats.addAction(act_ttest)
        act_append = QAction("Append &result to output", self)
        act_append.setShortcut(QKeySequence("Ctrl+Shift+A"))
        act_append.triggered.connect(self.append_result)
        m_stats.addAction(act_append)

        m_help = menu.addMenu("&Help")
        act_keys = QAction("&Keyboard shortcuts", self)
        act_keys.setShortcut(QKeySequence("F1"))
        act_keys.triggered.connect(self.shortcuts_dlg.show)
        m_help.addAction(act_keys)

        act_jump = QAction("Jump to &results", self)
        act_jump.setShortcut(QKeySequence("Ctrl+R"))
        act_jump.triggered.connect(self.jump_to_results)
        self.addAction(act_jump)

    def open_dialog(self):
        dlg = VariableDialog(self)
        dlg.exec()

    def append_result(self):
        if self.results is None:
            self.statusBar().showMessage("Web view unavailable; results pane disabled.")
            return
        self.results.page().runJavaScript(T_TEST_RESULT_JS)
        self.statusBar().showMessage("Result appended.")

    def jump_to_results(self):
        if self.results is not None:
            self.results.setFocus()
            self.results.page().runJavaScript(
                "document.getElementById('results-top').focus();"
            )


def main():
    app = QApplication(sys.argv)
    win = MainWindow()
    win.resize(1200, 800)
    win.show()
    print("MEASURE app_ready=1", flush=True)
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
