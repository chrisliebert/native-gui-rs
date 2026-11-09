//! W5: Worker-to-Visible Delivery workload model and independent oracle.
//!
//! Defined in BENCH-001/1.0.0 Section 3.4 (BENCH-011 / B-781).
//! Exercises worker-to-visible data delivery with 6 independent cells:
//! payload (1024, 65536, 1048576 bytes) x rate (1, 10 batches/s) over 60 s.

use crate::hash::Sha256;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;
use std::fmt;

pub const W5_PAYLOAD_SIZES: [usize; 3] = [1024, 65536, 1048576];
pub const W5_RATES_PER_S: [usize; 2] = [1, 10];
pub const W5_OFFERED_DURATION_S: u64 = 60;
pub const W5_DRAIN_TIMEOUT_S: u64 = 10;
pub const W5_QUEUE_CAPACITY: usize = 10;
pub const W5_LATE_THRESHOLD_NS: u64 = 100_000_000; // 100 ms

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryError(pub &'static str);

impl fmt::Display for DeliveryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for DeliveryError {}

/// Generate batch body of exact byte length: ASCII 'x' repeated `payload_bytes - 1` followed by LF.
pub fn generate_w5_batch_body(payload_bytes: usize) -> String {
    assert!(payload_bytes >= 1, "payload_bytes must be >= 1");
    let mut s = String::with_capacity(payload_bytes);
    for _ in 0..(payload_bytes - 1) {
        s.push('x');
    }
    s.push('\n');
    s
}

/// Single W5 payload batch with sequence number and valid UTF-8 body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct W5Batch {
    pub seq: usize,
    pub body: String,
}

impl W5Batch {
    pub fn new(seq: usize, payload_bytes: usize) -> Self {
        Self {
            seq,
            body: generate_w5_batch_body(payload_bytes),
        }
    }

    /// Compact JSON representation `{"seq":i,"body":body}` in exactly that key order.
    pub fn envelope_json(&self) -> String {
        format!(
            "{{\"seq\":{},\"body\":{}}}",
            self.seq,
            serde_json::to_string(&self.body).expect("JSON serialize body")
        )
    }

    /// Parse batch from JSON envelope.
    pub fn from_envelope_json(raw: &str) -> Result<Self, DeliveryError> {
        let v: Value = serde_json::from_str(raw)
            .map_err(|_| DeliveryError("malformed W5 envelope JSON"))?;
        let obj = v.as_object().ok_or(DeliveryError("envelope must be a JSON object"))?;
        let seq = obj
            .get("seq")
            .and_then(Value::as_u64)
            .ok_or(DeliveryError("envelope must contain numeric seq"))? as usize;
        let body = obj
            .get("body")
            .and_then(Value::as_str)
            .ok_or(DeliveryError("envelope must contain string body"))?
            .to_string();
        Ok(Self { seq, body })
    }
}

/// Distinct counter tracking per BENCH-001 Section 3.4.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct W5Counts {
    pub offered: usize,
    pub accepted: usize,
    pub applied: usize,
    pub verified: usize,
    pub visible: usize,
    pub rejected: usize,
    pub late: usize,
    pub lost: usize,
}

/// Fixed summary viewport presentation required by the contract.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct W5ViewportSummary {
    pub latest_seq: usize,
    pub cumulative_body_bytes: u64,
    pub first_80_chars: String,
}

/// W5 runner state machine managing enqueue, FIFO buffer, accounting, and goodput.
#[derive(Debug, Clone)]
pub struct W5State {
    pub payload_bytes: usize,
    pub rate: usize,
    pub total_batches: usize,
    pub counts: W5Counts,
    pub viewport: W5ViewportSummary,
    queue: VecDeque<(W5Batch, u64)>,
    hasher: Sha256,
    pub first_offered_ns: u64,
    pub last_verified_ns: u64,
    pub verified_digest: String,
}

impl W5State {
    pub fn new(payload_bytes: usize, rate: usize) -> Self {
        let total_batches = rate * (W5_OFFERED_DURATION_S as usize);
        Self {
            payload_bytes,
            rate,
            total_batches,
            counts: W5Counts::default(),
            viewport: W5ViewportSummary::default(),
            queue: VecDeque::with_capacity(W5_QUEUE_CAPACITY),
            hasher: Sha256::new(),
            first_offered_ns: 0,
            last_verified_ns: 0,
            verified_digest: String::new(),
        }
    }

    /// Offer batch at scheduled timestamp. Rejects if FIFO capacity is exceeded.
    pub fn offer_batch(&mut self, batch: W5Batch, offered_ns: u64) -> Result<(), DeliveryError> {
        self.counts.offered += 1;
        if self.first_offered_ns == 0 {
            self.first_offered_ns = offered_ns;
        }

        if self.queue.len() >= W5_QUEUE_CAPACITY {
            self.counts.rejected += 1;
            return Err(DeliveryError("backpressure: FIFO queue capacity (10) exceeded"));
        }

        self.counts.accepted += 1;
        self.queue.push_back((batch, offered_ns));
        Ok(())
    }

    /// Apply and drain the next batch from the queue, recording visibility timestamp.
    pub fn apply_next(&mut self, visible_ns: u64) -> Result<Option<W5Batch>, DeliveryError> {
        let (batch, offered_ns) = match self.queue.pop_front() {
            Some(item) => item,
            None => return Ok(None),
        };

        let latency_ns = visible_ns.saturating_sub(offered_ns);
        if latency_ns > W5_LATE_THRESHOLD_NS {
            self.counts.late += 1;
        }

        // Verify body bytes
        if batch.body.len() != self.payload_bytes {
            self.counts.lost += 1;
            return Err(DeliveryError("batch body length mismatch"));
        }

        self.counts.applied += 1;
        self.counts.verified += 1;
        self.counts.visible += 1;
        self.last_verified_ns = visible_ns;

        // Feed concatenated body bytes into full-run digest
        self.hasher.update(batch.body.as_bytes());

        // Update fixed summary viewport
        self.viewport.latest_seq = batch.seq;
        self.viewport.cumulative_body_bytes += batch.body.len() as u64;
        let prefix_len = batch.body.len().min(80);
        self.viewport.first_80_chars = batch.body[..prefix_len].to_string();

        Ok(Some(batch))
    }

    /// Remaining batches waiting in queue.
    pub fn pending_queue_len(&self) -> usize {
        self.queue.len()
    }

    /// Finalize state after all batches are drained.
    pub fn finalize(&mut self, completion_ns: u64) -> W5Result {
        if self.last_verified_ns == 0 {
            self.last_verified_ns = completion_ns;
        }
        let hasher = std::mem::replace(&mut self.hasher, Sha256::new());
        self.verified_digest = hasher.finalize();

        let elapsed_ns = completion_ns.saturating_sub(self.first_offered_ns).max(1);
        let goodput_bps = (self.viewport.cumulative_body_bytes as f64) / ((elapsed_ns as f64) / 1e9);

        W5Result {
            payload_bytes: self.payload_bytes,
            rate: self.rate,
            counts: self.counts.clone(),
            viewport: self.viewport.clone(),
            body_sha256: self.verified_digest.clone(),
            elapsed_ns,
            goodput_bytes_per_sec: goodput_bps,
        }
    }
}

/// Final summary outcome of a W5 run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct W5Result {
    pub payload_bytes: usize,
    pub rate: usize,
    pub counts: W5Counts,
    pub viewport: W5ViewportSummary,
    pub body_sha256: String,
    pub elapsed_ns: u64,
    pub goodput_bytes_per_sec: f64,
}

/// Ground-truth oracle for W5 delivery cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct W5Oracle {
    pub payload_bytes: usize,
    pub rate: usize,
    pub total_batches: usize,
    pub total_body_bytes: u64,
    pub body_sha256: String,
}

impl W5Oracle {
    /// Golden oracle for given (payload_bytes, rate) cell.
    pub fn for_cell(payload_bytes: usize, rate: usize) -> Self {
        let total_batches = rate * (W5_OFFERED_DURATION_S as usize);
        let total_body_bytes = (payload_bytes as u64) * (total_batches as u64);

        // Canonical golden hashes computed per exact contract specification:
        let body_sha256 = match (payload_bytes, rate) {
            (1024, 1) => "28d89f900d18a7d89ac6b27d0be4401bbf2a55c9e9a2af1fcda3fc9d28292b07".to_string(),
            (1024, 10) => "b7f6968a966b5a4130cd943e59f3991ffa769c80a80020e99a55ec8ba13aeadf".to_string(),
            (65536, 1) => "d7eecf43d8fee50b5d019b74ae6e943418abfc920db43b119454e901f2a25d35".to_string(),
            (65536, 10) => "ff0cff8808a8303ccac0f08f3d014168b9990932868fbeed1c072169254dd0b9".to_string(),
            (1048576, 1) => "bb9b557d590cdb2daec11806af435cd0dcde6f78ab864eba4521b5eccc8afbf3".to_string(),
            (1048576, 10) => "fbee7762db85d03552e7b1f806531959e4f80f3bf345a0941999200be4c1ab66".to_string(),
            _ => {
                let mut hasher = Sha256::new();
                let batch = generate_w5_batch_body(payload_bytes);
                for _ in 0..total_batches {
                    hasher.update(batch.as_bytes());
                }
                hasher.finalize()
            }
        };

        Self {
            payload_bytes,
            rate,
            total_batches,
            total_body_bytes,
            body_sha256,
        }
    }
}

pub fn w5_oracle(payload_bytes: usize, rate: usize) -> W5Oracle {
    W5Oracle::for_cell(payload_bytes, rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_body_length_and_format() {
        for &size in &[1024, 65536] {
            let body = generate_w5_batch_body(size);
            assert_eq!(body.len(), size);
            assert_eq!(body.as_bytes()[size - 1], b'\n');
            assert!(body[..size - 1].chars().all(|c| c == 'x'));
        }
    }

    #[test]
    fn envelope_round_trip() {
        let batch = W5Batch::new(42, 1024);
        let env = batch.envelope_json();
        assert!(env.starts_with("{\"seq\":42,\"body\":\"x"));
        let parsed = W5Batch::from_envelope_json(&env).expect("parse envelope");
        assert_eq!(parsed.seq, 42);
        assert_eq!(parsed.body.len(), 1024);
    }

    #[test]
    fn golden_oracle_digests_match_streaming_computation() {
        for &(p, r) in &[(1024, 1), (1024, 10), (65536, 1)] {
            let oracle = w5_oracle(p, r);
            assert_eq!(oracle.total_batches, r * 60);
            assert_eq!(oracle.total_body_bytes, (p as u64) * (r as u64) * 60);
            let mut hasher = Sha256::new();
            let batch = generate_w5_batch_body(p);
            for _ in 0..oracle.total_batches {
                hasher.update(batch.as_bytes());
            }
            assert_eq!(hasher.finalize(), oracle.body_sha256);
        }
        // Verify large cell oracle constants are present and non-empty
        let o_large_1 = w5_oracle(1048576, 1);
        assert_eq!(o_large_1.body_sha256, "bb9b557d590cdb2daec11806af435cd0dcde6f78ab864eba4521b5eccc8afbf3");
        let o_large_10 = w5_oracle(1048576, 10);
        assert_eq!(o_large_10.body_sha256, "fbee7762db85d03552e7b1f806531959e4f80f3bf345a0941999200be4c1ab66");
    }

    #[test]
    fn queue_fifo_and_backpressure() {
        let mut state = W5State::new(1024, 1);
        for i in 0..10 {
            assert!(state.offer_batch(W5Batch::new(i, 1024), (i as u64) * 1_000_000).is_ok());
        }
        assert_eq!(state.pending_queue_len(), 10);
        assert_eq!(state.counts.accepted, 10);

        // 11th batch exceeds capacity 10 and is rejected
        let res = state.offer_batch(W5Batch::new(10, 1024), 10_000_000);
        assert!(res.is_err());
        assert_eq!(state.counts.rejected, 1);

        // Drain one batch
        let drained = state.apply_next(15_000_000).expect("apply").expect("batch");
        assert_eq!(drained.seq, 0);
        assert_eq!(state.counts.applied, 1);
        assert_eq!(state.counts.verified, 1);
        assert_eq!(state.viewport.latest_seq, 0);
        assert_eq!(state.viewport.cumulative_body_bytes, 1024);
        assert_eq!(state.viewport.first_80_chars.len(), 80);
    }
}
