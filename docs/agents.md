# error-demand agent contract

## Call

- `load_observe(path) -> Result<Vec<Rec>, DemandError>`
- `parse_observe(bytes) -> Result<Vec<Rec>, DemandError>`
- `decode_errors(recs, origin) -> Result<Vec<f64>, DemandError>`
- `name_error_cells(positions, errors, threshold) -> Result<Vec<u32>, DemandError>`
- `measure_tick(recs, seed, tick, threshold, origin) -> Result<(ErrorDemand, Overlap), DemandError>`
- `occupancy_boundary_demand(positions) -> Result<Vec<u32>, DemandError>`
- `overlap(error_cells, boundary) -> Overlap`
- `occupancy_cell(x, y) -> u32`

Name the threshold and the origin. Keep the error-named set distinct from occupancy-boundary demand.

## Success

`Ok(ErrorDemand)` names rule `nvfp4-decode-error-threshold`, origin, seed, tick, threshold, and cell ids.

On seed 0 tick 0, threshold 0 named 64 cells, threshold 8 named 51, threshold 22 named 21, all inside boundary demand 317.

## Failure

| Error | Meaning |
|---|---|
| `DemandError::TapeIo` | the observe path could not be read |
| `DemandError::TapeLength` | the tape length was not 20736 records of 40 bytes |
| `DemandError::TapeDigest` | the SHA-256 did not match the named observe digest |
| `DemandError::TapeIndex` | seed or tick was outside the tape |
| `DemandError::LengthMismatch` | positions and errors differed in length |
| `DemandError::Empty` | no entity was present |
| `DemandError::NonFinite` | a coordinate or error was NaN or infinite |
| `DemandError::NegativeThreshold` | the threshold was negative or non-finite |
| `DemandError::Pack` | the NVFP4 pack refused |

On any error, emit no demand set.

## Invariants

- The error rule names cells by decode error, strictly above the threshold.
- Occupancy-boundary demand stays a distinct set.
- Raising the threshold can shrink the error-named set.
- Empty neighbors have no entity error.
- This crate does not own occupancy-boundary-4.

## Out of scope

Occupancy-boundary as the primary rule, t-minus scoring, GPU kernels, NVFP4 GEMM, and rate claims.

## Does not prove

An error-named set inside boundary demand does not prove the two rules are the same.

A threshold rematch does not prove dyadic recovery.

A set overlap does not prove a t-minus schedule.

A named cell does not prove an exclusive NVFP4 rate.
