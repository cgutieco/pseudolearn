use crate::builder::FunctionBuilder;
use crate::collection_builder::*;
use crate::collection_sort::{Pass, SortPlan};
use pseudolearn_ir::{BlockId, IrType, Operand, Operation, PredicateKind, ValueId};

pub(crate) fn pass(builder: &mut FunctionBuilder, plan: &SortPlan, pass: &Pass) {
    let zero = integer(builder, 0);
    let header = builder.create_block();
    let current = builder.next_value();
    builder.add_block_parameter(header, current, IrType::I64);
    let body = builder.create_block();
    let done = builder.create_block();
    jump_with(builder, header, vec![zero]);
    builder.set_current_block(header);
    let more = compare(builder, PredicateKind::LessThan, (current, pass.length));
    branch(builder, more, (body, done));
    builder.set_current_block(body);
    let middle = binary(builder, Operation::IntAdd, (current, pass.width));
    let middle = binary(builder, Operation::IntMin, (middle, pass.length));
    let end = binary(builder, Operation::IntAdd, (middle, pass.width));
    let end = binary(builder, Operation::IntMin, (end, pass.length));
    merge(builder, plan, pass, (current, middle, end));
    jump_with(builder, header, vec![end]);
    builder.set_current_block(done);
}

fn merge(
    builder: &mut FunctionBuilder,
    plan: &SortPlan,
    pass: &Pass,
    range: (ValueId, ValueId, ValueId),
) {
    let (start, middle, end) = range;
    let header = builder.create_block();
    let counters = block_parameters(builder, header, &[IrType::I64, IrType::I64, IrType::I64]);
    let (left, right, output) = match counters.as_slice() {
        [left, right, output] => (*left, *right, *output),
        _ => return,
    };
    let body = builder.create_block();
    let done = builder.create_block();
    jump_with(builder, header, vec![start, middle, start]);
    builder.set_current_block(header);
    let more = compare(builder, PredicateKind::LessThan, (output, end));
    branch(builder, more, (body, done));
    builder.set_current_block(body);
    let (next_left, next_right) = choose(
        builder,
        plan,
        pass,
        Choice {
            left,
            right,
            output,
            middle,
            end,
        },
    );
    let one = integer(builder, 1);
    let next_output = binary(builder, Operation::IntAdd, (output, one));
    jump_with(builder, header, vec![next_left, next_right, next_output]);
    builder.set_current_block(done);
}

struct Choice {
    left: ValueId,
    right: ValueId,
    output: ValueId,
    middle: ValueId,
    end: ValueId,
}

struct ChoiceBlocks {
    load_left: BlockId,
    load_right: BlockId,
    store_left: BlockId,
    store_right: BlockId,
    check_right: BlockId,
    compare_values: BlockId,
    merged: BlockId,
}

fn create_choice_blocks(builder: &mut FunctionBuilder) -> ChoiceBlocks {
    ChoiceBlocks {
        load_left: builder.create_block(),
        load_right: builder.create_block(),
        store_left: builder.create_block(),
        store_right: builder.create_block(),
        check_right: builder.create_block(),
        compare_values: builder.create_block(),
        merged: builder.create_block(),
    }
}

fn choose(
    builder: &mut FunctionBuilder,
    plan: &SortPlan,
    pass: &Pass,
    choice: Choice,
) -> (ValueId, ValueId) {
    let blocks = create_choice_blocks(builder);
    let left_leaves = block_parameters(builder, blocks.store_left, &plan.leaves);
    let right_leaves = block_parameters(builder, blocks.store_right, &plan.leaves);
    let next = block_parameters(builder, blocks.merged, &[IrType::I64, IrType::I64]);
    emit_choice_dispatch(builder, &choice, &blocks);
    emit_exhausted_loads(builder, plan, (pass, &choice), &blocks);
    emit_compare_step(
        builder,
        plan,
        (pass, &choice),
        (blocks.compare_values, blocks.store_left, blocks.store_right),
    );
    emit_store_branch(
        builder,
        pass,
        (&choice, true),
        (blocks.store_left, &left_leaves, blocks.merged),
    );
    emit_store_branch(
        builder,
        pass,
        (&choice, false),
        (blocks.store_right, &right_leaves, blocks.merged),
    );
    builder.set_current_block(blocks.merged);
    match next.as_slice() {
        [next_left, next_right] => (*next_left, *next_right),
        _ => (choice.left, choice.right),
    }
}

fn emit_exhausted_loads(
    builder: &mut FunctionBuilder,
    plan: &SortPlan,
    context: (&Pass, &Choice),
    blocks: &ChoiceBlocks,
) {
    let (pass, choice) = context;
    emit_exhausted_load(
        builder,
        plan,
        (pass.source, choice.left),
        (blocks.load_left, blocks.store_left),
    );
    emit_exhausted_load(
        builder,
        plan,
        (pass.source, choice.right),
        (blocks.load_right, blocks.store_right),
    );
}

fn emit_choice_dispatch(builder: &mut FunctionBuilder, choice: &Choice, blocks: &ChoiceBlocks) {
    let exhausted = compare(
        builder,
        PredicateKind::GreaterEqual,
        (choice.left, choice.middle),
    );
    branch(builder, exhausted, (blocks.load_right, blocks.check_right));
    builder.set_current_block(blocks.check_right);
    let exhausted = compare(
        builder,
        PredicateKind::GreaterEqual,
        (choice.right, choice.end),
    );
    branch(
        builder,
        exhausted,
        (blocks.load_left, blocks.compare_values),
    );
}

fn emit_compare_step(
    builder: &mut FunctionBuilder,
    plan: &SortPlan,
    context: (&Pass, &Choice),
    blocks: (BlockId, BlockId, BlockId),
) {
    let (pass, choice) = context;
    builder.set_current_block(blocks.0);
    let left_leaves = load_element(builder, plan, (pass.source, choice.left));
    let right_leaves = load_element(builder, plan, (pass.source, choice.right));
    let condition = order(builder, plan, pass, (&left_leaves, &right_leaves));
    branch_with(
        builder,
        condition,
        ((blocks.1, left_leaves), (blocks.2, right_leaves)),
    );
}

fn emit_exhausted_load(
    builder: &mut FunctionBuilder,
    plan: &SortPlan,
    source: (ValueId, ValueId),
    blocks: (BlockId, BlockId),
) {
    builder.set_current_block(blocks.0);
    let leaves = load_element(builder, plan, source);
    jump_with(builder, blocks.1, leaves);
}

fn emit_store_branch(
    builder: &mut FunctionBuilder,
    pass: &Pass,
    context: (&Choice, bool),
    target: (BlockId, &[ValueId], BlockId),
) {
    let (choice, take_left) = context;
    let (block, leaves, merged) = target;
    builder.set_current_block(block);
    let mut operands = vec![Operand::Value(pass.scratch), Operand::Value(choice.output)];
    operands.extend(leaves.iter().copied().map(Operand::Value));
    builder.emit_void(Operation::CollectionStore, operands, None);
    let one = integer(builder, 1);
    let arguments = if take_left {
        vec![
            binary(builder, Operation::IntAdd, (choice.left, one)),
            choice.right,
        ]
    } else {
        vec![
            choice.left,
            binary(builder, Operation::IntAdd, (choice.right, one)),
        ]
    };
    jump_with(builder, merged, arguments);
}

fn load_element(
    builder: &mut FunctionBuilder,
    plan: &SortPlan,
    source: (ValueId, ValueId),
) -> Vec<ValueId> {
    plan.leaves
        .iter()
        .enumerate()
        .map(|(index, kind)| load(builder, source, (index, kind.clone())))
        .collect()
}

fn order(
    builder: &mut FunctionBuilder,
    plan: &SortPlan,
    pass: &Pass,
    elements: (&[ValueId], &[ValueId]),
) -> ValueId {
    if let Some((code, environment)) = pass.comparator {
        let arguments = comparator_arguments(plan, elements, environment);
        let result = emit(
            builder,
            Operation::CallIndirect,
            vec![
                Operand::Value(code),
                Operand::FunctionTarget {
                    function_name: crate::function_prototypes::name(
                        plan.signature.unwrap_or(u32::MAX),
                    ),
                    arguments,
                },
            ],
        );
        builder.emit_void(
            Operation::CollectionCheck,
            vec![Operand::Value(pass.original), Operand::Value(pass.version)],
            None,
        );
        let zero = integer(builder, 0);
        return compare(builder, PredicateKind::LessEqual, (result, zero));
    }
    let kind = plan.leaves.first().cloned().unwrap_or(IrType::I64);
    let left = elements.0.first().copied().unwrap_or(pass.source);
    let right = elements.1.first().copied().unwrap_or(pass.source);
    crate::collection_queries::comparison(builder, kind, (left, right), PredicateKind::LessEqual)
}

fn comparator_arguments(
    plan: &SortPlan,
    elements: (&[ValueId], &[ValueId]),
    environment: ValueId,
) -> Vec<ValueId> {
    let mut arguments = vec![environment];
    for leaves in [elements.0, elements.1] {
        let mut ordered = vec![None; plan.leaves.len()];
        for (canonical, source) in plan.canonical.iter().enumerate() {
            if let (Some(slot), Some(value)) = (ordered.get_mut(*source), leaves.get(canonical)) {
                *slot = Some(*value);
            }
        }
        arguments.extend(ordered.into_iter().flatten());
    }
    arguments
}
