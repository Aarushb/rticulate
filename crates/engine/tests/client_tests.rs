// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! Engine integration tests against the scripted mock worker. These prove
//! the client, codec, and supervisor behave correctly on the wire without
//! needing R installed. The real R worker gets its own golden-file tests
//! (`tests/engine/golden/`), which run wherever R exists.

use engine::client::{AnalysisClient, EngineError, WorkerSpec};
use engine::protocol::{Request, ResponseStatus};
use engine::supervisor::SupervisedClient;

fn mock_spec() -> WorkerSpec {
    WorkerSpec::new(env!("CARGO_BIN_EXE_mock_worker"), "unused")
}

#[test]
fn init_handshake_returns_engine_info() {
    let mut client = AnalysisClient::spawn(&mock_spec()).unwrap();
    let info = client.init().unwrap();
    assert_eq!(info.r, "mock-4.5.1");
    assert!(info.capabilities.contains(&"t_test.independent".to_string()));
    client.shutdown();
}

#[test]
fn eval_echoes_code_in_output() {
    let mut client = AnalysisClient::spawn(&mock_spec()).unwrap();
    client.init().unwrap();
    let output = client.eval("mean(1:3)").unwrap();
    assert_eq!(output, "[mock] evaluated: mean(1:3)");
    client.shutdown();
}

#[test]
fn eval_targets_the_requested_dataset_handle() {
    let mut client = AnalysisClient::spawn(&mock_spec()).unwrap();
    client.init().unwrap();
    let resp = client
        .request(
            Request::Eval {
                code: "mean(df$extra)".into(),
                dataset: Some(2),
            },
            |_, _| {},
        )
        .unwrap();
    match resp.status {
        ResponseStatus::Done { output, .. } => {
            // The mock echoes the handle back, proving the field survives
            // the wire; the real worker binds df to it (golden-tested).
            assert_eq!(
                output.as_deref(),
                Some("[mock] evaluated: mean(df$extra) on dataset 2")
            );
        }
        other => panic!("expected done, got {other:?}"),
    }
    client.shutdown();
}

#[test]
fn analyze_streams_progress_before_done() {
    let mut client = AnalysisClient::spawn(&mock_spec()).unwrap();
    client.init().unwrap();
    let mut progress: Vec<(String, f64)> = Vec::new();
    let resp = client
        .request(
            Request::Analyze {
                analysis: "t_test.independent".into(),
                dataset: 1,
                params: serde_json::json!({}),
            },
            |step, pct| progress.push((step, pct)),
        )
        .unwrap();
    match resp.status {
        ResponseStatus::Done { syntax, .. } => {
            assert_eq!(syntax, "stats::t.test(score ~ group)")
        }
        other => panic!("expected done, got {other:?}"),
    }
    assert_eq!(progress, vec![("assumption_checks".to_string(), 50.0)]);
    client.shutdown();
}

#[test]
fn worker_death_surfaces_as_error() {
    let mut spec = mock_spec();
    spec.env.push(("MOCK_CRASH_AFTER".into(), "1".into()));
    let mut client = AnalysisClient::spawn(&spec).unwrap();
    client.init().unwrap(); // crash_after=1: this answer is the crash point
    match client.eval("1+1") {
        Err(EngineError::WorkerDied { .. }) => {} // expected
        other => panic!("expected WorkerDied, got {other:?}"),
    }
}

#[test]
fn supervisor_recovers_after_crash() {
    let mut spec = mock_spec();
    spec.env.push(("MOCK_CRASH_AFTER".into(), "2".into()));
    let mut sup = SupervisedClient::new(spec);
    sup.request(Request::Init { v: 1 }).unwrap(); // answers 1
    sup.request(Request::Eval {
        code: "a".into(),
        dataset: None,
    })
    .unwrap(); // answers 2
    // Next request hits a dead worker; the supervisor restarts, re-inits,
    // retries, and succeeds.
    let resp = sup
        .request(Request::Eval {
            code: "b".into(),
            dataset: None,
        })
        .expect("supervisor should recover");
    match resp.status {
        ResponseStatus::Done { output, .. } => {
            assert_eq!(output.as_deref(), Some("[mock] evaluated: b"))
        }
        other => panic!("expected done, got {other:?}"),
    }
    assert_eq!(sup.restarts(), 1);
    sup.shutdown();
}
