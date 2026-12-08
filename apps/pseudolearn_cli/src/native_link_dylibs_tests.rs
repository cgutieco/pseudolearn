use super::framework_imports;
use object::macho;

fn minimal_mach_o(dylib_name: Option<&str>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let command_size = dylib_name.map_or(0_u32, |name| {
        let raw = 24_usize.saturating_add(name.len()).saturating_add(1);
        let padded = raw.saturating_add(7) & !7;
        u32::try_from(padded).unwrap_or(0)
    });
    let command_count = u32::from(dylib_name.is_some());
    bytes.extend_from_slice(&macho::MH_MAGIC_64.to_le_bytes());
    bytes.extend_from_slice(&macho::CPU_TYPE_ARM64.0.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&macho::MH_EXECUTE.0.to_le_bytes());
    bytes.extend_from_slice(&command_count.to_le_bytes());
    bytes.extend_from_slice(&command_size.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    if let Some(name) = dylib_name {
        bytes.extend_from_slice(&macho::LC_LOAD_DYLIB.0.to_le_bytes());
        bytes.extend_from_slice(&command_size.to_le_bytes());
        bytes.extend_from_slice(&24_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
        while bytes.len() % 8 != 0 {
            bytes.push(0);
        }
    }
    bytes
}

#[test]
fn detects_security_framework_load_command() -> std::io::Result<()> {
    let security = "/System/Library/Frameworks/Security.framework/Versions/A/Security";
    let imports = framework_imports(&minimal_mach_o(Some(security)))?;
    assert_eq!(imports, vec![security.to_owned()]);
    Ok(())
}

#[test]
fn non_mach_o_bytes_return_an_error_without_panicking() {
    let outcome = framework_imports(b"not a mach-o executable");
    assert!(outcome.is_err());
}

#[test]
fn mach_o_without_framework_dylibs_returns_empty_list() -> std::io::Result<()> {
    assert_eq!(
        framework_imports(&minimal_mach_o(None))?,
        Vec::<String>::new()
    );
    assert_eq!(
        framework_imports(&minimal_mach_o(Some("/usr/lib/libSystem.B.dylib")))?,
        Vec::<String>::new()
    );
    Ok(())
}
