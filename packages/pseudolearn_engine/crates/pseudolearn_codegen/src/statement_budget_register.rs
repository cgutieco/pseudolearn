#![forbid(unsafe_code)]

use crate::block_accounting::StatementCharging;
use crate::error::CodegenError;
use crate::lowering::{Lowering, guard_trap};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, types};
use pseudolearn_ir::IrSpan;

pub(crate) fn initialize_budget(lowering: &mut Lowering<'_, '_>) {
    if lowering.environment.charging == StatementCharging::Disabled {
        return;
    }
    let variable = lowering.builder.declare_var(types::I64);
    let offset = lowering.environment.layout.instruction_remaining;
    let remaining = lowering.builder.ins().load(
        types::I64,
        MemFlagsData::trusted(),
        lowering.context,
        offset,
    );
    lowering.builder.def_var(variable, remaining);
    lowering.statement_budget = Some(variable);
}

pub(crate) fn flush_budget(lowering: &mut Lowering<'_, '_>) {
    let Some(variable) = lowering.statement_budget else {
        return;
    };
    let remaining = lowering.builder.use_var(variable);
    let offset = lowering.environment.layout.instruction_remaining;
    lowering
        .builder
        .ins()
        .store(MemFlagsData::trusted(), remaining, lowering.context, offset);
}

pub(crate) fn reload_budget(lowering: &mut Lowering<'_, '_>) {
    let Some(variable) = lowering.statement_budget else {
        return;
    };
    let offset = lowering.environment.layout.instruction_remaining;
    let remaining = lowering.builder.ins().load(
        types::I64,
        MemFlagsData::trusted(),
        lowering.context,
        offset,
    );
    lowering.builder.def_var(variable, remaining);
}

pub(crate) fn charge_budget_units(
    lowering: &mut Lowering<'_, '_>,
    units: u32,
    span: Option<IrSpan>,
) -> Result<(), CodegenError> {
    if units == 0 {
        return Ok(());
    }
    let Some(variable) = lowering.statement_budget else {
        return Ok(());
    };
    let remaining = lowering.builder.use_var(variable);
    let updated = lowering
        .builder
        .ins()
        .iadd_imm_s(remaining, i64::from(units).saturating_neg());
    lowering.builder.def_var(variable, updated);
    let exhausted = lowering
        .builder
        .ins()
        .icmp_imm_s(IntCC::SignedLessThan, updated, 0);
    guard_trap(lowering, exhausted, "statementBudgetExhausted", span)
}
