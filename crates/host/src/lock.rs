//! A small spin lock (the runtime has no OS locks wired up yet; held only for short work).

use core::cell::UnsafeCell;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, Ordering};

pub struct Lock<T> {
    held: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: access to `value` only through the guard, which the flag makes exclusive.
unsafe impl<T: Send> Sync for Lock<T> {}

impl<T> Lock<T> {
    pub const fn new(value: T) -> Self {
        Lock { held: AtomicBool::new(false), value: UnsafeCell::new(value) }
    }
    pub fn lock(&self) -> Guard<'_, T> {
        while self.held.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        Guard { lock: self }
    }
    /// The lock, unless another thread holds it now.
    pub fn try_lock(&self) -> Option<Guard<'_, T>> {
        self.held.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).ok().map(|_| Guard { lock: self })
    }
    /// RefinedVI: the lock, waiting up to `ms` milliseconds for the thread that holds it now.
    pub fn lock_within(&self, ms: u64) -> Option<Guard<'_, T>> {
        let from = crate::sys::now_ms();
        // The count ends it where there is no clock (win.rs `now_ms`).
        for _ in 0..1u32 << 26 {
            if let Some(guard) = self.try_lock() {
                return Some(guard);
            }
            if crate::sys::now_ms().saturating_sub(from) >= ms {
                break;
            }
            core::hint::spin_loop();
        }
        None
    }
}

pub struct Guard<'a, T> {
    lock: &'a Lock<T>,
}

impl<T> Deref for Guard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: the guard holds the lock.
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for Guard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: the guard holds the lock.
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for Guard<'_, T> {
    fn drop(&mut self) {
        self.lock.held.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_short_wait_gets_the_lock_and_a_long_one_ends() {
        static LOCK: Lock<u32> = Lock::new(1);
        let held = LOCK.lock();
        // Another thread holds it all the time: no lock, and no endless wait.
        assert!(std::thread::spawn(|| LOCK.lock_within(5).is_none()).join().unwrap());
        let waits = std::thread::spawn(|| LOCK.lock_within(2_000).map(|v| *v));
        std::thread::sleep(Duration::from_millis(5));
        drop(held);
        assert_eq!(waits.join().unwrap(), Some(1));
    }
}
