use super::result_instructions;
use pseudolearn_ir::parse_module;

#[test]
fn recognizes_scalar_result_cells_and_rejects_reference_or_stored_cells() -> Result<(), String> {
    let source = "module P es\n\
func @pair(%0: cell<i64>) -> unit {\n\
b0() mass 0:\n\
  %1 = const.i64 1\n\
  cell.store %0, %1\n\
  return\n\
}\n\
func @pair_str(%0: cell<str>) -> unit {\n\
b0() mass 0:\n\
  return\n\
}\n\
func @main() -> unit {\n\
b0() mass 0:\n\
  %0 = cell.local i64\n\
  call @pair(%0)\n\
  %1 = cell.load_raw %0\n\
  %2 = cell.local str\n\
  call @pair_str(%2)\n\
  %3 = cell.load_raw %2\n\
  %4 = cell.local i64\n\
  %5 = const.i64 2\n\
  cell.store %4, %5\n\
  call @pair(%4)\n\
  %6 = cell.load_raw %4\n\
  return\n\
}\n";
    let module = parse_module(source).map_err(|error| error.to_string())?;
    let main = module.functions.get(2).ok_or("missing main")?;
    let hoisted = result_instructions(main);
    assert_eq!(hoisted.len(), 1);
    Ok(())
}
