use std::mem::MaybeUninit;
use std::ops::{Deref, DerefMut, Drop};
use std::{ptr, sync::atomic};

/// String that is zeroed when dropped
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafeString {
    inner: String,
}

impl SafeString {
    pub fn new() -> SafeString {
        SafeString {
            inner: String::new(),
        }
    }

    pub fn from_string(inner: String) -> SafeString {
        SafeString { inner }
    }

    pub fn into_inner(mut self) -> String {
        self.wipe_unused();
        std::mem::take(&mut self.inner)
    }

    /// Like [`String::push`], but wipes the buffer it outgrows. Other methods that grow the
    /// string, such as `push_str`, do not.
    pub fn push(&mut self, c: char) {
        if self.inner.len() + c.len_utf8() > self.inner.capacity() {
            let mut grown = String::with_capacity((self.inner.capacity() * 2).max(8));
            grown.push_str(&self.inner);
            // Drops the old string, which wipes it.
            *self = SafeString::from_string(grown);
        }
        self.inner.push(c);
    }

    /// Zeroes the buffer after the string, where removed characters remain.
    fn wipe_unused(&mut self) {
        // SAFETY: Only the bytes after the string change, so it stays valid UTF-8.
        for byte in unsafe { self.inner.as_mut_vec() }.spare_capacity_mut() {
            unsafe { ptr::write_volatile(byte, MaybeUninit::new(0)) };
        }
    }
}

impl Drop for SafeString {
    fn drop(&mut self) {
        self.inner.clear();
        self.wipe_unused();

        atomic::fence(atomic::Ordering::SeqCst);
        atomic::compiler_fence(atomic::Ordering::SeqCst);
    }
}

impl Deref for SafeString {
    type Target = String;

    fn deref(&self) -> &String {
        &self.inner
    }
}

impl DerefMut for SafeString {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl From<String> for SafeString {
    fn from(value: String) -> SafeString {
        SafeString::from_string(value)
    }
}

impl From<&str> for SafeString {
    fn from(value: &str) -> SafeString {
        value.to_string().into()
    }
}

impl Default for SafeString {
    fn default() -> Self {
        Self::new()
    }
}
