use crate::{Handle, MemoryError};

#[cfg(test)]
#[path = "root_source_tests.rs"]
mod root_source_tests;

pub trait RootSource {
    fn collect_roots(&mut self, output: &mut Vec<Handle>) -> Result<(), MemoryError>;
}

impl RootSource for &[Handle] {
    fn collect_roots(&mut self, output: &mut Vec<Handle>) -> Result<(), MemoryError> {
        output
            .try_reserve(self.len())
            .map_err(|_| MemoryError::Resource)?;
        output.extend_from_slice(self);
        Ok(())
    }
}

impl<const COUNT: usize> RootSource for &[Handle; COUNT] {
    fn collect_roots(&mut self, output: &mut Vec<Handle>) -> Result<(), MemoryError> {
        output
            .try_reserve(COUNT)
            .map_err(|_| MemoryError::Resource)?;
        output.extend_from_slice(*self);
        Ok(())
    }
}

impl RootSource for &Vec<Handle> {
    fn collect_roots(&mut self, output: &mut Vec<Handle>) -> Result<(), MemoryError> {
        output
            .try_reserve(self.len())
            .map_err(|_| MemoryError::Resource)?;
        output.extend_from_slice(self);
        Ok(())
    }
}

impl<Source: RootSource + ?Sized> RootSource for &mut Source {
    fn collect_roots(&mut self, output: &mut Vec<Handle>) -> Result<(), MemoryError> {
        (**self).collect_roots(output)
    }
}

pub struct ExtraRoots<'extra, Source> {
    pub base: Source,
    pub extra: &'extra [Handle],
}

impl<Source: RootSource> RootSource for ExtraRoots<'_, Source> {
    fn collect_roots(&mut self, output: &mut Vec<Handle>) -> Result<(), MemoryError> {
        self.base.collect_roots(output)?;
        output
            .try_reserve(self.extra.len())
            .map_err(|_| MemoryError::Resource)?;
        output.extend_from_slice(self.extra);
        Ok(())
    }
}
