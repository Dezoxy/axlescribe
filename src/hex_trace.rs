//! Offline inspection of timestamped HEX USB HID events in Wine logs.

mod event;

use std::fmt;

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct TraceReport {
    pub schema_version: u8,
    pub source: &'static str,
    pub complete: bool,
    pub summary: TraceSummary,
    pub events: Vec<TraceEvent>,
    pub warnings: Vec<TraceWarning>,
}

#[derive(Debug, Default, Serialize)]
pub struct TraceSummary {
    pub opens: usize,
    pub removals: usize,
    pub inputs: usize,
    pub outputs: usize,
    pub feature_reads: usize,
    pub feature_writes: usize,
    pub nonzero_results: usize,
    pub queue_rejections: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longest_input_gap_ms: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct TraceEvent {
    pub line: usize,
    pub timestamp_ms: u64,
    #[serde(flatten)]
    pub event: Event,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_gap_ms: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct TraceWarning {
    pub line: usize,
    pub message: &'static str,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Open {
        result: u32,
    },
    Remove,
    Input {
        length: u32,
        result: u32,
        queued: bool,
    },
    Output {
        length: u32,
        result: u32,
    },
    FeatureRead {
        requested: u32,
        returned: u32,
        result: u32,
    },
    FeatureWrite {
        length: u32,
        result: u32,
    },
}

/// Parse captured events from a bounded Wine trace, retaining file order.
pub fn parse(bytes: &[u8]) -> Result<TraceReport, &'static str> {
    if bytes.len() > crate::autoscan::MAX_BYTES {
        return Err("trace exceeds the 16 MiB input limit");
    }

    let mut report = TraceReport {
        schema_version: 1,
        source: "wine_badraxusb_trace",
        complete: true,
        summary: TraceSummary::default(),
        events: Vec::new(),
        warnings: Vec::new(),
    };
    let mut last_input = None;
    let mut last_timestamp = None;

    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    for (index, bytes) in bytes.split(|&byte| byte == b'\n').enumerate() {
        let line = index + 1;
        // Parse each line separately because unrelated Wine output can contain
        // bytes outside UTF-8. The event grammar uses ASCII tokens.
        let row = String::from_utf8_lossy(bytes);
        let (timestamp_ms, event) = match event::parse_line(row.trim_end_matches('\r')) {
            Ok(Some(event)) => event,
            Ok(None) => continue,
            Err(message) => {
                report.warnings.push(TraceWarning { line, message });
                last_input = None;
                continue;
            }
        };

        if last_timestamp.is_some_and(|previous| timestamp_ms < previous) {
            report.warnings.push(TraceWarning {
                line,
                message: "timestamp moved backwards",
            });
            last_input = None;
        }
        last_timestamp = Some(timestamp_ms);

        let summary = &mut report.summary;
        let mut input_gap_ms = None;
        let result = match event {
            Event::Open { result } => {
                summary.opens += 1;
                last_input = None;
                result
            }
            Event::Remove => {
                summary.removals += 1;
                last_input = None;
                0
            }
            Event::Input { result, queued, .. } => {
                summary.inputs += 1;
                summary.queue_rejections += usize::from(!queued);
                if let Some(previous) = last_input.replace(timestamp_ms) {
                    let gap = timestamp_ms - previous;
                    input_gap_ms = Some(gap);
                    summary.longest_input_gap_ms = summary.longest_input_gap_ms.max(input_gap_ms);
                }
                result
            }
            Event::Output { result, .. } => {
                summary.outputs += 1;
                result
            }
            Event::FeatureRead { result, .. } => {
                summary.feature_reads += 1;
                result
            }
            Event::FeatureWrite { result, .. } => {
                summary.feature_writes += 1;
                result
            }
        };
        summary.nonzero_results += usize::from(result != 0);

        report.events.push(TraceEvent {
            line,
            timestamp_ms,
            event,
            input_gap_ms,
        });
    }

    if report.events.is_empty() {
        return Err("no captured HEX USB HID events");
    }
    report.complete = report.warnings.is_empty();
    Ok(report)
}

impl fmt::Display for TraceReport {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let summary = &self.summary;
        writeln!(
            out,
            "HEX USB HID trace ({})",
            if self.complete { "complete" } else { "partial" }
        )?;
        writeln!(
            out,
            "Opens: {}, removals: {}, inputs: {}, outputs: {}, feature reads: {}, feature writes: {}",
            summary.opens,
            summary.removals,
            summary.inputs,
            summary.outputs,
            summary.feature_reads,
            summary.feature_writes,
        )?;
        writeln!(
            out,
            "Nonzero results: {}, queue rejections: {}",
            summary.nonzero_results, summary.queue_rejections
        )?;
        match summary.longest_input_gap_ms {
            Some(gap) => writeln!(out, "Longest measured input gap: {gap} ms")?,
            None => writeln!(out, "Longest measured input gap: unavailable")?,
        }
        writeln!(out)?;
        for row in &self.events {
            write!(
                out,
                "Line {} at {} ms: {}",
                row.line, row.timestamp_ms, row.event
            )?;
            if let Some(gap) = row.input_gap_ms {
                write!(out, ", input gap {gap} ms")?;
            }
            writeln!(out)?;
        }
        for warning in &self.warnings {
            writeln!(out, "Warning on line {}: {}", warning.line, warning.message)?;
        }
        Ok(())
    }
}

impl fmt::Display for Event {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open { result } => write!(out, "open, result 0x{result:08X}"),
            Self::Remove => write!(out, "remove"),
            Self::Input {
                length,
                result,
                queued,
            } => write!(
                out,
                "input, {length} bytes, result 0x{result:08X}, queued={queued}"
            ),
            Self::Output { length, result } => {
                write!(out, "output, {length} bytes, result 0x{result:08X}")
            }
            Self::FeatureRead {
                requested,
                returned,
                result,
            } => write!(
                out,
                "feature read, {requested} bytes requested, {returned} returned, result 0x{result:08X}"
            ),
            Self::FeatureWrite { length, result } => {
                write!(out, "feature write, {length} bytes, result 0x{result:08X}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_gaps_cross_unrelated_rows_but_reset_at_capture_boundaries() {
        let report = parse(
            b"1.000:004a:trace:badraxusb:callback input length=64 result=0x00000000 queued=1\r\n\
              \xFF unrelated Wine output\r\n\
              1.000:004a:trace:badraxusb:callback input length=64 result=0x00000000 queued=1\n\
              1.010:004a:trace:badraxusb:callback output length=64 result=0xe00002c2\n\
              1.020:004a:trace:badraxusb:callback input length=64 result=0x00000000 queued=0\n\
              1.021:004a:trace:badraxusb:callback input length=invalid result=0x00000000 queued=1\n\
              1.100:004a:trace:badraxusb:callback input length=64 result=0x00000000 queued=1\n\
              1.200:004a:trace:badraxusb:callback open result=0x00000000\n\
              1.300:004a:trace:badraxusb:callback input length=64 result=0x00000000 queued=1\n\
              1.400:004a:trace:badraxusb:callback remove\n\
              1.500:004a:trace:badraxusb:callback input length=64 result=0x00000000 queued=1\n\
              1.025:004a:trace:badraxusb:callback input length=64 result=0x00000000 queued=1\n\
              1.026:004a:trace:badraxusb:callback input length=64 result=0x00000000 queued=1",
        )
        .unwrap();

        let inputs = report
            .events
            .iter()
            .filter(|row| matches!(row.event, Event::Input { .. }))
            .map(|row| (row.line, row.input_gap_ms))
            .collect::<Vec<_>>();
        assert_eq!(
            inputs,
            [
                (1, None),
                (3, Some(0)),
                (5, Some(20)),
                (7, None),
                (9, None),
                (11, None),
                (12, None),
                (13, Some(1)),
            ]
        );
        assert!(!report.complete);
        assert_eq!(report.summary.longest_input_gap_ms, Some(20));
        assert_eq!(report.summary.nonzero_results, 1);
        assert_eq!(report.summary.queue_rejections, 1);
        assert_eq!(report.warnings.len(), 2);
        assert_eq!(report.warnings[0].line, 6);
        assert_eq!(report.warnings[1].line, 12);
    }

    #[test]
    fn device_failures_are_complete_observations() {
        let report =
            parse(b"\xEF\xBB\xBF1.000:004a:trace:badraxusb:callback open result=0xe00002c2")
                .unwrap();
        assert!(report.complete);
        assert_eq!(report.summary.nonzero_results, 1);
        assert_eq!(report.summary.longest_input_gap_ms, None);
        assert!(report.to_string().contains("result 0xE00002C2"));
    }

    #[test]
    fn rejects_oversized_input_and_noise_without_events() {
        assert!(parse(&vec![0; crate::autoscan::MAX_BYTES + 1]).is_err());
        assert!(parse(b"\xFF unrelated Wine output\n").is_err());
    }
}
