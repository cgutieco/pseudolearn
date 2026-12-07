use pseudolearn_ir::{Operation, ValueId, parse_module};

const HEADER: &str = "module P es\nclass \"$vector<integer>\" { \"$leaf:value\": i64 }\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = collection.new obj<\"$vector<integer>\"> @1:1-1:2\n  %1 = collection.new obj<\"$vector<integer>\"> @1:1-1:2\n  %2 = cell.local obj<\"$vector<integer>\"> @1:1-1:2\n  snapshot.copy 1, %1, %2 @1:1-1:2\n  %3 = cell.load %2 @1:1-1:2\n";

fn snapshot_copy_roots(rest: &str) -> Result<Vec<ValueId>, String> {
    let source = format!("{HEADER}{rest}  return\n}}\n");
    let module = parse_module(&source).map_err(|error| error.to_string())?;
    let function = module.functions.first().ok_or("missing main")?;
    let types = crate::value_types::infer(&module, function);
    let roots = crate::liveness::live_roots(
        function,
        &types,
        crate::ParameterRoots::AllLive,
        &module.origins.entries,
    );
    let copy = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .find(|id| function.columns.operation(**id) == Some(Operation::SnapshotCopy))
        .ok_or("missing snapshot copy")?;
    roots
        .get(copy)
        .cloned()
        .ok_or_else(|| "snapshot copy is not a safe point".to_owned())
}

const READS_THE_FIRST_VECTOR_LATER: &str = "  %4 = collection.length %0 @1:1-1:2\n";

#[test]
fn roots_a_reference_live_only_in_a_register_across_a_snapshot_copy() -> Result<(), String> {
    let roots = snapshot_copy_roots(READS_THE_FIRST_VECTOR_LATER)?;
    assert!(roots.contains(&ValueId(0)));
    Ok(())
}

#[test]
fn roots_the_source_of_a_snapshot_copy() -> Result<(), String> {
    let roots = snapshot_copy_roots(READS_THE_FIRST_VECTOR_LATER)?;
    assert!(roots.contains(&ValueId(1)));
    Ok(())
}

#[test]
fn does_not_root_the_destination_cell_of_a_snapshot_copy() -> Result<(), String> {
    let roots = snapshot_copy_roots(READS_THE_FIRST_VECTOR_LATER)?;
    assert!(!roots.contains(&ValueId(2)));
    Ok(())
}

#[test]
fn does_not_root_a_reference_that_is_dead_after_the_snapshot_copy() -> Result<(), String> {
    let roots = snapshot_copy_roots("")?;
    assert_eq!(roots, vec![ValueId(1)]);
    Ok(())
}
