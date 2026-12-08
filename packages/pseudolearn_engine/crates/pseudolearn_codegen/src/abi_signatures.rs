#![forbid(unsafe_code)]

use crate::abi_table::{Slot, TABLE};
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
    TextLiteralSlot,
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
    CellRelease,
    CellLocal,
    CellTransport,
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
