//! Read-only diagnostic scan for Volkswagen group MQB cars.
//!
//! [`autoscan`] parses saved English reports into the shared [`report`] model.
//! It uses no vehicle transport.
//!
//! Simulation layers, bottom to top:
//! - [`vbus`]: an in-process CAN bus, so the tool runs without hardware.
//! - [`sim`]: simulated control modules that answer on that bus.
//! - [`modules`], [`ident`], [`dtc`]: VW addressing and data decoding (no I/O).
//! - [`guard`]: lets only the scan's read requests onto the bus.
//! - [`scan`]: the scan itself, on top of the `automotive` crate.

pub mod autoscan;
pub mod block_map;
pub mod clear_run;
pub mod compare;
mod csv_records;
pub mod dtc;
pub mod guard;
pub mod hex_trace;
pub mod ident;
pub mod inspect;
pub mod measurement_log;
pub mod modules;
pub mod optical_report;
pub mod profile;
pub mod report;
pub mod scan;
pub mod sim;
pub mod sim_clear;
pub mod sim_measurement;
pub mod vbus;
pub mod workshop_html;
