use std::{borrow::Cow, fmt::Display};

use tokio_util::sync::CancellationToken;
use tracing::{Instrument, debug, error, trace};

/// Spawns a future with tracing instrumentation.
#[track_caller]
pub fn spawn<E: Display + Send + 'static>(
    span: tracing::Span,
    name: impl Into<Cow<'static, str>>,
    fut: impl std::future::Future<Output = Result<(), E>> + Send + 'static,
) -> tokio::task::JoinHandle<()> {
    let name = name.into();
    let fut = async move {
        trace!("started");
        tokio::pin!(fut);
        let mut trace_interval = tokio::time::interval(std::time::Duration::from_secs(5));

        loop {
            tokio::select! {
                _ = trace_interval.tick() => {
                    trace!("still running");
                },
                r = &mut fut => {
                    match r {
                        Ok(_) => {
                            trace!("finished");
                        }
                        Err(e) => {
                            error!("{name} finished with error: {:#}", e)
                        }
                    }
                    return;
                }
            }
        }
    }
    .instrument(span);
    tokio::task::spawn(fut)
}

#[track_caller]
pub fn spawn_with_cancel<E: Display + Send + 'static>(
    span: tracing::Span,
    name: impl Into<Cow<'static, str>>,
    cancellation_token: CancellationToken,
    fut: impl std::future::Future<Output = Result<(), E>> + Send + 'static,
) -> tokio::task::JoinHandle<()> {
    spawn(span, name, async move {
        tokio::select! {
            biased;
            _ = cancellation_token.cancelled() => {
                debug!("task cancelled");
                Ok(())
            },
            r = fut => {
                if let Err(e) = &r
                    && cancellation_token.is_cancelled()
                {
                    debug!("task finished with error after cancellation: {e:#}");
                    return Ok(());
                }
                r
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    use tokio_util::sync::CancellationToken;
    use tracing::{Level, Metadata, Subscriber, span};

    use super::spawn_with_cancel;

    struct ErrorCountingSubscriber {
        errors: Arc<AtomicUsize>,
    }

    impl Subscriber for ErrorCountingSubscriber {
        fn enabled(&self, metadata: &Metadata<'_>) -> bool {
            *metadata.level() <= Level::ERROR
        }
        fn new_span(&self, _span: &span::Attributes<'_>) -> span::Id {
            span::Id::from_u64(1)
        }
        fn record(&self, _span: &span::Id, _values: &span::Record<'_>) {}
        fn record_follows_from(&self, _span: &span::Id, _follows: &span::Id) {}
        fn event(&self, event: &tracing::Event<'_>) {
            if *event.metadata().level() == Level::ERROR {
                self.errors.fetch_add(1, Ordering::Relaxed);
            }
        }
        fn enter(&self, _span: &span::Id) {}
        fn exit(&self, _span: &span::Id) {}
    }

    #[tokio::test]
    async fn pre_cancelled_token_does_not_poll_future() {
        for _ in 0..50 {
            let token = CancellationToken::new();
            token.cancel();
            let polled = Arc::new(AtomicBool::new(false));
            let polled_clone = polled.clone();

            spawn_with_cancel(tracing::Span::none(), "pre_cancelled", token, async move {
                polled_clone.store(true, Ordering::SeqCst);
                Err::<(), _>("should not run")
            })
            .await
            .unwrap();

            assert!(!polled.load(Ordering::SeqCst));
        }
    }

    #[tokio::test]
    async fn error_after_cancellation_is_not_logged_as_error() {
        let errors = Arc::new(AtomicUsize::new(0));
        let subscriber = ErrorCountingSubscriber {
            errors: errors.clone(),
        };
        let _guard = tracing::subscriber::set_default(subscriber);

        let token = CancellationToken::new();
        let token_for_task = token.clone();
        let started = Arc::new(tokio::sync::Notify::new());
        let started_clone = started.clone();

        let handle = spawn_with_cancel(tracing::Span::none(), "racing_task", token, async move {
            started_clone.notify_one();
            // Simulate cancelling on another thread while this poll returns Err.
            token_for_task.cancel();
            Err::<(), _>("chunk tracker empty, torrent was paused")
        });

        started.notified().await;
        handle.await.unwrap();
        assert_eq!(errors.load(Ordering::Relaxed), 0);

        let uncancelled_token = CancellationToken::new();
        spawn_with_cancel(
            tracing::Span::none(),
            "failing_task",
            uncancelled_token,
            async { Err::<(), _>("real failure") },
        )
        .await
        .unwrap();
        assert_eq!(errors.load(Ordering::Relaxed), 1);
    }
}
