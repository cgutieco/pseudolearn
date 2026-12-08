use super::super::{Fuel, RunOptions, create_owned_machine, load};
use super::collections::INLINE_COLLECTION_ARGUMENTS;
use crate::load::Source;
use crate::load::memory::{CollectionOperation, TypedSource, ValueSource};
use pseudolearn_bytecode::compile_text;
use pseudolearn_runtime::{CollectionCommand, ValueKind, VectorLayout};

fn scalar_operation(count: usize) -> CollectionOperation {
    let sources = (0..count)
        .map(|_| TypedSource {
            source: ValueSource::Scalar(Source::Immediate(7)),
            kind: ValueKind::Integer,
        })
        .collect();
    CollectionOperation {
        command: CollectionCommand::Length,
        layout: VectorLayout {
            scalar_words: 1,
            reference_words: 0,
            type_identity: 0,
        },
        key: None,
        leaf: 0,
        sources,
        destination: None,
    }
}

#[test]
fn collection_arguments_use_inline_buffer_and_handle_zero_max_and_spill() -> Result<(), String> {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    let bytecode = compile_text(source).map_err(|error| format!("{error:?}"))?;
    let program = load(&bytecode).map_err(|error| format!("{error:?}"))?;
    let machine = create_owned_machine(program, Fuel::unlimited(), RunOptions::default())
        .map_err(|error| format!("{error:?}"))?;

    for count in [
        0usize,
        INLINE_COLLECTION_ARGUMENTS,
        INLINE_COLLECTION_ARGUMENTS.saturating_add(2),
    ] {
        let operation = scalar_operation(count);
        let storage = machine
            .read_collection_arguments(&operation)
            .map_err(|fault| fault.to_owned())?;
        assert_eq!(storage.as_slice().len(), count);
        assert!(storage.as_slice().iter().all(|value| *value == 7));
    }
    Ok(())
}
