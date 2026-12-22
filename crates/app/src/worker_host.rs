// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! Worker host: resolves the R runtime + worker script, runs the engine on
//! a background thread, and posts events for the UI thread to pump.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use engine::client::{EngineError, WorkerSpec};
use engine::protocol::{DatasetInfo, EngineInfo, ResultBlock};
use engine::supervisor::SupervisedClient;

/// Everything the UI thread needs to react to a finished engine call.
#[derive(Debug, Clone)]
pub enum UiEvent {
    WorkerReady(EngineInfo),
    WorkerUnavailable(String),
    DatasetLoaded(DatasetInfo),
    DatasetSwitched {
        id: u64,
        info: DatasetInfo,
    },
    LoadFailed(String),
    AnalysisDone {
        syntax: String,
        summary: String,
        blocks: Vec<ResultBlock>,
    },
    AnalysisFailed(String),
    ConsoleDone {
        code: String,
        output: String,
    },
    TransformDone {
        summary: String,
        syntax: String,
        dataset: DatasetInfo,
    },
    /// The active session copy was written back to its original file.
    Saved { name: String },
}

/// The data-management transforms (M2): each maps to one worker op that
/// returns generated base-R syntax plus the updated dataset metadata.
#[derive(Debug, Clone)]
pub enum TransformKind {
    Sort { var: String, descending: bool },
    Filter { expr: String },
    Compute { name: String, expr: String },
}

impl TransformKind {
    pub fn op_name(&self) -> &'static str {
        match self {
            TransformKind::Sort { .. } => "sort",
            TransformKind::Filter { .. } => "filter",
            TransformKind::Compute { .. } => "compute",
        }
    }

    pub fn params(&self) -> serde_json::Value {
        match self {
            TransformKind::Sort { var, descending } => {
                serde_json::json!({"var": var, "descending": descending})
            }
            TransformKind::Filter { expr } => serde_json::json!({"expr": expr}),
            TransformKind::Compute { name, expr } => {
                serde_json::json!({"name": name, "expr": expr})
            }
        }
    }
}

/// Commands the UI thread hands to the engine thread.
#[derive(Debug, Clone)]
pub enum Cmd {
    LoadData(PathBuf),
    AnalyzeIndependentTTest {
        dv: String,
        group: String,
    },
    Transform(TransformKind),
    AnalyzeCorrelation {
        x: String,
        y: String,
        method: String,
    },
    AnalyzeChiSquare {
        row: String,
        col: String,
        correct: bool,
    },
    AnalyzeOneWayAnova {
        dv: String,
        group: String,
    },
    AnalyzeRegression {
        dv: String,
        ivs: Vec<String>,
    },
    AnalyzeDescriptives {
        vars: Vec<String>,
        by: Option<String>,
    },
    AnalyzeFrequencies {
        vars: Vec<String>,
    },
    TransformRecode {
        var: String,
        pairs: Vec<(String, String)>,
    },
    ConsoleEval {
        code: String,
    },
    SwitchDataset {
        index: usize,
    },
    /// Write the active dataset's session copy back to its original file.
    SaveDataset,
    /// Write the active dataset to a brand-new path chosen by the user
    /// (format follows the extension).
    ExportDataset {
        path: PathBuf,
    },
    RunPlot {
        kind: PlotKind,
        var: String,
    },
}

/// The graph types the Plots submenu offers; each maps to a worker
/// analysis that renders data-first tables plus a PNG.
#[derive(Debug, Clone, Copy)]
pub enum PlotKind {
    Histogram,
    Boxplot,
    Barplot,
}

impl PlotKind {
    pub fn analysis(&self) -> &'static str {
        match self {
            PlotKind::Histogram => "plot.histogram",
            PlotKind::Boxplot => "plot.boxplot",
            PlotKind::Barplot => "plot.barplot",
        }
    }
}

pub struct EngineHost {
    /// Events waiting for the UI timer to pick up.
    pub events: Arc<Mutex<Vec<UiEvent>>>,
    cmd_tx: Sender<Cmd>,
}

impl EngineHost {
    /// Resolve the R runtime and spawn the engine thread. Never blocks the
    /// UI thread; failures surface as a `WorkerUnavailable` event.
    pub fn start() -> Self {
        let events: Arc<Mutex<Vec<UiEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let (cmd_tx, cmd_rx): (Sender<Cmd>, Receiver<Cmd>) = std::sync::mpsc::channel();
        let event_sink = Arc::clone(&events);

        match resolve_worker_spec() {
            Some(spec) => {
                std::thread::spawn(move || engine_thread(spec, cmd_rx, event_sink));
            }
            None => {
                if let Ok(mut q) = event_sink.lock() {
                    q.push(UiEvent::WorkerUnavailable(
                        "R was not found. Install R, or point STA_RSCRIPT at Rscript.exe."
                            .into(),
                    ));
                }
            }
        }
        Self { events, cmd_tx }
    }

    pub fn send(&self, cmd: Cmd) {
        // Failure only means the engine thread died; the UI is informed on
        // the next pump anyway.
        let _ = self.cmd_tx.send(cmd);
    }
}

/// Session copies: the engine only ever sees files inside a per-run
/// folder. Transforms mutate the copy, and Save writes it back to the
/// original, so opening a file never risks the user's data.
mod session {
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    /// Stable per-run identifier so every load in one app run shares a
    /// folder, while different runs never mix.
    fn run_id() -> &'static String {
        static RUN_ID: OnceLock<String> = OnceLock::new();
        RUN_ID.get_or_init(|| {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            format!("run-{secs}")
        })
    }

    pub fn root() -> PathBuf {
        let base = std::env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        base.join("RTiculate").join("sessions").join(run_id())
    }

    /// Copy `original` into `dir` under a sequence-prefixed name so two
    /// files with the same name never fight over one session copy.
    pub fn copy_into(original: &Path, dir: &Path, seq: usize) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        let file_name = original
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| "data".into());
        let copy = dir.join(format!("{seq:03} - {}", file_name.to_string_lossy()));
        std::fs::copy(original, &copy)?;
        Ok(copy)
    }
}

#[cfg(test)]
mod session_tests {
    #[test]
    fn copies_file_with_sequenced_unique_names() {
        let dir = std::env::temp_dir().join(format!("rticulate-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = dir.join("orig.csv");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&a, "x\n1\n").unwrap();
        let first = super::session::copy_into(&a, &dir, 1).unwrap();
        let second = super::session::copy_into(&a, &dir, 2).unwrap();
        assert_ne!(first, second, "same-name loads must get distinct copies");
        assert!(first.to_string_lossy().ends_with("001 - orig.csv"));
        assert_eq!(
            std::fs::read_to_string(&first).unwrap(),
            "x\n1\n",
            "copy must match the original"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn engine_thread(spec: WorkerSpec, cmd_rx: Receiver<Cmd>, sink: Arc<Mutex<Vec<UiEvent>>>) {
    let push = |sink: &Arc<Mutex<Vec<UiEvent>>>, ev: UiEvent| {
        if let Ok(mut q) = sink.lock() {
            q.push(ev);
        }
    };

    let mut sup = SupervisedClient::new(spec);
    match sup.request(engine::protocol::Request::Init { v: 1 }) {
        Ok(resp) => {
            if let engine::protocol::ResponseStatus::InitOk { engine } = resp.status {
                push(&sink, UiEvent::WorkerReady(engine));
            }
        }
        Err(e) => {
            push(&sink, UiEvent::WorkerUnavailable(format!("worker init failed: {e}")));
            return;
        }
    }

    let mut datasets: Vec<(u64, DatasetInfo)> = Vec::new();
    // The user-facing file behind each session copy; Save writes back to it.
    let mut originals: Vec<PathBuf> = Vec::new();
    let mut active: usize = 0;

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            Cmd::LoadData(original) => {
                let copy = match session::copy_into(
                    &original,
                    &session::root(),
                    originals.len() + 1,
                ) {
                    Ok(c) => c,
                    Err(e) => {
                        push(
                            &sink,
                            UiEvent::LoadFailed(format!(
                                "Could not create a session copy of {}: {e}",
                                original.display()
                            )),
                        );
                        continue;
                    }
                };
                match sup.request(engine::protocol::Request::LoadData {
                    path: copy.to_string_lossy().into_owned(),
                    meta_path: None,
                }) {
                    Ok(resp) => match resp.status {
                        engine::protocol::ResponseStatus::Dataset { dataset } => {
                            let handle = dataset.handle.clone().unwrap_or_default();
                            let id = handle.parse::<u64>().unwrap_or(datasets.len() as u64 + 1);
                            active = datasets.len();
                            datasets.push((id, dataset.clone()));
                            originals.push(original);
                            push(&sink, UiEvent::DatasetLoaded(dataset));
                        }
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::LoadFailed(error.message));
                        }
                        other => push(
                            &sink,
                            UiEvent::LoadFailed(format!("unexpected worker reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::LoadFailed(e.to_string())),
                }
            }
            Cmd::TransformRecode { var, pairs } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let pair_json: Vec<serde_json::Value> = pairs
                    .iter()
                    .map(|(from, new)| {
                        serde_json::json!({"from": from, "new": new})
                    })
                    .collect();
                let resp = sup.request(engine::protocol::Request::Transform {
                    dataset,
                    op_name: "recode".into(),
                    params: serde_json::json!({
                        "var": var, "pairs": pair_json
                    }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, dataset: info, spoken_summary, ..
                        } => match info {
                            Some(meta) => {
                                // Keep the host's metadata current so a
                                // later dataset switch reports the
                                // post-transform counts instead of the
                                // ones from load time.
                                if let Some(slot) = datasets.get_mut(active) {
                                    slot.1 = meta.clone();
                                }
                                push(
                                    &sink,
                                    UiEvent::TransformDone {
                                        summary: spoken_summary.unwrap_or_default(),
                                        syntax,
                                        dataset: meta,
                                    },
                                )
                            }
                            None => push(
                                &sink,
                                UiEvent::AnalysisFailed(
                                    "recode returned no dataset metadata".into(),
                                ),
                            ),
                        },
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::SwitchDataset { index } => {
                if index < datasets.len() {
                    active = index;
                    let (id, info) = &datasets[index];
                    push(&sink, UiEvent::DatasetSwitched {
                        id: *id,
                        info: info.clone(),
                    });
                }
            }
            Cmd::ExportDataset { path } => {
                let target = match datasets.get(active) {
                    Some((id, _)) if active < originals.len() => {
                        Some((*id, originals[active].clone()))
                    }
                    _ => None,
                };
                let Some((handle, _)) = target else {
                    push(
                        &sink,
                        UiEvent::AnalysisFailed(
                            "Export failed: no dataset is loaded.".into(),
                        ),
                    );
                    continue;
                };
                let resp = sup.request(engine::protocol::Request::Save {
                    dataset: handle,
                    path: path.to_string_lossy().into_owned(),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done { .. } => {
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| path.to_string_lossy().into_owned());
                            push(&sink, UiEvent::Saved { name });
                        }
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(
                                &sink,
                                UiEvent::AnalysisFailed(format!(
                                    "Export failed: {}",
                                    error.message
                                )),
                            );
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(format!("Export failed: {e}"))),
                }
            }
            Cmd::SaveDataset => {
                let target = match datasets.get(active) {
                    Some((id, _)) if active < originals.len() => {
                        Some((*id, originals[active].clone()))
                    }
                    _ => None,
                };
                let Some((handle, original)) = target else {
                    push(
                        &sink,
                        UiEvent::AnalysisFailed(
                            "Save failed: no dataset is loaded.".into(),
                        ),
                    );
                    continue;
                };
                let resp = sup.request(engine::protocol::Request::Save {
                    dataset: handle,
                    path: original.to_string_lossy().into_owned(),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done { .. } => {
                            let name = original
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| original.to_string_lossy().into_owned());
                            push(&sink, UiEvent::Saved { name });
                        }
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(
                                &sink,
                                UiEvent::AnalysisFailed(format!("Save failed: {}", error.message)),
                            );
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(format!("Save failed: {e}"))),
                }
            }
            Cmd::ConsoleEval { code } => {
                // Pin `df` to the dataset the UI shows as active so a
                // console line always runs against what the user sees in
                // the grid, never whichever file loaded last.
                let dataset = datasets.get(active).map(|(id, _)| *id);
                let resp = sup.request(engine::protocol::Request::Eval {
                    code: code.clone(),
                    dataset,
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done { output, .. } => {
                            push(&sink, UiEvent::ConsoleDone {
                                code,
                                output: output.unwrap_or_default(),
                            });
                        }
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::ConsoleDone {
                                code,
                                output: format!("Error: {}", error.message),
                            });
                        }
                        other => push(&sink, UiEvent::ConsoleDone {
                            code,
                            output: format!("Error: unexpected reply {other:?}"),
                        }),
                    },
                    Err(e) => push(&sink, UiEvent::ConsoleDone {
                        code,
                        output: format!("Error: {e}"),
                    }),
                }
            }
            Cmd::Transform(kind) => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Transform {
                    dataset,
                    op_name: kind.op_name().into(),
                    params: kind.params(),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, dataset, spoken_summary, ..
                        } => match dataset {
                            Some(info) => {
                                // Keep the host's metadata current so a
                                // later dataset switch reports the
                                // post-transform counts instead of the
                                // ones from load time.
                                if let Some(slot) = datasets.get_mut(active) {
                                    slot.1 = info.clone();
                                }
                                push(
                                    &sink,
                                    UiEvent::TransformDone {
                                        summary: spoken_summary.unwrap_or_default(),
                                        syntax,
                                        dataset: info,
                                    },
                                )
                            }
                            None => push(
                                &sink,
                                UiEvent::AnalysisFailed(
                                    "transform returned no dataset metadata".into(),
                                ),
                            ),
                        },
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::RunPlot { kind, var } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Analyze {
                    analysis: kind.analysis().into(),
                    dataset,
                    params: serde_json::json!({ "var": var }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, results, spoken_summary, ..
                        } => push(
                            &sink,
                            UiEvent::AnalysisDone {
                                syntax,
                                summary: spoken_summary.unwrap_or_default(),
                                blocks: results,
                            },
                        ),
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::AnalyzeCorrelation { x, y, method } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Analyze {
                    analysis: "correlation".into(),
                    dataset,
                    params: serde_json::json!({
                        "x": x, "y": y, "method": method,
                        "alternative": "two.sided"
                    }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, results, spoken_summary, ..
                        } => push(
                            &sink,
                            UiEvent::AnalysisDone {
                                syntax,
                                summary: spoken_summary.unwrap_or_default(),
                                blocks: results,
                            },
                        ),
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::AnalyzeChiSquare { row, col, correct } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Analyze {
                    analysis: "chisq.independence".into(),
                    dataset,
                    params: serde_json::json!({
                        "row": row, "col": col, "correct": correct
                    }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, results, spoken_summary, ..
                        } => push(
                            &sink,
                            UiEvent::AnalysisDone {
                                syntax,
                                summary: spoken_summary.unwrap_or_default(),
                                blocks: results,
                            },
                        ),
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::AnalyzeOneWayAnova { dv, group } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Analyze {
                    analysis: "anova.oneway".into(),
                    dataset,
                    params: serde_json::json!({ "dv": dv, "group": group }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, results, spoken_summary, ..
                        } => push(
                            &sink,
                            UiEvent::AnalysisDone {
                                syntax,
                                summary: spoken_summary.unwrap_or_default(),
                                blocks: results,
                            },
                        ),
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::AnalyzeRegression { dv, ivs } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Analyze {
                    analysis: "regression.linear".into(),
                    dataset,
                    params: serde_json::json!({ "dv": dv, "ivs": ivs }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, results, spoken_summary, ..
                        } => push(
                            &sink,
                            UiEvent::AnalysisDone {
                                syntax,
                                summary: spoken_summary.unwrap_or_default(),
                                blocks: results,
                            },
                        ),
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::AnalyzeDescriptives { vars, by } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Analyze {
                    analysis: "descriptives".into(),
                    dataset,
                    params: serde_json::json!({
                        "vars": vars, "by": by
                    }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, results, spoken_summary, ..
                        } => push(
                            &sink,
                            UiEvent::AnalysisDone {
                                syntax,
                                summary: spoken_summary.unwrap_or_default(),
                                blocks: results,
                            },
                        ),
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::AnalyzeFrequencies { vars } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Analyze {
                    analysis: "frequencies".into(),
                    dataset,
                    params: serde_json::json!({ "vars": vars }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax, results, spoken_summary, ..
                        } => push(
                            &sink,
                            UiEvent::AnalysisDone {
                                syntax,
                                summary: spoken_summary.unwrap_or_default(),
                                blocks: results,
                            },
                        ),
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
            Cmd::AnalyzeIndependentTTest { dv, group } => {
                let dataset = datasets.get(active).map(|(id, _)| *id).unwrap_or(0);
                let resp = sup.request(engine::protocol::Request::Analyze {
                    analysis: "t_test.independent".into(),
                    dataset,
                    params: serde_json::json!({
                        "dv": dv, "group": group,
                        "var_equal": true, "alternative": "two.sided",
                        "ci_level": 0.95
                    }),
                });
                match resp {
                    Ok(r) => match r.status {
                        engine::protocol::ResponseStatus::Done {
                            syntax,
                            results,
                            spoken_summary,
                            ..
                        } => push(
                            &sink,
                            UiEvent::AnalysisDone {
                                syntax,
                                summary: spoken_summary.unwrap_or_default(),
                                blocks: results,
                            },
                        ),
                        engine::protocol::ResponseStatus::Error { error } => {
                            push(&sink, UiEvent::AnalysisFailed(error.message))
                        }
                        other => push(
                            &sink,
                            UiEvent::AnalysisFailed(format!("unexpected reply: {other:?}")),
                        ),
                    },
                    Err(e @ EngineError::Worker { .. }) => {
                        push(&sink, UiEvent::AnalysisFailed(e.to_string()))
                    }
                    Err(e) => push(&sink, UiEvent::AnalysisFailed(e.to_string())),
                }
            }
        }
    }
}

/// Resolve Rscript + the worker script. Order: explicit env override, the
/// project-scoped R under tools/ (dev machines), then PATH.
fn resolve_worker_spec() -> Option<WorkerSpec> {
    let rscript = find_rscript()?;
    let worker_script = find_worker_script()?;
    Some(WorkerSpec::new(rscript, worker_script))
}

pub fn find_rscript() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STA_RSCRIPT") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir: Option<PathBuf> = exe.parent().map(Path::to_path_buf);
        while let Some(d) = dir {
            let candidate = d.join("tools/R/app/bin/x64/Rscript.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
            dir = d.parent().map(Path::to_path_buf);
        }
    }
    which("Rscript.exe")
}

pub fn find_worker_script() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STA_WORKER") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir: Option<PathBuf> = exe.parent().map(Path::to_path_buf);
        while let Some(d) = dir {
            let candidate = d.join("r/worker/worker.R");
            if candidate.is_file() {
                return Some(candidate);
            }
            dir = d.parent().map(Path::to_path_buf);
        }
    }
    None
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var("PATH").ok()?;
    for dir in path.split(';') {
        let candidate = Path::new(dir).join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
