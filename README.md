# error-demand

`error-demand` names cells by NVFP4 decode error and keeps that set distinct from occupancy-boundary demand.

`refine-demand` owns occupancy-boundary demand. This crate names a cell when the max entity decode-plus-origin abs error in that occupancy cell is strictly above a named threshold.

This is an independent crate. The library has no dependencies. The NVFP4 pack rule and the occupancy-boundary comparison are copied into the crate.

## Install

The library name is `error_demand`.

```rust
use error_demand::{name_error_cells, occupancy_cell};

let cells = name_error_cells(&[(10.0, 10.0)], &[0.5], 0.0).unwrap();
assert_eq!(cells, vec![occupancy_cell(10.0, 10.0)]);
```

## Level 1 — error is not occupancy-boundary

An empty neighbor can sit in occupancy-boundary demand and still have no entity decode error.

## Level 2 — name the threshold

A cell is named when its max entity error is strictly above the threshold. Raising the threshold can shrink the named set.

## Level 3 — rematch tick-0 counts

On seed 0 tick 0, cell-corner Flat decode, threshold 0 named 64 cells, threshold 8 named 51, threshold 22 named 21, all inside boundary demand 317.

## Level 4 — what an overlap does not prove

Inclusion of the error-named set inside boundary demand is a set comparison. It is not a t-minus schedule and not a reconstruction proof.

## For agents

1. Decode-plus-origin first.
2. Name the threshold.
3. Keep the error-named set distinct from occupancy-boundary demand.
4. Do not replace this rule with occupancy-boundary-4.
5. Read [docs/guide.md](docs/guide.md) and [docs/agents.md](docs/agents.md).

## License

MIT OR Apache-2.0.
