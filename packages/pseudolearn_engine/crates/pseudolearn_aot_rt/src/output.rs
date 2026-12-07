use crate::context::AotRuntimeContext;
use crate::format::format_word;
use crate::guard::{Entry, run_entry};
use crate::kinds::{NEWLINE_FLAG, STATEMENT_END_FLAG, kind_code, kind_from_code, profile_index};
use crate::trap::Trap;
use std::io::Write;

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_write(
    context: *mut AotRuntimeContext,
    site: u32,
    word: u64,
    descriptor: u32,
) -> u32 {
    run_entry(context, site, |entry| write_value(entry, word, descriptor))
}

pub(crate) fn publish_output(entry: &mut Entry<'_>) -> Result<(), Trap> {
    let Err(_) = entry.engine.flush_output() else {
        return Ok(());
    };
    let Some(site) = entry.engine.last_output_site else {
        return Ok(());
    };
    entry.site = site;
    Err(Trap::resources_exhausted())
}

fn write_value(entry: &mut Entry<'_>, word: u64, descriptor: u32) -> Result<u64, Trap> {
    let kind = kind_from_code(kind_code(descriptor))?;
    let mut text = format_word(entry.engine, word, (kind, profile_index(descriptor)))?;
    if descriptor & NEWLINE_FLAG != 0 {
        text.push('\n');
    }
    entry.engine.last_output_site = Some(entry.site);
    entry
        .engine
        .streams
        .output
        .write_all(text.as_bytes())
        .map_err(|_| Trap::resources_exhausted())?;
    entry.engine.console_line.extend_from_slice(text.as_bytes());
    if descriptor & STATEMENT_END_FLAG != 0 {
        let bytes = std::mem::take(&mut entry.engine.console_line);
        entry
            .engine
            .effects
            .record_console("write", bytes.clone(), bytes)?;
    }
    Ok(0)
}
