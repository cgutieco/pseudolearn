use pseudolearn_ir::{InstructionId, Operation, parse_module};

const HEADER: &str = "module P es\nclass \"$effect:JsonValue\" {}\n";

fn transport_results(functions: &str) -> Result<Vec<u32>, String> {
    let source = format!("{HEADER}{functions}");
    let module = parse_module(&source).map_err(|error| error.to_string())?;
    let function = module.functions.last().ok_or("missing function")?;
    Ok(crate::transport_cells::transport_instructions(function)
        .into_iter()
        .filter_map(|instruction: InstructionId| function.columns.result(instruction))
        .map(|value| value.0)
        .collect())
}

fn local_count(functions: &str) -> Result<usize, String> {
    let source = format!("{HEADER}{functions}");
    let module = parse_module(&source).map_err(|error| error.to_string())?;
    let function = module.functions.last().ok_or("missing function")?;
    Ok(function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|id| function.columns.operation(**id) == Some(Operation::CellLocal))
        .count())
}

const EFFECT_IN_LOOP: &str = "func @main() -> unit {\nb0() mass 0:\n  %0 = value.undefined obj<\"$effect:JsonValue\">\n  %1 = const.str \"b\"\n  jump b1()\nb1() mass 1:\n  %2 = cell.local obj<\"$effect:JsonValue\">\n  %3 = effect_call %0, json_with_field, obj<\"$effect:JsonValue\">, n1, %1, %0, %2 @1:1-1:2\n  %4 = cell.load_raw %2\n  jump b1()\n}\n";

#[test]
fn hoists_the_result_cell_of_an_effect_call_inside_a_loop() -> Result<(), String> {
    assert_eq!(transport_results(EFFECT_IN_LOOP)?, vec![2]);
    Ok(())
}

#[test]
fn keeps_a_cell_read_with_a_checked_load() -> Result<(), String> {
    let program = EFFECT_IN_LOOP.replace("cell.load_raw %2", "cell.load %2");
    assert_eq!(transport_results(&program)?, Vec::<u32>::new());
    Ok(())
}

#[test]
fn keeps_a_cell_that_the_program_also_stores_into() -> Result<(), String> {
    let program = EFFECT_IN_LOOP.replace(
        "  %4 = cell.load_raw %2\n",
        "  %4 = cell.load_raw %2\n  cell.store %2, %0\n",
    );
    assert_eq!(transport_results(&program)?, Vec::<u32>::new());
    Ok(())
}

#[test]
fn keeps_a_by_reference_cell_passed_to_a_call() -> Result<(), String> {
    let program = "func @bump(%0: cell<i64>) -> unit {\nb0() mass 0:\n  return\n}\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 1\n  %1 = cell.local i64\n  cell.store %1, %0\n  call @bump(%1) @1:1-1:2\n  return\n}\n";
    assert_eq!(transport_results(program)?, Vec::<u32>::new());
    assert_eq!(local_count(program)?, 1);
    Ok(())
}

#[test]
fn keeps_a_cell_that_flows_through_a_block_parameter() -> Result<(), String> {
    let program = "func @main() -> unit {\nb0() mass 0:\n  %0 = value.undefined obj<\"$effect:JsonValue\">\n  %1 = const.str \"b\"\n  %2 = cell.local obj<\"$effect:JsonValue\">\n  %3 = effect_call %0, json_with_field, obj<\"$effect:JsonValue\">, n1, %1, %0, %2 @1:1-1:2\n  jump b1(%2)\nb1(%4: cell<obj<\"$effect:JsonValue\">>) mass 0:\n  %5 = cell.load_raw %4\n  return\n}\n";
    assert_eq!(transport_results(program)?, Vec::<u32>::new());
    Ok(())
}

#[test]
fn ignores_a_cell_that_nothing_uses() -> Result<(), String> {
    let program = "func @main() -> unit {\nb0() mass 0:\n  %0 = cell.local i64\n  return\n}\n";
    assert_eq!(transport_results(program)?, Vec::<u32>::new());
    Ok(())
}

#[test]
fn finds_nothing_in_a_function_without_cells() -> Result<(), String> {
    let program = "func @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    assert_eq!(transport_results(program)?, Vec::<u32>::new());
    assert_eq!(local_count(program)?, 0);
    Ok(())
}

fn buffer_results(functions: &str) -> Result<Vec<u32>, String> {
    let source = format!("module P es\nclass \"$effect:Clock\" {{}}\n{functions}");
    let module = parse_module(&source).map_err(|error| error.to_string())?;
    let function = module.functions.last().ok_or("missing function")?;
    let mut values: Vec<u32> = crate::transport_cells::buffer_cell_values(function)
        .into_iter()
        .map(|value| value.0)
        .collect();
    values.sort_unstable();
    Ok(values)
}

#[test]
fn buffers_scalar_clock_cells_and_keeps_reference_cell_in_table() -> Result<(), String> {
    let program = "func @main() -> unit {\nb0() mass 0:\n  %0 = value.undefined obj<\"$effect:Clock\">\n  %1 = cell.local i64 @1:1-1:2\n  %2 = cell.local i64 @1:1-1:2\n  %3 = cell.local str @1:1-1:2\n  %4 = effect_call %0, clock_now, i64, n1, %1, %2, %3 @1:1-1:2\n  %5 = cell.load_raw %1\n  %6 = cell.load_raw %2\n  %7 = cell.load_raw %3\n  return\n}\n";
    assert_eq!(buffer_results(program)?, vec![1, 2]);
    Ok(())
}

#[test]
fn keeps_scalar_cell_used_by_two_calls_or_read_in_another_block() -> Result<(), String> {
    let two_calls = "func @main() -> unit {\nb0() mass 0:\n  %0 = value.undefined obj<\"$effect:Clock\">\n  %1 = cell.local i64 @1:1-1:2\n  %2 = cell.local i64 @1:1-1:2\n  %3 = cell.local str @1:1-1:2\n  %4 = effect_call %0, clock_now, i64, n1, %1, %2, %3 @1:1-1:2\n  %5 = effect_call %0, clock_now, i64, n2, %1, %2, %3 @1:1-1:2\n  return\n}\n";
    assert_eq!(buffer_results(two_calls)?, Vec::<u32>::new());

    let cross_block = "func @main() -> unit {\nb0() mass 0:\n  %0 = value.undefined obj<\"$effect:Clock\">\n  %1 = cell.local i64 @1:1-1:2\n  %2 = cell.local i64 @1:1-1:2\n  %3 = cell.local str @1:1-1:2\n  %4 = effect_call %0, clock_now, i64, n1, %1, %2, %3 @1:1-1:2\n  jump b1()\nb1() mass 0:\n  %5 = cell.load_raw %1\n  return\n}\n";
    assert_eq!(buffer_results(cross_block)?, vec![2]);
    Ok(())
}

#[test]
fn effect_await_never_uses_buffer_cells() -> Result<(), String> {
    let awaited = "func @main() -> unit {\nb0() mass 0:\n  %0 = value.undefined obj<\"$effect:Clock\">\n  %1 = cell.local i64 @1:1-1:2\n  %2 = cell.local i64 @1:1-1:2\n  %3 = cell.local str @1:1-1:2\n  %4 = effect.await %0, clock_now, i64, n1, %1, %2, %3 @1:1-1:2\n  %5 = cell.load_raw %1\n  return\n}\n";
    assert_eq!(buffer_results(awaited)?, Vec::<u32>::new());
    Ok(())
}
