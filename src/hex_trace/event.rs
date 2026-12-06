use super::Event;

pub(super) fn parse_line(line: &str) -> Result<Option<(u64, Event)>, &'static str> {
    let line = line.trim_end_matches('\r');
    let Some((prefix, entry)) = line.split_once("trace:badraxusb") else {
        return Ok(None);
    };
    // Only the channel field can identify a trace row. An extra delimiter
    // before "trace" still leaves the channel recognizable for validation.
    let header = prefix.trim_end_matches(':');
    let separators = header.matches(':').count();
    if separators > 1
        || (header.contains(char::is_whitespace) && (separators == 0 || !prefix.ends_with(':')))
    {
        return Ok(None);
    }
    let entry = match entry.strip_prefix(':') {
        Some(entry) => entry,
        None if entry.is_empty() => return Err("missing USB trace message"),
        None => return Ok(None),
    };

    let prefix = prefix.strip_suffix(':').ok_or("invalid USB trace prefix")?;
    let (timestamp, thread) = prefix.split_once(':').ok_or("invalid USB trace prefix")?;
    if thread.is_empty() || !thread.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid USB trace thread");
    }

    let timestamp = parse_timestamp(timestamp).ok_or("invalid USB trace timestamp")?;
    let (function, message) = entry.split_once(' ').ok_or("missing USB trace message")?;
    if function.is_empty()
        || !function
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err("invalid USB trace function");
    }

    let mut fields = message.split(' ');
    let event = match fields.next() {
        Some("open") => Event::Open {
            result: parse_result(fields.next())?,
        },
        Some("remove") => Event::Remove,
        Some("input") => Event::Input {
            length: parse_size(fields.next(), "length=")?,
            result: parse_result(fields.next())?,
            queued: match fields.next() {
                Some("queued=0") => false,
                Some("queued=1") => true,
                _ => return Err("invalid USB trace queue status"),
            },
        },
        Some("output") => Event::Output {
            length: parse_size(fields.next(), "length=")?,
            result: parse_result(fields.next())?,
        },
        Some("feature-read") => Event::FeatureRead {
            requested: parse_size(fields.next(), "requested=")?,
            returned: parse_size(fields.next(), "returned=")?,
            result: parse_result(fields.next())?,
        },
        Some("feature-write") => Event::FeatureWrite {
            length: parse_size(fields.next(), "length=")?,
            result: parse_result(fields.next())?,
        },
        _ => return Err("unknown USB trace event"),
    };
    if fields.next().is_some() {
        return Err("unexpected USB trace fields");
    }

    Ok(Some((timestamp, event)))
}

fn parse_timestamp(value: &str) -> Option<u64> {
    let (seconds, millis) = value.split_once('.')?;
    if seconds.is_empty()
        || !seconds.bytes().all(|byte| byte.is_ascii_digit())
        || millis.len() != 3
        || !millis.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    seconds
        .parse::<u64>()
        .ok()?
        .checked_mul(1000)?
        .checked_add(millis.parse().ok()?)
}

fn parse_size(field: Option<&str>, key: &str) -> Result<u32, &'static str> {
    let raw = field
        .and_then(|field| field.strip_prefix(key))
        .filter(|value| value.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or("invalid USB trace report size")?;
    raw.parse().map_err(|_| "invalid USB trace report size")
}

fn parse_result(field: Option<&str>) -> Result<u32, &'static str> {
    let raw = field
        .and_then(|field| field.strip_prefix("result=0x"))
        .filter(|value| value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("invalid USB trace result")?;
    u32::from_str_radix(raw, 16).map_err(|_| "invalid USB trace result")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_instrumented_event_shapes() {
        for (function, message, expected) in [
            (
                "handle_DeviceMatchingCallback",
                "open result=0xe00002c5",
                Event::Open { result: 0xe00002c5 },
            ),
            ("handle_RemovalCallback", "remove", Event::Remove),
            (
                "handle_IOHIDDeviceIOHIDReportCallback",
                "input length=64 result=0x00000000 queued=1",
                Event::Input {
                    length: 64,
                    result: 0,
                    queued: true,
                },
            ),
            (
                "handle_IOHIDDeviceIOHIDReportCallback",
                "input length=0 result=0x00000000 queued=0",
                Event::Input {
                    length: 0,
                    result: 0,
                    queued: false,
                },
            ),
            (
                "iohid_device_set_output_report",
                "output length=64 result=0x00000000",
                Event::Output {
                    length: 64,
                    result: 0,
                },
            ),
            (
                "iohid_device_get_feature_report",
                "feature-read requested=64 returned=16 result=0x00000000",
                Event::FeatureRead {
                    requested: 64,
                    returned: 16,
                    result: 0,
                },
            ),
            (
                "iohid_device_set_feature_report",
                "feature-write length=16 result=0x00000000",
                Event::FeatureWrite {
                    length: 16,
                    result: 0,
                },
            ),
        ] {
            let line = format!("1000000.017:004a:trace:badraxusb:{function} {message}\r");
            assert_eq!(parse_line(&line), Ok(Some((1_000_000_017, expected))));
        }
    }

    #[test]
    fn ignores_chatter_and_other_channels() {
        for line in [
            "",
            "Wine launcher",
            "1.002:004a:warn:badraxusb:foo remove",
            "1.002:004a:trace:badraxusb_extra:foo remove",
            "1.002:004a:trace:other:foo observed trace:badraxusb:foo remove",
            "1.002:004a:trace:other:foo observed trace:badraxusb",
            "launcher mentioned trace:badraxusb:foo remove",
            "launcher: captured trace:badraxusb:foo remove",
        ] {
            assert_eq!(parse_line(line), Ok(None));
        }
    }

    #[test]
    fn rejects_malformed_trace_lines() {
        for line in [
            "trace:badraxusb:foo remove",
            "1.01:004a:trace:badraxusb:foo remove",
            "1.0 01:004a:trace:badraxusb:foo remove",
            "+1.001:004a:trace:badraxusb:foo remove",
            "18446744073709551.616:004a:trace:badraxusb:foo remove",
            "1.001:004z:trace:badraxusb:foo remove",
            "1.001:004 a:trace:badraxusb:foo remove",
            "1.001:004a::trace:badraxusb:foo remove",
            "1.001:004atrace:badraxusb:foo remove",
            "1.001:004a:trace:badraxusb",
            "1.001:004a:trace:badraxusb: remove",
            "1.001:004a:trace:badraxusb:foo",
            "1.001:004a:trace:badraxusb:foo unknown",
            "1.001:004a:trace:badraxusb:foo remove extra",
            "1.001:004a:trace:badraxusb:foo open result=0x0",
            "1.001:004a:trace:badraxusb:foo open result=0x+0000000",
            "1.001:004a:trace:badraxusb:foo input length=1 result=0x00000000 queued=2",
            "1.001:004a:trace:badraxusb:foo output length=4294967296 result=0x00000000",
            "1.001:004a:trace:badraxusb:foo feature-read requested=1 result=0x00000000",
            "1.001:004a:trace:badraxusb:foo feature-write length=-1 result=0x00000000",
        ] {
            assert!(parse_line(line).is_err(), "{line}");
        }
    }
}
