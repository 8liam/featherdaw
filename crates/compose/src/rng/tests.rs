use super::*;

#[test]
fn matches_reference_splitmix64() {
    assert_eq!(Rng::new(0).next_u64(), 0xE220_A839_7B1D_CDAF);
}

#[test]
fn stays_in_bounds() {
    let mut rng = Rng::new(9);
    for _ in 0..1000 {
        assert!(rng.below(5) < 5);
        assert!((0.0..1.0).contains(&rng.unit()));
        assert!((-3..=3).contains(&rng.spread(3)));
    }
}
