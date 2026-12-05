//! dxfaudit: check flat-pattern ASCII DXF files for open contours, duplicate and
//! zero-length entities, and measure the bounding box, cut length, and pierce count.
//!
//! Modules, in data-flow order:
//! - `parse`: DXF text to segments, circles, and parse findings.
//! - `geom`: arcs, bulges, curves, bounding box, endpoint graph, and area.
//! - `audit`: the rules and the metrics for one file.
//! - `report`: text, stats, and JSON output.
//! - `samples`: the DXF writer and the synthetic sample files.
//! - `cli`: the command line.

pub mod audit;
pub mod cli;
pub mod geom;
pub mod parse;
pub mod report;
pub mod samples;

pub const VERSION: &str = "1.0.0";
