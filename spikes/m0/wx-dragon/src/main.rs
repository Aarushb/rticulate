// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! M0 bake-off prototype: wxDragon (wxWidgets 3.3.3, statically linked).
//!
//! Same checklist as the PySide6 twin: an editable 100,000-row wxGrid with
//! row/column headers, a wxWebView (Edge/WebView2) results pane with
//! marked-up HTML tables, a StyledTextCtrl editor pane, one labeled dialog,
//! menu mnemonics, and a Ctrl+R jump via the char hook.
//!
//! Env: M0_QUICK=1 fills 1,000 rows instead of 100,000 (fast iteration);
//! the measured run uses the full grid so the default string-table cost
//! is visible.

use std::cell::Cell;
use std::io::Write as _;
use std::rc::Rc;

use wxdragon::event::WebViewEvents;
use wxdragon::prelude::*;
use wxdragon::widgets::{WebView, WebViewBackend};

const ROWS: i32 = 100_000;
const COLS: i32 = 8;
const COL_HEADERS: [&str; 8] = ["id", "group", "score", "age", "trial", "site", "dose", "response"];

const ID_TTEST: i32 = 2001;
const ID_APPEND: i32 = 2002;
const ID_SHORTCUTS: i32 = 2003;

fn measure(msg: &str) {
    let out = std::io::stdout();
    let mut lock = out.lock();
    let _ = writeln!(lock, "MEASURE {msg}");
    let _ = lock.flush();
}

fn cell_values(r: i32) -> [String; 8] {
    [
        r.to_string(),
        format!("g{}", r % 3),
        format!("{:.1}", (r * 7 % 1000) as f64 / 10.0),
        format!("{}", 18 + r % 50),
        format!("t{}", r % 4),
        format!("s{}", r % 5),
        format!("{}mg", (r % 6) * 5),
        format!("{:.1}", (r * 13 % 997) as f64 / 10.0),
    ]
}

fn results_shell() -> String {
    String::from(
        r#"<!doctype html>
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
</body></html>"#,
    )
}

const T_TEST_APPEND: &str = r#"
var d = document.getElementById('results');
d.insertAdjacentHTML('beforeend',
 '<h2 id="r1" tabindex="-1">Independent samples t-test<\/h2>' +
 '<p>t(57.8) = 2.31, p = .025; Cohen\'s d = 0.60, 95% CI [0.10, 0.87]. The treated group scored higher.<\/p>' +
 '<table><caption>Group statistics<\/caption>' +
 '<tr><th scope="col">Group<\/th><th scope="col">N<\/th><th scope="col">Mean<\/th><th scope="col">SD<\/th><\/tr>' +
 '<tr><th scope="row">control<\/th><td>30<\/td><td>71.2<\/td><td>4.1<\/td><\/tr>' +
 '<tr><th scope="row">treated<\/th><td>30<\/td><td>76.9<\/td><td>4.4<\/td><\/tr><\/table>' +
 '<table><caption>Independent samples t-test<\/caption>' +
 '<tr><th scope="col">Term<\/th><th scope="col">t<\/th><th scope="col">df<\/th><th scope="col">p<\/th><th scope="col">Cohen\'s d<\/th><\/tr>' +
 '<tr><th scope="row">score by group<\/th><td>2.313<\/td><td>57.8<\/td><td>.025<\/td><td>0.599<\/td><\/tr><\/table>');
"#;

fn main() {
    SystemOptions::set_option_by_int("msw.no-manifest-check", 1);
    let _ = wxdragon::main(|_| {
        let frame = Frame::builder()
            .with_title("stataccess M0 prototype (wxDragon)")
            .with_size(Size::new(1200, 800))
            .build();
        frame.create_status_bar(1, 0, -1, "statusbar");

        let panel = Panel::builder(&frame).build();
        let sizer = BoxSizer::builder(Orientation::Vertical).build();

        // --- 1. The editable grid ------------------------------------------------
        let grid = Grid::builder(&panel).build();
        let quick = std::env::var("M0_QUICK").is_ok();
        let rows = if quick { 1_000 } else { ROWS };

        let start = std::time::Instant::now();
        grid.create_grid(rows, COLS, GridSelectionMode::Cells);
        for (i, c) in COL_HEADERS.iter().enumerate() {
            grid.set_col_label_value(i as i32, c);
        }
        grid.set_corner_label_value("#");
        for r in 0..rows {
            for (c, v) in cell_values(r).iter().enumerate() {
                grid.set_cell_value(r, c as i32, v);
            }
            grid.set_row_label_value(r, &(r + 1).to_string());
        }
        measure(&format!("fill_ms={}", start.elapsed().as_millis()));

        // --- 2. The results pane (Edge/WebView2, never the IE fallback) ----------
        let webview = if WebView::is_backend_available(WebViewBackend::Edge) {
            measure("webview_backend=Edge");
            let wv = WebView::builder(&panel).with_backend(WebViewBackend::Edge).build();
            wv.enable_browser_accelerator_keys(false);
            wv.set_page(&results_shell(), "");
            let flag = Rc::new(Cell::new(false));
            let wv2 = wv;
            let flag2 = flag.clone();
            wv2.on_loaded(move |_| {
                if !flag2.get() {
                    flag2.set(true);
                    wv2.run_script(T_TEST_APPEND);
                }
            });
            Some(wv)
        } else {
            measure("webview_backend=unavailable");
            None
        };

        // --- 3. The syntax editor pane -------------------------------------------
        let editor = StyledTextCtrl::builder(&panel).build();
        editor.set_text(
            "# Generated code for the current result\n\
             stats::t.test(formula = score ~ group, data = df, paired = FALSE,\n\
             \x20             alternative = \"two.sided\", var.equal = TRUE)\n",
        );

        // --- Layout ---------------------------------------------------------------
        sizer.add(&grid, 3, SizerFlag::Expand | SizerFlag::All, 4);
        if let Some(ref wv) = webview {
            sizer.add(wv, 2, SizerFlag::Expand | SizerFlag::All, 4);
        }
        sizer.add(&editor, 0, SizerFlag::Expand | SizerFlag::All, 4);
        panel.set_sizer(sizer, true);

        // --- Menus ------------------------------------------------------------------
        let stats_menu = Menu::builder()
            .append_item(ID_TTEST, "&Independent samples t-test...\tCtrl+T", "Open the t-test dialog")
            .append_item(ID_APPEND, "Append &result to output\tCtrl+Shift+A", "Append a sample result to the output pane")
            .build();
        let help_menu = Menu::builder()
            .append_item(ID_SHORTCUTS, "&Keyboard shortcuts\tF1", "Show the keyboard shortcut reference")
            .build();
        let menu_bar = MenuBar::builder()
            .append(stats_menu, "&Statistics")
            .append(help_menu, "&Help")
            .build();
        frame.set_menu_bar(menu_bar);

        // --- The labeled dialog -------------------------------------------------------
        frame.on_menu(move |event| match event.get_id() {
            ID_TTEST => {
                let dialog = Dialog::builder(&frame, "Independent Samples T-Test")
                    .with_size(520, 420)
                    .build();
                let dlg_sizer = BoxSizer::builder(Orientation::Vertical).build();

                let avail_label =
                    StaticText::builder(&dialog).with_label("Available variables:").build();
                let available = ListBox::builder(&dialog).build();
                for name in COL_HEADERS {
                    available.append(name);
                }
                available.set_accessibility_label("Available variables");

                let move_btn = Button::builder(&dialog).with_label("Move to test variables").build();
                let back_btn = Button::builder(&dialog).with_label("Move back").build();

                let test_label = StaticText::builder(&dialog).with_label("Test variables:").build();
                let test_vars = ListBox::builder(&dialog).build();
                test_vars.set_accessibility_label("Test variables");

                let group_label =
                    StaticText::builder(&dialog).with_label("Grouping variable:").build();
                let grouping = ComboBox::builder(&dialog).build();
                for name in ["group", "site", "trial"] {
                    grouping.append(name);
                }
                grouping.set_selection(0);

                let paired = CheckBox::builder(&dialog).with_label("Paired samples").build();

                let ci_label =
                    StaticText::builder(&dialog).with_label("Confidence level (%):").build();
                let ci = SpinCtrl::builder(&dialog).with_range(80, 99).build();
                ci.set_value(95);

                dlg_sizer.add(&avail_label, 0, SizerFlag::All, 4);
                dlg_sizer.add(&available, 2, SizerFlag::Expand | SizerFlag::All, 4);
                dlg_sizer.add(&move_btn, 0, SizerFlag::All, 4);
                dlg_sizer.add(&back_btn, 0, SizerFlag::All, 4);
                dlg_sizer.add(&test_label, 0, SizerFlag::All, 4);
                dlg_sizer.add(&test_vars, 2, SizerFlag::Expand | SizerFlag::All, 4);
                dlg_sizer.add(&group_label, 0, SizerFlag::All, 4);
                dlg_sizer.add(&grouping, 0, SizerFlag::Expand | SizerFlag::All, 4);
                dlg_sizer.add(&paired, 0, SizerFlag::All, 4);
                dlg_sizer.add(&ci_label, 0, SizerFlag::All, 4);
                dlg_sizer.add(&ci, 0, SizerFlag::Expand | SizerFlag::All, 4);
                dialog.set_sizer(dlg_sizer, true);
                dialog.show_modal();
            }
            ID_APPEND => {
                if let Some(ref wv) = webview {
                    wv.run_script(T_TEST_APPEND);
                }
            }
            ID_SHORTCUTS => {
                let dialog = Dialog::builder(&frame, "Keyboard shortcuts")
                    .with_size(360, 200)
                    .build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                for line in [
                    "Ctrl+T  Independent samples t-test dialog",
                    "Ctrl+Shift+A  Append result to output",
                    "Ctrl+R  Jump to newest result",
                    "F1  This reference",
                ] {
                    s.add(
                        &StaticText::builder(&dialog).with_label(line).build(),
                        0,
                        SizerFlag::All,
                        4,
                    );
                }
                let close = Button::builder(&dialog).with_label("Close").build();
                {
                    let dialog = dialog.clone();
                    close.on_click(move |_| dialog.end_modal(0));
                }
                s.add(&close, 0, SizerFlag::All, 4);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            _ => {}
        });

        // --- Ctrl+R jump via the char hook ------------------------------------------
        frame.on_char(move |event| {
            let WindowEventData::Keyboard(ref key) = event else {
                event.skip(true);
                return;
            };
            const R_KEY: i32 = 82;
            if key.control_down() && key.get_key_code() == Some(R_KEY) {
                if let Some(ref wv) = webview {
                    wv.set_focus();
                    wv.run_script("document.getElementById('results-top').focus();");
                }
            } else {
                event.skip(true);
            }
        });

        frame.show(true);
        frame.centre();
    });
}
