use error_demand::{
    load_observe, measure_tick, occupancy_boundary_demand, Origin, RULE_ERROR_THRESHOLD,
    RULE_OCCUPANCY_BOUNDARY_4,
};
use std::path::PathBuf;

fn tape() -> Vec<error_demand::Rec> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/observe.bin");
    load_observe(&path).expect("observe tape")
}

fn tick0_positions(recs: &[error_demand::Rec]) -> Vec<(f64, f64)> {
    recs[..64].iter().map(|r| (r.x, r.y)).collect()
}

/// First falsifier: rematch tick-0 threshold counts, all inside boundary 317.
#[test]
fn tick0_threshold_0_names_64() {
    let recs = tape();
    let (demand, overlap) = measure_tick(&recs, 0, 0, 0.0, Origin::CellCorner).unwrap();
    assert_eq!(demand.rule, RULE_ERROR_THRESHOLD);
    assert_eq!(demand.cells.len(), 64);
    assert_eq!(overlap.error_count, 64);
    assert_eq!(overlap.boundary_count, 317);
    assert_eq!(overlap.inside_boundary, 64);
    assert_eq!(overlap.error_only, 0);
}

#[test]
fn tick0_threshold_8_names_51() {
    let recs = tape();
    let (demand, overlap) = measure_tick(&recs, 0, 0, 8.0, Origin::CellCorner).unwrap();
    assert_eq!(demand.cells.len(), 51);
    assert_eq!(overlap.inside_boundary, 51);
    assert_eq!(overlap.boundary_count, 317);
}

#[test]
fn tick0_threshold_22_names_21() {
    let recs = tape();
    let (demand, overlap) = measure_tick(&recs, 0, 0, 22.0, Origin::CellCorner).unwrap();
    assert_eq!(demand.cells.len(), 21);
    assert_eq!(overlap.inside_boundary, 21);
    assert_eq!(overlap.boundary_count, 317);
}

#[test]
fn raising_threshold_shrinks_the_named_set() {
    let recs = tape();
    let (t0, _) = measure_tick(&recs, 0, 0, 0.0, Origin::CellCorner).unwrap();
    let (t8, _) = measure_tick(&recs, 0, 0, 8.0, Origin::CellCorner).unwrap();
    let (t22, _) = measure_tick(&recs, 0, 0, 22.0, Origin::CellCorner).unwrap();
    assert!(t0.cells.len() > t8.cells.len());
    assert!(t8.cells.len() > t22.cells.len());
}

#[test]
fn error_set_stays_distinct_from_boundary_demand() {
    let recs = tape();
    let positions = tick0_positions(&recs);
    let boundary = occupancy_boundary_demand(&positions).unwrap();
    let (demand, overlap) = measure_tick(&recs, 0, 0, 0.0, Origin::CellCorner).unwrap();
    assert_eq!(boundary.len(), 317);
    assert_ne!(demand.cells, boundary);
    assert_ne!(demand.rule, RULE_OCCUPANCY_BOUNDARY_4);
    assert!(overlap.boundary_only > 0);
    assert_eq!(overlap.error_only, 0);
}

#[test]
fn error_rule_is_not_refine_demand_boundary() {
    assert_eq!(RULE_ERROR_THRESHOLD, "nvfp4-decode-error-threshold");
    assert_ne!(RULE_ERROR_THRESHOLD, RULE_OCCUPANCY_BOUNDARY_4);
}
