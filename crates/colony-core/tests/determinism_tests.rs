use colony_core::*;

#[test]
fn test_determinism_basic() {
    let mut rng1 = tick_rng(42, 100);
    let mut rng2 = tick_rng(42, 100);
    use rand::Rng;
    assert_eq!(rng1.gen::<u32>(), rng2.gen::<u32>());
}
