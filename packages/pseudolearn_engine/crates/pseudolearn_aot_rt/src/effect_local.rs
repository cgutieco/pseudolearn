use crate::cells::store_word;
use crate::effects::{EffectFrame, store_reply};
use crate::guard::Entry;
use crate::trap::Trap;
use pseudolearn_runtime::{EffectOperation, Handle, HostReply};

const VIEW_CELLS: u64 = 1;

pub(crate) fn answer_locally(
    entry: &mut Entry<'_>,
    operation: &EffectOperation,
    frame: &EffectFrame<'_>,
) -> Result<bool, Trap> {
    if let Some(value) =
        pseudolearn_library::local_text_query(&entry.engine.heap, operation, frame.arguments)?
    {
        store_reply(entry, operation, frame, &HostReply::Committed(value))?;
        return Ok(true);
    }
    if !pseudolearn_library::is_local_json_view(operation) {
        return Ok(false);
    }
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
    frame: &EffectFrame<'_>,
    value: u64,
) -> Result<(), Trap> {
    let [cell] = frame.cells else {
        return Err(internal());
    };
    store_word(entry, u32::try_from(*cell).map_err(|_| internal())?, value)
}

fn internal() -> Trap {
    Trap::named("internalFault")
}
