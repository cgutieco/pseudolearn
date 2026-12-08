#![forbid(unsafe_code)]

use crate::error::CodegenError;
use crate::lowering::Lowering;
use crate::statement_budget_register::charge_budget_units;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, types};
use pseudolearn_ir::{Block, IrSpan, Operation};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StatementCharging {
    Disabled,
    PerBlock,
    PerStatement,
}

pub(crate) fn charge_block_mass(
    lowering: &mut Lowering<'_, '_>,
    block: &Block,
) -> Result<(), CodegenError> {
    charge_quantum(lowering, block.mass);
    if lowering.environment.charging != StatementCharging::PerBlock {
        return Ok(());
    }
    let span = first_statement_span(lowering, block);
    charge_units(lowering, block.mass, span)
}

fn charge_quantum(lowering: &mut Lowering<'_, '_>, mass: u32) {
    if !lowering.environment.task_runtime || mass == 0 {
        return;
    }
    let offset = lowering.environment.layout.quantum_mass;
    let context = lowering.context;
    let flags = MemFlagsData::trusted();
    let accumulated = lowering
        .builder
        .ins()
        .load(types::I64, flags, context, offset);
    let updated = lowering
        .builder
        .ins()
        .iadd_imm_s(accumulated, i64::from(mass));
    lowering
        .builder
        .ins()
        .store(flags, updated, context, offset);
}

pub(crate) fn charge_statement(
    lowering: &mut Lowering<'_, '_>,
    span: Option<IrSpan>,
) -> Result<(), CodegenError> {
    if lowering.environment.charging != StatementCharging::PerStatement {
        return Ok(());
    }
    charge_units(lowering, 1, span)
}

fn charge_units(
    lowering: &mut Lowering<'_, '_>,
    units: u32,
    span: Option<IrSpan>,
) -> Result<(), CodegenError> {
    charge_budget_units(lowering, units, span)
}

fn first_statement_span(lowering: &Lowering<'_, '_>, block: &Block) -> Option<IrSpan> {
    let columns = &lowering.function.columns;
    block
        .instructions
        .iter()
        .find(|identifier| columns.operation(**identifier) == Some(Operation::StmtEnter))
        .and_then(|identifier| columns.span(*identifier))
}
