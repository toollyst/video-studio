use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

/// Something the card will tell once, some time later. One waits for it, another brings it.
pub(crate) struct Later<T>(Arc<Mutex<State<T>>>);

struct State<T> {
    value: Option<T>,
    waiting: Option<Waker>,
}

impl<T> Later<T> {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(State {
            value: None,
            waiting: None,
        })))
    }

    pub(crate) fn tell(&self, value: T) {
        let mut state = self.state();
        state.value = Some(value);
        if let Some(waiting) = state.waiting.take() {
            waiting.wake();
        }
    }

    pub(crate) async fn told(&self) -> T {
        std::future::poll_fn(|cx| {
            let mut state = self.state();
            match state.value.take() {
                Some(value) => Poll::Ready(value),
                None => {
                    state.waiting = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await
    }

    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Clone for Later<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}
