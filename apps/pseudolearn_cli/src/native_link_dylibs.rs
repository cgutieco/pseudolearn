use crate::native_link_stubs::LIBRARIES;
use object::read::macho::{LoadCommandVariant, MachOFile64};
use object::{Endianness, Object, ObjectSymbol};
use std::collections::BTreeSet;
use std::io::{Error, Result};

pub(crate) fn framework_imports(executable: &[u8]) -> Result<Vec<String>> {
    let macho = MachOFile64::<Endianness>::parse(executable).map_err(Error::other)?;
    let endian = macho.endian();
    let mut found = BTreeSet::new();
    let mut commands = macho.macho_load_commands().map_err(Error::other)?;
    while let Some(command) = commands.next().map_err(Error::other)? {
        if let LoadCommandVariant::Dylib(dylib) = command.variant().map_err(Error::other)? {
            let bytes = command
                .string(endian, dylib.dylib.name)
                .map_err(Error::other)?;
            if let Ok(name) = std::str::from_utf8(bytes)
                && is_framework_library(name)
            {
                found.insert(name.to_owned());
            }
        }
    }
    collect_undefined_framework_symbols(&macho, &mut found);
    Ok(found.into_iter().collect())
}

fn is_framework_library(install_name: &str) -> bool {
    LIBRARIES
        .iter()
        .any(|(library, _)| *library == install_name)
}

fn collect_undefined_framework_symbols(
    macho: &MachOFile64<'_, Endianness>,
    found: &mut BTreeSet<String>,
) {
    for symbol in macho.symbols() {
        if !symbol.is_undefined() {
            continue;
        }
        let Ok(name) = symbol.name() else { continue };
        if LIBRARIES
            .iter()
            .any(|(_, prefixes)| prefixes.iter().any(|prefix| name.starts_with(prefix)))
        {
            found.insert(name.to_owned());
        }
    }
}

#[cfg(test)]
#[path = "native_link_dylibs_tests.rs"]
mod native_link_dylibs_tests;
