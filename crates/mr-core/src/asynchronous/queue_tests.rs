//! What waits in a queue whose reader takes nothing but what is asked of it.
use super::*;

/// What is asked waits alone, the newest, however many may wait and whatever began anew between;
/// what asks for nothing takes the place of nothing.
#[test]
fn the_newest_asked_waits_alone() {
    let mut queue = Queue::new(&[Port::of::<u32>("asks")], &[None], None, ("receiver".into(), "receiver".into()), (ReadBy::Output, vec![Reads::Asked]));
    let mut put = |asks: &[u32], mark| queue.put(vec![(asks.into(), None)], mark);
    let anew = Mark { but: Arc::new(BTreeSet::from(["source".to_string()])), ..Mark::default() };
    put(&[8], Mark::default());
    put(&[9], anew.clone());
    put(&[], anew);
    assert!(queue.asks_anew());
    let (taken, _) = queue.take(|_| true).expect("one waits");
    assert_eq!((&taken[0].0[..], queue.replaced), (&[9][..], 1));
    assert!(queue.take(|_| true).is_none() && !queue.asks_anew());
}
