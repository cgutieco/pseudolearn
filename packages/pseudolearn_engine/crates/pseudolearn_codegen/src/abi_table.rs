#![forbid(unsafe_code)]

use crate::abi_signatures::{
    Entry, FAULT_SYMBOL, INTEGER_POWER_SYMBOL, MATH_UNARY_SYMBOL, REAL_POWER_SYMBOL,
};

#[derive(Clone, Copy)]
pub(crate) enum Slot {
    Word32,
    Word64,
    Address,
}

const NO_OPERANDS: &[Slot] = &[];
const ONE_WORD32: &[Slot] = &[Slot::Word32];
const TWO_WORD64: &[Slot] = &[Slot::Word64, Slot::Word64];
const WORD32_ADDRESS: &[Slot] = &[Slot::Word32, Slot::Address];

pub(crate) const TABLE: &[(Entry, &str, &[Slot])] = &[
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
    (
        Entry::TextLiteralSlot,
        "rt_aot_text_literal_slot",
        &[Slot::Address, Slot::Word64],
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
    (Entry::CellRelease, "rt_aot_cell_release", ONE_WORD32),
    (Entry::CellLocal, "rt_aot_cell_local", ONE_WORD32),
    (Entry::CellTransport, "rt_aot_cell_transport", ONE_WORD32),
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
