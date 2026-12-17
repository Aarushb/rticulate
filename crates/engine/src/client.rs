// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! Synchronous client for the persistent R worker.
//!
//! One request in flight at a time (R executes sequentially by design); the
//! queueing lives in the UI layer. Calls block on the response and may run
//! long, so the app invokes them from a worker thread and posts results to
//! the GUI thread. Progress lines stream through a callback on the way.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::codec::{decode_response, encode_request};
use crate::protocol::{
    DatasetInfo, EngineInfo, Request, RequestId, Response, ResponseStatus,
};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("worker process died (exit {exit:?})")]
    WorkerDied { exit: Option<i32> },
    #[error("codec: {0}")]
    Codec(#[from] crate::codec::CodecError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("worker error [{code}]: {message}")]
    Worker { code: String, message: String },
    #[error("protocol violation: {0}")]
    Protocol(String),
}

pub struct AnalysisClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: RequestId,
}

/// Where to find the R worker. The app resolves these once at startup.
#[derive(Debug, Clone)]
pub struct WorkerSpec {
    pub rscript: PathBuf,
    pub worker_script: PathBuf,
    pub env: Vec<(String, String)>,
}

impl WorkerSpec {
    pub fn new(rscript: impl Into<PathBuf>, worker_script: impl Into<PathBuf>) -> Self {
        Self {
            rscript: rscript.into(),
            worker_script: worker_script.into(),
            env: Vec::new(),
        }
    }
}

impl AnalysisClient {
    /// Spawn the R worker with `--vanilla` (no user profile, no saved
    /// workspace) so sessions are reproducible and startup is clean.
    pub fn spawn(spec: &WorkerSpec) -> std::io::Result<Self> {
        let mut child = Command::new(&spec.rscript)
            .arg("--vanilla")
            .arg(&spec.worker_script)
            .envs(spec.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take().ok_or_else(|| {
            std::io::Error::other("worker stdin unavailable")
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            std::io::Error::other("worker stdout unavailable")
        })?;
        Ok(Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
        })
    }

    fn send(&mut self, req: &Request, id: RequestId) -> Result<(), EngineError> {
        let line = match req {
            // Every request except init carries an id on the wire.
            Request::Shutdown | Request::Init { .. } => encode_request(req),
            other => request_line(other, id),
        };
        self.stdin.write_all(line.as_bytes())?;
        self.stdin.flush()?;
        Ok(())
    }

    /// Send a request and block until its matching response arrives.
    /// Progress lines for this request are passed to `on_progress`; lines
    /// for other (stale) requests are dropped, though one-request-at-a-time
    /// operation makes that a defensive case only.
    pub fn request(
        &mut self,
        req: Request,
        mut on_progress: impl FnMut(String, f64),
    ) -> Result<Response, EngineError> {
        let id = self.next_id;
        self.next_id += 1;
        // init/shutdown go over the wire without an id, so their response
        // legitimately arrives id-less.
        let expects_id = !matches!(req, Request::Init { .. } | Request::Shutdown);
        self.send(&req, id)?;

        let mut line = String::new();
        loop {
            line.clear();
            let n = self.stdout.read_line(&mut line)?;
            if n == 0 {
                return Err(EngineError::WorkerDied {
                    exit: self.child.try_wait()?.map(|s| s.code().unwrap_or(-1)),
                });
            }
            let resp = decode_response(line.trim_end())?;
            match resp.id {
                Some(got) if got == id => return Ok(resp),
                None if !expects_id => return Ok(resp),
                // Id-less lines for id-bearing requests are progress for
                // that request (the worker emits them before done).
                None => match &resp.status {
                    ResponseStatus::Progress { step, pct } => on_progress(step.clone(), *pct),
                    other => {
                        return Err(EngineError::Protocol(format!(
                            "id-less response for request {id}: {other:?}"
                        )))
                    }
                },
                Some(_) => continue, // stale; drop
            }
        }
    }

    /// Handshake. Returns the worker's engine info (R version, pinned
    /// package versions, capability list).
    pub fn init(&mut self) -> Result<EngineInfo, EngineError> {
        let resp = self.request(Request::Init { v: 1 }, |_, _| {})?;
        match resp.status {
            ResponseStatus::InitOk { engine } => Ok(engine),
            ResponseStatus::Error { error } => Err(EngineError::Worker {
                code: error.code,
                message: error.message,
            }),
            other => Err(EngineError::Protocol(format!(
                "expected init_ok, got {other:?}"
            ))),
        }
    }

    /// Load a CSV (optionally with a JSON metadata sidecar) into the
    /// worker's session; the returned info drives the data grid model.
    pub fn load_data(
        &mut self,
        path: &Path,
        meta_path: Option<&Path>,
    ) -> Result<DatasetInfo, EngineError> {
        let resp = self.request(
            Request::LoadData {
                path: path.to_string_lossy().into_owned(),
                meta_path: meta_path.map(|p| p.to_string_lossy().into_owned()),
            },
            |_, _| {},
        )?;
        match resp.status {
            ResponseStatus::Dataset { dataset } => Ok(dataset),
            ResponseStatus::Error { error } => Err(EngineError::Worker {
                code: error.code,
                message: error.message,
            }),
            other => Err(EngineError::Protocol(format!(
                "expected dataset, got {other:?}"
            ))),
        }
    }

    /// Evaluate user-typed R. Returns captured console output.
    pub fn eval(&mut self, code: &str) -> Result<String, EngineError> {
        let resp = self.request(
            Request::Eval {
                code: code.into(),
                dataset: None,
            },
            |_, _| {},
        )?;
        match resp.status {
            ResponseStatus::Done { output, .. } => Ok(output.unwrap_or_default()),
            ResponseStatus::Error { error } => Err(EngineError::Worker {
                code: error.code,
                message: error.message,
            }),
            other => Err(EngineError::Protocol(format!(
                "expected done, got {other:?}"
            ))),
        }
    }

    /// Run a transform (sort/filter/compute/...) on a loaded dataset.
    /// Returns the generated syntax and the updated dataset metadata.
    pub fn transform(
        &mut self,
        dataset: u64,
        op_name: &str,
        params: serde_json::Value,
    ) -> Result<(String, Option<crate::protocol::DatasetInfo>), EngineError> {
        let resp = self.request(
            Request::Transform {
                dataset,
                op_name: op_name.into(),
                params,
            },
            |_, _| {},
        )?;
        match resp.status {
            ResponseStatus::Done { syntax, dataset, .. } => Ok((syntax, dataset)),
            ResponseStatus::Error { error } => Err(EngineError::Worker {
                code: error.code,
                message: error.message,
            }),
            other => Err(EngineError::Protocol(format!(
                "expected done, got {other:?}"
            ))),
        }
    }

    pub fn shutdown(mut self) {
        let _ = self.send(&Request::Shutdown, 0);
        let _ = self.stdin.flush();
        // Close stdin so a worker blocked on read returns and exits; then
        // reap it.
        drop(self.stdin);
        let _ = self.child.wait();
    }
}

fn request_line(req: &Request, id: RequestId) -> String {
    // Request has no id field on the Rust side (it is a wire detail); the
    // id is injected into the serialized object: {"id": N, "op": ...}.
    let mut value = serde_json::to_value(req).expect("protocol types serialize");
    if let serde_json::Value::Object(ref mut map) = value {
        map.insert("id".into(), serde_json::json!(id));
    }
    let mut line = serde_json::to_string(&value).expect("id injection keeps the shape");
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_injection_preserves_op() {
        let req = Request::Eval {
            code: "1+1".into(),
            dataset: None,
        };
        let line = request_line(&req, 7);
        let v: serde_json::Value = serde_json::from_str(line.trim_end()).unwrap();
        assert_eq!(v["id"], 7);
        assert_eq!(v["op"], "eval");
        assert_eq!(v["code"], "1+1");
    }
}
