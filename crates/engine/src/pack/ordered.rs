//! Work for several threads whose results are used in the order of the tasks.
use anyhow::{Context, Result};
use std::{
    collections::VecDeque,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    },
};

enum Waiting<R> {
    Ready(R),
    Later(mpsc::Receiver<R>),
}

/// Tasks that are given to the threads and not yet used.
pub(super) struct Queue<'a, T, R> {
    /// With one thread the work is done here at once.
    here: Option<Box<dyn FnMut(T) -> R + 'a>>,
    tasks: mpsc::Sender<(T, mpsc::Sender<R>)>,
    waiting: VecDeque<(usize, Waiting<R>)>,
    /// The weight of all tasks that wait, and how much of it is enough.
    weight: usize,
    enough: usize,
}

impl<T, R> Queue<'_, T, R> {
    /// Add a task. Its weight stands for the memory it needs.
    pub(super) fn push(&mut self, task: T, weight: usize) {
        let result = if let Some(work) = &mut self.here {
            Waiting::Ready(work(task))
        } else {
            let (sender, receiver) = mpsc::channel();
            // Without any thread left, the missing result is the error.
            let _ = self.tasks.send((task, sender));
            Waiting::Later(receiver)
        };
        self.weight += weight;
        self.waiting.push_back((weight, result));
    }

    /// Use a result before the next task, so that they do not pile up.
    pub(super) fn is_full(&self) -> bool {
        self.weight >= self.enough
    }

    /// Wait for the result of the oldest task. `None` if there is none.
    pub(super) fn next(&mut self) -> Result<Option<R>> {
        let Some((weight, result)) = self.waiting.pop_front() else {
            return Ok(None);
        };
        self.weight -= weight;
        Ok(Some(match result {
            Waiting::Ready(result) => result,
            Waiting::Later(result) => result.recv().context("A worker stopped")?,
        }))
    }
}

/// Run `body` with a queue for `threads` workers. Each worker has a state of
/// its own. When `body` returns early, tasks that wait are dropped.
pub(super) fn ordered<S, T: Send, R: Send, O>(
    threads: usize,
    enough: usize,
    state: impl Fn() -> S + Sync,
    work: impl Fn(&mut S, T) -> R + Sync,
    body: impl FnOnce(&mut Queue<'_, T, R>) -> Result<O>,
) -> Result<O> {
    let (sender, receiver) = mpsc::channel::<(T, mpsc::Sender<R>)>();
    let queue = |here, tasks, enough| Queue {
        here,
        tasks,
        waiting: VecDeque::new(),
        weight: 0,
        enough,
    };
    if threads <= 1 {
        let mut state = state();
        let work = &work;
        let here: Box<dyn FnMut(T) -> R> = Box::new(move |task| work(&mut state, task));
        return body(&mut queue(Some(here), sender, 1));
    }
    let tasks = Mutex::new(receiver);
    let stopped = AtomicBool::new(false);
    std::thread::scope(|scope| {
        // The threads end when this is dropped, also after an error.
        let mut queue = queue(None, sender, enough);
        for i in 0..threads {
            let run = || {
                let mut state = state();
                loop {
                    // One worker waits for a task, the others for the lock.
                    let task = tasks.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok((task, result)) = task else { break };
                    // Do not start what nobody will use.
                    if stopped.load(Relaxed) {
                        break;
                    }
                    // Nobody waits for the result after an error.
                    let _ = result.send(work(&mut state, task));
                }
            };
            match std::thread::Builder::new().spawn_scoped(scope, run) {
                Err(error) if i == 0 => return Err(error.into()),
                // Go on with fewer.
                Err(_) => break,
                Ok(_) => {}
            }
        }
        let result = body(&mut queue);
        stopped.store(true, Relaxed);
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn results_keep_the_order_and_do_not_pile_up() -> Result<()> {
        for threads in [1, 2, 7] {
            let open = AtomicUsize::new(0);
            let states = AtomicUsize::new(0);
            let work = |count: &mut usize, i: usize| {
                // Early tasks take longest.
                std::thread::sleep(std::time::Duration::from_micros(300 / (1 + i as u64)));
                *count += 1;
                (i, *count)
            };
            let results = ordered(
                threads,
                10,
                || {
                    states.fetch_add(1, Relaxed);
                    0
                },
                work,
                |queue| {
                    let mut results = Vec::new();
                    let mut take = |r: Option<(usize, usize)>| {
                        open.fetch_sub(1, Relaxed);
                        results.push(r.unwrap());
                    };
                    for i in 0..100 {
                        queue.push(i, 2);
                        assert!(open.fetch_add(1, Relaxed) < 5);
                        while queue.is_full() {
                            take(queue.next()?);
                        }
                    }
                    while open.load(Relaxed) > 0 {
                        take(queue.next()?);
                    }
                    assert!(queue.next()?.is_none());
                    Ok(results)
                },
            )?;
            assert!(results.iter().map(|r| r.0).eq(0..100));
            // One state per worker. On a busy PC one can do all the work.
            assert_eq!(states.load(Relaxed), threads);
            let first = results.iter().filter(|r| r.1 == 1).count();
            assert!((1..=threads).contains(&first));
        }
        Ok(())
    }

    #[test]
    fn an_error_drops_the_tasks_that_wait() {
        let done = AtomicUsize::new(0);
        let work = |_: &mut (), _| {
            std::thread::sleep(std::time::Duration::from_millis(2));
            done.fetch_add(1, Relaxed);
        };
        let result: Result<()> = ordered(
            2,
            1000,
            || (),
            work,
            |queue| {
                (0..500).for_each(|i| queue.push(i, 1));
                queue.next()?;
                anyhow::bail!("no space")
            },
        );
        assert_eq!(result.unwrap_err().to_string(), "no space");
        assert!(done.load(Relaxed) < 100);
    }
}
