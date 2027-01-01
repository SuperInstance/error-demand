//! Name cells by NVFP4 decode error.
//!
//! Occupancy-boundary demand names occupied cells and empty 4-neighbors.
//! This crate names a cell when the max entity decode-plus-origin abs error
//! in that occupancy cell is strictly above a named threshold. The two sets
//! stay distinct. This is not the occupancy-boundary rule.
//!
//! ```
//! use error_demand::{name_error_cells, occupancy_cell};
//!
//! let cells = name_error_cells(&[(10.0, 10.0)], &[0.5], 0.0).unwrap();
//! assert_eq!(cells, vec![occupancy_cell(10.0, 10.0)]);
//! assert!(name_error_cells(&[(10.0, 10.0)], &[0.0], 0.0).unwrap().is_empty());
//! ```

#![forbid(unsafe_code)]

mod nvfp4;
mod sha256;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::Path;

/// Observe tape SHA-256 used by the sitting rematch.
pub const OBSERVE_SHA256: &str = "02d13650a3bd5393a560970db3747b5033c93e7f68f4d7814ba8eae5650e4008";
/// Records on the observe tape.
pub const TAPE_RECORDS: usize = 20736;
/// Bytes per observe record.
pub const RECORD_BYTES: usize = 40;
/// Fine grid side.
pub const FINE_SIDE: usize = 128;
/// Entities per tick.
pub const ENTITIES: usize = 64;
/// Ticks per seed.
pub const TICKS: usize = 81;
/// Seeds on the tape.
pub const SEEDS: usize = 4;
/// World units on one fine cell side.
pub const CELL_SIDE: f64 = 256.0;
/// Fixed-point scale.
pub const FIXED_SCALE: f64 = 65536.0;
/// Error rule name. Distinct from occupancy-boundary-4.
pub const RULE_ERROR_THRESHOLD: &str = "nvfp4-decode-error-threshold";
/// Occupancy-boundary rule name, copied for the overlap comparison only.
pub const RULE_OCCUPANCY_BOUNDARY_4: &str = "occupancy-boundary-4";

/// Named origin used before NVFP4 pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// `floor(coord / 256) * 256`.
    CellCorner,
    /// `floor(coord / 256) * 256 + 128`.
    CellCenter,
}

impl Origin {
    /// Stable name.
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::CellCorner => "cell-corner",
            Origin::CellCenter => "cell-center",
        }
    }

    fn of(self, v: f64) -> f64 {
        let corner = (v / CELL_SIDE).floor() * CELL_SIDE;
        match self {
            Origin::CellCorner => corner,
            Origin::CellCenter => corner + 128.0,
        }
    }
}

/// One observe record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rec {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}

/// Named error-demand set, kept distinct from occupancy-boundary demand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorDemand {
    pub rule: &'static str,
    pub origin: Origin,
    pub seed: usize,
    pub tick: u64,
    pub threshold: u64,
    pub cells: Vec<u32>,
}

/// Overlap of an error-named set with occupancy-boundary demand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overlap {
    pub error_count: usize,
    pub boundary_count: usize,
    pub inside_boundary: usize,
    pub error_only: usize,
    pub boundary_only: usize,
}

/// Refusal from a tape load or a demand name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DemandError {
    TapeIo { path: String },
    TapeLength { bytes: usize },
    TapeDigest { got: String },
    TapeIndex { seed: usize, tick: u64 },
    LengthMismatch { positions: usize, errors: usize },
    Empty,
    NonFinite,
    NegativeThreshold,
    Pack(&'static str),
}

impl fmt::Display for DemandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DemandError::TapeIo { path } => write!(f, "could not read observe tape {path}"),
            DemandError::TapeLength { bytes } => write!(f, "observe tape length {bytes}"),
            DemandError::TapeDigest { got } => write!(f, "observe tape digest {got}"),
            DemandError::TapeIndex { seed, tick } => {
                write!(f, "tape index seed {seed} tick {tick}")
            }
            DemandError::LengthMismatch { positions, errors } => {
                write!(f, "positions {positions} errors {errors}")
            }
            DemandError::Empty => write!(f, "no entity"),
            DemandError::NonFinite => write!(f, "non-finite value"),
            DemandError::NegativeThreshold => write!(f, "threshold must be finite and >= 0"),
            DemandError::Pack(msg) => write!(f, "pack refused: {msg}"),
        }
    }
}

impl std::error::Error for DemandError {}

/// Occupancy-tile cell index: `xf = round(x * 65536)`; `cx = min(xf >> 24, 127)`.
/// Negative `xf` clamps to cell 0.
pub fn occupancy_axis(v: f64) -> usize {
    let xf = (v * FIXED_SCALE).round() as i64;
    if xf < 0 {
        0
    } else {
        ((xf >> 24) as usize).min(FINE_SIDE - 1)
    }
}

/// Occupancy cell id, row-major `cy * 128 + cx`.
pub fn occupancy_cell(x: f64, y: f64) -> u32 {
    (occupancy_axis(y) * FINE_SIDE + occupancy_axis(x)) as u32
}

/// Name cells whose max entity decode error is strictly above `threshold`.
///
/// Empty cells have no entity error, so they stay unnamed by this rule.
pub fn name_error_cells(
    positions: &[(f64, f64)],
    errors: &[f64],
    threshold: f64,
) -> Result<Vec<u32>, DemandError> {
    if positions.is_empty() {
        return Err(DemandError::Empty);
    }
    if positions.len() != errors.len() {
        return Err(DemandError::LengthMismatch {
            positions: positions.len(),
            errors: errors.len(),
        });
    }
    if !threshold.is_finite() || threshold < 0.0 {
        return Err(DemandError::NegativeThreshold);
    }
    let mut cell_max = vec![0.0f64; FINE_SIDE * FINE_SIDE];
    let mut has_entity = vec![false; FINE_SIDE * FINE_SIDE];
    for (pos, err) in positions.iter().zip(errors.iter()) {
        if !pos.0.is_finite() || !pos.1.is_finite() || !err.is_finite() {
            return Err(DemandError::NonFinite);
        }
        let idx = occupancy_cell(pos.0, pos.1) as usize;
        has_entity[idx] = true;
        if *err > cell_max[idx] {
            cell_max[idx] = *err;
        }
    }
    let mut cells = Vec::new();
    for idx in 0..(FINE_SIDE * FINE_SIDE) {
        if has_entity[idx] && cell_max[idx] > threshold {
            cells.push(idx as u32);
        }
    }
    Ok(cells)
}

fn wrap(i: isize, side: usize) -> usize {
    let s = side as isize;
    (((i % s) + s) % s) as usize
}

/// Occupancy-boundary demand, copied for the overlap comparison.
///
/// This crate does not own that rule. The error-named set stays distinct.
pub fn occupancy_boundary_demand(positions: &[(f64, f64)]) -> Result<Vec<u32>, DemandError> {
    if positions.is_empty() {
        return Err(DemandError::Empty);
    }
    let mut occupied = vec![false; FINE_SIDE * FINE_SIDE];
    for pos in positions {
        if !pos.0.is_finite() || !pos.1.is_finite() {
            return Err(DemandError::NonFinite);
        }
        occupied[occupancy_cell(pos.0, pos.1) as usize] = true;
    }
    let mut demand = Vec::new();
    for y in 0..FINE_SIDE {
        for x in 0..FINE_SIDE {
            let idx = y * FINE_SIDE + x;
            let neighbors = [
                (wrap(x as isize - 1, FINE_SIDE), y),
                (wrap(x as isize + 1, FINE_SIDE), y),
                (x, wrap(y as isize - 1, FINE_SIDE)),
                (x, wrap(y as isize + 1, FINE_SIDE)),
            ];
            let mut neighbor_empty = false;
            let mut neighbor_occupied = false;
            for (nx, ny) in neighbors {
                if occupied[ny * FINE_SIDE + nx] {
                    neighbor_occupied = true;
                } else {
                    neighbor_empty = true;
                }
            }
            let named = if occupied[idx] {
                neighbor_empty
            } else {
                neighbor_occupied
            };
            if named {
                demand.push(idx as u32);
            }
        }
    }
    Ok(demand)
}

/// Compare an error-named set with occupancy-boundary demand.
pub fn overlap(error_cells: &[u32], boundary: &[u32]) -> Overlap {
    let error: BTreeSet<u32> = error_cells.iter().copied().collect();
    let bound: BTreeSet<u32> = boundary.iter().copied().collect();
    Overlap {
        error_count: error.len(),
        boundary_count: bound.len(),
        inside_boundary: error.intersection(&bound).count(),
        error_only: error.difference(&bound).count(),
        boundary_only: bound.difference(&error).count(),
    }
}

/// Parse an observe tape. SHA-256 must match [`OBSERVE_SHA256`].
pub fn parse_observe(bytes: &[u8]) -> Result<Vec<Rec>, DemandError> {
    if bytes.len() != TAPE_RECORDS * RECORD_BYTES {
        return Err(DemandError::TapeLength { bytes: bytes.len() });
    }
    let digest = sha256::hex32(&sha256::sha256(bytes));
    if digest != OBSERVE_SHA256 {
        return Err(DemandError::TapeDigest { got: digest });
    }
    let mut out = Vec::with_capacity(TAPE_RECORDS);
    for i in 0..TAPE_RECORDS {
        let o = i * RECORD_BYTES;
        let mut f = [0f64; 4];
        for (k, value) in f.iter_mut().enumerate() {
            let b = o + 8 + k * 8;
            *value = f64::from_bits(u64::from_le_bytes(bytes[b..b + 8].try_into().unwrap()));
        }
        out.push(Rec {
            x: f[0],
            y: f[1],
            vx: f[2],
            vy: f[3],
        });
    }
    Ok(out)
}

/// Load an observe tape from a path.
pub fn load_observe(path: impl AsRef<Path>) -> Result<Vec<Rec>, DemandError> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|_| DemandError::TapeIo {
        path: path.display().to_string(),
    })?;
    parse_observe(&bytes)
}

fn slice_positions(recs: &[Rec], seed: usize, tick: u64) -> Result<Vec<(f64, f64)>, DemandError> {
    if seed >= SEEDS || tick >= TICKS as u64 {
        return Err(DemandError::TapeIndex { seed, tick });
    }
    let base = seed * TICKS * ENTITIES + (tick as usize) * ENTITIES;
    Ok(recs[base..base + ENTITIES]
        .iter()
        .map(|r| (r.x, r.y))
        .collect())
}

/// Decode-plus-origin abs error `max(|x_hat - x|, |y_hat - y|)` for every tape row.
///
/// Pack is full-tape Flat `x` then `y` of `(coord - origin)`, MidpointUp, global scale 1.
pub fn decode_errors(recs: &[Rec], origin: Origin) -> Result<Vec<f64>, DemandError> {
    if recs.is_empty() {
        return Err(DemandError::Empty);
    }
    let mut src = Vec::with_capacity(recs.len() * 2);
    let mut origins = Vec::with_capacity(recs.len());
    for r in recs {
        let ox = origin.of(r.x);
        let oy = origin.of(r.y);
        origins.push((ox, oy));
        src.push((r.x - ox) as f32);
        src.push((r.y - oy) as f32);
    }
    let decoded = nvfp4::roundtrip(&src).map_err(DemandError::Pack)?;
    let mut errors = Vec::with_capacity(recs.len());
    for i in 0..recs.len() {
        let px = decoded[i * 2] as f64 + origins[i].0;
        let py = decoded[i * 2 + 1] as f64 + origins[i].1;
        errors.push((px - recs[i].x).abs().max((py - recs[i].y).abs()));
    }
    Ok(errors)
}

/// Name error-demand cells for one seed and tick.
pub fn measure_tick(
    recs: &[Rec],
    seed: usize,
    tick: u64,
    threshold: f64,
    origin: Origin,
) -> Result<(ErrorDemand, Overlap), DemandError> {
    let positions = slice_positions(recs, seed, tick)?;
    let errors = decode_errors(recs, origin)?;
    let base = seed * TICKS * ENTITIES + (tick as usize) * ENTITIES;
    let slice_err = &errors[base..base + ENTITIES];
    let cells = name_error_cells(&positions, slice_err, threshold)?;
    let boundary = occupancy_boundary_demand(&positions)?;
    let ov = overlap(&cells, &boundary);
    Ok((
        ErrorDemand {
            rule: RULE_ERROR_THRESHOLD,
            origin,
            seed,
            tick,
            threshold: threshold as u64,
            cells,
        },
        ov,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_rule_is_not_occupancy_boundary() {
        assert_ne!(RULE_ERROR_THRESHOLD, RULE_OCCUPANCY_BOUNDARY_4);
    }

    #[test]
    fn threshold_zero_names_a_positive_error() {
        let cells = name_error_cells(&[(10.0, 10.0)], &[0.5], 0.0).unwrap();
        assert_eq!(cells.len(), 1);
    }

    #[test]
    fn error_at_threshold_is_not_named() {
        let cells = name_error_cells(&[(10.0, 10.0)], &[8.0], 8.0).unwrap();
        assert!(cells.is_empty());
    }

    #[test]
    fn raising_threshold_can_shrink_the_named_set() {
        let positions = [(10.0, 10.0), (300.0, 10.0)];
        let errors = [9.0, 3.0];
        let low = name_error_cells(&positions, &errors, 0.0).unwrap();
        let high = name_error_cells(&positions, &errors, 8.0).unwrap();
        assert_eq!(low.len(), 2);
        assert_eq!(high.len(), 1);
        assert_ne!(low, high);
    }

    #[test]
    fn empty_neighbor_is_boundary_and_not_error_named() {
        let positions = [(10.0, 10.0)];
        let error = name_error_cells(&positions, &[1.0], 0.0).unwrap();
        let boundary = occupancy_boundary_demand(&positions).unwrap();
        let ov = overlap(&error, &boundary);
        assert_eq!(ov.error_count, 1);
        assert!(ov.boundary_count > ov.error_count);
        assert_eq!(ov.error_only, 0);
        assert!(ov.boundary_only > 0);
    }

    #[test]
    fn sha256_empty_known_answer() {
        assert_eq!(
            sha256::hex32(&sha256::sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
