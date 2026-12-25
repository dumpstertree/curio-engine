//! Work shared out between the machine's cores.
use std::sync::atomic::{AtomicUsize, Ordering};

/// `make` for each of `list`, in its order.
pub fn each<T: Sync, R: Send>(list: &[T], make: impl Fn(&T) -> R + Sync) -> Vec<R> {
    each_with(list, || (), |_, x| make(x))
}

/// `make` for each of `list`, in its order. Each core has something of its own from `own`, to keep what it worked out.
pub fn each_with<T: Sync, R: Send, S>(list: &[T], own: impl Fn() -> S + Sync, make: impl Fn(&mut S, &T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism()
        .map_or(1, |x| x.get())
        .min(8)
        .min(list.len());
    if cores <= 1 {
        let mut state = own();
        return list.iter().map(|x| make(&mut state, x)).collect();
    }
    let next = AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|scope| {
        let work = || {
            let mut state = own();
            let mut done = vec![];
            while let Some((i, x)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, list.get(i)?))) {
                done.push((i, make(&mut state, x)));
            }
            done
        };
        let threads: Vec<_> = (0..cores).map(|_| scope.spawn(work)).collect();
        threads
            .into_iter()
            .flat_map(|x| x.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}
