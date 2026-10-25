//! Bounded byte ring buffer between the audio reader thread and the cpal
//! callback. Backpressure: `push` blocks (condvar) while full; `pop_slice`
//! never blocks (underrun = silence).

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

pub struct Ring {
    data: Mutex<VecDeque<u8>>,
    capacity: usize,
    space: Condvar,
}

impl Ring {
    pub fn with_capacity(capacity: usize) -> Self {
        Ring {
            data: Mutex::new(VecDeque::with_capacity(capacity)),
            capacity,
            space: Condvar::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.data.lock().expect("ring lock").len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Blocking push of a whole buffer; wakes after a clear() so a stale
    /// reader cannot block forever after a seek.
    pub fn push(&self, bytes: &[u8], interrupted: &dyn Fn() -> bool) {
        let mut guard = self.data.lock().expect("ring lock");
        let mut offset = 0;
        while offset < bytes.len() {
            while guard.len() >= self.capacity {
                if interrupted() {
                    return;
                }
                guard = self
                    .space
                    .wait_timeout(guard, std::time::Duration::from_millis(100))
                    .expect("ring lock")
                    .0;
            }
            let room = self.capacity - guard.len();
            let take = room.min(bytes.len() - offset);
            guard.extend(&bytes[offset..offset + take]);
            offset += take;
        }
    }

    /// Non-blocking pop up to `out.len()` bytes; returns how many were filled.
    pub fn pop_slice(&self, out: &mut [u8]) -> usize {
        let mut guard = self.data.lock().expect("ring lock");
        let n = out.len().min(guard.len());
        for slot in out.iter_mut().take(n) {
            *slot = guard.pop_front().expect("len checked above");
        }
        if n > 0 {
            self.space.notify_all();
        }
        n
    }

    /// Drop all buffered bytes and wake any blocked producer.
    pub fn clear(&self) {
        let mut guard = self.data.lock().expect("ring lock");
        guard.clear();
        self.space.notify_all();
    }
}
