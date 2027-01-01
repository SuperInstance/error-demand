# error-demand guide

## Why an error-named set exists

Occupancy-boundary demand names occupied cells and empty 4-neighbors. NVFP4 decode error can name a smaller set of occupied cells. Those two rules stay distinct.

## Error rule

A cell is error-named when at least one entity occupies that occupancy cell and the max entity decode-plus-origin abs error is strictly above the named threshold.

Decode-plus-origin abs error of an entity is `max(|x_hat - x|, |y_hat - y|)` after packing origin-relative `x,y`, decoding, and adding the named origin back.

Occupancy cell: `xf = round(x * 65536)`; `cx = min(xf >> 24, 127)`.

This is not occupancy-boundary-4. Empty neighbors have no entity error.

## Sitting rematch, seed 0 tick 0, cell-corner, layout Flat

| Threshold | named cells | inside boundary 317 |
|---:|---:|---:|
| 0 | 64 | 64 |
| 8 | 51 | 51 |
| 22 | 21 | 21 |

Raising the threshold shrinks the named set. Boundary demand stays 317.

## Caller job

1. Load the observe tape and check the SHA-256.
2. Decode-plus-origin with the named origin.
3. Call `measure_tick` or `name_error_cells`.
4. Compare with occupancy-boundary demand. Keep the sets distinct.
5. Do not ship this rule as occupancy-boundary demand.
