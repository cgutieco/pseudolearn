#![forbid(unsafe_code)]

use crate::error::CodegenError;
use crate::lowering::{Instruction, Lowering, bind_result, guard_trap, operand_value};
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{InstBuilder, Value, types};
use pseudolearn_ir::Operation;

const MINIMUM_INTEGER_AS_REAL: f64 = -9_223_372_036_854_775_808.0;
const EXCLUSIVE_MAXIMUM_INTEGER_AS_REAL: f64 = 9_223_372_036_854_775_808.0;

pub(crate) fn lower_real_to_integer(
    lowering: &mut Lowering<'_, '_>,
    instruction: &Instruction<'_>,
) -> Result<(), CodegenError> {
    let operand = operand_value(lowering, instruction, 0)?;
    let rounded = match instruction.operation {
        Operation::RealTrunc => lowering.builder.ins().trunc(operand),
        Operation::RealFloor => lowering.builder.ins().floor(operand),
        Operation::RealCeil => lowering.builder.ins().ceil(operand),
        _ => return Err(CodegenError::InvalidModule("unexpected rounding operation")),
    };
    let in_range = check_integer_bounds(lowering, rounded);
    let out_of_range = lowering.builder.ins().icmp_imm_s(IntCC::Equal, in_range, 0);
    guard_trap(lowering, out_of_range, "integerOverflow", instruction.span)?;
    let integer = lowering.builder.ins().fcvt_to_sint(types::I64, rounded);
    bind_result(lowering, instruction, integer);
    Ok(())
}

fn check_integer_bounds(lowering: &mut Lowering<'_, '_>, rounded: Value) -> Value {
    let lower = lowering.builder.ins().f64const(MINIMUM_INTEGER_AS_REAL);
    let upper = lowering
        .builder
        .ins()
        .f64const(EXCLUSIVE_MAXIMUM_INTEGER_AS_REAL);
    let at_least_lower = lowering
        .builder
        .ins()
        .fcmp(FloatCC::GreaterThanOrEqual, rounded, lower);
    let below_upper = lowering
        .builder
        .ins()
        .fcmp(FloatCC::LessThan, rounded, upper);
    lowering.builder.ins().band(at_least_lower, below_upper)
}
