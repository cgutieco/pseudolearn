use sha2::{Digest, Sha256};
use std::io::{self, Write};

pub(crate) struct ByteCounter {
    total: usize,
}

impl ByteCounter {
    pub(crate) fn new() -> Self {
        Self { total: 0 }
    }

    #[cfg(test)]
    pub(crate) fn with_total(total: usize) -> Self {
        Self { total }
    }

    pub(crate) fn total(&self) -> usize {
        self.total
    }
}

impl Write for ByteCounter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.total = self.total.saturating_add(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) struct DigestWriter<'hasher> {
    hasher: &'hasher mut Sha256,
}

impl<'hasher> DigestWriter<'hasher> {
    pub(crate) fn new(hasher: &'hasher mut Sha256) -> Self {
        Self { hasher }
    }
}

impl Write for DigestWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.hasher.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
