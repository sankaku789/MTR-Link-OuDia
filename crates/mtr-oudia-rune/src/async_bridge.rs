//! Non-blocking bridge between backend `oneshot::Receiver`s and Rune's `poll` loop.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
};

use futures::channel::oneshot;
use rune::Waker;

use crate::state::MtrShellState;

type Task = Box<dyn FnOnce(&mut MtrShellState) -> bool + Send + 'static>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone, Default)]
pub struct AsyncTaskQueue {
    inner: Arc<QueueInner>,
}

#[derive(Default)]
struct QueueInner {
    tasks: Mutex<VecDeque<Task>>,
    waker: Mutex<Option<Waker>>,
}

impl AsyncTaskQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.inner.waker) = Some(waker);
    }

    pub fn pending_count(&self) -> usize {
        lock(&self.inner.tasks).len()
    }

    pub fn push(&self, task: impl FnOnce(&mut MtrShellState) -> bool + Send + 'static) {
        lock(&self.inner.tasks).push_back(Box::new(task));
        let waker = lock(&self.inner.waker).clone();
        if let Some(wake) = waker {
            wake();
        }
    }

    pub fn push_update(&self, update: impl FnOnce(&mut MtrShellState) + Send + 'static) {
        self.push(move |shell| {
            update(shell);
            true
        });
    }

    pub fn spawn_oneshot<T, F>(&self, rx: oneshot::Receiver<T>, apply: F)
    where
        T: Send + 'static,
        F: FnOnce(&mut MtrShellState, Result<T, oneshot::Canceled>) + Send + 'static,
    {
        let queue = self.clone();
        let spawned = std::thread::Builder::new()
            .name("rune-async-oneshot".into())
            .spawn(move || {
                let outcome = futures::executor::block_on(rx);
                queue.push_update(move |shell| apply(shell, outcome));
            });
        if let Err(error) = spawned {
            eprintln!("mtr-oudia-rune: failed to spawn async receiver thread: {error}");
        }
    }

    pub fn drain_into(&self, shell: &mut MtrShellState) -> bool {
        let tasks: VecDeque<Task> = {
            let mut pending = lock(&self.inner.tasks);
            std::mem::take(&mut *pending)
        };
        let mut changed = false;
        for task in tasks {
            changed |= task(shell);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{
            Arc, Mutex,
            atomic::{AtomicUsize, Ordering},
        },
        time::{Duration, Instant},
    };

    use crate::state::AppStatus;

    fn wait_until(condition: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !condition() {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for asynchronous update"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn queue_drains_updates_in_order_and_reports_changes() {
        let queue = AsyncTaskQueue::new();
        let order = Arc::new(Mutex::new(Vec::new()));
        for value in [10, 20] {
            let order = Arc::clone(&order);
            queue.push_update(move |_| {
                order.lock().unwrap().push(value);
            });
        }
        queue.push(|_| false);
        assert_eq!(queue.pending_count(), 3);

        let mut shell = MtrShellState::new(Ok(()));
        assert!(queue.drain_into(&mut shell));
        assert_eq!(*order.lock().unwrap(), vec![10, 20]);
        assert_eq!(queue.pending_count(), 0);
        assert!(!queue.drain_into(&mut shell));
    }

    #[test]
    fn set_waker_is_called_for_every_pushed_update() {
        let queue = AsyncTaskQueue::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        queue.set_waker(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));

        queue.push_update(|shell| {
            shell.status = AppStatus::Detecting;
        });
        queue.push(|_| true);
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn spawn_oneshot_applies_result_on_ui_thread_and_wakes() {
        let queue = AsyncTaskQueue::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        queue.set_waker(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));

        let (tx, rx) = oneshot::channel::<String>();
        queue.spawn_oneshot(rx, |shell, result| match result {
            Ok(endpoint) => {
                shell.apply_detection_result(Ok(vec![mtr_oudia_application::EndpointDto {
                    url: endpoint,
                }]));
            }
            Err(_) => {
                shell.status = AppStatus::DetectionError {
                    title: "自動検出が中断されました".to_string(),
                    detail: "channel closed".to_string(),
                };
            }
        });

        tx.send("http://127.0.0.1:49182/".to_string()).unwrap();
        wait_until(|| wraps_count(&wakes) > 0);
        assert_eq!(queue.pending_count(), 1);

        let mut shell = MtrShellState::new(Ok(()));
        assert!(queue.drain_into(&mut shell));
        assert_eq!(
            shell.status,
            AppStatus::DetectedSingle {
                endpoint: "http://127.0.0.1:49182/".to_string(),
            }
        );
    }

    fn wraps_count(counter: &Arc<AtomicUsize>) -> usize {
        counter.load(Ordering::SeqCst)
    }

    #[test]
    fn spawn_oneshot_reports_cancelled_channel() {
        let queue = AsyncTaskQueue::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        queue.set_waker(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));

        let (tx, rx) = oneshot::channel::<String>();
        drop(tx);
        queue.spawn_oneshot(rx, |shell, result| {
            assert!(result.is_err());
            shell.status = AppStatus::DetectionError {
                title: "自動検出が中断されました".to_string(),
                detail: "バックグラウンド処理との通信が終了しました。".to_string(),
            };
        });
        wait_until(|| wraps_count(&wakes) > 0);

        let mut shell = MtrShellState::new(Ok(()));
        assert!(queue.drain_into(&mut shell));
        assert_eq!(
            shell.status,
            AppStatus::DetectionError {
                title: "自動検出が中断されました".to_string(),
                detail: "バックグラウンド処理との通信が終了しました。".to_string(),
            }
        );
    }
}
