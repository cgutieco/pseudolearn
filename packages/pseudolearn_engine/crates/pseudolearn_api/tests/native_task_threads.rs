#![cfg(feature = "native")]

#[path = "native_access/support.rs"]
mod support;

fn launches(count: i64) -> String {
    format!(
        "SubProceso Suspendible EmitValue(value Como Entero)\nEscribir value;\nFinSubProceso\nAlgoritmo P\nDefinir i Como Entero;\nTareas\nPara i <- 1 Hasta {count} Hacer\nLanzar EmitValue(i);\nFinPara\nFinTareas\nEscribir \"fin\";\nFinAlgoritmo\n"
    )
}

#[test]
fn many_launched_tasks_hand_the_baton_like_the_vm() -> Result<(), String> {
    support::compare(&launches(200))
}

#[test]
fn empty_and_single_task_scopes_match_the_vm() -> Result<(), String> {
    support::compare(&launches(0))?;
    support::compare(&launches(1))
}

#[test]
fn a_failing_task_scope_matches_the_vm() -> Result<(), String> {
    support::compare(
        "SubProceso Suspendible Divide(value Como Entero)\nEscribir 10 / value;\nFinSubProceso\nAlgoritmo P\nTareas\nLanzar Divide(2);\nLanzar Divide(0);\nFinTareas\nEscribir \"unexpected\";\nFinAlgoritmo\n",
    )?;
    support::compare(
        "SubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"problem\");\nFinSubProceso\nSubProceso Suspendible Unstarted()\nEscribir \"unexpected\";\nFinSubProceso\nAlgoritmo Main\nTareas failure\nLanzar Fail();\nLanzar Unstarted();\nFinTareas\nSegun failure Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    )
}
