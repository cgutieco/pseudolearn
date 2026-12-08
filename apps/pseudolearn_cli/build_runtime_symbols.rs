use object::read::archive::ArchiveFile;
use object::{Object, ObjectSymbol};
use std::collections::BTreeSet;
use std::io::{Error, Result};

pub fn undefined_archive_symbols(archive_bytes: &[u8]) -> Result<Vec<String>> {
    let mut defined = BTreeSet::new();
    let mut referenced = BTreeSet::new();
    let archive = ArchiveFile::parse(archive_bytes).map_err(Error::other)?;
    for member in archive.members() {
        let member = member.map_err(Error::other)?;
        let bytes = member.data(archive_bytes).map_err(Error::other)?;
        if object::File::parse(bytes).is_ok() {
            collect_object_symbols(bytes, (&mut defined, &mut referenced))?;
        }
    }
    Ok(referenced.difference(&defined).cloned().collect())
}

fn collect_object_symbols(
    bytes: &[u8],
    (defined, referenced): (&mut BTreeSet<String>, &mut BTreeSet<String>),
) -> Result<()> {
    let file = object::File::parse(bytes).map_err(Error::other)?;
    for symbol in file.symbols() {
        let Ok(name) = symbol.name() else { continue };
        if symbol.is_undefined() {
            referenced.insert(name.to_owned());
        } else if symbol.is_global() {
            defined.insert(name.to_owned());
        }
    }
    Ok(())
}
