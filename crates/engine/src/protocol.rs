// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! Protocol v1 message types (`docs/TECHNICAL_SPEC.md` section 4).
//!
//! Field names are the wire contract with the R worker; renaming them
//! breaks the worker, so they are explicit `#[serde(rename)]`s rather than
//! Rust conventions where they differ.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type RequestId = u64;
pub type DatasetId = u64;
pub type AnalysisId = String;

/// One request line from the GUI to the worker.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op")]
pub enum Request {
    #[serde(rename = "init")]
    Init { v: u32 },
    #[serde(rename = "load_data")]
    LoadData {
        #[serde(rename = "path")]
        path: String,
        #[serde(rename = "meta_path")]
        meta_path: Option<String>,
    },
    #[serde(rename = "transform")]
    Transform {
        dataset: DatasetId,
        #[serde(rename = "op_name")]
        op_name: String,
        params: Value,
    },
    #[serde(rename = "analyze")]
    Analyze {
        analysis: AnalysisId,
        dataset: DatasetId,
        params: Value,
    },
    #[serde(rename = "eval")]
    Eval {
        code: String,
        /// Dataset handle to bind as `df` for this eval. `None` lets the
        /// worker fall back to its most recently loaded dataset, which is
        /// what scripted use (and the golden harness) has always relied on.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dataset: Option<DatasetId>,
    },
    /// Write a loaded dataset back out to a path; the format follows the
    /// extension (csv, tsv, xlsx, sav).
    #[serde(rename = "save")]
    Save {
        dataset: DatasetId,
        path: String,
    },
    #[serde(rename = "cancel")]
    Cancel { target: RequestId },
    #[serde(rename = "shutdown")]
    Shutdown,
}

/// One response line from the worker to the GUI. Every response echoes the
/// request id (except `InitOk`). The status enum is flattened so the wire
/// shape is flat: {"id":1,"status":"done","syntax":...}.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Response {
    /// Matches the request id; absent on `InitOk` and progress lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
    #[serde(flatten)]
    pub status: ResponseStatus,
}

/// Status envelope. `Done` carries the typed payload for its op.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ResponseStatus {
    InitOk {
        engine: EngineInfo,
    },
    Dataset {
        dataset: DatasetInfo,
    },
    Progress {
        step: String,
        pct: f64,
    },
    Done {
        syntax: String,
        results: Vec<ResultBlock>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spoken_summary: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output: Option<String>,
        /// Transforms return the updated dataset metadata (a compute adds a
        /// variable; a filter changes the row count) so the UI can refresh
        /// its views without a second round trip.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dataset: Option<DatasetInfo>,
    },
    Error {
        #[serde(rename = "error")]
        error: WorkerError,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EngineInfo {
    pub r: String,
    pub packages: std::collections::BTreeMap<String, String>,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DatasetInfo {
    #[serde(rename = "n_rows")]
    pub n_rows: u64,
    #[serde(rename = "n_vars")]
    pub n_vars: u64,
    pub variables: Vec<VariableInfo>,
    /// The worker's session handle for this dataset, used as the `dataset`
    /// parameter of later requests. Serialized as a JSON string by the
    /// worker; kept opaque here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    /// For Excel/SPSS sources the worker mirrors the data to a CSV session
    /// file; the GUI reads its grid from that mirror.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_csv: Option<String>,
    /// Source file base name, for status and switch announcements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VariableInfo {
    pub name: String,
    #[serde(rename = "type")]
    pub var_type: String,
    pub missing: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// One block of a result: a table, a plot, or a note. The UI renders these
/// as accessible tables / described plots / leveled messages.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResultBlock {
    Table {
        title: String,
        columns: Vec<ColumnSpec>,
        rows: Vec<Vec<Value>>,
    },
    Plot {
        title: String,
        format: String,
        path: String,
        description: Value,
    },
    Note {
        level: String,
        text: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ColumnSpec {
    pub name: String,
    pub label: String,
    #[serde(rename = "type")]
    pub col_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fmt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkerError {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub recoverable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_request_roundtrip() {
        let req = Request::Init { v: 1 };
        let line = serde_json::to_string(&req).unwrap();
        assert!(line.contains("\"op\":\"init\""), "line: {line}");
        let back: Request = serde_json::from_str(&line).unwrap();
        assert_eq!(req, back);
    }

    #[test]
    fn analyze_request_roundtrip() {
        let req = Request::Analyze {
            analysis: "t_test.independent".into(),
            dataset: 42,
            params: serde_json::json!({"dv": "score", "ci_level": 0.95}),
        };
        let line = serde_json::to_string(&req).unwrap();
        assert!(line.contains("\"op\":\"analyze\""), "line: {line}");
        assert!(line.contains("\"analysis\":\"t_test.independent\""));
        let back: Request = serde_json::from_str(&line).unwrap();
        assert_eq!(req, back);
    }

    #[test]
    fn done_response_roundtrip_with_blocks() {
        let resp = Response {
            id: Some(8),
            status: ResponseStatus::Done {
                syntax: "stats::t.test(score ~ group)".into(),
                results: vec![
                    ResultBlock::Table {
                        title: "Independent Samples T-Test".into(),
                        columns: vec![ColumnSpec {
                            name: "t".into(),
                            label: "t".into(),
                            col_type: "number".into(),
                            fmt: Some(".3f".into()),
                        }],
                        rows: vec![vec![serde_json::json!(2.313)]],
                    },
                    ResultBlock::Note {
                        level: "info".into(),
                        text: "Welch applied".into(),
                    },
                ],
                spoken_summary: Some("t(57.8) = 2.31, p = .025".into()),
                output: None,
                dataset: None,
            },
        };
        let line = serde_json::to_string(&resp).unwrap();
        assert!(line.contains("\"kind\":\"table\""), "line: {line}");
        assert!(line.contains("\"kind\":\"note\""));
        let back: Response = serde_json::from_str(&line).unwrap();
        assert_eq!(resp, back);
    }

    #[test]
    fn error_response_roundtrip() {
        let resp = Response {
            id: Some(9),
            status: ResponseStatus::Error {
                error: WorkerError {
                    code: "E_VAR_TYPE".into(),
                    message: "Variable 'score' is not numeric.".into(),
                    recoverable: true,
                },
            },
        };
        let line = serde_json::to_string(&resp).unwrap();
        let back: Response = serde_json::from_str(&line).unwrap();
        assert_eq!(resp, back);
    }
}
