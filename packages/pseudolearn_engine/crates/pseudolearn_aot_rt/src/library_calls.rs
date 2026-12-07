use crate::cells::store_word;
use crate::context::AotRuntimeContext;
use crate::effect_channel::EffectChannel;
use crate::effects::{
    EffectFrame, HEADER_WORDS, decode_arguments, operation_at, result_cell_count, store_reply,
};
use crate::guard::{Entry, borrow_slice_mut, run_entry};
use crate::trap::Trap;
use pseudolearn_runtime::{EffectOperation, Handle, HostReply, HostValue};

const VIEW_CELLS: u64 = 1;

#[unsafe(no_mangle)]
pub extern "C" fn rt_aot_library_call(
    context: *mut AotRuntimeContext,
    site: u32,
    descriptor: u32,
    buffer: *mut u64,
) -> u32 {
    run_entry(context, site, |entry| {
        let operation = operation_at(descriptor)?;
        if operation.effect {
            return Err(internal());
        }
        let count = HEADER_WORDS
            .saturating_add(operation.parameters.len())
            .saturating_add(result_cell_count(operation));
        let words = borrow_slice_mut(buffer, count).ok_or_else(internal)?;
        let mut frame = EffectFrame::split(operation, words)?;
        perform_library_operation(entry, operation, &mut frame)
    })
}

pub(crate) fn perform_library_operation(
    entry: &mut Entry<'_>,
    operation: &'static EffectOperation,
    frame: &mut EffectFrame<'_>,
) -> Result<u64, Trap> {
    if answer_locally(entry, operation, frame)? {
        return Ok(0);
    }
    let receiver = Handle(u32::try_from(frame.capability).map_err(|_| internal())?);
    let arguments = decode_arguments(entry, operation, frame.arguments)?;
    let reply = local_effect_reply(entry, receiver, operation, &arguments)?;
    store_reply(entry, operation, frame, &reply)?;
    Ok(0)
}

fn answer_locally(
    entry: &mut Entry<'_>,
    operation: &EffectOperation,
    frame: &mut EffectFrame<'_>,
) -> Result<bool, Trap> {
    if let Some(value) =
        pseudolearn_library::local_text_query(&entry.engine.heap, operation, frame.arguments)?
    {
        store_reply(entry, operation, frame, &HostReply::Committed(value))?;
        return Ok(true);
    }
    if pseudolearn_library::is_local_json_view(operation) {
        return answer_json_view(entry, operation, frame);
    }
    if pseudolearn_library::is_local_json_build(operation) {
        return answer_json_build(entry, operation, frame);
    }
    if operation.family == "json" {
        let receiver = Handle(u32::try_from(frame.capability).map_err(|_| internal())?);
        if let Some(value) =
            pseudolearn_library::local_json_query(&entry.engine.heap, receiver, operation)?
        {
            store_reply(entry, operation, frame, &HostReply::Committed(value))?;
            return Ok(true);
        }
    }
    Ok(false)
}

fn answer_json_view(
    entry: &mut Entry<'_>,
    operation: &EffectOperation,
    frame: &mut EffectFrame<'_>,
) -> Result<bool, Trap> {
    let receiver = Handle(u32::try_from(frame.capability).map_err(|_| internal())?);
    let roots = view_roots(entry, operation, frame, receiver)?;
    let call =
        pseudolearn_library::LocalJsonViewCall::new(receiver, operation, frame.arguments, &roots);
    let Some(value) = pseudolearn_library::local_json_view(&mut entry.engine.heap, call)? else {
        return Ok(false);
    };
    store_local_view(entry, frame, value)?;
    Ok(true)
}

fn answer_json_build(
    entry: &mut Entry<'_>,
    operation: &EffectOperation,
    frame: &mut EffectFrame<'_>,
) -> Result<bool, Trap> {
    let receiver = Handle(u32::try_from(frame.capability).map_err(|_| internal())?);
    let roots = match pseudolearn_library::local_json_build_cells(
        &entry.engine.heap,
        receiver,
        operation,
        frame.arguments,
    ) {
        Some(cells) => entry.allocation_roots(cells)?,
        None => entry.roots()?,
    };
    let call =
        pseudolearn_library::LocalJsonBuildCall::new(receiver, operation, frame.arguments, &roots);
    let Some(value) = pseudolearn_library::local_json_build(&mut entry.engine.heap, call)? else {
        return Ok(false);
    };
    store_local_view(entry, frame, value)?;
    Ok(true)
}

fn view_roots(
    entry: &Entry<'_>,
    operation: &EffectOperation,
    frame: &EffectFrame<'_>,
    receiver: Handle,
) -> Result<Vec<Handle>, Trap> {
    if !entry.engine.heap.may_collect_within(VIEW_CELLS) {
        return Ok(Vec::new());
    }
    let mut roots = entry.roots()?;
    roots
        .try_reserve(frame.arguments.len().saturating_add(1))
        .map_err(|_| pseudolearn_runtime::MemoryError::Resource)?;
    roots.push(receiver);
    for (word, kind) in frame.arguments.iter().zip(operation.parameters) {
        if !EffectOperation::is_scalar(*kind) {
            roots.push(Handle(u32::try_from(*word).map_err(|_| internal())?));
        }
    }
    Ok(roots)
}

fn store_local_view(
    entry: &mut Entry<'_>,
    frame: &mut EffectFrame<'_>,
    value: u64,
) -> Result<(), Trap> {
    let [slot] = frame.cells else {
        return Err(internal());
    };
    if *slot == 0 {
        *slot = value;
        return Ok(());
    }
    store_word(entry, u32::try_from(*slot).map_err(|_| internal())?, value)
}

fn local_effect_reply(
    entry: &Entry<'_>,
    receiver: Handle,
    operation: &EffectOperation,
    arguments: &[HostValue],
) -> Result<HostReply, Trap> {
    local_reply(pseudolearn_library::LocalOperationRequest {
        heap: &entry.engine.heap,
        receiver,
        operation,
        arguments,
        maximum_json_depth: configured_json_depth(&entry.engine.effects),
    })
    .map_err(|trap| crate::effect_text_faults::with_text_position(trap, arguments))
    .map_err(|trap| {
        let size = (operation.identity == crate::effect_bytes_faults::BYTES_AT)
            .then(|| pseudolearn_runtime::bytes_length(&entry.engine.heap, receiver).ok())
            .flatten();
        crate::effect_bytes_faults::with_bytes_index(trap, (operation.identity, size), arguments)
    })
}

fn local_reply(request: pseudolearn_library::LocalOperationRequest<'_>) -> Result<HostReply, Trap> {
    match pseudolearn_library::local_operation(request)? {
        Some(value) => Ok(HostReply::Committed(value)),
        None => pseudolearn_runtime::local_effect(
            request.heap,
            request.receiver,
            request.operation,
            request.arguments,
        )
        .map_err(Trap::from),
    }
}

fn configured_json_depth(effects: &EffectChannel) -> usize {
    effects
        .session()
        .tape()
        .identity
        .limits
        .get("max_json_depth")
        .and_then(|depth| usize::try_from(*depth).ok())
        .unwrap_or(pseudolearn_runtime::DEFAULT_JSON_DEPTH)
}

fn internal() -> Trap {
    Trap::named("internalFault")
}
