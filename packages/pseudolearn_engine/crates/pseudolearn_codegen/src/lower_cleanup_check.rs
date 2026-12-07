#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::lowering::{Instruction, Lowering};
use crate::runtime_calls::{RuntimeCall, call_runtime};
use cranelift_codegen::ir::InstBuilder;

pub(crate) fn lower(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let deferred = call_runtime(
        lowering,
        &RuntimeCall {
            target: Entry::TaskCleanupCheck,
            code_name: "internalFault",
            span: instruction.span,
            operands: &[],
        },
    )?;
    let (landing, arguments) =
        crate::lower_control::target_of(lowering, instruction.operands.first())?;
    let next = lowering.builder.create_block();
    lowering
        .builder
        .ins()
        .brif(deferred, landing, &arguments, next, &[]);
    lowering.builder.switch_to_block(next);
    Ok(())
}
