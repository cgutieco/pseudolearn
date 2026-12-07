use crate::context::AotRuntimeContext;
use crate::format::format_word_into;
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
    let mut line = std::mem::take(&mut entry.engine.console_line);
    let start = line.len();
    let result = format_and_write(entry, &mut line, (word, kind, descriptor), start);
    entry.engine.console_line = line;
    result.map(|()| 0)
}

fn format_and_write(
    entry: &mut Entry<'_>,
    line: &mut Vec<u8>,
    (word, kind, descriptor): (u64, pseudolearn_runtime::ValueKind, u32),
    start: usize,
) -> Result<(), Trap> {
    format_word_into(entry.engine, word, (kind, profile_index(descriptor)), line)?;
    if descriptor & NEWLINE_FLAG != 0 {
        line.push(b'\n');
    }
    entry.engine.last_output_site = Some(entry.site);
    let written = line.get(start..).unwrap_or_default();
    if entry.engine.streams.output.write_all(written).is_err() {
        line.truncate(start);
        return Err(Trap::resources_exhausted());
    }
    if descriptor & STATEMENT_END_FLAG != 0 {
        entry.engine.effects.record_console_output("write", line)?;
    }
    Ok(())
}
