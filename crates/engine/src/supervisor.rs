// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! Crash-restart supervision around [`AnalysisClient`].
//!
//! If the worker dies, the supervisor restarts it, replays the init
//! handshake, and re-primes every dataset the GUI believes is loaded (from
//! the session files on disk, which is why datasets live in session files
//! and not only in worker memory). The request that hit the death is then
//! retried once: load/eval/analyze are idempotent reads, so a retry is
//! safe and is the behavior a user wants (the analysis they asked for
//! happens, even if the worker picked that moment to die).

use std::path::PathBuf;

use crate::client::{AnalysisClient, EngineError, WorkerSpec};
use crate::protocol::{DatasetId, Request, Response, ResponseStatus};

pub struct SupervisedClient {
    spec: WorkerSpec,
    client: Option<AnalysisClient>,
    loaded_datasets: Vec<(DatasetId, PathBuf, Option<PathBuf>)>,
    next_dataset_id: DatasetId,
    restarts: u64,
}

impl SupervisedClient {
    pub fn new(spec: WorkerSpec) -> Self {
        Self {
            spec,
            client: None,
            loaded_datasets: Vec::new(),
            next_dataset_id: 1,
            restarts: 0,
        }
    }

    /// Spawn a fresh worker and prime it. The init handshake is skipped
    /// when the caller's request IS the init (the normal cold start), so
    /// the protocol sees exactly one init per worker lifetime.
    fn restart_worker(&mut self, req: &Request) -> Result<(), EngineError> {
        let mut client = AnalysisClient::spawn(&self.spec)?;
        if !matches!(req, Request::Init { .. }) {
            client.init()?;
            // Re-prime the worker with everything the GUI thinks is loaded.
            for (_, path, meta) in &self.loaded_datasets {
                client.load_data(path, meta.as_deref())?;
            }
        }
        self.client = Some(client);
        Ok(())
    }

    pub fn request(&mut self, req: Request) -> Result<Response, EngineError> {
        // Retry once on worker death; a second consecutive death is a real
        // problem and surfaces to the caller.
        for attempt in 0..2 {
            if self.client.is_none() {
                if let Err(e) = self.restart_worker(&req) {
                    return Err(e);
                }
            }
            let result = self
                .client
                .as_mut()
                .expect("just ensured")
                .request(req.clone(), |_, _| {});
            match result {
                Ok(resp) => {
                    if attempt > 0 {
                        self.restarts += 1;
                    }
                    self.track_side_effects(&req, &resp);
                    return Ok(resp);
                }
                Err(EngineError::WorkerDied { .. }) => {
                    if let Some(client) = self.client.take() {
                        client.shutdown();
                    }
                    if attempt == 1 {
                        return Err(EngineError::WorkerDied { exit: None });
                    }
                }
                Err(other) => return Err(other),
            }
        }
        unreachable!("loop returns on every path")
    }

    /// load_data responses carry a dataset handle the GUI stores; keep the
    /// session file paths so a restarted worker can be re-primed.
    fn track_side_effects(&mut self, req: &Request, resp: &Response) {
        if let (Request::LoadData { path, meta_path }, ResponseStatus::Dataset { .. }) =
            (req, &resp.status)
        {
            let id = self.next_dataset_id;
            self.next_dataset_id += 1;
            self.loaded_datasets
                .push((id, PathBuf::from(path), meta_path.clone().map(PathBuf::from)));
        }
    }

    pub fn restarts(&self) -> u64 {
        self.restarts
    }

    pub fn shutdown(mut self) {
        if let Some(client) = self.client.take() {
            client.shutdown();
        }
    }
}
