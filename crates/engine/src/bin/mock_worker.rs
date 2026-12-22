// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! A scripted fake R worker for engine tests: speaks protocol v1 without R.
//!
//! Env knobs:
//!   MOCK_CRASH_AFTER=<n>  exit(1) after answering n requests (exercises
//!                         supervision restart paths)
//!
//! Behavior: init -> init_ok; load_data -> dataset (3 rows, 2 vars);
//! eval -> done with the code echoed back as output; analyze -> one
//! progress line then done with syntax; anything else -> E_UNKNOWN error.

use std::io::{BufRead, Write};

fn main() {
    let crash_after: Option<u64> = std::env::var("MOCK_CRASH_AFTER")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut answered: u64 = 0;

    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line.expect("stdin");
        if line.trim().is_empty() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(&line).expect("json line");
        let id = v.get("id").and_then(|x| x.as_u64());
        let op = v.get("op").and_then(|x| x.as_str()).unwrap_or("");

        if let Some(limit) = crash_after {
            if answered >= limit {
                std::process::exit(1);
            }
        }

        let response = match op {
            "init" => serde_json::json!({
                "status": "init_ok",
                "engine": {
                    "r": "mock-4.5.1",
                    "packages": {"jsonlite": "2.0.0"},
                    "capabilities": ["t_test.independent", "eval"]
                }
            }),
            "load_data" => serde_json::json!({
                "id": id,
                "status": "dataset",
                "dataset": {
                    "n_rows": 3,
                    "n_vars": 2,
                    "variables": [
                        {"name": "score", "type": "numeric", "missing": 0},
                        {"name": "group", "type": "factor", "missing": 1}
                    ]
                }
            }),
            "eval" => {
                let code = v.get("code").and_then(|x| x.as_str()).unwrap_or("");
                let dataset = v.get("dataset").and_then(|x| x.as_u64());
                serde_json::json!({
                    "id": id,
                    "status": "done",
                    "syntax": "",
                    "results": [],
                    "output": match dataset {
                        Some(d) => format!("[mock] evaluated: {code} on dataset {d}"),
                        None => format!("[mock] evaluated: {code}"),
                    }
                })
            }
            "save" => {
                let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("");
                serde_json::json!({
                    "id": id,
                    "status": "done",
                    "syntax": "",
                    "results": [],
                    "spoken_summary": format!("[mock] saved {path}")
                })
            }
            "analyze" => {
                let progress = serde_json::json!({
                    "status": "progress", "step": "assumption_checks", "pct": 50.0
                });
                writeln!(out, "{progress}").expect("stdout");
                out.flush().expect("flush");
                serde_json::json!({
                    "id": id,
                    "status": "done",
                    "syntax": "stats::t.test(score ~ group)",
                    "results": [{"kind": "note", "level": "info", "text": "mock"}],
                    "spoken_summary": "mock analysis complete."
                })
            }
            "shutdown" => {
                // The client closes stdin after sending this; just exit.
                std::process::exit(0);
            }
            other => serde_json::json!({
                "id": id,
                "status": "error",
                "error": {"code": "E_UNKNOWN", "message": format!("unknown op {other}"), "recoverable": true}
            }),
        };
        writeln!(out, "{response}").expect("stdout");
        out.flush().expect("flush");
        answered += 1;
    }
}
