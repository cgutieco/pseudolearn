const SLOW: &str = "SubProceso Suspendible Slow() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Error(\"failed\");\nFinSubProceso\n";
const REPORT: &str = "Segun failureReport Hacer\nNada: Escribir \"none\";\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n";

pub const RETURNING_BODY: &str = "SubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDiferir\nEscribir \"body-start\";\nDefinir spin Como Entero <- 0;\nPara j <- 1 Hasta 5000 Hacer\nspin <- spin + 1;\nFinPara\nEscribir \"body-end\";\nFinDiferir\nRetornar Exito(0);\nFinSubProceso\n";

pub const LOOP_BODY: &str = "SubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDiferir\nEscribir \"outer\";\nFinDiferir\nPara k <- 1 Hasta 2 Hacer\nDiferir\nEscribir \"body-start\";\nDefinir spin Como Entero <- 0;\nPara j <- 1 Hasta 5000 Hacer\nspin <- spin + 1;\nFinPara\nEscribir \"body-end\";\nFinDiferir\nFinPara\nEscribir \"after\";\nRetornar Exito(0);\nFinSubProceso\n";

pub fn cancelled_by_slow_sibling(spin: &str) -> String {
    format!(
        "{spin}{SLOW}Algoritmo P\nTareas failureReport\nLanzar Spin();\nLanzar Slow();\nFinTareas\n{REPORT}"
    )
}

pub fn alone(spin: &str) -> String {
    format!("{spin}Algoritmo P\nTareas failureReport\nLanzar Spin();\nFinTareas\n{REPORT}")
}

const FAILING: &str = "SubProceso Suspendible Fails() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\n";
const BURN: &str = "SubProceso Burn()\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 3000 Hacer\ntotal <- total + 1;\nFinPara\nFinSubProceso\nSubProceso Suspendible Pause() Como Entero\nRetornar 1;\nFinSubProceso\n";
const ITEMS: &str =
    "Definir items Como Vector<Entero> <- Vector();\nitems.Agregar(1);\nitems.Agregar(2);\n";

pub enum Printing {
    Pending,
    Closed,
    Within,
}

pub fn cancelled_while_printing(printing: &Printing) -> String {
    let body = match printing {
        Printing::Pending => {
            "Diferir\nEscribir \"cleanup\";\nFinDiferir\nBurn();\nEscribir items;\n"
        }
        Printing::Closed => {
            "Si Longitud(\"a\") = 1 Entonces\nDiferir\nEscribir \"cleanup\";\nFinDiferir\nDefinir paused Como Entero <- Aguardar Pause();\nFinSi\nBurn();\nEscribir items;\n"
        }
        Printing::Within => "Diferir\nBurn();\nEscribir items;\nEscribir \"end\";\nFinDiferir\n",
    };
    format!(
        "{BURN}SubProceso Suspendible Prints() Como Resultado<Entero, Cadena>\n{ITEMS}{body}Retornar Exito(0);\nFinSubProceso\n{FAILING}Algoritmo P\nTareas failureReport\nLanzar Prints();\nLanzar Fails();\nFinTareas\n{REPORT}"
    )
}

pub fn cancelled_beside_a_busy_task(spin: &str) -> String {
    format!(
        "{spin}{SLOW}SubProceso Suspendible Group() Como Resultado<Entero, Cadena>\nTareas failureReport\nLanzar Spin();\nLanzar Slow();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir \"calm\";\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nRetornar Exito(0);\nFinSubProceso\nSubProceso Suspendible Busy() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 40000 Hacer\ntotal <- total + 1;\nFinPara\nEscribir \"busy\";\nRetornar Exito(0);\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Group();\nLanzar Busy();\nFinTareas\n{REPORT}"
    )
}
