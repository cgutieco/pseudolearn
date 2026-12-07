#![forbid(unsafe_code)]

use crate::abi_signatures::Entry;
use crate::error::CodegenError;
use crate::lowering::{Instruction, Lowering};
use crate::runtime_calls::{RuntimeCall, call_runtime};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, types};

pub(crate) fn lower(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    if !lowering.environment.task_runtime {
        return Ok(());
    }
    let mass = lowering.builder.ins().load(
        types::I64,
        MemFlagsData::trusted(),
        lowering.context,
        lowering.environment.layout.quantum_mass,
    );
    let due = lowering.builder.ins().icmp_imm_s(
        IntCC::SignedGreaterThanOrEqual,
        mass,
        i64::try_from(pseudolearn_aot_rt::TASK_QUANTUM).unwrap_or(i64::MAX),
    );
    let yielding = lowering.builder.create_block();
    let next = lowering.builder.create_block();
    lowering.builder.set_cold_block(yielding);
    lowering.builder.ins().brif(due, yielding, &[], next, &[]);
    lowering.builder.switch_to_block(yielding);
    register_guarded_landing(lowering, instruction)?;
    crate::lower_tasks::rooted(lowering, instruction, Entry::TaskYield, &[])?;
    lowering.builder.ins().jump(next, &[]);
    lowering.builder.switch_to_block(next);
    Ok(())
}

fn register_guarded_landing(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let Some(index) = crate::task_unwinding::guarded_landing(lowering, instruction.identifier)
    else {
        return Ok(());
    };
    let landing = lowering.builder.ins().iconst(types::I32, i64::from(index));
    call_runtime(
        lowering,
        &RuntimeCall {
            target: Entry::TaskCancelPoint,
            code_name: "internalFault",
            span: instruction.span,
            operands: &[landing],
        },
    )
    .map(|_| ())
}
