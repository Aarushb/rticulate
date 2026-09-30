//! stataccess engine: the client half of the R worker protocol.
//!
//! The worker is a persistent R process speaking line-delimited JSON over
//! stdin/stdout (protocol v1, `docs/TECHNICAL_SPEC.md` section 4). This
//! crate owns the message types, the codec, the client (spawn, request
//! queue, progress streaming), and crash-restart supervision. It never
//! contains statistics and never writes R code: the worker builds the call
//! and returns it, so the code shown to the user is the code that ran.

pub mod client;
pub mod codec;
pub mod protocol;
pub mod supervisor;

pub use client::AnalysisClient;
pub use codec::{decode_line, encode_line};
pub use protocol::{AnalysisId, DatasetId, Request, Response, ResultBlock};
pub use supervisor::SupervisedClient;
