use std::future::Future;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use tokio::sync::watch;

#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Analysis cancelled.")
    }
}
impl std::error::Error for Cancelled {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Running,
    Cancelled,
    Published,
}

#[derive(Clone)]
pub struct Cancellation {
    phase: Arc<Mutex<Phase>>,
    signal: watch::Sender<bool>,
    interruption_error: Arc<Mutex<Option<String>>>,
}

impl Default for Cancellation {
    fn default() -> Self {
        Self {
            phase: Arc::new(Mutex::new(Phase::Running)),
            signal: watch::channel(false).0,
            interruption_error: Arc::new(Mutex::new(None)),
        }
    }
}

impl Cancellation {
    pub fn record_interruption_error(&self, error: String) {
        *self
            .interruption_error
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(error);
    }

    pub fn interruption_error(&self) -> Option<String> {
        self.interruption_error
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn cancel(&self) -> bool {
        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
        if *phase == Phase::Published {
            return false;
        }
        *phase = Phase::Cancelled;
        self.signal.send_replace(true);
        true
    }

    pub fn is_cancelled(&self) -> bool {
        *self.signal.borrow()
    }

    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(Cancelled.into())
        } else {
            Ok(())
        }
    }

    pub async fn cancelled(&self) {
        let mut receiver = self.signal.subscribe();
        while !*receiver.borrow_and_update() {
            if receiver.changed().await.is_err() {
                return;
            }
        }
    }

    /// Only use for cancellation-safe futures, such as a local HTTP request.
    pub async fn run<T>(&self, future: impl Future<Output = Result<T>>) -> Result<T> {
        tokio::select! {
            biased;
            _ = self.cancelled() => Err(Cancelled.into()),
            result = future => result,
        }
    }

    /// Serialize cancellation with the synchronous snapshot transaction.
    pub fn publish<T>(&self, publish: impl FnOnce() -> Result<T>) -> Result<T> {
        let mut phase = self.phase.lock().unwrap_or_else(|p| p.into_inner());
        if *phase == Phase::Cancelled {
            return Err(Cancelled.into());
        }
        let result = publish()?;
        *phase = Phase::Published;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[tokio::test]
    async fn cancellation_wakes_active_and_future_waiters() {
        let cancel = Cancellation::default();
        let worker = cancel.clone();
        let task =
            tokio::spawn(async move { worker.run(std::future::pending::<Result<()>>()).await });
        tokio::task::yield_now().await;
        assert!(cancel.cancel());
        assert!(task.await.unwrap().unwrap_err().is::<Cancelled>());
        assert!(cancel
            .run(async { Ok(42) })
            .await
            .unwrap_err()
            .is::<Cancelled>());
    }

    #[test]
    fn cancellation_prevents_publication_and_completed_publication_wins() {
        let cancel = Cancellation::default();
        cancel.cancel();
        let published = AtomicBool::new(false);
        assert!(cancel
            .publish(|| {
                published.store(true, Ordering::SeqCst);
                Ok(())
            })
            .is_err());
        assert!(!published.load(Ordering::SeqCst));
        let complete = Cancellation::default();
        assert_eq!(complete.publish(|| Ok(42)).unwrap(), 42);
        assert!(!complete.cancel());
        assert!(!complete.is_cancelled());
    }
}
