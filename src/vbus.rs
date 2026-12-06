//! An in-process CAN bus with two ends, for running without hardware.
//!
//! `automotive`'s adapter wrapper treats a transmit as done only when the
//! adapter hands the frame back marked `loopback`, the way real hardware
//! confirms a transmit. So every frame goes two ways here: to the peer as a
//! normal frame, and back to the sender as its echo.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use automotive::can::{CanAdapter, Frame};

/// How long `recv` waits for a peer frame when it has nothing to return. The
/// wrapper polls in a tight loop, so without this each end would spin a core.
const IDLE_WAIT: Duration = Duration::from_millis(1);

/// One end of a virtual bus.
pub struct VirtualCan {
    to_peer: Sender<Frame>,
    from_peer: Receiver<Frame>,
    echoes: VecDeque<Frame>,
}

impl CanAdapter for VirtualCan {
    fn send(&mut self, frames: &mut VecDeque<Frame>) -> automotive::Result<()> {
        while let Some(frame) = frames.pop_front() {
            let mut wire = frame.clone();
            wire.loopback = false;
            // A peer that has gone away is a bus with nobody listening, not an error.
            let _ = self.to_peer.send(wire);

            let mut echo = frame;
            echo.loopback = true;
            self.echoes.push_back(echo);
        }
        Ok(())
    }

    fn recv(&mut self) -> automotive::Result<Vec<Frame>> {
        let mut frames: Vec<Frame> = self.echoes.drain(..).collect();
        if frames.is_empty() {
            match self.from_peer.recv_timeout(IDLE_WAIT) {
                Ok(frame) => frames.push(frame),
                Err(RecvTimeoutError::Timeout) => {}
                // Peer dropped: sleep the wait out so the caller's loop does not spin.
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(IDLE_WAIT),
            }
        }
        frames.extend(self.from_peer.try_iter());
        Ok(frames)
    }
}

/// The two ends of a virtual bus: what one end sends, the other receives.
pub fn pair() -> (VirtualCan, VirtualCan) {
    let (a_tx, b_rx) = channel();
    let (b_tx, a_rx) = channel();
    let end = |to_peer, from_peer| VirtualCan {
        to_peer,
        from_peer,
        echoes: VecDeque::new(),
    };
    (end(a_tx, a_rx), end(b_tx, b_rx))
}
