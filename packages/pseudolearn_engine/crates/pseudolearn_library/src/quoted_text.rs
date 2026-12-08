use pseudolearn_runtime::{
    ExtraRoots, Handle, Heap, MemoryError, RootSource, new_text_with_roots, text_cells,
    text_content, text_length,
};

pub fn quote_text(
    heap: &mut Heap,
    handle: Handle,
    mut roots: &[Handle],
) -> Result<Handle, MemoryError> {
    quote_text_with_roots(heap, handle, &mut roots)
}

pub fn quote_text_with_roots(
    heap: &mut Heap,
    handle: Handle,
    roots: &mut dyn RootSource,
) -> Result<Handle, MemoryError> {
    let content = text_content(heap, handle)?;
    let mut quoted = String::new();
    let maximum = content
        .len()
        .checked_mul(10)
        .and_then(|count| count.checked_add(2))
        .ok_or(MemoryError::Resource)?;
    quoted
        .try_reserve(maximum)
        .map_err(|_| MemoryError::Resource)?;
    quoted.push('"');
    for character in content.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            control if control.is_control() => quoted.extend(control.escape_unicode()),
            ordinary => quoted.push(ordinary),
        }
    }
    quoted.push('"');
    let extra = [handle];
    let mut combined = ExtraRoots {
        base: roots,
        extra: &extra,
    };
    new_text_with_roots(heap, &quoted, false, &mut combined)
}

pub fn quote_cells_bound(heap: &Heap, handle: Handle) -> Result<u64, MemoryError> {
    text_cells(
        text_length(heap, handle)?
            .checked_mul(10)
            .and_then(|points| points.checked_add(2))
            .ok_or(MemoryError::Resource)?,
    )
}
