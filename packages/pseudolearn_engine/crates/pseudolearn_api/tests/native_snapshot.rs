#![cfg(feature = "native")]

#[path = "native_access/support.rs"]
mod support;

use pseudolearn_api::{ExecuteRequest, ExecutionLimits};

const KEPT_AND_FROZEN: &str = "Algoritmo Main\nDefinir kept Como Vector<Entero> <- Vector();\nkept.Agregar(1);\nDefinir values Como Vector<Entero> <- Vector();\nvalues.Agregar(7);\nDefinir frozen Como Inmutable<Vector<Entero>> <- Instantanea(values);\nEscribir kept[0];\nEscribir frozen[0];\nFinAlgoritmo\n";

const SNAPSHOTS_IN_A_FUNCTION_LOOP: &str = "Funcion total <- Sumar(values Como Vector<Entero>)\nDefinir total Como Entero <- 0;\nDefinir kept Como Vector<Entero> <- Vector();\nkept.Agregar(1);\nDefinir i Como Entero;\nPara i <- 1 Hasta 50 Hacer\nDefinir frozen Como Inmutable<Vector<Entero>> <- Instantanea(values);\ntotal <- total + frozen[0] + kept[0];\nFinPara\nFinFuncion\nAlgoritmo Main\nDefinir values Como Vector<Entero> <- Vector();\nvalues.Agregar(2);\nEscribir Sumar(values);\nFinAlgoritmo\n";

fn compare_within_cells(source: &str, cells: u64) -> Result<(), String> {
    let request = ExecuteRequest {
        program: source.to_owned(),
        limits: ExecutionLimits {
            cells: Some(cells),
            ..Default::default()
        },
        ..Default::default()
    };
    let expected = pseudolearn_api::execute_program(&request);
    let object =
        pseudolearn_api::build_native_object(&pseudolearn_api::conformance_build_request(&request))
            .map_err(|error| format!("{error:?}"))?;
    let actual = support::run_object(&request, object)?;
    assert_eq!(actual.output, expected.output, "{source}");
    assert_eq!(actual.termination, expected.termination, "{source}");
    Ok(())
}

#[test]
fn a_vector_live_only_in_a_register_survives_a_native_snapshot_under_forced_collection()
-> Result<(), String> {
    support::compare(KEPT_AND_FROZEN)
}

#[test]
fn every_record_leaf_of_a_native_snapshot_survives_forced_collection() -> Result<(), String> {
    support::compare(
        "Registro Pair\nDefinir first Como Vector<Entero>;\nDefinir second Como Vector<Entero>;\nFinRegistro\nAlgoritmo Main\nDefinir kept Como Vector<Entero> <- Vector();\nkept.Agregar(1);\nDefinir pair Como Pair;\npair.first <- Vector();\npair.first.Agregar(7);\npair.second <- Vector();\npair.second.Agregar(8);\nDefinir frozen Como Inmutable<Pair> <- Instantanea(pair);\nEscribir kept[0];\nEscribir frozen.first[0];\nEscribir frozen.second[0];\nFinAlgoritmo\n",
    )
}

#[test]
fn released_snapshot_cells_keep_loop_values_alive_under_forced_collection() -> Result<(), String> {
    support::compare(SNAPSHOTS_IN_A_FUNCTION_LOOP)
}

#[test]
fn a_snapshot_fails_like_the_virtual_machine_when_live_vectors_fill_the_budget()
-> Result<(), String> {
    compare_within_cells(KEPT_AND_FROZEN, 5)
}

#[test]
fn a_snapshot_completes_like_the_virtual_machine_at_the_exact_budget() -> Result<(), String> {
    compare_within_cells(KEPT_AND_FROZEN, 6)
}

#[test]
fn snapshots_in_a_function_loop_do_not_accumulate_cells_until_return() -> Result<(), String> {
    compare_within_cells(SNAPSHOTS_IN_A_FUNCTION_LOOP, 12)
}
