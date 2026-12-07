use pseudolearn_ir::parse_module;

const HEADER: &str = "module P es\nclass \"$vector<integer>\" { \"$leaf:value\": i64 }\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = collection.new obj<\"$vector<integer>\"> @1:1-1:2\n  %1 = collection.new obj<\"$vector<integer>\"> @1:1-1:2\n";

const SINGLE_COPY: &str = "  %2 = cell.local obj<\"$vector<integer>\"> @1:1-1:2\n  snapshot.copy 1, %0, %2 @1:1-1:2\n  %3 = cell.load %2 @1:1-1:2\n  return\n}\n";

fn release_points(body: &str) -> Result<Vec<(u32, u32)>, String> {
    let source = format!("{HEADER}{body}");
    let module = parse_module(&source).map_err(|error| error.to_string())?;
    let function = module.functions.first().ok_or("missing main")?;
    let mut points: Vec<(u32, u32)> = crate::snapshot_cells::release_points(function)
        .into_iter()
        .filter_map(|(load, cell)| function.columns.result(load).map(|value| (value.0, cell.0)))
        .collect();
    points.sort_unstable();
    Ok(points)
}

#[test]
fn releases_the_destination_cell_after_its_load() -> Result<(), String> {
    assert_eq!(release_points(SINGLE_COPY)?, vec![(3, 2)]);
    Ok(())
}

#[test]
fn releases_every_destination_from_the_first_cell_after_the_last_load() -> Result<(), String> {
    let body = "  %2 = cell.local obj<\"$vector<integer>\"> @1:1-1:2\n  %3 = cell.local obj<\"$vector<integer>\"> @1:1-1:2\n  snapshot.copy 2, %0, %1, %2, %3 @1:1-1:2\n  %4 = cell.load %2 @1:1-1:2\n  %5 = cell.load %3 @1:1-1:2\n  return\n}\n";
    assert_eq!(release_points(body)?, vec![(5, 2)]);
    Ok(())
}

#[test]
fn keeps_a_destination_cell_that_the_program_loads_twice() -> Result<(), String> {
    let body = SINGLE_COPY.replace("  return\n", "  %4 = cell.load %2 @1:1-1:2\n  return\n");
    assert_eq!(release_points(&body)?, Vec::<(u32, u32)>::new());
    Ok(())
}

#[test]
fn keeps_a_destination_cell_that_the_program_also_stores_into() -> Result<(), String> {
    let body = SINGLE_COPY.replace("  return\n", "  cell.store %2, %1\n  return\n");
    assert_eq!(release_points(&body)?, Vec::<(u32, u32)>::new());
    Ok(())
}

#[test]
fn keeps_a_destination_cell_read_after_another_instruction() -> Result<(), String> {
    let body = SINGLE_COPY.replace(
        "  %3 = cell.load %2 @1:1-1:2\n",
        "  %4 = collection.length %1 @1:1-1:2\n  %3 = cell.load %2 @1:1-1:2\n",
    );
    assert_eq!(release_points(&body)?, Vec::<(u32, u32)>::new());
    Ok(())
}

#[test]
fn keeps_a_destination_cell_created_before_another_instruction() -> Result<(), String> {
    let body = SINGLE_COPY.replace(
        "  snapshot.copy",
        "  %4 = collection.length %1 @1:1-1:2\n  snapshot.copy",
    );
    assert_eq!(release_points(&body)?, Vec::<(u32, u32)>::new());
    Ok(())
}

#[test]
fn keeps_a_destination_cell_that_flows_through_a_block_parameter() -> Result<(), String> {
    let body = "  %2 = cell.local obj<\"$vector<integer>\"> @1:1-1:2\n  snapshot.copy 1, %0, %2 @1:1-1:2\n  jump b1(%2)\nb1(%3: cell<obj<\"$vector<integer>\">>) mass 0:\n  %4 = cell.load %3 @1:1-1:2\n  return\n}\n";
    assert_eq!(release_points(body)?, Vec::<(u32, u32)>::new());
    Ok(())
}

#[test]
fn finds_nothing_in_a_function_without_snapshots() -> Result<(), String> {
    assert_eq!(release_points("  return\n}\n")?, Vec::<(u32, u32)>::new());
    Ok(())
}
