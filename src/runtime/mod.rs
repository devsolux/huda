pub mod auth;
pub mod framing;
pub mod ipc;
pub mod profile;
pub use profile::Profile;

pub mod helper;
mod transport;

/// How long a listener keeps going when `accept` fails. One failure is about one peer (it left
/// before it was accepted) or passes (too many open files), and a listener that ends for it takes
/// every other client down. Failures without a break in between mean the listener is broken.
#[derive(Default)]
pub(crate) struct AcceptFailures(u32);
impl AcceptFailures {
    /// Ten seconds of retries, one every 25 ms.
    const LIMIT: u32 = 400;
    pub(crate) fn reset(&mut self) {
        self.0 = 0;
    }
    /// Counts one failure, and tells whether to try again.
    pub(crate) fn retry(&mut self) -> bool {
        self.0 += 1;
        self.0 < Self::LIMIT
    }
}

#[cfg(test)]
mod tests {
    use super::AcceptFailures;

    #[test]
    fn only_failures_without_a_break_end_a_listener() {
        let mut failures = AcceptFailures::default();
        for _ in 0..3 {
            assert!((1..AcceptFailures::LIMIT).all(|_| failures.retry()));
            failures.reset();
        }
        assert!((1..AcceptFailures::LIMIT).all(|_| failures.retry()));
        assert!(!failures.retry());
    }
}
#[cfg(windows)]
pub(crate) mod windows_security;
