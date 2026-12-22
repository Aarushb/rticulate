// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! RTiculate main window: the wx shell wired to the R worker engine.
//!
//! Four regions per the PRD: the data grid, the statistics menus, the
//! results pane (HTML in an embedded web view), and the syntax editor.
//! Engine calls run on a background thread (worker_host) and land in the
//! UI through a timer pump, so the interface never blocks on R.

mod worker_host;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use engine::protocol::{DatasetInfo, ResultBlock};
use live_region::announce;
use wxdragon::event::WebViewEvents;
use wxdragon::event::window_events::WindowEventData;
use wxdragon::keycode::{WXK_DOWN, WXK_RETURN, WXK_UP};
use wxdragon::prelude::*;
use wxdragon::widgets::list_ctrl::{ListColumnFormat, ListCtrlStyle};
use wxdragon::widgets::{CheckListBox, ListCtrl, WebView, WebViewBackend};

use worker_host::{Cmd, EngineHost, PlotKind, TransformKind, UiEvent};

const ID_OPEN: i32 = 3001;
const ID_SAVE: i32 = 3026;
const ID_EXIT: i32 = 3002;
const ID_TTEST: i32 = 3003;
const ID_SHORTCUTS: i32 = 3004;
const ID_SORT: i32 = 3006;
const ID_FILTER: i32 = 3007;
const ID_COMPUTE: i32 = 3008;
const ID_NEXT_PAGE: i32 = 3009;
const ID_EXPORT: i32 = 3030;
const ID_CONSOLE_FIND: i32 = 3031;
const ID_CONSOLE_LINE: i32 = 3032;
const ID_CONSOLE_VERBOSITY: i32 = 3033;
const ID_PLOT_HIST: i32 = 3027;
const ID_PLOT_BOX: i32 = 3028;
const ID_PLOT_BAR: i32 = 3029;
const ID_VIEW_DATA: i32 = 3014;
const ID_VIEW_VARS: i32 = 3015;
const ID_VIEW_RESULTS: i32 = 3016;
const ID_VIEW_SYNTAX: i32 = 3017;
const ID_VIEW_CONSOLE: i32 = 3025;
const ID_CORRELATION: i32 = 3010;
const ID_CHISQ: i32 = 3011;
const ID_ANOVA: i32 = 3012;
const ID_REGRESSION: i32 = 3013;
const ID_DESCRIPTIVES: i32 = 3018;
const ID_FREQUENCIES: i32 = 3019;
const ID_RECODE: i32 = 3020;
const ID_DS_PREV: i32 = 3022;
const ID_DS_NEXT: i32 = 3023;
const ID_CONTEXT_HELP: i32 = 3024;
const ID_SWITCH_DATASET: i32 = 3021;
const ID_JUMP_RESULTS: i32 = 3005;
/// Private id for dialog OK buttons; nothing standard, so wx's
/// affirmative-id auto-close never fires for it (see ok_cancel_buttons).
const ID_DIALOG_OK: i32 = 4044;

/// How much of each console result is spoken when it lands. Cycled
/// from the View menu; session-only, resets on restart.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Verbosity {
    Off,
    Line,
    Output,
}

impl Verbosity {
    fn next(&self) -> Self {
        match self {
            Verbosity::Off => Verbosity::Line,
            Verbosity::Line => Verbosity::Output,
            Verbosity::Output => Verbosity::Off,
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Verbosity::Off => "off",
            Verbosity::Line => "first line only",
            Verbosity::Output => "full output, up to 200 characters",
        }
    }
}

/// Character offset of the first case-insensitive match of `needle` at
/// or after byte offset `start`, wrapping once; None when absent.
fn find_offset(haystack: &str, needle: &str, start: usize) -> Option<usize> {
    let lowered = haystack.to_lowercase();
    let term = needle.to_lowercase();
    if term.is_empty() {
        return None;
    }
    let mut from = start.min(lowered.len());
    while from > 0 && !lowered.is_char_boundary(from) {
        from -= 1;
    }
    let hit = lowered[from..]
        .find(&term)
        .map(|i| from + i)
        .or_else(|| lowered.find(&term));
    hit
}

/// wx text positions count UTF-16 units, not bytes.
fn wx_position(text: &str, byte_index: usize) -> i64 {
    let mut boundary = byte_index.min(text.len());
    while boundary > 0 && !text.is_char_boundary(boundary) {
        boundary -= 1;
    }
    text[..boundary].encode_utf16().count() as i64
}

struct AppState {
    host: EngineHost,
    dataset: Mutex<Option<DatasetInfo>>,
    datasets: Mutex<Vec<(u64, DatasetInfo)>>,
    active_dataset: Mutex<usize>,
    csv_path: Mutex<Option<PathBuf>>,
    /// Console command history: Enter appends, Up/Down walk it.
    console_history: Mutex<Vec<String>>,
    /// Position inside the history being recalled; None when the user is
    /// typing fresh input.
    console_hist_pos: Mutex<Option<usize>>,
    /// View-name announcement queued on page switches, spoken by the pump
    /// after a short delay so it never speaks over the screen reader's
    /// own focus readout of the switch.
    pending_announce: Mutex<Option<(Instant, String)>>,
    /// Console result verbosity (off / first line / up to 200 chars).
    console_verbosity: Mutex<Verbosity>,
    /// The live region through which non-focus events are spoken (analysis
    /// lifecycle and results, never anything a native control announces).
    announcer: Mutex<Option<StaticText>>,
}


/// Standard dialog button row: OK (or a custom label) wired as the
/// affirmative default so Enter presses it, Cancel wired as the escape
/// button so Escape closes. Returns the two buttons.
///
/// The OK button deliberately carries a private id instead of the wx
/// standard OK id: a button whose id matches the dialog's affirmative id
/// is auto-closed by wxDialogBase::OnButton even when the click handler
/// refuses (this is what made refused recodes and chi-squares close the
/// dialog out from under the user). Enter does not need the affirmative
/// id - set_default drives that - and only the handler ends the modal.
fn ok_cancel_buttons(
    dialog: &Dialog,
    ok_label: &str,
) -> (Button, Button) {
    let ok = Button::builder(dialog)
        .with_id(ID_DIALOG_OK)
        .with_label(ok_label)
        .build();
    ok.set_default();
    let cancel = Button::builder(dialog)
        .with_id(ID_CANCEL)
        .with_label("Cancel")
        .build();
    dialog.set_escape_id(ID_CANCEL);
    (ok, cancel)
}

fn close_button(dialog: &Dialog) -> Button {
    let close = Button::builder(dialog)
        .with_id(ID_CANCEL)
        .with_label("Close")
        .build();
    dialog.set_escape_id(ID_CANCEL);
    dialog.set_affirmative_id(ID_CANCEL);
    close.set_default();
    close
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Minimal standard-alphabet base64 with padding, for embedding plot
/// PNGs into the results HTML as data URIs (WebView2 blocks file://
/// subresources on our blank page). One call site, so no dependency.
fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Parse recode mapping lines ("old = new"), one pair per line; blank lines
/// and lines without a usable split are skipped. The first '=' separates
/// old from new, so a quoted new value may itself contain '='.
fn parse_recode_pairs(text: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(eq) = line.find('=') {
            let from = line[..eq].trim().to_string();
            let new = line[eq + 1..].trim().to_string();
            if !from.is_empty() && !new.is_empty() {
                pairs.push((from, new));
            }
        }
    }
    pairs
}

/// Speak a non-focus message through the app's live region. Usable while
/// dialogs are open: NVDA reports live-region changes wherever focus sits.
fn speak(state: &AppState, msg: &str) {
    if let Ok(slot) = state.announcer.lock() {
        if let Some(a) = slot.as_ref() {
            announce(a.clone(), msg);
        }
    }
}

/// Refuse a dialog run: explain in the dialog's own hint line, speak it,
/// and put focus back on the control that needs fixing. The dialog stays
/// open - only the handler ends the modal, never wx.
fn refuse_dialog<W: wxdragon::window::WxWidget>(
    state: &AppState,
    hint: &StaticText,
    focus: &W,
    msg: &str,
) {
    hint.set_label(msg);
    speak(state, msg);
    focus.set_focus();
}

/// What a jump to the data grid or variables list should say once focus
/// settles: their bare readouts ("grid table", "list") carry no names,
/// which is the gap this fills. The console, results, and syntax panes
/// read their own labels and headings, so they get no delayed line.
fn view_line(state: &AppState, selection: usize) -> String {
    match selection {
        1 => state
            .dataset
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .map(|info| format!("Variables view: {} variables.", info.n_vars))
            .unwrap_or_else(|| String::from("Variables view: no dataset loaded.")),
        _ => state
            .dataset
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .map(|info| {
                let name = info
                    .file_name
                    .clone()
                    .unwrap_or_else(|| String::from("dataset"));
                format!(
                    "Data view: {}, {} rows, {} variables.",
                    name, info.n_rows, info.n_vars
                )
            })
            .unwrap_or_else(|| String::from("Data view: no dataset loaded.")),
    }
}

/// Queue a view-name announcement; the pump speaks it after a short
/// delay so it lands after the screen reader's own focus readout of the
/// switch instead of speaking over it.
fn queue_view_announce(state: &AppState, msg: String) {
    if let Ok(mut slot) = state.pending_announce.lock() {
        *slot = Some((Instant::now(), msg));
    }
}

/// Validate and submit the Recode dialog. A refusal puts the explanation
/// in the dialog's own hint line, speaks it, and returns focus to the
/// mappings editor — no nested message dialog, because its OK cascades
/// into closing this dialog (reproduced and confirmed). Returns true when
/// the request was sent.
fn submit_recode(
    state: &AppState,
    dialog: &Dialog,
    var_name: &str,
    text: &str,
    hint: &StaticText,
    edit: &TextCtrl,
) -> bool {
    if var_name.trim().is_empty() {
        hint.set_label("Choose a variable to recode first.");
        speak(state, "Recode needs a variable: choose a variable to recode first.");
        edit.set_focus();
        return false;
    }
    let pairs = parse_recode_pairs(text);
    if pairs.is_empty() {
        hint.set_label("No value mappings found. One mapping per line, as old = new, for example 1 = \"control\".");
        speak(state, "Recode needs mappings: one mapping per line, as old = new, for example 1 = \"control\".");
        edit.set_focus();
        return false;
    }
    hint.set_label("");
    state.host.send(Cmd::TransformRecode {
        var: var_name.to_string(),
        pairs,
    });
    dialog.end_modal(5100);
    true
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
 h2:focus, p:focus { outline: 2px solid #06c; }
 .summary { font-weight: bold; }
 .note-info { color: #333; }
 .note-warning { color: #8a6d00; }
 .note-error { color: #a00; font-weight: bold; }
 @media (prefers-color-scheme: dark) {
   body { background: #202020; color: #e8e8e8; }
   th { background: #3a3a3a; }
   th, td { border-color: #666; }
   h2:focus, p:focus { outline-color: #6ab0ff; }
 }
</style></head>
<body>
<h1 id="results-top" tabindex="-1">Results</h1>
<div id="results"></div>
<script>
document.addEventListener('keydown', function(e) {
  if (e.key === 'Escape') {
    e.preventDefault();
    if (window.sta) { window.sta.postMessage('escape'); }
  } else if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key >= '1' && e.key <= '5') {
    // WebView2 eats plain Ctrl+number before the app's menu
    // accelerators can see them, so the view jumps are relayed here.
    e.preventDefault();
    if (window.sta) { window.sta.postMessage('view:' + e.key); }
  }
});
</script>
</body></html>"#,
    )
}

/// Render result blocks as accessible HTML: real tables with captions and
/// scoped headers (screen reader table navigation), notes as leveled
/// paragraphs, the spoken summary first.
/// Format a cell value per its column hint: fixed decimals for ".Nf",
/// APA style for "p" (no leading zero, three decimals, "< .001" floor).
fn format_cell(raw: &str, fmt: Option<&str>) -> String {
    let Ok(value) = raw.parse::<f64>() else {
        return raw.to_string();
    };
    match fmt {
        Some(f) if f.starts_with('.') && f.ends_with('f') => {
            if let Ok(prec) = f[1..f.len() - 1].parse::<usize>() {
                format!("{:.*}", prec, value)
            } else {
                raw.to_string()
            }
        }
        Some("p") => {
            if value < 0.001 {
                "< .001".to_string()
            } else {
                format!("{:.3}", value).trim_start_matches('0').to_string()
            }
        }
        _ => raw.to_string(),
    }
}

fn blocks_to_html(
    blocks: &[ResultBlock],
    summary: &str,
    heading: Option<&str>,
) -> String {
    let mut html = String::new();
    // One h2 per result: NVDA's H key jumps result to result, and the
    // heading text is the analysis summary sentence.
    if let Some(h) = heading {
        html.push_str(&format!(
            "<h2 class=\"summary\" tabindex=\"-1\">{}</h2>\n",
            esc(h)
        ));
    } else if !summary.is_empty() {
        html.push_str(&format!(
            "<p class=\"summary\" tabindex=\"-1\">{}</p>\n",
            esc(summary)
        ));
    }
    for block in blocks {
        match block {
            ResultBlock::Table {
                title,
                columns,
                rows,
            } => {
                html.push_str("<table>\n");
                html.push_str(&format!("<caption>{}</caption>\n", esc(title)));
                html.push_str("<tr>");
                for c in columns {
                    html.push_str(&format!("<th scope=\"col\">{}</th>", esc(&c.label)));
                }
                html.push_str("</tr>\n");
                for row in rows {
                    html.push_str("<tr>");
                    for (i, cell) in row.iter().enumerate() {
                        let raw = match cell {
                            serde_json::Value::String(s) => s.clone(),
                            serde_json::Value::Null => String::new(),
                            other => other.to_string(),
                        };
                        let fmt = columns.get(i).and_then(|c| c.fmt.as_deref());
                        let text = format_cell(&raw, fmt);
                        html.push_str(&format!("<td>{}</td>", esc(&text)));
                    }
                    html.push_str("</tr>\n");
                }
                html.push_str("</table>\n");
            }
            ResultBlock::Note { level, text } => {
                html.push_str(&format!(
                    "<p class=\"note-{level}\" tabindex=\"-1\">{}</p>\n",
                    esc(text)
                ));
            }
                        ResultBlock::Plot {
                title,
                path,
                description,
                ..
            } => {
                let summary = description
                    .get("summary")
                    .and_then(|v| v.as_str())
                    .unwrap_or(title);
                match std::fs::read(path) {
                    Ok(bytes) => {
                        // Tables come first in the results; the visual is
                        // embedded as a data URI (alt text = the spoken
                        // summary) so sighted peers get the same figure.
                        html.push_str("<figure tabindex=\"-1\">
");
                        html.push_str(&format!(
                            "<img src=\"data:image/png;base64,{}\" alt=\"{}\" width=\"720\">
",
                            base64_encode(&bytes),
                            esc(summary)
                        ));
                        html.push_str(&format!(
                            "<figcaption>{}</figcaption>
</figure>
",
                            esc(title)
                        ));
                    }
                    Err(e) => html.push_str(&format!(
                        "<p class=\"note-error\" tabindex=\"-1\">Plot image unavailable ({}): {}</p>
",
                        esc(path),
                        esc(&e.to_string())
                    )),
                }
            }
        }
    }
    html
}

fn main() {
    SystemOptions::set_option_by_int("msw.no-manifest-check", 1);
    let _ = wxdragon::main(|_| {
        let frame = Frame::builder()
            .with_title("RTiculate")
            .with_size(Size::new(1280, 860))
            .build();
        frame.create_status_bar(1, 0, -1, "statusbar");
        frame.set_status_text("Starting engine...", 0);

        let panel = Panel::builder(&frame).build();
        let sizer = BoxSizer::builder(Orientation::Vertical).build();

        // The live region through which non-focus events are spoken
        // (analysis lifecycle and results, never what native controls
        // already announce).
        let announcer = StaticText::builder(&panel).with_label("").build();
        live_region::set_live_region(&announcer);

        let state = Arc::new(AppState {
            host: EngineHost::start(),
            dataset: Mutex::new(None),
            datasets: Mutex::new(Vec::new()),
            active_dataset: Mutex::new(0),
            csv_path: Mutex::new(None),
            console_history: Mutex::new(Vec::new()),
            console_hist_pos: Mutex::new(None),
            pending_announce: Mutex::new(None),
            console_verbosity: Mutex::new(Verbosity::Output),
            announcer: Mutex::new(Some(announcer)),
        });

        // --- Data + Variables pages ------------------------------------
        let notebook = Notebook::builder(&panel).build();
        let data_page = Panel::builder(&notebook).build();
        let vars_page = Panel::builder(&notebook).build();

        // --- Data grid (the editing surface; native, MSAA-announced) ----
        let grid = Grid::builder(&data_page).build();
        grid.create_grid(1, 1, GridSelectionMode::Cells);
        grid.set_col_label_value(0, "value");
        grid.set_row_label_value(0, "1");
        let data_sizer = BoxSizer::builder(Orientation::Vertical).build();
        data_sizer.add(&grid, 1, SizerFlag::Expand | SizerFlag::All, 0);
        data_page.set_sizer(data_sizer, true);

        // --- Variable view (read-only, native list = solid a11y) --------
        let vars_list = ListCtrl::builder(&vars_page)
            .with_style(ListCtrlStyle::Report)
            .build();
        vars_list.insert_column(0, "Name", ListColumnFormat::Left, 160);
        vars_list.insert_column(1, "Type", ListColumnFormat::Left, 100);
        vars_list.insert_column(2, "Missing", ListColumnFormat::Right, 90);
        vars_list.insert_column(3, "Label", ListColumnFormat::Left, 220);
        let vars_sizer = BoxSizer::builder(Orientation::Vertical).build();
        vars_sizer.add(&vars_list, 1, SizerFlag::Expand | SizerFlag::All, 0);
        vars_page.set_sizer(vars_sizer, true);

        notebook.add_page(&data_page, "Data", true, None);
        notebook.add_page(&vars_page, "Variables", false, None);

        // --- Console page: type R, see the result in the same view ------
        let console_page = Panel::builder(&notebook).build();
        let out_label = StaticText::builder(&console_page)
            .with_label("Console output:")
            .build();
        let console_out = TextCtrl::builder(&console_page)
            .with_style(
                TextCtrlStyle::MultiLine | TextCtrlStyle::ReadOnly,
            )
            .build();
        let df_hint = StaticText::builder(&console_page)
            .with_label("df = (no dataset loaded)")
            .build();
        let in_label = StaticText::builder(&console_page)
            .with_label("Console input (Enter runs):")
            .build();
        let console_in = TextCtrl::builder(&console_page)
            .with_style(TextCtrlStyle::ProcessEnter)
            .build();
        let console_sizer = BoxSizer::builder(Orientation::Vertical).build();
        console_sizer.add(&out_label, 0, SizerFlag::All, 4);
        console_sizer.add(&console_out, 1, SizerFlag::Expand | SizerFlag::All, 0);
        console_sizer.add(&df_hint, 0, SizerFlag::All, 4);
        console_sizer.add(&in_label, 0, SizerFlag::All, 4);
        console_sizer.add(&console_in, 0, SizerFlag::Expand | SizerFlag::All, 4);
        console_page.set_sizer(console_sizer, true);
        notebook.add_page(&console_page, "Console", false, None);
        console_out.set_value(
            "R console. df is the active dataset named below. Enter runs the line; Up arrow recalls previous commands.
",
        );
        let state_console = Arc::clone(&state);
        {
            let console_in_c = console_in.clone();
            console_in.on_text_enter(move |_| {
                let code = console_in_c.get_value();
                if !code.trim().is_empty() {
                    // Enter stores the line; Up/Down walk the history.
                    if let Ok(mut hist) = state_console.console_history.lock() {
                        hist.push(code.clone());
                    }
                    if let Ok(mut pos) = state_console.console_hist_pos.lock() {
                        *pos = None;
                    }
                    state_console.host.send(Cmd::ConsoleEval { code });
                }
                console_in_c.set_value("");
            });
        }
        // Up/Down recall previous console commands; every other key falls
        // through so normal editing is untouched.
        {
            let console_in_k = console_in.clone();
            let state_keys = Arc::clone(&state);
            console_in_k.on_key_down(move |event| {
                let (key, ctrl) = match event {
                    WindowEventData::Keyboard(ref kbd) => {
                        (kbd.get_key_code().unwrap_or(0), kbd.control_down())
                    }
                    _ => (0, false),
                };
                if ctrl || (key != WXK_UP && key != WXK_DOWN) {
                    event.skip(true);
                    return;
                }
                let hist_len = state_keys
                    .console_history
                    .lock()
                    .map(|h| h.len())
                    .unwrap_or(0);
                if hist_len == 0 {
                    event.skip(true);
                    return;
                }
                let current = state_keys
                    .console_hist_pos
                    .lock()
                    .ok()
                    .map(|p| *p)
                    .flatten();
                if key == WXK_UP {
                    // Walk back from the newest entry; stop at the first.
                    let prev = current.map_or(Some(hist_len - 1), |p| {
                        if p > 0 {
                            Some(p - 1)
                        } else {
                            Some(0)
                        }
                    });
                    if let Ok(mut pos) = state_keys.console_hist_pos.lock() {
                        *pos = prev;
                    }
                    if let Some(p) = prev {
                        if let Ok(hist) = state_keys.console_history.lock() {
                            if let Some(cmd) = hist.get(p) {
                                console_in_k.set_value(cmd);
                                console_in_k.set_insertion_point_end();
                            }
                        }
                    }
                } else {
                    match current {
                        // Down with nothing being recalled: normal caret.
                        None => {
                            event.skip(true);
                        }
                        Some(p) if p + 1 < hist_len => {
                            if let Ok(mut pos) = state_keys.console_hist_pos.lock() {
                                *pos = Some(p + 1);
                            }
                            if let Ok(hist) = state_keys.console_history.lock() {
                                if let Some(cmd) = hist.get(p + 1) {
                                    console_in_k.set_value(cmd);
                                    console_in_k.set_insertion_point_end();
                                }
                            }
                        }
                        // Past the newest entry: clear the line like a shell.
                        Some(_) => {
                            if let Ok(mut pos) = state_keys.console_hist_pos.lock() {
                                *pos = None;
                            }
                            console_in_k.set_value("");
                            console_in_k.set_insertion_point_end();
                        }
                    }
                }
                // Consumed: Up/Down mean history here, not caret motion.
            });
        }

        // --- Results pane (HTML in an embedded web view; Edge only) ----
        let webview = if WebView::is_backend_available(WebViewBackend::Edge) {
            let wv = WebView::builder(&panel)
                .with_backend(WebViewBackend::Edge)
                .build();
            wv.enable_browser_accelerator_keys(false);
            wv.add_script_message_handler("sta");
            // Escape inside the results pane posts back to the app, which
            // returns focus to the grid: the pane is a deliberate stop,
            // never a trap (WebView2 consumes keys while focused).
            wv.set_page(&results_shell(), "");
            Some(wv)
        } else {
            None
        };

        // --- Syntax editor --------------------------------------------
        let editor = StyledTextCtrl::builder(&panel).build();
        editor.set_text("# Generated code appears here as analyses run.\n");
        // Escape and the Ctrl+1..5 view jumps, relayed out of the results
        // pane by the page's keydown script: WebView2 consumes those keys
        // while focused, so they never reach the menu accelerators. The
        // handler is attached here because the dispatch needs the editor,
        // which is only created above.
        if let Some(ref wv) = webview {
            let grid_for_escape = grid.clone();
            let nb_for_views = notebook.clone();
            let vars_for_views = vars_list.clone();
            let console_for_views = console_in.clone();
            let wv_for_views = wv.clone();
            let editor_for_views = editor.clone();
            let state_for_views = Arc::clone(&state);
            wv.on_script_message_received(move |event| {
                match event.get_string().as_deref() {
                    Some("escape") => grid_for_escape.set_focus(),
                    Some(msg) if msg.starts_with("view:") => match &msg[5..] {
                        "1" => {
                            nb_for_views.set_selection(0);
                            grid_for_escape.set_focus();
                            queue_view_announce(
                                &state_for_views,
                                view_line(&state_for_views, 0),
                            );
                        }
                        "2" => {
                            nb_for_views.set_selection(1);
                            vars_for_views.set_focus();
                            queue_view_announce(
                                &state_for_views,
                                view_line(&state_for_views, 1),
                            );
                        }
                        "3" => {
                            nb_for_views.set_selection(2);
                            console_for_views.set_focus();
                        }
                        // Results and syntax are not notebook pages; they
                        // sit beside it, so selecting a page here would be
                        // out of range (the debug assert that fired).
                        "4" => {
                            wv_for_views.set_focus();
                            wv_for_views.run_script(
                                "document.getElementById('results-top').focus();",
                            );
                        }
                        "5" => {
                            editor_for_views.set_focus();
                        }
                        _ => {}
                    },
                    _ => {}
                }
            });
        }
        // Escape inside the syntax editor returns to the grid: Scintilla
        // swallows Tab for indentation, so the pane must not be a trap.
        {
            let grid_esc = grid.clone();
            editor.on_char(move |event| {
                let WindowEventData::Keyboard(ref key) = event else {
                    event.skip(true);
                    return;
                };
                const ESCAPE: i32 = 27;
                if key.get_key_code() == Some(ESCAPE) {
                    grid_esc.set_focus();
                } else {
                    event.skip(true);
                }
            });
        }

        sizer.add(&notebook, 3, SizerFlag::Expand | SizerFlag::All, 4);
        if let Some(ref wv) = webview {
            sizer.add(wv, 2, SizerFlag::Expand | SizerFlag::All, 4);
        }
        sizer.add(&editor, 0, SizerFlag::Expand | SizerFlag::All, 4);
        sizer.add(&announcer, 0, SizerFlag::Expand | SizerFlag::All, 2);
        panel.set_sizer(sizer, true);

        // --- Menus ------------------------------------------------------
        let file_menu = Menu::builder()
            .append_item(ID_OPEN, "&Open data...\tCtrl+O", "Open a CSV, Excel, or SPSS data file")
            .append_item(ID_SAVE, "&Save\tCtrl+S", "Save the active dataset back to the file it was opened from")
            .append_item(ID_EXPORT, "&Export dataset as...\tCtrl+E", "Write the active dataset to a new CSV, Excel, or SPSS file")
            .append_separator()
            .append_item(ID_EXIT, "E&xit\tAlt+F4", "Exit the application")
            .build();
        let stats_menu = Menu::builder()
            .append_item(
                ID_DESCRIPTIVES,
                "&Descriptives...",
                "Means, standard deviations, medians, and ranges",
            )
            .append_item(
                ID_FREQUENCIES,
                "&Frequencies...",
                "Count tables for categorical variables",
            )
            .append_item(
                ID_TTEST,
                "&Independent samples t-test...	Ctrl+T",
                "Compare two group means",
            )
            .append_item(
                ID_CORRELATION,
                "&Correlation...",
                "Correlation between two numeric variables",
            )
            .append_item(
                ID_CHISQ,
                "Chi-&square test of independence...",
                "Test association between two categorical variables",
            )
            .append_item(
                ID_ANOVA,
                "One-&way ANOVA...",
                "Compare means across two or more groups",
            )
            .append_item(
                ID_REGRESSION,
                "Linear re&gression...",
                "Predict a numeric variable from one or more predictors",
            )
            .build();
        let graphs_menu = Menu::builder()
            .append_item(ID_PLOT_HIST, "&Histogram...", "Plot the distribution of a numeric column")
            .append_item(ID_PLOT_BOX, "&Boxplot...", "Plot the spread of a numeric column")
            .append_item(ID_PLOT_BAR, "&Bar plot...", "Plot counts per category of a column")
            .build();
        stats_menu.append_submenu(graphs_menu, "&Plots", "Graphs with accessible tables");
        let data_menu = Menu::builder()
            .append_item(ID_SORT, "&Sort cases...", "Sort rows by a variable")
            .append_item(ID_FILTER, "&Filter cases...", "Keep only rows matching a condition")
            .append_item(
                ID_COMPUTE,
                "Compute variable...",
                "Create a new variable from an R expression",
            )
            .append_item(
                ID_RECODE,
                "Rec&ode into values...",
                "Replace specific values of a variable",
            )
            .append_separator()
            .append_item(
                ID_DS_PREV,
                "Activate dataset &1	Ctrl+Shift+1",
                "Make the first loaded dataset active",
            )
            .append_item(
                ID_DS_NEXT,
                "Activate dataset &2	Ctrl+Shift+2",
                "Make the second loaded dataset active",
            )
            .append_item(
                ID_SWITCH_DATASET,
                "&Switch active dataset...",
                "Choose which loaded dataset analyses run on",
            )
            .build();
        let view_menu = Menu::builder()
            .append_item(
                ID_VIEW_DATA,
                "&Data grid\tCtrl+1",
                "Move focus to the data grid",
            )
            .append_item(
                ID_VIEW_VARS,
                "&Variables view\tCtrl+2",
                "Move focus to the variables list",
            )
            .append_item(
                ID_VIEW_CONSOLE,
                "&Console\tCtrl+3",
                "Move focus to the console input; type R and press Enter",
            )
            .append_item(
                ID_VIEW_RESULTS,
                "Res&ults pane\tCtrl+4",
                "Move focus to the newest result in the output pane",
            )
            .append_item(
                ID_VIEW_SYNTAX,
                "S&yntax editor\tCtrl+5",
                "Move focus to the syntax editor",
            )
            .append_item(
                ID_NEXT_PAGE,
                "Next &page\tCtrl+Tab",
                "Switch between the Data and Variables views",
            )
            .append_item(
                ID_CONTEXT_HELP,
                "Where am I? (context &help)\tShift+F1",
                "A short tip for the pane you are currently in",
            )
            .append_item(
                ID_JUMP_RESULTS,
                "Jump to newest &result\tCtrl+R",
                "Move focus to the newest result in the output pane",
            )
            .append_separator()
            .append_item(
                ID_CONSOLE_FIND,
                "&Find in console output...\tCtrl+F",
                "Search the console output from the last position",
            )
            .append_item(
                ID_CONSOLE_LINE,
                "&Go to console line...\tCtrl+G",
                "Move the console output cursor to a line number",
            )
            .append_item(
                ID_CONSOLE_VERBOSITY,
                "Console announcement &mode\tCtrl+L",
                "Cycle how much of each console result is spoken: full, first line, or off",
            )
            .build();
        let help_menu = Menu::builder()
            .append_item(
                ID_SHORTCUTS,
                "&Keyboard shortcuts\tF1",
                "Show the keyboard shortcut reference",
            )
            .build();
        let menu_bar = MenuBar::builder()
            .append(file_menu, "&File")
            .append(data_menu, "&Data")
            .append(stats_menu, "&Statistics")
            .append(view_menu, "&View")
            .append(help_menu, "&Help")
            .build();
        frame.set_menu_bar(menu_bar);


        let state_open = Arc::clone(&state);
        frame.on_menu(move |event| match event.get_id() {
            ID_OPEN => {
                let dialog = FileDialog::builder(&frame)
                    .with_message("Open a data file")
                    .with_wildcard(
                        "Data files (*.csv;*.tsv;*.xlsx;*.xls;*.sav)|*.csv;*.tsv;*.xlsx;*.xls;*.sav",
                    )
                    .build();
                if dialog.show_modal() == 5100 && dialog.get_path().is_some() {
                    let path = dialog.get_path().unwrap();
                    state_open.host.send(Cmd::LoadData(PathBuf::from(&path)));
                }
            }
            ID_SAVE => {
                // The engine works on session copies; this is the one
                // moment the user's original file gets written.
                let have = state_open.dataset.lock().ok().and_then(|g| g.clone()).is_some();
                if !have {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                }
                state_open.host.send(Cmd::SaveDataset);
            }
            ID_CONSOLE_FIND => {
                // Find only means something when the console page is up;
                // the output edit is the searched surface.
                if notebook.selection() != 2 {
                    frame.set_status_text(
                        "Find works on the console page (Ctrl+3).",
                        0,
                    );
                    return;
                }
                let entry = TextEntryDialog::builder(
                    &frame,
                    "Text to find (searches forward from the last position):",
                    "Find in console output",
                )
                .build();
                if entry.show_modal() != 5100 {
                    return;
                }
                let term = entry.get_value().unwrap_or_default();
                if term.trim().is_empty() {
                    return;
                }
                let text = console_out.get_value();
                let start = console_out.get_insertion_point();
                let start = if start < 0 { 0 } else { start as usize };
                let found = match find_offset(&text, &term, start) {
                    Some(pos) => pos,
                    None => {
                        speak(&state_open, &format!("Not found: {}", term.trim()));
                        frame.set_status_text(&format!("Not found: {}", term.trim()), 0);
                        return;
                    }
                };
                let len = term.encode_utf16().count() as i64;
                let pos = wx_position(&text, found);
                console_out.set_selection(pos, pos + len);
                console_out.set_insertion_point(pos);
                let line = text[..found].matches('\n').count() + 1;
                let total = console_out.get_number_of_lines();
                speak(&state_open, &format!(
                    "Found on line {line} of {total}. Selection holds the match."
                ));
            }
            ID_CONSOLE_LINE => {
                if notebook.selection() != 2 {
                    frame.set_status_text(
                        "Go to line works on the console page (Ctrl+3).",
                        0,
                    );
                    return;
                }
                let entry = TextEntryDialog::builder(
                    &frame,
                    "Line number to jump to:",
                    "Go to console line",
                )
                .build();
                if entry.show_modal() != 5100 {
                    return;
                }
                let wanted = entry
                    .get_value()
                    .unwrap_or_default()
                    .trim()
                    .parse::<i64>();
                let wanted = match wanted {
                    Ok(n) if n >= 1 => n,
                    _ => {
                        speak(&state_open, "Go to line needs a positive line number.");
                        return;
                    }
                };
                let lines_total = console_out.get_number_of_lines();
                if lines_total == 0 {
                    speak(&state_open, "The console output is empty.");
                    return;
                }
                let target = wanted.min(lines_total as i64) - 1;
                let pos = console_out.xy_to_position(0, target);
                console_out.set_insertion_point(pos);
                console_out.set_selection(pos, pos);
                speak(&state_open, &format!(
                    "Line {} of {}. {}",
                    target + 1,
                    lines_total,
                    console_out.get_line_text(target)
                ));
            }
            ID_CONSOLE_VERBOSITY => {
                let next = {
                    let current = state_open.console_verbosity.lock().ok().map(|g| *g);
                    match current {
                        Some(v) => v.next(),
                        None => Verbosity::Output,
                    }
                };
                if let Ok(mut slot) = state_open.console_verbosity.lock() {
                    *slot = next;
                }
                speak(&state_open, &format!("Console announcements: {}.", next.label()));
            }
            ID_EXPORT => {
                // Same writer as Save; the only difference is the path
                // comes from a save dialog, so the format follows it.
                let have = state_open.dataset.lock().ok().and_then(|g| g.clone()).is_some();
                if !have {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                }
                let dialog = FileDialog::builder(&frame)
                    .with_message("Export the active dataset as")
                    .with_wildcard("Data files (*.csv;*.xlsx;*.sav)|*.csv;*.xlsx;*.sav")
                    .with_style(FileDialogStyle::Save | FileDialogStyle::OverwritePrompt)
                    .build();
                if dialog.show_modal() == 5100 && dialog.get_path().is_some() {
                    let path = PathBuf::from(dialog.get_path().unwrap());
                    state_open.host.send(Cmd::ExportDataset { path });
                }
            }
            ID_TTEST => {
                let info = state_open.dataset.lock().ok().and_then(|g| g.clone());
                let Some(info) = info else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog = Dialog::builder(&frame, "Independent Samples T-Test")
                    .with_size(460, 240)
                    .build();
                let s = BoxSizer::builder(Orientation::Vertical).build();

                let dv_label = StaticText::builder(&dialog)
                    .with_label("Test variable (numeric):")
                    .build();
                let dv = ComboBox::builder(&dialog).build();
                let group_label =
                    StaticText::builder(&dialog).with_label("Grouping variable:").build();
                let group = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    match v.var_type.as_str() {
                        // Integers are often group codes (1/2), so they are
                        // candidates for both roles.
                        "numeric" => dv.append(&v.name),
                        "integer" => {
                            dv.append(&v.name);
                            group.append(&v.name);
                        }
                        _ => group.append(&v.name),
                    }
                }
                if info.n_vars > 0 {
                    dv.set_selection(0);
                }
                group.set_selection(0);

                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Run test");

                let dialog_dv = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let dv_c = dv.clone();
                let group_c = group.clone();
                let hint_c = hint.clone();
                let dv_f = dv.clone();
                let group_f = group.clone();
                ok.on_click(move |_| {
                    let dv_name = dv_c.get_value();
                    let group_name = group_c.get_value();
                    if dv_name.is_empty() || group_name.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            if dv_name.is_empty() { &dv_f } else { &group_f },
                            "Choose both a test variable and a grouping variable.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::AnalyzeIndependentTTest {
                        dv: dv_name,
                        group: group_name,
                    });
                    dialog_dv.end_modal(5100);
                });
                {
                    let dialog_cancel = dialog.clone();
                    cancel.on_click(move |_| dialog_cancel.end_modal(5101));
                }

                s.add(&dv_label, 0, SizerFlag::All, 4);
                s.add(&dv, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&group_label, 0, SizerFlag::All, 4);
                s.add(&group, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_DESCRIPTIVES => {
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog =
                    Dialog::builder(&frame, "Descriptives").with_size(520, 360).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();

                let vars_label = StaticText::builder(&dialog)
                    .with_label("Variables to summarize:")
                    .build();
                let vars = CheckListBox::builder(&dialog).build();
                for v in &info.variables {
                    if v.var_type == "numeric" || v.var_type == "integer" {
                        vars.append(&v.name);
                    }
                }

                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                let select_all =
                    Button::builder(&dialog).with_label("Check all").build();
                let clear_sel =
                    Button::builder(&dialog).with_label("Uncheck all").build();
                {
                    let vars_c = vars.clone();
                    select_all.on_click(move |_| {
                        for i in 0..vars_c.get_count() {
                            vars_c.check(i, true);
                        }
                    });
                }
                {
                    let vars_c = vars.clone();
                    clear_sel.on_click(move |_| {
                        for i in 0..vars_c.get_count() {
                            vars_c.check(i, false);
                        }
                    });
                }

                let by_label = StaticText::builder(&dialog)
                    .with_label("Optional grouping variable:")
                    .build();
                let by = ComboBox::builder(&dialog).build();
                by.append("(none)");
                for v in &info.variables {
                    if v.var_type != "numeric" {
                        by.append(&v.name);
                    }
                }
                by.set_selection(0);

                // Space on the focused item must toggle its checkbox;
                // some NVDA focus paths bypass the native toggle, so bind
                // it explicitly on the list itself.
                {
                    let vars_c = vars.clone();
                    vars.on_char(move |event| {
                        let WindowEventData::Keyboard(ref key) = event else {
                            event.skip(true);
                            return;
                        };
                        const SPACE: i32 = 32;
                        if key.get_key_code() == Some(SPACE) {
                            if let Some(sel) = vars_c.get_selection() {
                                let now = !vars_c.is_checked(sel);
                                vars_c.check(sel, now);
                            }
                        } else {
                            event.skip(true);
                        }
                    });
                }

                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Run descriptives");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let vars_c = vars.clone();
                let by_c = by.clone();
                let hint_c = hint.clone();
                let vars_f = vars.clone();
                ok.on_click(move |_| {
                    let mut chosen: Vec<String> = Vec::new();
                    for i in 0..vars_c.get_count() {
                        if vars_c.is_checked(i) {
                            if let Some(t) = vars_c.get_string(i as usize) {
                                chosen.push(t);
                            }
                        }
                    }
                    if chosen.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &vars_f,
                            "Check at least one variable to summarize.",
                        );
                        return;
                    }
                    // get_selection is 0-based: item 0 is "(none)",
                    // item 1 is the first real grouping variable.
                    let grouping = match by_c.get_selection() {
                        Some(0) | None => None,
                        Some(k) => by_c.get_string(k),
                    };
                    state_run.host.send(Cmd::AnalyzeDescriptives {
                        vars: chosen,
                        by: grouping,
                    });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }

                s.add(&vars_label, 0, SizerFlag::All, 4);
                s.add(&vars, 2, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                s.add(&by_label, 0, SizerFlag::All, 4);
                s.add(&by, 0, SizerFlag::Expand | SizerFlag::All, 4);
                let run_buttons = BoxSizer::builder(Orientation::Horizontal).build();
                run_buttons.add(&ok, 0, SizerFlag::All, 4);
                run_buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&run_buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_FREQUENCIES => {
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog =
                    Dialog::builder(&frame, "Frequencies").with_size(520, 360).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();

                let vars_label = StaticText::builder(&dialog)
                    .with_label("Variables to tabulate (categorical):")
                    .build();
                let vars = CheckListBox::builder(&dialog).build();
                for v in &info.variables {
                    if v.var_type != "numeric" {
                        vars.append(&v.name);
                    }
                }

                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                let select_all =
                    Button::builder(&dialog).with_label("Check all").build();
                let clear_sel =
                    Button::builder(&dialog).with_label("Uncheck all").build();
                {
                    let vars_c = vars.clone();
                    select_all.on_click(move |_| {
                        for i in 0..vars_c.get_count() {
                            vars_c.check(i, true);
                        }
                    });
                }
                {
                    let vars_c = vars.clone();
                    clear_sel.on_click(move |_| {
                        for i in 0..vars_c.get_count() {
                            vars_c.check(i, false);
                        }
                    });
                }

                {
                    let vars_c = vars.clone();
                    vars.on_char(move |event| {
                        let WindowEventData::Keyboard(ref key) = event else {
                            event.skip(true);
                            return;
                        };
                        const SPACE: i32 = 32;
                        if key.get_key_code() == Some(SPACE) {
                            if let Some(sel) = vars_c.get_selection() {
                                let now = !vars_c.is_checked(sel);
                                vars_c.check(sel, now);
                            }
                        } else {
                            event.skip(true);
                        }
                    });
                }

                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Run frequencies");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let vars_c = vars.clone();
                let hint_c = hint.clone();
                let vars_f = vars.clone();
                ok.on_click(move |_| {
                    let mut chosen: Vec<String> = Vec::new();
                    for i in 0..vars_c.get_count() {
                        if vars_c.is_checked(i) {
                            if let Some(t) = vars_c.get_string(i as usize) {
                                chosen.push(t);
                            }
                        }
                    }
                    if chosen.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &vars_f,
                            "Check at least one variable to tabulate.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::AnalyzeFrequencies { vars: chosen });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }

                s.add(&vars_label, 0, SizerFlag::All, 4);
                s.add(&vars, 2, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                let run_buttons = BoxSizer::builder(Orientation::Horizontal).build();
                run_buttons.add(&ok, 0, SizerFlag::All, 4);
                run_buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&run_buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_CORRELATION => {
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog =
                    Dialog::builder(&frame, "Correlation").with_size(460, 260).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                let x_label = StaticText::builder(&dialog)
                    .with_label("First variable (numeric):")
                    .build();
                let x = ComboBox::builder(&dialog).build();
                let y_label = StaticText::builder(&dialog)
                    .with_label("Second variable (numeric):")
                    .build();
                let y = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    if v.var_type == "numeric" || v.var_type == "integer" {
                        x.append(&v.name);
                        y.append(&v.name);
                    }
                }
                if info.n_vars > 0 {
                    x.set_selection(0);
                    if info.n_vars > 1 {
                        y.set_selection(1);
                    }
                }
                let method_label =
                    StaticText::builder(&dialog).with_label("Method:").build();
                let method = ComboBox::builder(&dialog).build();
                method.append("Pearson");
                method.append("Spearman");
                method.set_selection(0);
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Run correlation");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let x_c = x.clone();
                let y_c = y.clone();
                let method_c = method.clone();
                let hint_c = hint.clone();
                let x_f = x.clone();
                let y_f = y.clone();
                ok.on_click(move |_| {
                    let x_name = x_c.get_value();
                    let y_name = y_c.get_value();
                    if x_name.is_empty() || y_name.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            if x_name.is_empty() { &x_f } else { &y_f },
                            "Choose both a first and a second variable.",
                        );
                        return;
                    }
                    let m = if method_c.get_selection() == Some(1) {
                        "spearman"
                    } else {
                        "pearson"
                    };
                    state_run.host.send(Cmd::AnalyzeCorrelation {
                        x: x_name,
                        y: y_name,
                        method: m.into(),
                    });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&x_label, 0, SizerFlag::All, 4);
                s.add(&x, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&y_label, 0, SizerFlag::All, 4);
                s.add(&y, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&method_label, 0, SizerFlag::All, 4);
                s.add(&method, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_ANOVA => {
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog =
                    Dialog::builder(&frame, "One-Way ANOVA").with_size(460, 220).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                let dv_label = StaticText::builder(&dialog)
                    .with_label("Dependent variable (numeric):")
                    .build();
                let dv = ComboBox::builder(&dialog).build();
                let group_label = StaticText::builder(&dialog)
                    .with_label("Grouping variable:")
                    .build();
                let group = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    match v.var_type.as_str() {
                        "numeric" => dv.append(&v.name),
                        "integer" => {
                            dv.append(&v.name);
                            group.append(&v.name);
                        }
                        _ => group.append(&v.name),
                    }
                }
                if info.n_vars > 0 {
                    dv.set_selection(0);
                }
                group.set_selection(0);
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Run ANOVA");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let dv_c = dv.clone();
                let group_c = group.clone();
                let hint_c = hint.clone();
                let dv_f = dv.clone();
                let group_f = group.clone();
                ok.on_click(move |_| {
                    let dv_name = dv_c.get_value();
                    let group_name = group_c.get_value();
                    if dv_name.is_empty() || group_name.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            if dv_name.is_empty() { &dv_f } else { &group_f },
                            "Choose both a dependent variable and a grouping variable.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::AnalyzeOneWayAnova {
                        dv: dv_name,
                        group: group_name,
                    });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&dv_label, 0, SizerFlag::All, 4);
                s.add(&dv, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&group_label, 0, SizerFlag::All, 4);
                s.add(&group, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_REGRESSION => {
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog =
                    Dialog::builder(&frame, "Linear Regression").with_size(520, 360).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();

                let dv_label = StaticText::builder(&dialog)
                    .with_label("Dependent variable (numeric):")
                    .build();
                let dv = ComboBox::builder(&dialog).build();
                let mut numeric_names: Vec<String> = Vec::new();
                for v in &info.variables {
                    if v.var_type == "numeric" || v.var_type == "integer" {
                        dv.append(&v.name);
                        numeric_names.push(v.name.clone());
                    }
                }
                if info.n_vars > 0 {
                    dv.set_selection(0);
                }

                let avail_label = StaticText::builder(&dialog)
                    .with_label("Available predictors:")
                    .build();
                let available = ListBox::builder(&dialog).build();
                for n in &numeric_names {
                    available.append(n);
                }

                let add = Button::builder(&dialog).with_label("Add predictor >").build();
                let remove = Button::builder(&dialog).with_label("< Remove predictor").build();

                let pred_label = StaticText::builder(&dialog)
                    .with_label("Predictors (in model order):")
                    .build();
                let predictors = ListBox::builder(&dialog).build();

                let avail_c = available.clone();
                add.on_click(move |_| {
                    if let Some(sel) = avail_c.get_string_selection() {
                        predictors.append(&sel);
                    }
                });
                let pred_r = predictors.clone();
                remove.on_click(move |_| {
                    if let Some(sel) = pred_r.get_string_selection() {
                        // Remove the first matching entry (duplicates allowed:
                        // a term can legitimately appear once per model).
                        if let Some(count) = Some(pred_r.get_count()) {
                            for i in 0..count {
                                if pred_r.get_string(i).as_deref() == Some(sel.as_str()) {
                                    pred_r.delete(i);
                                    break;
                                }
                            }
                        }
                    }
                });

                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Run regression");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let dv_c = dv.clone();
                let pred_ok = predictors.clone();
                let hint_c = hint.clone();
                let dv_f = dv.clone();
                let avail_f = available.clone();
                ok.on_click(move |_| {
                    let dv_name = dv_c.get_value();
                    if dv_name.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &dv_f,
                            "Choose a dependent variable.",
                        );
                        return;
                    }
                    let mut ivs: Vec<String> = Vec::new();
                    for i in 0..pred_ok.get_count() {
                        if let Some(t) = pred_ok.get_string(i) {
                            ivs.push(t);
                        }
                    }
                    if ivs.is_empty() {
                        // Focus the available list, not the empty chosen
                        // one: an empty list gives the screen reader
                        // nothing to announce.
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &avail_f,
                            "Add at least one predictor from the available list.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::AnalyzeRegression { dv: dv_name, ivs });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }

                s.add(&dv_label, 0, SizerFlag::All, 4);
                s.add(&dv, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&avail_label, 0, SizerFlag::All, 4);
                s.add(&available, 2, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&add, 0, SizerFlag::All, 4);
                buttons.add(&remove, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                s.add(&pred_label, 0, SizerFlag::All, 4);
                s.add(&predictors, 2, SizerFlag::Expand | SizerFlag::All, 4);
                let run_buttons = BoxSizer::builder(Orientation::Horizontal).build();
                run_buttons.add(&ok, 0, SizerFlag::All, 4);
                run_buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&run_buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_CHISQ => {
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog = Dialog::builder(&frame, "Chi-square Test of Independence")
                    .with_size(480, 240)
                    .build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                let row_label = StaticText::builder(&dialog)
                    .with_label("Row variable (categorical):")
                    .build();
                let row = ComboBox::builder(&dialog).build();
                let col_label = StaticText::builder(&dialog)
                    .with_label("Column variable (categorical):")
                    .build();
                let col = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    if v.var_type != "numeric" {
                        row.append(&v.name);
                        col.append(&v.name);
                    }
                }
                if info.n_vars > 0 {
                    row.set_selection(0);
                    if info.n_vars > 1 {
                        col.set_selection(1);
                    }
                }
                let yates = CheckBox::builder(&dialog)
                    .with_label("Apply Yates' continuity correction (2 x 2 tables)")
                    .build();
                // Refusals land here, inside the dialog, so dismissing an
                // error can never close the dialog itself.
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Run test");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let info_c = info.clone();
                let row_c = row.clone();
                let col_c = col.clone();
                let hint_c = hint.clone();
                let row_focus = row.clone();
                let col_focus = col.clone();
                ok.on_click(move |_| {
                    let row_name = row_c.get_value();
                    let col_name = col_c.get_value();
                    if row_name.is_empty() || col_name.is_empty() {
                        // Silence was the bug: say exactly why the test
                        // will not run instead of just refusing.
                        let cats: Vec<String> = info_c
                            .variables
                            .iter()
                            .filter(|v| v.var_type != "numeric")
                            .map(|v| v.name.clone())
                            .collect();
                        let msg = if cats.len() < 2 {
                            format!(
                                "This dataset has only {} categorical variable(s){}. A chi-square test of independence needs two different categorical variables.",
                                cats.len(),
                                if cats.is_empty() {
                                    String::new()
                                } else {
                                    format!(" ({})", cats.join(", "))
                                }
                            )
                        } else {
                            "Choose both a row and a column variable before running the test."
                                .to_string()
                        };
                        hint_c.set_label(&msg);
                        speak(&state_run, &msg);
                        if row_name.is_empty() {
                            row_focus.set_focus();
                        } else {
                            col_focus.set_focus();
                        }
                        return;
                    }
                    hint_c.set_label("");
                    state_run.host.send(Cmd::AnalyzeChiSquare {
                        row: row_name,
                        col: col_name,
                        correct: yates.get_value(),
                    });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&row_label, 0, SizerFlag::All, 4);
                s.add(&row, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&col_label, 0, SizerFlag::All, 4);
                s.add(&col, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&yates, 0, SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_SORT => {
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog =
                    Dialog::builder(&frame, "Sort Cases").with_size(420, 200).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                let var_label =
                    StaticText::builder(&dialog).with_label("Sort by variable:").build();
                let var = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    var.append(&v.name);
                }
                var.set_selection(0);
                let order_label =
                    StaticText::builder(&dialog).with_label("Order:").build();
                let order = ComboBox::builder(&dialog).build();
                order.append("Ascending");
                order.append("Descending");
                order.set_selection(0);
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Sort");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let var_c = var.clone();
                let order_c = order.clone();
                let hint_c = hint.clone();
                let var_f = var.clone();
                ok.on_click(move |_| {
                    let name = var_c.get_value();
                    if name.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &var_f,
                            "Choose a variable to sort by.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::Transform(TransformKind::Sort {
                        var: name,
                        descending: order_c.get_selection() == Some(1),
                    }));
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&var_label, 0, SizerFlag::All, 4);
                s.add(&var, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&order_label, 0, SizerFlag::All, 4);
                s.add(&order, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_FILTER => {
                let have = state_open.dataset.lock().ok().and_then(|g| g.clone()).is_some();
                if !have {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                }
                let dialog =
                    Dialog::builder(&frame, "Filter Cases").with_size(520, 220).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                s.add(
                    &StaticText::builder(&dialog)
                        .with_label("Keep rows where (R condition):")
                        .build(),
                    0,
                    SizerFlag::All,
                    4,
                );
                let cond = TextCtrl::builder(&dialog).build();
                s.add(&cond, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(
                    &StaticText::builder(&dialog)
                        .with_label("Example: group == 1")
                        .build(),
                    0,
                    SizerFlag::All,
                    4,
                );
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Apply filter");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let cond_c = cond.clone();
                let hint_c = hint.clone();
                let cond_f = cond.clone();
                ok.on_click(move |_| {
                    let expr = cond_c.get_value();
                    if expr.trim().is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &cond_f,
                            "Type the condition for rows to keep, like group == 1.",
                        );
                        return;
                    }
                    state_run
                        .host
                        .send(Cmd::Transform(TransformKind::Filter { expr }));
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_COMPUTE => {
                let have = state_open.dataset.lock().ok().and_then(|g| g.clone()).is_some();
                if !have {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                }
                let dialog =
                    Dialog::builder(&frame, "Compute Variable").with_size(520, 240).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                let name_label =
                    StaticText::builder(&dialog).with_label("New variable name:").build();
                let name = TextCtrl::builder(&dialog).build();
                let expr_label =
                    StaticText::builder(&dialog).with_label("R expression:").build();
                let expr = TextCtrl::builder(&dialog).build();
                s.add(&name_label, 0, SizerFlag::All, 4);
                s.add(&name, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&expr_label, 0, SizerFlag::All, 4);
                s.add(&expr, 0, SizerFlag::Expand | SizerFlag::All, 4);
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Compute");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let name_c = name.clone();
                let expr_c = expr.clone();
                let hint_c = hint.clone();
                let name_f = name.clone();
                let expr_f = expr.clone();
                ok.on_click(move |_| {
                    let var_name = name_c.get_value();
                    let expression = expr_c.get_value();
                    if var_name.trim().is_empty() || expression.trim().is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            if var_name.trim().is_empty() { &name_f } else { &expr_f },
                            "Type a variable name and an R expression.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::Transform(TransformKind::Compute {
                        name: var_name,
                        expr: expression,
                    }));
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_VIEW_DATA => {
                notebook.set_selection(0);
                grid.set_focus();
                queue_view_announce(&state_open, view_line(&state_open, 0));
            }
            ID_VIEW_VARS => {
                notebook.set_selection(1);
                vars_list.set_focus();
                queue_view_announce(&state_open, view_line(&state_open, 1));
            }
            ID_VIEW_CONSOLE => {
                // Land in the input: the console exists to be typed into.
                // No queued line here: the screen reader's own readout of
                // "Console input (Enter runs)" already names the pane, and
                // the delayed announcement only interrupted it.
                notebook.set_selection(2);
                console_in.set_focus();
            }
            ID_VIEW_RESULTS => {
                // Same: the results heading reads itself.
                if let Some(ref wv) = webview {
                    wv.set_focus();
                    wv.run_script("document.getElementById('results-top').focus();");
                }
            }
            ID_VIEW_SYNTAX => {
                editor.set_focus();
            }
            ID_NEXT_PAGE => {
                // No live-region announcement here: the screen reader
                // already speaks the tab selection and the newly focused
                // control, and our extra message used to speak right over
                // them. Focus the page's main control so the readout is
                // complete and unambiguous.
                notebook.advance_selection(true);
                let sel = notebook.selection();
                if sel == 1 {
                    vars_list.set_focus();
                } else {
                    grid.set_focus();
                }
                queue_view_announce(
                    &state_open,
                    view_line(&state_open, sel.max(0) as usize),
                );
            }
            ID_PLOT_HIST => {
                // Histogram: numeric column.
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog = Dialog::builder(&frame, "Histogram").with_size(420, 200).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                let var_label =
                    StaticText::builder(&dialog).with_label("Variable (numeric):").build();
                let var = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    if v.var_type == "numeric" || v.var_type == "integer" {
                        var.append(&v.name);
                    }
                }
                var.set_selection(0);
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Plot");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let var_c = var.clone();
                let var_f = var.clone();
                let hint_c = hint.clone();
                ok.on_click(move |_| {
                    let var_name = var_c.get_value();
                    if var_name.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &var_f,
                            "Choose a numeric variable to plot.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::RunPlot {
                        kind: PlotKind::Histogram,
                        var: var_name,
                    });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&var_label, 0, SizerFlag::All, 4);
                s.add(&var, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }

            ID_PLOT_BOX => {
                // Boxplot: numeric column.
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog = Dialog::builder(&frame, "Boxplot").with_size(420, 200).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                let var_label =
                    StaticText::builder(&dialog).with_label("Variable (numeric):").build();
                let var = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    if v.var_type == "numeric" || v.var_type == "integer" {
                        var.append(&v.name);
                    }
                }
                var.set_selection(0);
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Plot");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let var_c = var.clone();
                let var_f = var.clone();
                let hint_c = hint.clone();
                ok.on_click(move |_| {
                    let var_name = var_c.get_value();
                    if var_name.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &var_f,
                            "Choose a numeric variable to plot.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::RunPlot {
                        kind: PlotKind::Boxplot,
                        var: var_name,
                    });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&var_label, 0, SizerFlag::All, 4);
                s.add(&var, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }

            ID_PLOT_BAR => {
                // Bar plot: any column.
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog = Dialog::builder(&frame, "Bar plot").with_size(420, 200).build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                let var_label =
                    StaticText::builder(&dialog).with_label("Variable:").build();
                let var = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    var.append(&v.name);
                }
                var.set_selection(0);
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Plot");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let var_c = var.clone();
                let var_f = var.clone();
                let hint_c = hint.clone();
                ok.on_click(move |_| {
                    let var_name = var_c.get_value();
                    if var_name.is_empty() {
                        refuse_dialog(
                            &state_run,
                            &hint_c,
                            &var_f,
                            "Choose a variable to plot.",
                        );
                        return;
                    }
                    state_run.host.send(Cmd::RunPlot {
                        kind: PlotKind::Barplot,
                        var: var_name,
                    });
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                s.add(&var_label, 0, SizerFlag::All, 4);
                s.add(&var, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let buttons = BoxSizer::builder(Orientation::Horizontal).build();
                buttons.add(&ok, 0, SizerFlag::All, 4);
                buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }

            ID_RECODE => {
                let Some(info) = state_open.dataset.lock().ok().and_then(|g| g.clone())
                else {
                    frame.set_status_text("Open a data file first (File > Open data).", 0);
                    return;
                };
                let dialog =
                    Dialog::builder(&frame, "Recode into Values")
                        .with_size(540, 300)
                        .build();
                let s = BoxSizer::builder(Orientation::Vertical).build();

                let var_label = StaticText::builder(&dialog)
                    .with_label("Variable to recode:")
                    .build();
                let var = ComboBox::builder(&dialog).build();
                for v in &info.variables {
                    var.append(&v.name);
                }
                var.set_selection(0);

                let map_label = StaticText::builder(&dialog)
                    .with_label("Value mappings, one per line (old = new):")
                    .build();
                let map_edit = TextCtrl::builder(&dialog)
                    .with_style(TextCtrlStyle::MultiLine)
                    .build();
                map_edit.set_value("1 = \"control\"
2 = \"treatment\"
");

                // Refusals land here, inside the dialog, so dismissing an
                // error can never close the dialog itself.
                let hint = StaticText::builder(&dialog).with_label("").build();
                let (ok, cancel) = ok_cancel_buttons(&dialog, "Recode");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let var_c = var.clone();
                let map_c = map_edit.clone();
                let hint_c = hint.clone();
                ok.on_click(move |_| {
                    let var_name = var_c.get_value();
                    let text = map_c.get_value();
                    submit_recode(
                        &state_run,
                        &dialog_ok,
                        &var_name,
                        &text,
                        &hint_c,
                        &map_c,
                    );
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }
                // Ctrl+Enter submits from inside the mapping editor, where
                // plain Enter must stay a newline between mappings.
                {
                    let map_k = map_edit.clone();
                    let var_k = var.clone();
                    let dialog_k = dialog.clone();
                    let state_k = Arc::clone(&state_open);
                    let hint_k = hint.clone();
                    map_k.on_key_down(move |event| {
                        let (key, ctrl) = match event {
                            WindowEventData::Keyboard(ref kbd) => {
                                (kbd.get_key_code().unwrap_or(0), kbd.control_down())
                            }
                            _ => (0, false),
                        };
                        if key == WXK_RETURN && ctrl {
                            let var_name = var_k.get_value();
                            let text = map_k.get_value();
                            submit_recode(
                                &state_k,
                                &dialog_k,
                                &var_name,
                                &text,
                                &hint_k,
                                &map_k,
                            );
                        } else {
                            // Plain Enter (and everything else) keeps the
                            // normal editing behaviour, newline included.
                            event.skip(true);
                        }
                    });
                }

                s.add(&var_label, 0, SizerFlag::All, 4);
                s.add(&var, 0, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&map_label, 0, SizerFlag::All, 4);
                s.add(&map_edit, 1, SizerFlag::Expand | SizerFlag::All, 4);
                s.add(&hint, 0, SizerFlag::Expand | SizerFlag::All, 2);
                let run_buttons = BoxSizer::builder(Orientation::Horizontal).build();
                run_buttons.add(&ok, 0, SizerFlag::All, 4);
                run_buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&run_buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_DS_PREV | ID_DS_NEXT => {
                // Direct jumps: Ctrl+Shift+1 -> first loaded dataset,
                // Ctrl+Shift+2 -> second. Announce when the target does
                // not exist instead of silently doing nothing.
                let target_index = if event.get_id() == ID_DS_PREV { 0 } else { 1 };
                let count = state_open
                    .datasets
                    .lock()
                    .ok()
                    .map(|l| l.len())
                    .unwrap_or(0);
                if target_index >= count {
                    frame.set_status_text(
                        &format!(
                            "No dataset {} is loaded ({} loaded).",
                            target_index + 1, count
                        ),
                        0,
                    );
                    return;
                }
                state_open.host.send(Cmd::SwitchDataset { index: target_index });
            }
            ID_SWITCH_DATASET => {
                let list_snapshot = state_open
                    .datasets
                    .lock()
                    .ok()
                    .map(|l| l.clone())
                    .unwrap_or_default();
                if list_snapshot.is_empty() {
                    frame.set_status_text("No datasets loaded yet.", 0);
                    return;
                }
                let active = state_open.active_dataset.lock().ok()
                    .map(|a| *a).unwrap_or(0);

                let dialog =
                    Dialog::builder(&frame, "Switch Active Dataset")
                        .with_size(520, 300)
                        .build();
                let s = BoxSizer::builder(Orientation::Vertical).build();

                let list_label = StaticText::builder(&dialog)
                    .with_label("Loaded datasets (analyses run on the selected one):")
                    .build();
                // Arrow to choose, Enter or Switch to activate; [active]
                // marks the current one.
                let choices = ListBox::builder(&dialog).build();
                for (i, (id, info)) in list_snapshot.iter().enumerate() {
                    let name = info.file_name.clone().unwrap_or_else(|| {
                        format!("dataset {}", id)
                    });
                    choices.append(&format!(
                        "{} ({} rows, {} variables){}",
                        name, info.n_rows, info.n_vars,
                        if i == active { "  [active]" } else { "" }
                    ));
                }
                if active < list_snapshot.len() {
                    choices.set_selection(active as u32, true);
                }

                let (ok, cancel) = ok_cancel_buttons(&dialog, "Switch");
                let dialog_ok = dialog.clone();
                let state_run = Arc::clone(&state_open);
                let choices_c = choices.clone();
                ok.on_click(move |_| {
                    if let Some(sel) = choices_c.get_selection() {
                        state_run.host.send(Cmd::SwitchDataset { index: sel as usize });
                    }
                    dialog_ok.end_modal(5100);
                });
                {
                    let d = dialog.clone();
                    cancel.on_click(move |_| d.end_modal(5101));
                }

                s.add(&list_label, 0, SizerFlag::All, 4);
                s.add(&choices, 1, SizerFlag::Expand | SizerFlag::All, 4);
                let run_buttons = BoxSizer::builder(Orientation::Horizontal).build();
                run_buttons.add(&ok, 0, SizerFlag::All, 4);
                run_buttons.add(&cancel, 0, SizerFlag::All, 4);
                s.add_sizer(&run_buttons, 0, SizerFlag::AlignCenterHorizontal, 0);
                dialog.set_sizer(s, true);
                dialog.show_modal();
            }
            ID_CONTEXT_HELP => {
                // Pane-specific tips: only what the app does differently
                // from a standard editor, per the context-help design.
                let tip = match notebook.selection() {
                    0 => String::from(
                        "Data grid. Arrow keys move between cells; typing edits the focused cell and Enter confirms. Open data with Ctrl+O. Every analysis in the Statistics menu runs on the dataset shown here.",
                    ),
                    1 => String::from(
                        "Variables view. Lists each column of the active dataset with its type and missing count.",
                    ),
                    2 => String::from(
                        "Console. Type R code in the input and press Enter; the result is spoken and appears above. df is the active dataset named just above the input. Up arrow recalls previous lines.",
                    ),
                    3 => String::from(
                        "Results pane. Newest analysis results, readable as tables with captions. Ctrl+R jumps here after any run; Escape returns to the grid.",
                    ),
                    _ => String::from(
                        "Syntax editor. The generated R code for the current result appears here; edit it and press Enter on a line to run. Escape returns to the grid.",
                    ),
                };
                // The pump's `say` helper lives in the timer closure; here
                // we announce through the announcer directly.
                if let Ok(slot) = state_open.announcer.lock() {
                    if let Some(a) = slot.as_ref() {
                        announce(a.clone(), &tip);
                    }
                }
                frame.set_status_text(&tip, 0);
            }
            ID_JUMP_RESULTS => {
                if let Some(ref wv) = webview {
                    wv.set_focus();
                    wv.run_script("document.getElementById('results-top').focus();");
                }
            }
            ID_SHORTCUTS => {
                let dialog = Dialog::builder(&frame, "Keyboard shortcuts")
                    .with_size(520, 320)
                    .build();
                let s = BoxSizer::builder(Orientation::Vertical).build();
                // Read-only multiline text: it takes focus, NVDA reads it
                // with the arrow keys, and the content can be selected and
                // copied. Static labels would be invisible to Tab.
                let text = TextCtrl::builder(&dialog)
                    .with_style(
                        TextCtrlStyle::MultiLine | TextCtrlStyle::ReadOnly,
                    )
                    .build();
                text.set_value(
                    "RTiculate keyboard shortcuts\n\n\
                     Ctrl+O  Open a data file (CSV, Excel, SPSS)\n\
                     Ctrl+S  Save the active dataset to its file\n\
                     Ctrl+E  Export the active dataset to a new file\n\
                     Ctrl+F  Find in the console output\n\
                     Ctrl+G  Go to a console output line\n\
                     Ctrl+L  Cycle console announcement mode\n\
                     Ctrl+T  Independent samples t-test dialog\n\
                     Ctrl+R  Jump to results (output pane)\n\
                     Ctrl+Tab  Next page (Data / Variables)\n\
                     Ctrl+1  Data grid\n\
                     Ctrl+2  Variables view\n\
                     Ctrl+3  Console (type R, Enter runs)\n\
                     Ctrl+4  Results (output pane)\n\
                     Ctrl+5  Syntax editor\n\
                     Up/Down  Console: previous/next command\n\
                     Ctrl+Enter  Recode dialog: submit from the mapping editor\n\
                     Escape  Leave the current editor pane, back to the grid\n\
                     Ctrl+Shift+1/2  Activate dataset 1 or 2
\
                     Shift+F1  Context help for the current pane
\
                     F1  This reference\n",
                );
                s.add(&text, 1, SizerFlag::Expand | SizerFlag::All, 8);
                let close = close_button(&dialog);
                {
                    let d = dialog.clone();
                    close.on_click(move |_| d.end_modal(5101));
                }
                s.add(&close, 0, SizerFlag::All, 8);
                dialog.set_sizer(s, true);
                text.set_focus();
                dialog.show_modal();
            }
            _ => {}
        });

        // --- Engine event pump (timer -> UI thread) ---------------------
        let state_pump = Arc::clone(&state);
        // True until the first load announces how saving works; the
        // session-copy model is invisible otherwise.
        let save_hint_pending = Arc::new(Mutex::new(true));
        let timer = Timer::new(&frame);
        timer.on_tick(move |_| {
            let events: Vec<UiEvent> = if let Ok(mut q) = state_pump.host.events.lock() {
                std::mem::take(&mut *q)
            } else {
                return;
            };
            let say = |text: &str| {
                if let Ok(slot) = state_pump.announcer.lock() {
                    if let Some(a) = slot.as_ref() {
                        announce(a.clone(), text);
                    }
                }
            };
            // Speak a queued view announcement only once the screen
            // reader's own focus readout has had a head start; anything
            // sooner spoke right over it (the reason the old immediate
            // announcement was removed).
            let due = state_pump.pending_announce.lock().ok().and_then(|slot| {
                slot.as_ref().and_then(|(when, msg)| {
                    (when.elapsed().as_millis() >= 500).then(|| msg.clone())
                })
            });
            if let Some(msg) = due {
                say(&msg);
                if let Ok(mut slot) = state_pump.pending_announce.lock() {
                    *slot = None;
                }
            }
            for ev in events {
                match ev {
                    UiEvent::WorkerReady(info) => {
                        let msg = format!(
                            "RTiculate engine ready, R {}. Open a data file to begin.",
                            info.r
                        );
                        say(&msg);
                        frame.set_status_text(
                            &format!("Engine ready: R {} — open a data file to begin.", info.r),
                            0,
                        );
                    }
                    UiEvent::WorkerUnavailable(msg) => {
                        frame.set_status_text(&msg, 0);
                    }
                    UiEvent::DatasetLoaded(info) => {
                        let name = info.file_name.clone().unwrap_or_else(|| {
                            format!("dataset {}", info.handle.clone().unwrap_or_default())
                        });
                        df_hint.set_label(&format!("df = {}", name));
                        say(&format!(
                            "Loaded {}: {} rows, {} variables.",
                            name, info.n_rows, info.n_vars
                        ));
                        // The session-copy model is new and invisible; say
                        // how saving works once, on the first load.
                        if save_hint_pending.lock().ok().map(|mut h| std::mem::take(&mut *h)).unwrap_or(false) {
                            say("Changes are kept in a working copy. Control S saves to the original file.");
                        }
                        frame.set_status_text(
                            &format!("Loaded {}: {} rows, {} variables.",
                                     name, info.n_rows, info.n_vars),
                            0,
                        );
                        {
                            let mut slot = state_pump.dataset.lock().unwrap();
                            *slot = Some(info.clone());
                            let mut list = state_pump.datasets.lock().unwrap();
                            let handle = info.handle.clone().unwrap_or_default();
                            let id = handle.parse::<u64>().unwrap_or(list.len() as u64 + 1);
                            let pos = match list.iter().position(|(i, _)| *i == id) {
                                Some(pos) => pos,
                                None => {
                                    // New dataset: register it. The push
                                    // must happen before the index read or
                                    // an empty list underflows here.
                                    list.push((id, info.clone()));
                                    list.len() - 1
                                }
                            };
                            *state_pump.active_dataset.lock().unwrap() = pos;
                        }
                        // Excel/SPSS sources load through a CSV mirror the
                        // worker writes; the grid reads the mirror, not the
                        // binary original.
                        // The worker always reports the dataset's grid
                        // source path; fall back to the previous one only
                        // if it somehow didn't.
                        if let Some(csv) = &info.session_csv {
                            if let Ok(mut cp) = state_pump.csv_path.lock() {
                                *cp = Some(PathBuf::from(csv));
                            }
                        }
                        fill_grid(&grid, &state_pump);
                        fill_vars(&vars_list, &info);
                        // Opening a file is a deliberate act: the user's
                        // next step is almost always inspecting the data,
                        // so focus goes to the grid like a spreadsheet.
                        // Focus must land on the grid's current CELL, not
                        // the grid widget, or screen readers announce the
                        // bare container ("GridWindow") instead of a cell.
                        notebook.set_selection(0);
                        grid.set_grid_cursor(0, 0);
                        grid.make_cell_visible(0, 0);
                        grid.set_focus();
                    }
                    UiEvent::LoadFailed(msg) => {
                        say(&format!("Load failed: {msg}"));
                        frame.set_status_text(&format!("Load failed: {msg}"), 0);
                    }
                    UiEvent::AnalysisDone {
                        syntax,
                        summary,
                        blocks,
                    } => {
                        say(&format!(
                            "{summary} Results ready in Output. Control R to review."
                        ));
                        if let Some(ref wv) = webview {
                            let html =
                                blocks_to_html(&blocks, &summary, Some(&summary));
                            let js = format!(
                                "document.getElementById('results').insertAdjacentHTML('beforeend', {});",
                                serde_json::to_string(&html).unwrap_or_default()
                            );
                            wv.run_script(&js);
                        }
                        editor.set_text(&format!(
                            "# Generated code for the current result\n{syntax}\n"
                        ));
                        frame.set_status_text(&summary, 0);
                    }
                    UiEvent::AnalysisFailed(msg) => {
                        say(&format!("Analysis failed: {msg}"));
                        frame.set_status_text(&format!("Analysis failed: {msg}"), 0);
                    }
                    UiEvent::ConsoleDone { code, output } => {
                        let entry = format!(
                            "> {}
{}
", code, output
                        );
                        console_out.append_text(&entry);
                        console_out.set_insertion_point_end();
                        frame.set_status_text(
                            &format!("Console: {}", output),
                            0,
                        );
                        // Verbosity (View > Console announcement mode)
                        // decides how much of the result is spoken; the
                        // text output always keeps everything.
                        let verbosity = state_pump
                            .console_verbosity
                            .lock()
                            .ok()
                            .map(|g| *g)
                            .unwrap_or(Verbosity::Output);
                        let output = if verbosity == Verbosity::Line {
                            output.lines().next().unwrap_or_default().to_string()
                        } else {
                            output
                        };
                        let one_line: String =
                            output.split_whitespace().collect::<Vec<_>>().join(" ");
                        let mut spoken = one_line.as_str();
                        while spoken.starts_with('[') {
                            match spoken.find(']') {
                                Some(end) if end <= 5 && spoken[1..end].chars().all(|c| c.is_ascii_digit()) => {
                                    spoken = spoken[end + 1..].trim_start();
                                }
                                _ => break,
                            }
                        }
                        if verbosity == Verbosity::Off {
                            // Status only: the user chose silence.
                        } else if spoken.is_empty() {
                            say("No output.");
                        } else {
                            let head: String = spoken.chars().take(200).collect();
                            if head.len() < spoken.len() {
                                say(&format!("{head} … more in the console output."));
                            } else {
                                say(head.as_str());
                            }
                        }
                    }
                    UiEvent::DatasetSwitched { id, info } => {
                        let name = info.file_name.clone().unwrap_or_else(|| {
                            format!("dataset {}", id)
                        });
                        df_hint.set_label(&format!("df = {}", name));
                        // Keep the active-dataset mirror on the switched
                        // position so the Switch dialog marks [active]
                        // correctly next time it opens.
                        if let Ok(list) = state_pump.datasets.lock() {
                            if let Some(pos) =
                                list.iter().position(|(did, _)| *did == id)
                            {
                                if let Ok(mut a) = state_pump.active_dataset.lock() {
                                    *a = pos;
                                }
                            }
                        }
                        if let Ok(mut slot) = state_pump.dataset.lock() {
                            *slot = Some(info.clone());
                        }
                        // The worker always reports the dataset's grid
                        // source path; fall back to the previous one only
                        // if it somehow didn't.
                        if let Some(csv) = &info.session_csv {
                            if let Ok(mut cp) = state_pump.csv_path.lock() {
                                *cp = Some(PathBuf::from(csv));
                            }
                        }
                        fill_grid(&grid, &state_pump);
                        fill_vars(&vars_list, &info);
                        let name = info.file_name.clone().unwrap_or_else(|| {
                            format!("dataset {}", id)
                        });
                        say(&format!(
                            "Switched to {}: {} rows, {} variables.",
                            name, info.n_rows, info.n_vars
                        ));
                        frame.set_status_text(
                            &format!("Active: {} ({} rows, {} variables).",
                                     name, info.n_rows, info.n_vars),
                            0,
                        );
                    }
                    UiEvent::TransformDone {
                        summary,
                        syntax,
                        dataset,
                    } => {
                        say(&format!(
                            "{summary} Generated code shown in Syntax."
                        ));
                        if let Ok(mut slot) = state_pump.dataset.lock() {
                            *slot = Some(dataset.clone());
                        }
                        // Mirror the new metadata into the dataset list so
                        // the Switch dialog shows post-transform counts.
                        if let Some(idx) =
                            state_pump.active_dataset.lock().ok().map(|a| *a)
                        {
                            if let Ok(mut list) = state_pump.datasets.lock() {
                                if idx < list.len() {
                                    list[idx].1 = dataset.clone();
                                }
                            }
                        }
                        fill_grid(&grid, &state_pump);
                        fill_vars(&vars_list, &dataset);
                        editor.set_text(&format!(
                            "# Generated code for the last transform
{syntax}
"
                        ));
                        frame.set_status_text(&summary, 0);
                    }
                    UiEvent::Saved { name } => {
                        say(&format!("Saved {name}."));
                        frame.set_status_text(&format!("Saved {name}."), 0);
                    }
                }
            }
        });
        timer.start(150, false);
        // The timer must outlive this setup closure or its Drop stops the
        // event pump; the app process lifetime is the timer lifetime.
        std::mem::forget(timer);

        // Test/automation hook: STA_OPEN=<path>[|<path>...] loads files at
        // startup, so scripted drives never have to automate the file
        // dialog. The last file becomes the active dataset.
        if let Ok(spec) = std::env::var("STA_OPEN") {
            for path in spec.split('|') {
                let path = path.trim();
                if path.is_empty() {
                    continue;
                }
                state.host.send(Cmd::LoadData(PathBuf::from(path)));
            }
        }

        frame.show(true);
        frame.centre();
    });
}

/// Fill the grid from the CSV the user opened. The GUI reads the same file
/// the worker loaded: the file is the shared truth, per the spec's data
/// model (session files are the boundary, not per-cell protocol calls).
fn fill_vars(list: &ListCtrl, info: &DatasetInfo) {
    list.delete_all_items();
    for (i, v) in info.variables.iter().enumerate() {
        let idx = list.insert_item(i as i64, &v.name, None);
        let _ = idx;
        list.set_item_text_by_column(i as i64, 0, &v.name);
        list.set_item_text_by_column(i as i64, 1, &v.var_type);
        list.set_item_text_by_column(i as i64, 2, &v.missing.to_string());
        list.set_item_text_by_column(
            i as i64,
            3,
            v.label.as_deref().unwrap_or(""),
        );
    }
}

fn fill_grid(grid: &Grid, state: &AppState) {
    let path = match state.csv_path.lock().ok().and_then(|g| g.clone()) {
        Some(p) => p,
        None => return,
    };
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("grid read failed for {}: {e}", path.display());
            return;
        }
    };
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(file);

    let headers: Vec<String> = match reader.headers() {
        Ok(h) => h.iter().map(|s| s.to_string()).collect(),
        Err(e) => {
            // A binary file parsed as CSV lands here; the status bar plus
            // stderr tell the user and the developer instead of silently
            // keeping stale grid contents.
            eprintln!("grid read failed for {}: {e}", path.display());
            return;
        }
    };
    let mut rows: Vec<Vec<String>> = Vec::new();
    for record in reader.records().flatten() {
        rows.push(record.iter().map(|s| s.to_string()).collect());
    }

    let n_rows = rows.len().max(1) as i32;
    let n_cols = headers.len().max(1) as i32;

    grid.clear_grid();
    let extra_rows = n_rows - grid.get_number_rows();
    if extra_rows > 0 {
        grid.append_rows(extra_rows, false);
    } else if extra_rows < 0 {
        // Transforms can shrink the data (filter); the grid must shrink
        // with it or filtered-out rows linger on as empty ghosts.
        grid.delete_rows(n_rows, -extra_rows, false);
    }
    let extra_cols = n_cols - grid.get_number_cols();
    if extra_cols > 0 {
        grid.append_cols(extra_cols, false);
    } else if extra_cols < 0 {
        grid.delete_cols(n_cols, -extra_cols, false);
    }
    for (i, h) in headers.iter().enumerate() {
        grid.set_col_label_value(i as i32, h);
    }
    for r in 0..n_rows {
        grid.set_row_label_value(r, &(r + 1).to_string());
        for c in 0..(n_cols as usize) {
            let value = rows
                .get(r as usize)
                .and_then(|row| row.get(c))
                .map(|s| s.as_str())
                .unwrap_or("");
            grid.set_cell_value(r, c as i32, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_recode_pairs;

    #[test]
    fn parses_mappings_and_skips_blank_lines() {
        let pairs = parse_recode_pairs("1 = \"control\"\n\n2 = \"treatment\"\n");
        assert_eq!(
            pairs,
            vec![
                ("1".to_string(), "\"control\"".to_string()),
                ("2".to_string(), "\"treatment\"".to_string()),
            ]
        );
    }

    #[test]
    fn skips_lines_without_a_usable_split() {
        assert!(parse_recode_pairs("no equals here\n= 5\n5 =\n").is_empty());
    }

    #[test]
    fn first_equals_sign_splits_so_quoted_values_keep_theirs() {
        assert_eq!(
            parse_recode_pairs("a = b = c"),
            vec![("a".to_string(), "b = c".to_string())]
        );
    }
}

#[cfg(test)]
mod find_tests {
    use super::{find_offset, wx_position};

    #[test]
    fn finds_case_insensitive_and_wraps() {
        let text = "alpha Beta gamma Beta";
        assert_eq!(find_offset(text, "beta", 0), Some(6));
        // Cursors sit at match ends, so 11 finds the next occurrence.
        assert_eq!(find_offset(text, "beta", 11), Some(17));
        // Past the last match: wraps to the first.
        assert_eq!(find_offset(text, "beta", 21), Some(6));
        assert_eq!(find_offset(text, "missing", 0), None);
        assert_eq!(find_offset(text, "", 0), None);
    }

    #[test]
    fn respects_char_boundaries() {
        let text = "h\u{e9}llo w\u{e9}orld marker";
        let start_inside_accent = 4;
        assert_eq!(
            find_offset(text, "marker", start_inside_accent),
            Some(text.find("marker").unwrap())
        );
    }

    #[test]
    fn wx_positions_count_utf16_units() {
        // a (1) + emoji (2) + b (1) + space (1) + "marker" (6) = 11.
        let text = "a\u{1F600}b marker";
        assert_eq!(wx_position(text, 0), 0);
        assert_eq!(wx_position(text, text.len()), 11);
    }
}

mod base64_tests {
    use super::base64_encode;

    #[test]
    fn encodes_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }
}
