//! The read-only promise, enforced where frames leave the tool.
//!
//! [`crate::scan::scan`] puts every adapter behind [`ReadOnly`], so whatever
//! the code above asks for, only the frames [`permits`] lets through reach
//! the car. A refusal is an error from the adapter, which stops its worker:
//! nothing further is sent and the scan reports the failure.

use std::collections::VecDeque;
use std::io;
use std::sync::Arc;

use automotive::can::{CanAdapter, Frame};

/// Whether the scan may transmit this frame.
///
/// Every request of the scan fits one CAN frame, so this reads the frame
/// directly: the first byte is the ISO-TP header, the rest the UDS request.
pub fn permits(frame: &Frame, allow_session_control: bool) -> bool {
    let Some(id) = frame.id() else {
        return false;
    };
    // One module at a time, on the identifiers `modules` can produce. This
    // leaves out the broadcast addresses 0x700 and 0x7DF.
    if !id.is_standard() || !matches!(id.as_raw(), 0x701..=0x775 | 0x7E0..=0x7E7) {
        return false;
    }
    if frame.is_fd() || frame.is_remote() {
        return false;
    }
    match frame.data() {
        // Flow control, "continue to send": lets a module finish a long answer.
        [0x30, ..] => true,
        // TesterPresent, with an answer.
        [0x02, 0x3E, 0x00, ..] => true,
        // ReadDataByIdentifier, one identifier.
        [0x03, 0x22, _, _, ..] => true,
        // ReadDTCInformation, reportDTCByStatusMask.
        [0x03, 0x19, 0x02, _, ..] => true,
        // DiagnosticSessionControl to the extended session, when asked for.
        [0x02, 0x10, 0x03, ..] => allow_session_control,
        // Anything else, including every request longer than one frame.
        _ => false,
    }
}

/// An adapter that transmits only what [`permits`] allows.
pub struct ReadOnly<A> {
    inner: A,
    allow_session_control: bool,
}

impl<A> ReadOnly<A> {
    pub fn new(inner: A, allow_session_control: bool) -> Self {
        Self {
            inner,
            allow_session_control,
        }
    }
}

impl<A: CanAdapter> CanAdapter for ReadOnly<A> {
    fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
        // Check the whole batch first, so a refused frame takes its
        // neighbours down with it instead of following them onto the bus.
        if let Some(refused) = frames
            .iter()
            .find(|frame| !permits(frame, self.allow_session_control))
        {
            let message = format!(
                "read-only guard refused to transmit {:02X?} to {}",
                refused.data(),
                refused.id().map_or_else(
                    || "no identifier".into(),
                    |id| format!("0x{:03X}", id.as_raw())
                ),
            );
            return Err(automotive::Error::IoError(Arc::new(io::Error::new(
                io::ErrorKind::PermissionDenied,
                message,
            ))));
        }
        self.inner.send(frames)
    }

    fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
        self.inner.recv()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use automotive::can::Identifier;

    const PAD: u8 = 0x55;

    fn frame(id: u32, request: &[u8]) -> Frame {
        let mut data = request.to_vec();
        data.resize(8, PAD);
        Frame::new(0, Identifier::standard(id).unwrap(), &data).unwrap()
    }

    #[test]
    fn the_scan_s_own_requests_pass() {
        for request in [
            &[0x02, 0x3E, 0x00][..],
            &[0x03, 0x22, 0xF1, 0x87],
            &[0x03, 0x22, 0x2A, 0x26],
            &[0x03, 0x19, 0x02, 0xAE],
            &[0x30, 0x00, 0x00],
        ] {
            assert!(permits(&frame(0x710, request), false), "{request:02X?}");
            assert!(permits(&frame(0x7E0, request), false), "{request:02X?}");
        }
    }

    #[test]
    fn the_extended_session_passes_only_when_allowed() {
        let request = frame(0x715, &[0x02, 0x10, 0x03]);
        assert!(!permits(&request, false));
        assert!(permits(&request, true));
        // The programming session never passes.
        assert!(!permits(&frame(0x715, &[0x02, 0x10, 0x02]), true));
    }

    #[test]
    fn services_that_change_a_module_are_refused() {
        for request in [
            &[0x04, 0x14, 0xFF, 0xFF, 0xFF][..],   // clear fault memory
            &[0x02, 0x11, 0x01],                   // reset
            &[0x02, 0x27, 0x01],                   // security access
            &[0x03, 0x28, 0x03, 0x01],             // communication control
            &[0x04, 0x2E, 0xF1, 0x90, 0x00],       // write data
            &[0x05, 0x2F, 0x01, 0x00, 0x03, 0x00], // actuator control
            &[0x04, 0x31, 0x01, 0xFF, 0x00],       // routine control
            &[0x02, 0x85, 0x02],                   // fault recording off
            &[0x02, 0x3E, 0x80],                   // TesterPresent, no answer wanted
            &[0x03, 0x19, 0x0A],                   // a fault report the scan does not use
            &[0x10, 0x0A, 0x2E, 0xF1, 0x90, 0x00], // first frame of a long request
            &[0x21, 0x00, 0x00],                   // consecutive frame
            &[0x31, 0x00, 0x00],                   // flow control "wait"
            &[],
        ] {
            assert!(!permits(&frame(0x710, request), true), "{request:02X?}");
        }
    }

    #[test]
    fn only_single_module_11_bit_addresses_pass() {
        let request = &[0x02, 0x3E, 0x00];
        for id in [0x700, 0x7DF, 0x776, 0x77A, 0x7E8, 0x123] {
            assert!(!permits(&frame(id, request), true), "0x{id:03X}");
        }
        let extended = Frame::new(
            0,
            Identifier::extended(0x17FC_0010).unwrap(),
            &[0x02, 0x3E, 0x00, PAD, PAD, PAD, PAD, PAD],
        )
        .unwrap();
        assert!(!permits(&extended, true));
    }

    /// Records what reaches it.
    #[derive(Default)]
    struct Recorder(Vec<Frame>);

    impl CanAdapter for Recorder {
        fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
            self.0.extend(frames.drain(..));
            Ok(())
        }
        fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn a_refused_frame_stops_the_whole_batch() {
        let mut guard = ReadOnly::new(Recorder::default(), false);
        let mut batch = VecDeque::from([
            frame(0x7E0, &[0x02, 0x3E, 0x00]),
            frame(0x7E0, &[0x04, 0x14, 0xFF, 0xFF, 0xFF]),
        ]);

        let error = guard.send(&mut batch).unwrap_err().to_string();

        assert!(error.contains("read-only guard"), "{error}");
        assert!(error.contains("0x7E0"), "{error}");
        assert!(guard.inner.0.is_empty(), "nothing reached the bus");
        assert_eq!(batch.len(), 2);
    }

    #[test]
    fn permitted_frames_are_passed_on_unchanged() {
        let mut guard = ReadOnly::new(Recorder::default(), false);
        let request = frame(0x714, &[0x03, 0x22, 0xF1, 0x90]);
        let mut batch = VecDeque::from([request.clone()]);

        guard.send(&mut batch).unwrap();

        assert!(batch.is_empty());
        assert_eq!(guard.inner.0.len(), 1);
        assert_eq!(guard.inner.0[0].data(), request.data());
    }
}
