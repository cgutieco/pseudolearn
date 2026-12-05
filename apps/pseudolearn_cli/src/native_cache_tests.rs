use super::native_cache::ExecutableCache;
use std::cell::Cell;
use std::io::Result;
use std::path::Path;

fn object(number: u32) -> Vec<u8> {
    format!("object {number}").into_bytes()
}

fn fake_link(calls: &Cell<u32>) -> impl Fn(&[u8], &Path) -> Result<()> + '_ {
    move |bytes, output| {
        calls.set(calls.get().saturating_add(1));
        std::fs::write(output, bytes)
    }
}

fn filled(cache: &mut ExecutableCache, calls: &Cell<u32>) -> Result<Vec<std::path::PathBuf>> {
    (0..32)
        .map(|number| cache.executable_for_with(&object(number), fake_link(calls)))
        .collect()
}

#[cfg(unix)]
#[test]
fn an_evicted_slot_keeps_its_path_and_inode_with_the_new_program() -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let calls = Cell::new(0);
    let mut cache = ExecutableCache::create()?;
    let paths = filled(&mut cache, &calls)?;
    let oldest = paths.first().cloned().unwrap_or_default();
    let inode = std::fs::metadata(&oldest)?.ino();
    let reused = cache.executable_for_with(&object(32), fake_link(&calls))?;
    assert_eq!(reused, oldest);
    assert_eq!(std::fs::metadata(&reused)?.ino(), inode);
    assert_eq!(std::fs::read(&reused)?, object(32));
    assert!(!cache.directory().join("staging").exists());
    Ok(())
}

#[test]
fn a_failed_relink_leaves_no_entry_pointing_at_old_bytes() -> Result<()> {
    let calls = Cell::new(0);
    let mut cache = ExecutableCache::create()?;
    let paths = filled(&mut cache, &calls)?;
    let oldest = paths.first().cloned().unwrap_or_default();
    let failing = |_: &[u8], _: &Path| Err(std::io::Error::other("linker failed"));
    assert!(cache.executable_for_with(&object(32), failing).is_err());
    assert!(!oldest.exists());
    let before = calls.get();
    let relinked = cache.executable_for_with(&object(0), fake_link(&calls))?;
    assert_eq!(calls.get(), before.saturating_add(1));
    assert_eq!(std::fs::read(relinked)?, object(0));
    Ok(())
}

#[test]
fn a_repeated_object_is_served_without_linking() -> Result<()> {
    let calls = Cell::new(0);
    let mut cache = ExecutableCache::create()?;
    let first = cache.executable_for_with(&object(1), fake_link(&calls))?;
    let second = cache.executable_for_with(&object(1), fake_link(&calls))?;
    assert_eq!(first, second);
    assert_eq!(calls.get(), 1);
    Ok(())
}
