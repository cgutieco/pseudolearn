use object::{Object, ObjectSymbol};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

pub(crate) const ENABLE_NETWORK_SYMBOL: &str = "rt_aot_enable_network";
pub(crate) const LIBRARIES: &[(&str, &[&str])] = &[
    (
        "/System/Library/Frameworks/CoreFoundation.framework/Versions/A/CoreFoundation",
        &["_CF", "_kCF", "___CF"],
    ),
    (
        "/System/Library/Frameworks/Security.framework/Versions/A/Security",
        &["_Sec", "_kSec"],
    ),
];
const SYSTEM_LIBRARY: &str = "/usr/lib/libSystem.B.dylib";
const STUB_BINDER: &str = "dyld_stub_binder";

pub(crate) struct MachOStubPlan {
    pub(crate) files: Vec<PathBuf>,
    pub(crate) extra_flags: Vec<OsString>,
}

pub(crate) fn object_references_symbol(object_bytes: &[u8], expected: &str) -> Result<bool> {
    let file = object::File::parse(object_bytes).map_err(Error::other)?;
    for symbol in file.symbols() {
        if !symbol.is_undefined() {
            continue;
        }
        if let Ok(name) = symbol.name()
            && name.strip_prefix('_').unwrap_or(name) == expected
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn write_stubs(
    undefined_symbols: &[&str],
    architecture: &str,
    directory: &Path,
    needs_frameworks: bool,
) -> Result<MachOStubPlan> {
    let mut files = Vec::new();
    let mut extra_flags = Vec::new();
    let mut remaining: BTreeSet<String> = undefined_symbols
        .iter()
        .map(|symbol| (*symbol).to_owned())
        .collect();
    remaining.insert(STUB_BINDER.to_owned());
    for (index, (install_name, prefixes)) in LIBRARIES.iter().enumerate() {
        let owned = partition_framework_symbols(&mut remaining, prefixes);
        if needs_frameworks {
            let path = directory.join(format!("framework{index}.tbd"));
            std::fs::write(&path, stub(install_name, architecture, &owned))?;
            files.push(path);
        } else {
            for symbol in owned {
                extra_flags.push(OsString::from("-U"));
                extra_flags.push(OsString::from(symbol));
            }
        }
    }
    let path = directory.join("system.tbd");
    std::fs::write(&path, stub(SYSTEM_LIBRARY, architecture, &remaining))?;
    files.push(path);
    Ok(MachOStubPlan { files, extra_flags })
}

pub(crate) fn partition_framework_symbols(
    remaining: &mut BTreeSet<String>,
    prefixes: &[&str],
) -> BTreeSet<String> {
    let owned: BTreeSet<String> = remaining
        .iter()
        .filter(|symbol| prefixes.iter().any(|prefix| symbol.starts_with(prefix)))
        .cloned()
        .collect();
    remaining.retain(|symbol| !owned.contains(symbol));
    owned
}

fn stub(install_name: &str, architecture: &str, symbols: &BTreeSet<String>) -> String {
    let listed: Vec<String> = symbols.iter().map(|symbol| format!("'{symbol}'")).collect();
    format!(
        "--- !tapi-tbd\ntbd-version: 4\ntargets: [ {architecture}-macos ]\ninstall-name: '{install_name}'\nexports:\n  - targets: [ {architecture}-macos ]\n    symbols: [ {} ]\n...\n",
        listed.join(", ")
    )
}

#[cfg(test)]
#[path = "native_link_stubs_tests.rs"]
mod native_link_stubs_tests;
