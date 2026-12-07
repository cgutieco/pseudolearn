#![forbid(unsafe_code)]

use crate::error::CodegenError;
use cranelift_codegen::ir::{AbiParam, FuncRef, Function, Signature, Type, types};
use cranelift_module::{FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use std::collections::HashMap;

pub const FAULT_SYMBOL: &str = "rt_aot_fault";
pub const MATH_UNARY_SYMBOL: &str = "rt_aot_math_unary";
pub const REAL_POWER_SYMBOL: &str = "rt_aot_real_power";
pub const INTEGER_POWER_SYMBOL: &str = "rt_aot_integer_power";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Entry {
    Fault,
    MathUnary,
    MathBinary,
    RealPower,
    IntegerPower,
    TextLiteral,
    TextConcat,
    TextFormat,
    TextQuote,
    TextQuery,
    TextCharacter,
    TextCompare,
    RandomReal,
    RandomBelow,
    RandomBetween,
    Write,
    Read,
    ArrayNew,
    ObjectNew,
    ObjectCopy,
    ArrayLoad,
    ArrayStore,
    ObjectLoad,
    ObjectStore,
    CellMark,
    CellRelease,
    CellLocal,
    CellElement,
    CellField,
    CellLoad,
    CellStore,
    Collection,
    EffectCall,
    LibraryCall,
    EffectAwait,
    SnapshotCopy,
    TaskScopeOpen,
    TaskSpawn,
    TaskAwait,
    TaskScopeJoin,
    TaskYield,
    TaskOutcome,
    TaskScopeResult,
    TaskValueLoad,
    TaskCancelPoint,
    TaskCleanupCheck,
    TaskScopeBoundary,
    TaskLand,
    TaskReturn,
    TaskChannel,
}

#[derive(Clone, Copy)]
enum Slot {
    Word32,
    Word64,
    Address,
}

const NO_OPERANDS: &[Slot] = &[];
const ONE_WORD32: &[Slot] = &[Slot::Word32];
const TWO_WORD64: &[Slot] = &[Slot::Word64, Slot::Word64];
const WORD32_ADDRESS: &[Slot] = &[Slot::Word32, Slot::Address];

const TABLE: &[(Entry, &str, &[Slot])] = &[
    (Entry::Collection, "rt_aot_collection", WORD32_ADDRESS),
    (Entry::Fault, FAULT_SYMBOL, NO_OPERANDS),
    (
        Entry::MathUnary,
        MATH_UNARY_SYMBOL,
        &[Slot::Word32, Slot::Word64],
    ),
    (Entry::MathBinary, "rt_aot_math_binary", WORD32_ADDRESS),
    (Entry::RealPower, REAL_POWER_SYMBOL, TWO_WORD64),
    (Entry::IntegerPower, INTEGER_POWER_SYMBOL, TWO_WORD64),
    (
        Entry::TextLiteral,
        "rt_aot_text_literal",
        &[Slot::Address, Slot::Address],
    ),
    (Entry::TextConcat, "rt_aot_text_concat", TWO_WORD64),
    (Entry::TextQuote, "rt_aot_text_quote", ONE_WORD32),
    (
        Entry::TextFormat,
        "rt_aot_text_format",
        &[Slot::Word64, Slot::Word32],
    ),
    (
        Entry::TextQuery,
        "rt_aot_text_query",
        &[Slot::Word32, Slot::Word64],
    ),
    (Entry::TextCharacter, "rt_aot_text_character", TWO_WORD64),
    (Entry::TextCompare, "rt_aot_text_compare", TWO_WORD64),
    (Entry::RandomReal, "rt_aot_random_real", NO_OPERANDS),
    (Entry::RandomBelow, "rt_aot_random_below", &[Slot::Word64]),
    (Entry::RandomBetween, "rt_aot_random_between", TWO_WORD64),
    (Entry::Write, "rt_aot_write", &[Slot::Word64, Slot::Word32]),
    (Entry::Read, "rt_aot_read", ONE_WORD32),
    (Entry::ArrayNew, "rt_aot_array_new", WORD32_ADDRESS),
    (Entry::ObjectNew, "rt_aot_object_new", ONE_WORD32),
    (Entry::ObjectCopy, "rt_aot_object_copy", ONE_WORD32),
    (Entry::ArrayLoad, "rt_aot_array_load", WORD32_ADDRESS),
    (Entry::ArrayStore, "rt_aot_array_store", WORD32_ADDRESS),
    (
        Entry::ObjectLoad,
        "rt_aot_object_load",
        &[Slot::Word32, Slot::Word32],
    ),
    (Entry::ObjectStore, "rt_aot_object_store", WORD32_ADDRESS),
    (Entry::CellMark, "rt_aot_cell_mark", NO_OPERANDS),
    (Entry::CellRelease, "rt_aot_cell_release", ONE_WORD32),
    (Entry::CellLocal, "rt_aot_cell_local", ONE_WORD32),
    (Entry::CellElement, "rt_aot_cell_element", WORD32_ADDRESS),
    (
        Entry::CellField,
        "rt_aot_cell_field",
        &[Slot::Word32, Slot::Word32],
    ),
    (Entry::CellLoad, "rt_aot_cell_load", ONE_WORD32),
    (
        Entry::CellStore,
        "rt_aot_cell_store",
        &[Slot::Word32, Slot::Word64],
    ),
    (Entry::EffectCall, "rt_aot_effect_call", WORD32_ADDRESS),
    (Entry::LibraryCall, "rt_aot_library_call", WORD32_ADDRESS),
    (Entry::EffectAwait, "rt_aot_effect_await", WORD32_ADDRESS),
    (Entry::SnapshotCopy, "rt_aot_snapshot_copy", WORD32_ADDRESS),
    (Entry::TaskScopeOpen, "rt_aot_task_scope_open", NO_OPERANDS),
    (
        Entry::TaskSpawn,
        "rt_aot_task_spawn",
        &[Slot::Word64, Slot::Address],
    ),
    (
        Entry::TaskAwait,
        "rt_aot_task_await",
        &[Slot::Word64, Slot::Word32],
    ),
    (
        Entry::TaskScopeJoin,
        "rt_aot_task_scope_join",
        &[Slot::Word64],
    ),
    (Entry::TaskYield, "rt_aot_task_yield", NO_OPERANDS),
    (Entry::TaskOutcome, "rt_aot_task_outcome", WORD32_ADDRESS),
    (
        Entry::TaskScopeResult,
        "rt_aot_task_scope_result",
        &[Slot::Word64, Slot::Address],
    ),
    (
        Entry::TaskValueLoad,
        "rt_aot_task_value_load",
        &[Slot::Word64],
    ),
    (
        Entry::TaskCancelPoint,
        "rt_aot_task_cancel_point",
        ONE_WORD32,
    ),
    (
        Entry::TaskScopeBoundary,
        "rt_aot_task_scope_boundary",
        &[Slot::Word64, Slot::Word32],
    ),
    (
        Entry::TaskCleanupCheck,
        "rt_aot_task_cleanup_check",
        NO_OPERANDS,
    ),
    (Entry::TaskLand, "rt_aot_task_land", NO_OPERANDS),
    (Entry::TaskReturn, "rt_aot_task_return", ONE_WORD32),
    (Entry::TaskChannel, "rt_aot_task_channel", WORD32_ADDRESS),
];

pub(crate) struct RuntimeImports {
    identifiers: Vec<(Entry, FuncId)>,
}

pub(crate) struct RuntimeRefs {
    references: HashMap<Entry, FuncRef>,
}

impl RuntimeRefs {
    pub(crate) fn get(&self, entry: Entry) -> Result<FuncRef, CodegenError> {
        self.references
            .get(&entry)
            .copied()
            .ok_or(CodegenError::InvalidModule("undeclared runtime entry"))
    }
}

impl RuntimeImports {
    pub(crate) fn declare(
        module: &mut ObjectModule,
        ir_module: &pseudolearn_ir::Module,
        pointer: Type,
    ) -> Result<Self, CodegenError> {
        let host_effects = uses_host_effects(ir_module);
        let mut identifiers = Vec::new();
        for (entry, symbol, operands) in TABLE {
            if *entry == Entry::EffectCall && !host_effects {
                continue;
            }
            let mut parameters = vec![pointer, types::I32];
            parameters.extend(operands.iter().map(|slot| slot_type(*slot, pointer)));
            identifiers.push((*entry, declare_import(module, symbol, &parameters)?));
        }
        Ok(Self { identifiers })
    }

    pub(crate) fn import_into(
        &self,
        module: &mut ObjectModule,
        function: &mut Function,
    ) -> RuntimeRefs {
        RuntimeRefs {
            references: self
                .identifiers
                .iter()
                .map(|(entry, identifier)| {
                    (*entry, module.declare_func_in_func(*identifier, function))
                })
                .collect(),
        }
    }
}

fn uses_host_effects(module: &pseudolearn_ir::Module) -> bool {
    module.functions.iter().any(function_uses_host_effects)
}

fn function_uses_host_effects(function: &pseudolearn_ir::Function) -> bool {
    function.blocks.iter().any(|block| {
        block
            .instructions
            .iter()
            .any(|identifier| instruction_uses_host_effect(function, *identifier))
    })
}

fn instruction_uses_host_effect(
    function: &pseudolearn_ir::Function,
    identifier: pseudolearn_ir::InstructionId,
) -> bool {
    if function.columns.operation(identifier) != Some(pseudolearn_ir::Operation::EffectCall) {
        return false;
    }
    match function.columns.operands(identifier).get(1) {
        Some(pseudolearn_ir::Operand::Identifier(identity)) => {
            pseudolearn_aot_rt::effect_operation_is_pure(identity) != Some(true)
        }
        _ => true,
    }
}

fn slot_type(slot: Slot, pointer: Type) -> Type {
    match slot {
        Slot::Word32 => types::I32,
        Slot::Word64 => types::I64,
        Slot::Address => pointer,
    }
}

fn declare_import(
    module: &mut ObjectModule,
    symbol: &str,
    parameters: &[Type],
) -> Result<FuncId, CodegenError> {
    let mut signature: Signature = module.make_signature();
    for parameter in parameters {
        signature.params.push(AbiParam::new(*parameter));
    }
    signature.returns.push(AbiParam::new(types::I32));
    module
        .declare_function(symbol, Linkage::Import, &signature)
        .map_err(CodegenError::backend)
}
