use super::*;

fn ids(n: u8) -> Vec<Identity> {
    let mut v: Vec<Identity> = (0..n).map(|i| Identity(n333_crypto::hash(b"t", &[i]))).collect();
    v.sort();
    v
}

fn ring(epoch: u64, ids: &[Identity]) -> Ring {
    Ring::new(epoch, ids.iter().enumerate().map(|(i, id)| (u32::try_from(i).unwrap(), id)))
}

#[test]
fn three_distinct_verifiers_never_the_prover() {
    let v = ids(20);
    for e in 0..50 {
        let r = ring(e, &v);
        for (i, id) in v.iter().enumerate() {
            let i = u32::try_from(i).unwrap();
            let d = r.draw(i, id);
            assert_eq!(d.len(), DRAWN);
            assert!(!d.contains(&i));
            let mut s = d.clone();
            s.sort_unstable();
            s.dedup();
            assert_eq!(s.len(), DRAWN);
        }
    }
}

#[test]
fn no_padding_when_few_candidates() {
    let v = ids(3);
    let r = ring(7, &v);
    assert_eq!(r.draw(0, &v[0]).len(), 2);
    let one = ring(7, &v[..1]);
    assert!(one.draw(0, &v[0]).is_empty());
    assert!(ring(7, &[]).draw(0, &v[0]).is_empty());
}

#[test]
fn draw_is_order_independent_and_changes_with_the_epoch() {
    let v = ids(30);
    let a = ring(9, &v);
    let mut shuffled: Vec<(u32, &Identity)> = v.iter().enumerate().map(|(i, id)| (u32::try_from(i).unwrap(), id)).collect();
    shuffled.reverse();
    let b = Ring::new(9, shuffled.into_iter());
    assert_eq!(a, b);
    let c = ring(10, &v);
    let changed = (0..30u32).filter(|i| a.draw(*i, &v[*i as usize]) != c.draw(*i, &v[*i as usize])).count();
    assert!(changed > 20, "a new epoch reshuffles the draw ({changed}/30 changed)");
}

#[test]
fn verifiers_follow_the_aim_clockwise() {
    let v = ids(10);
    let e = 4;
    let r = ring(e, &v);
    let prover = 3u32;
    let a = aim(e, &v[3]);
    let mut by_point: Vec<(u32, u32)> = v.iter().enumerate().map(|(i, id)| (point(id), u32::try_from(i).unwrap())).collect();
    by_point.sort_unstable();
    let mut expected = Vec::new();
    let start = by_point.iter().position(|p| p.0 >= a).unwrap_or(0);
    for k in 0..by_point.len() {
        let (_, i) = by_point[(start + k) % by_point.len()];
        if i != prover && expected.len() < DRAWN {
            expected.push(i);
        }
    }
    assert_eq!(r.draw(prover, &v[3]), expected);
    assert_eq!(r.slot(prover, &v[3], expected[1]), Some(1));
    assert_eq!(r.slot(prover, &v[3], prover), None);
}

#[test]
fn points_are_fixed_and_first_extends_the_draw() {
    let v = ids(12);
    let r = ring(77, &v);
    let five = r.first(4, &v[4], 5);
    assert_eq!(five.len(), 5);
    assert_eq!(&five[..DRAWN], r.draw(4, &v[4]).as_slice());
    assert!(!five.contains(&4));
    // The ring order (by fixed point) is the same in every epoch.
    assert_eq!(ring(1, &v).indices().collect::<Vec<_>>(), r.indices().collect::<Vec<_>>());
}

#[test]
fn load_is_spread() {
    let v = ids(100);
    let r = ring(1234, &v);
    let mut load = [0u32; 100];
    for (i, id) in v.iter().enumerate() {
        for d in r.draw(u32::try_from(i).unwrap(), id) {
            load[d as usize] += 1;
        }
    }
    assert_eq!(load.iter().sum::<u32>(), 300);
    assert!(*load.iter().max().unwrap() <= 20, "no verifier carries a crowd: {load:?}");
}
