#![forbid(unsafe_code)]

use pseudolearn_ir::{parse_module, verify_module};

#[test]
fn accepts_well_formed_program() {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 0\n  jump b1(%0)\nb1(%1: i64) mass 1:\n  stmt.enter @4:1-6:12\n  %2 = const.i64 3\n  %3 = int.cmp lt, %1, %2\n  decide.bool %3 @4:10-4:15\n  branch %3, b2(), b3()\nb2() mass 0:\n  %4 = const.i64 1\n  %5 = int.add %1, %4 @5:6-5:11\n  jump b1(%5)\nb3() mass 0:\n  stmt.exit @4:1-6:12\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Ok(()));
    }
}

#[test]
fn rejects_unknown_instruction_as_rule1() {
    let source =
        "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = int.teleport\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_err());
}

#[test]
fn rejects_use_before_definition_as_rule2() {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = int.cmp lt, %1, %1\n  %1 = const.i64 1\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R2"));
    }
}

#[test]
fn rejects_operand_type_mismatch_as_rule3() {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 1\n  %1 = const.bool true\n  %2 = int.add %0, %1 @1:1-1:2\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R3"));
    }
}

#[test]
fn verifies_direct_object_field_reads_and_writes() {
    let source = "module P es\nclass C { value: i64 }\nfunc @main() -> i64 {\nb0() mass 0:\n  %0 = object.new C @1:1-1:2\n  %1 = const.i64 42\n  object.store %0, value, %1\n  %2 = object.load %0, value @4:1-4:2\n  return %2\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Ok(()));
    }
}

#[test]
fn rejects_direct_object_field_writes_with_incompatible_values() {
    let source = "module P es\nclass C { value: i64 }\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = object.new C @1:1-1:2\n  %1 = const.bool true\n  object.store %0, value, %1\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R3"));
    }
}

#[test]
fn rejects_missing_terminator_as_rule4() {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 1\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R4"));
    }
}

#[test]
fn rejects_branch_arity_mismatch_as_rule5() {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  jump b1()\nb1(%0: i64) mass 0:\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R5"));
    }
}

#[test]
fn accepts_derived_values_at_base_typed_block_parameters() {
    let source = "module P es\nclass Base {}\nclass Derived : Base {}\nclass Other {}\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = object.new Derived @1:1-1:2\n  jump b1(%0)\nb1(%1: obj<Base>) mass 0:\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Ok(()));
    }
}

#[test]
fn rejects_unrelated_values_at_base_typed_block_parameters() {
    let source = "module P es\nclass Base {}\nclass Derived : Base {}\nclass Other {}\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = object.new Other @1:1-1:2\n  jump b1(%0)\nb1(%1: obj<Base>) mass 0:\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R5"));
    }
}

#[test]
fn accepts_derived_values_stored_through_base_typed_cells() {
    let source = "module P es\nclass Base {}\nclass Derived : Base {}\nfunc @main(%0: cell<obj<Base>>) -> unit {\nb0() mass 0:\n  %1 = object.new Derived @1:1-1:2\n  cell.store %0, %1\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Ok(()));
    }
}

#[test]
fn rejects_unrelated_values_stored_through_base_typed_cells() {
    let source = "module P es\nclass Base {}\nclass Other {}\nfunc @main(%0: cell<obj<Base>>) -> unit {\nb0() mass 0:\n  %1 = object.new Other @1:1-1:2\n  cell.store %0, %1\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R3"));
    }
}

#[test]
fn accepts_derived_values_stored_in_base_typed_arrays() {
    let source = "module P es\nclass Base {}\nclass Derived : Base {}\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 1\n  %1 = array.new array<obj<Base>, 1>, %0 @1:1-1:2\n  %2 = object.new Derived @1:1-1:2\n  %3 = const.i64 0\n  array.store %1, %3, %2 @1:1-1:2\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Ok(()));
    }
}

#[test]
fn rejects_unrelated_values_stored_in_base_typed_arrays() {
    let source = "module P es\nclass Base {}\nclass Other {}\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 1\n  %1 = array.new array<obj<Base>, 1>, %0 @1:1-1:2\n  %2 = object.new Other @1:1-1:2\n  %3 = const.i64 0\n  array.store %1, %3, %2 @1:1-1:2\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R3"));
    }
}

#[test]
fn rejects_mass_mismatch_as_rule6() {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 2:\n  stmt.enter @1:1-1:2\n  stmt.exit @1:1-1:2\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R6"));
    }
}

#[test]
fn rejects_missing_span_on_trapping_instruction_as_rule7() {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = const.i64 1\n  %1 = int.div %0, %0\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R7"));
    }
}

#[test]
fn a_local_cell_traps_on_exhausted_resources_and_needs_its_span() {
    let unspanned =
        "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = cell.local i64\n  return\n}\n";
    let spanned = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  %0 = cell.local i64 @1:1-1:2\n  return\n}\n";
    assert!(pseudolearn_ir::Operation::CellLocal.can_trap());
    let verdicts = [unspanned, spanned].map(|source| {
        parse_module(source)
            .map_err(|error| error.to_string())
            .map(|module| verify_module(&module))
    });
    assert_eq!(verdicts, [Ok(Err("IR.WELL-FORMEDNESS#R7")), Ok(Ok(()))]);
}

#[test]
fn a_field_cell_traps_on_exhausted_resources_and_needs_its_span() {
    let verdicts = ["", " @1:1-1:2"].map(|span| {
        let source = format!(
            "module P es\nclass C {{ value: i64 }}\nfunc @main(%0: obj<C>) -> unit {{\nb0() mass 0:\n  %1 = cell.field %0, value{span}\n  return\n}}\n"
        );
        parse_module(&source)
            .map_err(|error| error.to_string())
            .map(|module| verify_module(&module))
    });
    assert_eq!(verdicts, [Ok(Err("IR.WELL-FORMEDNESS#R7")), Ok(Ok(()))]);
}

#[test]
fn yielding_and_waiting_tasks_may_exhaust_resources() {
    for operation in [
        pseudolearn_ir::Operation::TaskAwait,
        pseudolearn_ir::Operation::TaskScopeJoin,
        pseudolearn_ir::Operation::TaskYieldCheck,
    ] {
        assert!(operation.can_trap());
    }
}

#[test]
fn rejects_missing_function_call_as_rule8() {
    let source = "module P es\nfunc @main() -> unit {\nb0() mass 0:\n  call @sub.missing() @1:1-1:2\n  return\n}\n";
    let module = parse_module(source);
    assert!(module.is_ok());
    if let Ok(parsed) = module {
        assert_eq!(verify_module(&parsed), Err("IR.WELL-FORMEDNESS#R8"));
    }
}

fn verify_source(source: &str) -> Result<(), &'static str> {
    let module = parse_module(source).map_err(|_| "parse")?;
    verify_module(&module)
}

#[test]
fn rejects_duplicate_class_field_as_rule10() {
    let source = "module P es\nclass C { value: i64, value: i64 }\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    assert_eq!(verify_source(source), Err("IR.WELL-FORMEDNESS#R10"));
}

#[test]
fn rejects_unit_class_field_as_rule10() {
    let source =
        "module P es\nclass C { value: unit }\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    assert_eq!(verify_source(source), Err("IR.WELL-FORMEDNESS#R10"));
}

#[test]
fn rejects_unordered_environment_fields_as_rule10() {
    let source = "module P es\nclass \"$environment1\" { capture2: i64, capture0: i64 }\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    assert_eq!(verify_source(source), Err("IR.WELL-FORMEDNESS#R10"));
}

#[test]
fn rejects_misnamed_environment_field_as_rule10() {
    let source = "module P es\nclass \"$environment1\" { value: i64 }\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    assert_eq!(verify_source(source), Err("IR.WELL-FORMEDNESS#R10"));
}

#[test]
fn accepts_sparse_ordered_environment_fields() {
    let source = "module P es\nclass \"$environment1\" { capture0: i64, capture3: str }\nfunc @main() -> unit {\nb0() mass 0:\n  return\n}\n";
    assert_eq!(verify_source(source), Ok(()));
}

#[test]
fn accepts_class_field_count_at_operand_limit() {
    let fields = (0..65_535)
        .map(|index| format!("f{index}: i64"))
        .collect::<Vec<_>>()
        .join(", ");
    let source = format!(
        "module P es\nclass C {{ {fields} }}\nfunc @main() -> unit {{\nb0() mass 0:\n  return\n}}\n"
    );
    assert_eq!(verify_source(&source), Ok(()));
}

#[test]
fn rejects_class_field_count_over_operand_limit_as_rule11() {
    let fields = (0..65_536)
        .map(|index| format!("f{index}: i64"))
        .collect::<Vec<_>>()
        .join(", ");
    let source = format!(
        "module P es\nclass C {{ {fields} }}\nfunc @main() -> unit {{\nb0() mass 0:\n  return\n}}\n"
    );
    assert_eq!(verify_source(&source), Err("IR.WELL-FORMEDNESS#R11"));
}
