// Copyright (c) 2026 Aarush Bhat
// SPDX-License-Identifier: MPL-2.0
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//! Line-delimited JSON codec for the worker protocol.
//!
//! One JSON object per line, UTF-8, terminated by `\n`. The worker flushes
//! after every line; the client reads until newline, so partial writes are
//! handled by buffering (the client uses `BufReader::read_line`).

use crate::protocol::{Request, Response};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("line exceeds maximum length of {max} bytes")]
    LineTooLong { max: usize },
}

/// Hard cap on one protocol line (a results payload can be large, but not
/// 100 MB). Protects against a runaway worker pouring bytes.
pub const MAX_LINE_BYTES: usize = 32 * 1024 * 1024;

pub fn encode_request(req: &Request) -> String {
    let mut line = serde_json::to_string(req).expect("protocol types serialize");
    line.push('\n');
    line
}

pub fn encode_response(resp: &Response) -> String {
    let mut line = serde_json::to_string(resp).expect("protocol types serialize");
    line.push('\n');
    line
}

pub fn decode_request(line: &str) -> Result<Request, CodecError> {
    if line.len() > MAX_LINE_BYTES {
        return Err(CodecError::LineTooLong {
            max: MAX_LINE_BYTES,
        });
    }
    Ok(serde_json::from_str(line)?)
}

pub fn decode_response(line: &str) -> Result<Response, CodecError> {
    if line.len() > MAX_LINE_BYTES {
        return Err(CodecError::LineTooLong {
            max: MAX_LINE_BYTES,
        });
    }
    Ok(serde_json::from_str(line)?)
}

// The generic aliases keep call sites readable without losing the type
// documentation above.
#[allow(dead_code)]
pub fn decode_line(line: &str) -> Result<Response, CodecError> {
    decode_response(line)
}

#[allow(dead_code)]
pub fn encode_line(req: &Request) -> String {
    encode_request(req)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Request, Response, ResponseStatus};

    #[test]
    fn request_line_roundtrip() {
        let req = Request::Eval {
            code: "x <- 1:3\nmean(x)".into(),
            dataset: None,
        };
        let line = encode_request(&req);
        assert!(line.ends_with('\n'));
        assert_eq!(line.lines().count(), 1, "must be exactly one line");
        let back = decode_request(line.trim_end()).unwrap();
        assert_eq!(req, back);
    }

    #[test]
    fn response_with_embedded_newlines_stays_one_line() {
        // R output contains newlines; they must be JSON-escaped so the
        // line framing holds.
        let resp = Response {
            id: Some(3),
            status: ResponseStatus::Done {
                syntax: "cat('a\nb')".into(),
                results: vec![],
                spoken_summary: None,
                output: Some("line one\nline two".into()),
                dataset: None,
            },
        };
        let line = encode_response(&resp);
        assert_eq!(line.lines().count(), 1, "newline must be escaped: {line}");
        let back = decode_response(line.trim_end()).unwrap();
        assert_eq!(resp, back);
    }

    #[test]
    fn garbage_line_is_an_error_not_a_panic() {
        assert!(decode_response("not json at all").is_err());
        assert!(decode_request("").is_err());
    }
}
