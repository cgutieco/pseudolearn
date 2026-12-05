use crate::native_linker::link_executable;
use std::io::Result;
use std::path::{Path, PathBuf};

const CAPACITY: usize = 32;

struct CachedExecutable {
    object: Vec<u8>,
    path: PathBuf,
}

pub struct ExecutableCache {
    directory: PathBuf,
    entries: Vec<CachedExecutable>,
    counter: u64,
}

impl ExecutableCache {
    pub fn create() -> Result<Self> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let directory =
            std::env::temp_dir().join(format!("pseudo_aot_{}_{nanos}", std::process::id()));
        std::fs::create_dir_all(&directory)?;
        Ok(Self {
            directory,
            entries: Vec::new(),
            counter: 0,
        })
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn executable_for(&mut self, object: &[u8]) -> Result<PathBuf> {
        self.executable_for_with(object, |bytes, output| {
            link_executable(bytes, output)
                .map_err(|failure| std::io::Error::other(format!("{failure:?}")))
        })
    }

    pub fn executable_for_with(
        &mut self,
        object: &[u8],
        link: impl Fn(&[u8], &Path) -> Result<()>,
    ) -> Result<PathBuf> {
        if let Some(found) = self.entries.iter().find(|entry| entry.object == object) {
            return Ok(found.path.clone());
        }
        let path = if self.entries.len() >= CAPACITY {
            let slot = self.entries.remove(0).path;
            self.relink_slot(object, &slot, link)?;
            slot
        } else {
            self.counter = self.counter.saturating_add(1);
            let path = self.directory.join(format!("program_{}", self.counter));
            link(object, &path)?;
            path
        };
        self.entries.push(CachedExecutable {
            object: object.to_vec(),
            path: path.clone(),
        });
        Ok(path)
    }

    fn relink_slot(
        &self,
        object: &[u8],
        slot: &Path,
        link: impl Fn(&[u8], &Path) -> Result<()>,
    ) -> Result<()> {
        let staging = self.directory.join("staging");
        let outcome = link(object, &staging).and_then(|()| rewrite_in_place(&staging, slot));
        if outcome.is_err() {
            let _removed = std::fs::remove_file(slot);
            let _staged = std::fs::remove_file(&staging);
        }
        outcome
    }
}

fn rewrite_in_place(staging: &Path, slot: &Path) -> Result<()> {
    let mut source = std::fs::File::open(staging)?;
    let mut target = std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(slot)?;
    std::io::copy(&mut source, &mut target)?;
    target.sync_all()?;
    std::fs::remove_file(staging)
}

impl Drop for ExecutableCache {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.directory);
    }
}
