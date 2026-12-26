//! A few threads that draw together.
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

type Job = *const (dyn Fn(usize) + Sync);
#[derive(Clone, Copy)]
struct Work { f: Job, n: usize, round: u64 }
unsafe impl Send for Work {}
struct Shared { work: Mutex<Option<Work>>, wake: Condvar, next: AtomicUsize, busy: AtomicUsize, done: Condvar, gate: Mutex<()> }
pub struct Pool { s: Arc<Shared>, pub threads: usize, round: Mutex<u64> }

impl Pool {
    pub fn new(threads: usize) -> Pool {
        let s = Arc::new(Shared { work: Mutex::new(None), wake: Condvar::new(), next: AtomicUsize::new(0), busy: AtomicUsize::new(0), done: Condvar::new(), gate: Mutex::new(()) });
        for i in 1..threads {
            let s = s.clone();
            let _ = std::thread::Builder::new().name(format!("draw{i}")).spawn(move || {
                let mut last = 0;
                loop {
                    let w = { let mut g = s.work.lock().unwrap(); loop { match *g { Some(w) if w.round != last => { s.busy.fetch_add(1, AcqRel); break w; } _ => g = s.wake.wait(g).unwrap() } } };
                    last = w.round;
                    loop { let i = s.next.fetch_add(1, AcqRel); if i >= w.n { break; } unsafe { (*w.f)(i) }; }
                    let _g = s.gate.lock().unwrap();
                    if s.busy.fetch_sub(1, AcqRel) == 1 { s.done.notify_all(); }
                }
            });
        }
        Pool { s, threads, round: Mutex::new(0) }
    }
    /// Carry out `f(0)` to `f(n - 1)`, on all threads; returns when all are done.
    pub fn run(&self, n: usize, f: &(dyn Fn(usize) + Sync)) {
        if self.threads < 2 || n < 2 { for i in 0..n { f(i); } return; }
        let mut round = self.round.lock().unwrap();
        *round += 1;
        let job: Job = unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync), Job>(f as *const _) };
        self.s.next.store(0, Release);
        *self.s.work.lock().unwrap() = Some(Work { f: job, n, round: *round });
        self.s.wake.notify_all();
        loop { let i = self.s.next.fetch_add(1, AcqRel); if i >= n { break; } f(i); }
        // nobody may begin with it any more; those who did have to finish
        *self.s.work.lock().unwrap() = None;
        let mut g = self.s.gate.lock().unwrap();
        while self.s.busy.load(Acquire) != 0 { g = self.s.done.wait(g).unwrap(); }
    }
}
/// The one that everybody uses.
pub fn pool() -> &'static Pool {
    static P: OnceLock<Pool> = OnceLock::new();
    P.get_or_init(|| Pool::new(std::env::var("ASTRA_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8))))
}
