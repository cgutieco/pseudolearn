use super::{LIBRARIES, partition_framework_symbols, write_stubs};
use crate::runtime_archive::RUNTIME_ARCHIVES;
use object::read::archive::ArchiveFile;
use object::{Object, ObjectSymbol};
use std::collections::BTreeSet;
use std::io::{Error, Result};

fn live_undefined_symbols(archive_bytes: &[u8]) -> Result<Vec<String>> {
    let mut defined = BTreeSet::new();
    let mut referenced = BTreeSet::new();
    let archive = ArchiveFile::parse(archive_bytes).map_err(Error::other)?;
    for member in archive.members() {
        let member = member.map_err(Error::other)?;
        let bytes = member.data(archive_bytes).map_err(Error::other)?;
        if object::File::parse(bytes).is_ok() {
            collect_symbols(bytes, (&mut defined, &mut referenced))?;
        }
    }
    Ok(referenced.difference(&defined).cloned().collect())
}

fn collect_symbols(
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

fn table_matches_archive(embedded: &[&str], archive_bytes: &[u8]) -> Result<bool> {
    let computed = live_undefined_symbols(archive_bytes)?;
    let embedded_owned: Vec<String> = embedded.iter().map(|symbol| (*symbol).to_owned()).collect();
    Ok(embedded_owned == computed)
}

#[test]
fn embedded_mach_o_symbol_table_matches_live_archive_scan() -> Result<()> {
    for runtime in RUNTIME_ARCHIVES {
        if !runtime.triple.contains("apple-darwin") {
            continue;
        }
        assert!(table_matches_archive(
            runtime.undefined_symbols,
            runtime.archive
        )?);
    }
    Ok(())
}

#[test]
fn tampered_symbol_table_missing_an_entry_fails_verification() -> Result<()> {
    for runtime in RUNTIME_ARCHIVES {
        if !runtime.triple.contains("apple-darwin") || runtime.undefined_symbols.is_empty() {
            continue;
        }
        let truncated = runtime.undefined_symbols.get(1..).unwrap_or_default();
        assert!(!table_matches_archive(truncated, runtime.archive)?);
    }
    Ok(())
}

#[test]
fn symbols_without_framework_prefixes_yield_empty_framework_sets() {
    let mut remaining: BTreeSet<String> = ["_malloc", "_free", "_write"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    for (_, prefixes) in LIBRARIES {
        let owned = partition_framework_symbols(&mut remaining, prefixes);
        assert!(owned.is_empty());
    }
    assert_eq!(remaining.len(), 3);
}

#[test]
fn triple_underscore_cf_symbol_is_classified_into_core_foundation() {
    let mut remaining: BTreeSet<String> = ["___CFConstantStringClassReference", "_malloc"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let Some((_, core_foundation_prefixes)) = LIBRARIES.first() else {
        return;
    };
    let owned = partition_framework_symbols(&mut remaining, core_foundation_prefixes);
    assert!(owned.contains("___CFConstantStringClassReference"));
    assert!(!remaining.contains("___CFConstantStringClassReference"));
    assert!(remaining.contains("_malloc"));
}

#[test]
fn omitting_frameworks_skips_framework_tbds_and_emits_dynamic_lookup_flags() -> Result<()> {
    let directory =
        std::env::temp_dir().join(format!("pseudolearn_stubs_test_{}", std::process::id()));
    std::fs::create_dir_all(&directory)?;
    let symbols = ["_CFRelease", "_SecTrustEvaluate", "_malloc"];
    let plan = write_stubs(&symbols, "arm64", &directory, false)?;
    assert_eq!(plan.files.len(), 1);
    assert!(plan.files.iter().all(|path| path.ends_with("system.tbd")));
    let flags: Vec<String> = plan
        .extra_flags
        .iter()
        .map(|flag| flag.to_string_lossy().into_owned())
        .collect();
    assert_eq!(flags, ["-U", "_CFRelease", "-U", "_SecTrustEvaluate"]);
    let _removed = std::fs::remove_dir_all(&directory);
    Ok(())
}
