//! # aether-performance
//!
//! Performance measurement (MTS-001 section 11): "A stable 60 FPS
//! experience is more important than a short-lived 120 FPS peak."
//!
//! * [`FrameTimeRecorder`] keeps a ring window of frame times and computes
//!   average FPS, 1% low FPS (1000 / p99 frame time), worst frame and
//!   jitter — the numbers the spec requires us to measure.
//! * [`memory_probe`] reads process memory on Linux (`/proc/self/statm` —
//!   the same mechanism works in the Android app process; iOS and future
//!   platforms report through the platform layer).
//! * [`PerfSnapshot`] is the overlay data model (FFI: C struct + JSON).
//!
//! Everything is pure math over observed data — no fabricated numbers.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Frame-time samples, milliseconds.
pub struct FrameTimeRecorder {
    window: VecDeque<f64>,
    cap: usize,
}

/// Statistics over the current window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FrameStats {
    pub fps: f64,
    pub frame_time_ms_avg: f64,
    pub one_percent_low_fps: f64,
    pub frame_time_ms_max: f64,
    /// Standard deviation of frame times (jitter).
    pub jitter_ms: f64,
    pub samples: usize,
}

impl Default for FrameTimeRecorder {
    fn default() -> Self {
        FrameTimeRecorder::new(512)
    }
}

impl FrameTimeRecorder {
    pub fn new(cap: usize) -> Self {
        FrameTimeRecorder {
            window: VecDeque::with_capacity(cap.min(4096)),
            cap: cap.clamp(8, 4096),
        }
    }

    /// Record one frame time in milliseconds (delta between presents).
    pub fn push(&mut self, frame_time_ms: f64) {
        if frame_time_ms.is_finite() && frame_time_ms >= 0.0 {
            if self.window.len() == self.cap {
                self.window.pop_front();
            }
            self.window.push_back(frame_time_ms);
        }
    }

    pub fn len(&self) -> usize {
        self.window.len()
    }

    pub fn is_empty(&self) -> bool {
        self.window.is_empty()
    }

    /// Percentile of frame times (p in 0..=100), linear interpolation.
    fn percentile(&self, p: f64) -> f64 {
        let mut v: Vec<f64> = self.window.iter().copied().collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        if v.is_empty() {
            return 0.0;
        }
        if v.len() == 1 {
            return v[0];
        }
        let idx = (p / 100.0) * (v.len() - 1) as f64;
        let lo = idx.floor() as usize;
        let hi = idx.ceil() as usize;
        let t = idx - lo as f64;
        v[lo] * (1.0 - t) + v[hi.min(v.len() - 1)] * t
    }

    pub fn stats(&self) -> Option<FrameStats> {
        if self.window.is_empty() {
            return None;
        }
        let n = self.window.len() as f64;
        let sum: f64 = self.window.iter().sum();
        let avg = sum / n;
        let mean = avg;
        let var: f64 = self
            .window
            .iter()
            .map(|t| (t - mean) * (t - mean))
            .sum::<f64>()
            / n;
        let p99 = self.percentile(99.0);
        Some(FrameStats {
            fps: 1000.0 / avg,
            frame_time_ms_avg: avg,
            one_percent_low_fps: if p99 > 0.0 { 1000.0 / p99 } else { 0.0 },
            frame_time_ms_max: self
                .window
                .iter()
                .copied()
                .fold(f64::NEG_INFINITY, f64::max),
            jitter_ms: var.sqrt(),
            samples: self.window.len(),
        })
    }
}

/// Process memory in KiB, read from /proc when on Linux (works for the
/// Android app process too). Returns `None` where unsupported — never a
/// fabricated number.
pub fn memory_rss_kb() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/self/statm").ok()?;
        let fields: Vec<&str> = text.split_whitespace().collect();
        // statm: [size] [resident] [shared] ... in pages
        let resident: u64 = fields.get(1)?.parse().ok()?;
        let page_kb = 4;
        Some(resident * page_kb)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Thermal state as reported by the platform. Desktop Linux has no unified
/// interface for app-level thermal, so it stays `Unknown` here; the
/// Android platform layer maps battery thermal status onto this enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThermalState {
    Unknown = 0,
    Nominal = 1,
    Fair = 2,
    Serious = 3,
    Critical = 4,
}

impl Default for ThermalState {
    fn default() -> Self {
        ThermalState::Unknown
    }
}

/// The overlay snapshot: exactly what MTS-001 section 11 asks the optional
/// overlay to show, and the payload of `aether_perf_snapshot`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PerfSnapshot {
    pub fps: f64,
    pub frame_time_ms_avg: f64,
    pub one_percent_low_fps: f64,
    pub frame_time_ms_max: f64,
    pub rss_kb: Option<u64>,
    pub render_distance: u32,
    pub thermal_state: ThermalState,
}

impl PerfSnapshot {
    pub fn from_stats(stats: &FrameStats, render_distance: u8) -> PerfSnapshot {
        PerfSnapshot {
            fps: stats.fps,
            frame_time_ms_avg: stats.frame_time_ms_avg,
            one_percent_low_fps: stats.one_percent_low_fps,
            frame_time_ms_max: stats.frame_time_ms_max,
            rss_kb: memory_rss_kb(),
            render_distance: render_distance as u32,
            thermal_state: ThermalState::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_60fps_math() {
        let mut rec = FrameTimeRecorder::new(128);
        for _ in 0..120 {
            rec.push(1000.0 / 60.0);
        }
        let s = rec.stats().unwrap();
        assert!((s.fps - 60.0).abs() < 0.1, "fps {}", s.fps);
        assert!((s.one_percent_low_fps - 60.0).abs() < 0.5);
        assert!((s.frame_time_ms_avg - 16.666).abs() < 0.01);
        assert!(s.jitter_ms < 0.01);
    }

    #[test]
    fn one_percent_low_captures_the_worst_tail() {
        let mut rec = FrameTimeRecorder::new(128);
        // 95 frames at 16.7ms and 5 stutters at 100ms (>1% of 100 samples)
        for _ in 0..95 {
            rec.push(16.7);
        }
        for _ in 0..5 {
            rec.push(100.0);
        }
        let s = rec.stats().unwrap();
        assert!(s.fps > 40.0 && s.fps < 55.0, "avg fps {}", s.fps);
        // the p99 lands inside the stutter cluster -> 1% low ~10fps
        assert!(
            (s.one_percent_low_fps - 10.0).abs() < 1.0,
            "1% low {}",
            s.one_percent_low_fps
        );
        assert!((s.frame_time_ms_max - 100.0).abs() < 1e-9);
    }

    #[test]
    fn window_is_bounded() {
        let mut rec = FrameTimeRecorder::new(16);
        for i in 0..100 {
            rec.push(i as f64);
        }
        assert_eq!(rec.len(), 16);
        // the oldest samples are gone: max is the newest value
        let s = rec.stats().unwrap();
        assert_eq!(s.frame_time_ms_max, 99.0);
    }

    #[test]
    fn nonfinite_samples_are_dropped() {
        let mut rec = FrameTimeRecorder::new(8);
        rec.push(f64::NAN);
        rec.push(f64::INFINITY);
        rec.push(16.7);
        assert_eq!(rec.len(), 1);
    }

    #[test]
    fn empty_recorder_has_no_stats() {
        let rec = FrameTimeRecorder::new(64);
        assert!(rec.stats().is_none());
    }

    #[test]
    fn memory_probe_on_linux_is_real() {
        // This test runs on the Linux build host; asserts a plausible
        // nonzero RSS for our own process.
        if let Some(kb) = memory_rss_kb() {
            assert!(kb > 1024, "rss {} KiB implausibly small", kb);
            assert!(kb < 4 * 1024 * 1024);
        }
    }
}
