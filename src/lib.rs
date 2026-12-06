//! Read-only diagnostic scan for Volkswagen group MQB cars.
//!
//! Layering, bottom to top:
//! - [`vbus`]: an in-process CAN bus, so the tool runs without hardware.
//! - [`sim`]: simulated control modules that answer on that bus.
//! - [`modules`], [`ident`], [`dtc`]: VW addressing and data decoding (no I/O).
//! - [`guard`]: lets only the scan's read requests onto the bus.
//! - [`scan`]: the scan itself, on top of the `automotive` crate.

pub mod dtc;
pub mod guard;
pub mod ident;
pub mod modules;
pub mod scan;
pub mod sim;
pub mod vbus;
