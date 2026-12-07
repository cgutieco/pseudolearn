---
{
  "formato": "see/1",
  "id": "LANG.TASK.SCOPE",
  "titulo": "Ámbitos obligatorios de tareas",
  "dominio": "lenguaje",
  "estado": "estable",
  "version": "1.0.1",
  "duenos": [
    "responsable-lenguaje"
  ],
  "cambio": {
    "clase": "verificacion_anadida",
    "impacto_usuarios": "Ninguno; precisa que una tarea suspendida por el cuanto en un bucle y cancelada por el fallo de una hermana ejecuta sus limpiezas pendientes y no altera la ejecución de las demás tareas.",
    "impacto_implementaciones": "Un sujeto que, al cancelar una tarea suspendida en una arista de retorno de bucle, omita sus limpiezas falla C37; uno cuya tarea cancelada siga actuando sobre el estado compartido mientras otra ejecuta falla C36; uno que, tras volver de una unidad que cedió por el cuanto, siga usando la continuación de limpieza de esa unidad falla C38; uno que reutilice la continuación de limpieza de un ámbito ya cerrado falla C39, C40 y C43; uno que abandone o repita un cuerpo de Diferir en curso al cancelar falla C41 y C42; uno en el que una tarea en limpieza intente ceder el turno a otra lista falla C44; uno que, al cancelar una tarea que cedió mientras daba formato a una colección, omita o repita limpiezas falla C45 y C46.",
    "justificacion": "Los casos previos de R6 solo suspendían la tarea cancelada en un Aguardar; ninguno cubría la cancelación de una tarea cedida por el cuanto de ENG.TASK.AGENDA, ni con limpiezas pendientes, ni dentro de una unidad aguardada, ni con trabajo del padre posterior al ámbito; ningún caso cubría la cancelación tras cerrar un ámbito con limpiezas ni la cancelación dentro de un cuerpo de Diferir, con o sin otra tarea lista, ni la cancelación de una tarea cedida mientras escribe una colección.",
    "revisado_por": "César Antonio Gutiérrez Contreras"
  },
  "revisado_por": [
    "César Antonio Gutiérrez Contreras"
  ],
  "sujetos": [
    "engine",
    "aot"
  ],
  "resumen": "Ámbitos léxicos que poseen y unen a sus tareas hijas.",
  "edicion": {
    "introducida_en": "2027"
  },
  "depende_de": [
    {
      "id": "LANG.TASK.SUSPENSION",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "requiere"
    },
    {
      "id": "LANG.CONTROL.CLEANUP",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "requiere"
    },
    {
      "id": "LANG.PROFILE.VOCABULARY",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "requiere"
    },
    {
      "id": "LANG.SYNTAX.GRAMMAR",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "requiere"
    },
    {
      "id": "DIAG.CATALOG",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "requiere"
    },
    {
      "id": "LANG.SUBPROGRAM.BY-REFERENCE",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "requiere"
    },
    {
      "id": "ENG.EXEC.MODEL",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "usa"
    },
    {
      "id": "ENG.EFFECT.TAPE",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "usa"
    }
  ]
}
---

# Ámbitos obligatorios de tareas

```regla
{
  "id": "R1",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Tareas [vínculo] … FinTareas abre un ámbito léxico, que puede estar vacío. Lanzar solo es válido en el cuerpo léxico directo del ámbito; una aparición fuera de él produce spawnOutsideTaskScope. Tareas o Lanzar dentro de Diferir producen taskScopeInsideDefer.",
  "verificacion": [
    "C1",
    "C3",
    "C4",
    "C5",
    "C6",
    "C7",
    "C22",
    "C34"
  ]
}
```

```regla
{
  "id": "R2",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Lanzar nombra directamente una unidad suspendible y evalúa sus argumentos en el padre, de izquierda a derecha. Cada argumento debe ser transferible y no puede corresponder a un parámetro por referencia; las infracciones producen spawnTargetNotSuspendible, taskArgumentNotTransferable o taskByReferenceArgument. Lanzar crea una hija del ámbito actual sin ceder la ejecución del padre.",
  "verificacion": [
    "C1",
    "C8",
    "C9",
    "C10"
  ]
}
```

```regla
{
  "id": "R3",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Lanzar una unidad que retorna T crea un asa local Tarea<T>; si retorna Resultado<T, E>, el asa contiene T y el ámbito conserva el error. Una unidad sin valor solo puede lanzarse como sentencia. La sentencia descarta el valor exitoso, nunca un error.",
  "verificacion": [
    "C1",
    "C2",
    "C11",
    "C17"
  ]
}
```

```regla
{
  "id": "R4",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Un asa solo se declara como vínculo inmutable Tarea<T> inicializado directamente por Lanzar dentro de su ámbito. Su único uso es Aguardar asa. Asignar, pasar, retornar, capturar, almacenar, comparar o escribir el asa produce taskHandleEscape. Aguardar el mismo asa más de una vez devuelve el mismo valor.",
  "verificacion": [
    "C11",
    "C12",
    "C13",
    "C14",
    "C17"
  ]
}
```

```regla
{
  "id": "R5",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "FinTareas une a todas las hijas del ámbito. La tarea dueña espera si todavía hay hijas vivas y continúa sin suspender si ya terminaron. Ninguna hija sobrevive a su ámbito.",
  "verificacion": [
    "C1",
    "C3",
    "C4",
    "C18"
  ]
}
```

```regla
{
  "id": "R6",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "La cancelación cooperativa solo se solicita a una tarea que no está ejecutando y surte efecto al reanudarse, antes de otra sentencia fuera de Diferir. La tarea cancela y une primero a sus hijas vivas en orden de identidad; luego ejecuta sus limpiezas pendientes en orden inverso y termina cancelled. Un fallo de hermana solicita la misma cancelación y une el ámbito.",
  "verificacion": [
    "C15",
    "C16",
    "C33",
    "C36",
    "C37",
    "C38",
    "C39",
    "C40",
    "C41",
    "C42",
    "C43",
    "C44",
    "C45",
    "C46"
  ]
}
```

```regla
{
  "id": "R7",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Dentro de una limpieza ejecutada por cancelación se permiten efectos sin Aguardar. Aguardar, Lanzar y Tareas siguen prohibidos estáticamente.",
  "verificacion": [
    "C6",
    "C7",
    "C15"
  ]
}
```

```regla
{
  "id": "R8",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "Cancelar una tarea suspendida por un efecto concurrente la termina sin esperar al anfitrión y marca el efecto como abandoned. Si la respuesta llega después, se registra su entrega y se descarta; si la ejecución finaliza primero, la cinta sella abandoned. Una operación de escritura deja UncertainExternalState.",
  "verificacion": [
    "C19"
  ]
}
```

```regla
{
  "id": "R9",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "La cancelación solicitada por el anfitrión conserva la semántica de ENG.EXEC.MODEL: detiene toda la ejecución de inmediato, no ejecuta limpiezas de tarea y sella la cinta como Incomplete.",
  "verificacion": [
    "C20"
  ]
}
```

```regla
{
  "id": "R10",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "Una trampa en cualquier tarea termina toda la ejecución como failed y no ejecuta limpiezas pendientes. La cancelación cooperativa de hermanos no convierte una trampa en un error de tarea recuperable.",
  "verificacion": [
    "C21"
  ]
}
```

```caso
{
  "id": "C1",
  "regla": "R1",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible EmitValue(value Como Entero)\nEscribir value;\nFinSubProceso\nAlgoritmo P\nTareas\nLanzar EmitValue(1);\nLanzar EmitValue(2);\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable EmitValue(value as integer)\nwrite value;\nendSubroutine\nalgorithm P\ntasks\nspawn EmitValue(1);\nspawn EmitValue(2);\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "1\n2\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C21",
  "regla": "R10",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Crash()\nDiferir\nEscribir \"cleanup\";\nFinDiferir\nDefinir value Como Entero <- 1 / 0;\nFinSubProceso\nAlgoritmo P\nTareas\nLanzar Crash();\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Crash()\ndefer\nwrite \"cleanup\";\nendDefer\ndefine value as integer <- 1 / 0;\nendSubroutine\nalgorithm P\ntasks\nspawn Crash();\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "",
    "terminacion": "failed"
  }
}
```

```caso
{
  "id": "C2",
  "regla": "R3",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work()\nEscribir 1;\nFinSubProceso\nAlgoritmo P\nTareas\nLanzar Work();\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work()\nwrite 1;\nendSubroutine\nalgorithm P\ntasks\nspawn Work();\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C3",
  "regla": "R5",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work()\nEscribir 1;\nFinSubProceso\nAlgoritmo P\nTareas\nTareas\nTareas\nLanzar Work();\nFinTareas\nFinTareas\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work()\nwrite 1;\nendSubroutine\nalgorithm P\ntasks\ntasks\ntasks\nspawn Work();\nendTasks\nendTasks\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C4",
  "regla": "R5",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "Algoritmo P\nTareas\nFinTareas\nFinAlgoritmo\n",
    "en": "algorithm P\ntasks\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C5",
  "regla": "R1",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work()\nFinSubProceso\n\nAlgoritmo P\n  Lanzar Work();\nFinAlgoritmo\n",
    "en": "Subroutine Suspendable Work()\nEndSubroutine\n\nAlgorithm P\n  Spawn Work();\nEndAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "spawnOutsideTaskScope",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C6",
  "regla": "R7",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work()\nFinSubProceso\nAlgoritmo P\nDiferir\nTareas\nLanzar Work();\nFinTareas\nFinDiferir\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work()\nendSubroutine\nalgorithm P\ndefer\ntasks\nspawn Work();\nendTasks\nendDefer\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskScopeInsideDefer",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C7",
  "regla": "R7",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work()\nFinSubProceso\nAlgoritmo P\nTareas\nDiferir\nLanzar Work();\nFinDiferir\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work()\nendSubroutine\nalgorithm P\ntasks\ndefer\nspawn Work();\nendDefer\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskScopeInsideDefer",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C22",
  "regla": "R1",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work()\nFinSubProceso\nAlgoritmo P\nTareas\nDefinir operation Como SubProceso() <- SubProceso()\nLanzar Work();\nFinSubProceso;\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work()\nendSubroutine\nalgorithm P\ntasks\ndefine operation as subroutine() <- subroutine()\nspawn Work();\nendSubroutine;\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "spawnOutsideTaskScope",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C8",
  "regla": "R2",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Use(items Como Vector<Entero>)\nFinSubProceso\nAlgoritmo P\nDefinir items Como Vector<Entero> <- Vector();\nTareas\nLanzar Use(items);\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Use(items as vector<integer>)\nendSubroutine\nalgorithm P\ndefine items as vector<integer> <- vector();\ntasks\nspawn Use(items);\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskArgumentNotTransferable",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C9",
  "regla": "R2",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Use(value Como Entero Por Referencia)\nFinSubProceso\nAlgoritmo P\nDefinir value Como Entero <- 1;\nTareas\nLanzar Use(value);\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Use(value as integer by reference)\nendSubroutine\nalgorithm P\ndefine value as integer <- 1;\ntasks\nspawn Use(value);\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskByReferenceArgument",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C10",
  "regla": "R2",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Work()\nFinSubProceso\nAlgoritmo P\nTareas\nLanzar Work();\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine Work()\nendSubroutine\nalgorithm P\ntasks\nspawn Work();\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "spawnTargetNotSuspendible",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C11",
  "regla": "R4",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Entero\nRetornar 1;\nFinSubProceso\nAlgoritmo P\nTareas\nDefinir t Como Tarea<Entero> <- Lanzar Work();\nDefinir other Como Tarea<Entero> <- Lanzar Work();\nt <- other;\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as integer\nreturn 1;\nendSubroutine\nalgorithm P\ntasks\ndefine t as task<integer> <- spawn Work();\ndefine other as task<integer> <- spawn Work();\nt <- other;\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskHandleEscape",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C12",
  "regla": "R4",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Entero\nRetornar 1;\nFinSubProceso\nSubProceso Leak() Como Tarea<Entero>\nTareas\nDefinir t Como Tarea<Entero> <- Lanzar Work();\nRetornar t;\nFinTareas\nFinSubProceso\nAlgoritmo P\nTareas\nLanzar Work();\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as integer\nreturn 1;\nendSubroutine\nsubroutine Leak() as task<integer>\ntasks\ndefine t as task<integer> <- spawn Work();\nreturn t;\nendTasks\nendSubroutine\nalgorithm P\ntasks\nspawn Work();\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskHandleEscape",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C13",
  "regla": "R4",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Entero\nRetornar 1;\nFinSubProceso\nAlgoritmo P\nTareas\nDefinir t Como Tarea<Entero> <- Lanzar Work();\nDefinir closure Como SubProceso() <- SubProceso()\nDefinir captured Como Tarea<Entero> <- t;\nFinSubProceso;\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as integer\nreturn 1;\nendSubroutine\nalgorithm P\ntasks\ndefine t as task<integer> <- spawn Work();\ndefine closure as subroutine() <- subroutine()\ndefine captured as task<integer> <- t;\nendSubroutine;\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskHandleEscape",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C14",
  "regla": "R4",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Entero\nRetornar 1;\nFinSubProceso\nSubProceso Consume(t Como Tarea<Entero>)\nFinSubProceso\nAlgoritmo P\nTareas\nDefinir t Como Tarea<Entero> <- Lanzar Work();\nConsume(t);\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as integer\nreturn 1;\nendSubroutine\nsubroutine Consume(t as task<integer>)\nendSubroutine\nalgorithm P\ntasks\ndefine t as task<integer> <- spawn Work();\nConsume(t);\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskHandleEscape",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C15",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Wait() Como Resultado<Entero, Cadena>\nDiferir\nEscribir \"cleanup-first\";\nFinDiferir\nDiferir\nEscribir \"cleanup-second\";\nFinDiferir\nSegun SolicitarTemporizador() Hacer\nExito(timer):\nDefinir limit Como Entero <- 100;\nSegun Aguardar timer.Esperar(limit) Hacer\nExito(value): Retornar Exito(value);\nError(problem): Retornar Error(\"timer\");\nFinSegun\nError(problem): Retornar Error(\"request\");\nFinSegun\nFinSubProceso\nSubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas report\nDefinir waiting Como Tarea<Entero> <- Lanzar Wait();\nDefinir failed Como Tarea<Entero> <- Lanzar Fail();\nFinTareas\nSegun report Hacer\nNada: Escribir \"ok\";\nAlgo(problem): Escribir problem.Primero;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Wait() as result<integer, string>\ndefer\nwrite \"cleanup-first\";\nendDefer\ndefer\nwrite \"cleanup-second\";\nendDefer\nswitch requestTimer() do\nsuccess(timer):\ndefine limit as integer <- 100;\nswitch await timer.wait(limit) do\nsuccess(value): return success(value);\nfailure(problem): return failure(\"timer\");\nendSwitch\nfailure(problem): return failure(\"request\");\nendSwitch\nendSubroutine\nsubroutine suspendable Fail() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks report\ndefine waiting as task<integer> <- spawn Wait();\ndefine failed as task<integer> <- spawn Fail();\nendTasks\nswitch report do\nnone: write \"ok\";\nsome(problem): write problem.first;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "anfitrion": {
    "grabar_y_reproducir": true
  },
  "espera": {
    "salida": "cleanup-second\ncleanup-first\nfailed\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C16",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Wait(stream Como Canal<Entero>) Como Resultado<Entero, Cadena>\nDiferir\nEscribir \"grandchild\";\nFinDiferir\nDefinir accepted Como Logico <- Aguardar stream.Enviar(1);\nSi accepted Entonces\nSino\nRetornar Error(\"closed\");\nFinSi\nSegun SolicitarTemporizador() Hacer\nExito(timer):\nDefinir limit Como Entero <- 100;\nSegun Aguardar timer.Esperar(limit) Hacer\nExito(value): Retornar Exito(value);\nError(problem): Retornar Error(\"timer\");\nFinSegun\nError(problem): Retornar Error(\"request\");\nFinSegun\nFinSubProceso\nSubProceso Suspendible Child(stream Como Canal<Entero>)\nDiferir\nEscribir \"child\";\nFinDiferir\nTareas childReport\nLanzar Wait(stream);\nFinTareas\nDescartar childReport;\nFinSubProceso\nSubProceso Suspendible Fail(stream Como Canal<Entero>) Como Resultado<Entero, Cadena>\nSegun Aguardar stream.Recibir() Hacer\nAlgo(signal): Retornar Error(\"failed\");\nNada: Retornar Error(\"closed\");\nFinSegun\nFinSubProceso\nAlgoritmo P\nDefinir stream Como Canal<Entero> <- Canal(1);\nTareas report\nLanzar Child(stream);\nLanzar Fail(stream);\nFinTareas\nSegun report Hacer\nNada: Escribir \"ok\";\nAlgo(problem): Escribir problem.Primero;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Wait(stream as channel<integer>) as result<integer, string>\ndefer\nwrite \"grandchild\";\nendDefer\ndefine accepted as boolean <- await stream.send(1);\nif accepted then\nelse\nreturn failure(\"closed\");\nendIf\nswitch requestTimer() do\nsuccess(timer):\ndefine limit as integer <- 100;\nswitch await timer.wait(limit) do\nsuccess(value): return success(value);\nfailure(problem): return failure(\"timer\");\nendSwitch\nfailure(problem): return failure(\"request\");\nendSwitch\nendSubroutine\nsubroutine suspendable Child(stream as channel<integer>)\ndefer\nwrite \"child\";\nendDefer\ntasks childReport\nspawn Wait(stream);\nendTasks\ndiscard childReport;\nendSubroutine\nsubroutine suspendable Fail(stream as channel<integer>) as result<integer, string>\nswitch await stream.receive() do\nsome(signal): return failure(\"failed\");\nnone: return failure(\"closed\");\nendSwitch\nendSubroutine\nalgorithm P\ndefine stream as channel<integer> <- channel(1);\ntasks report\nspawn Child(stream);\nspawn Fail(stream);\nendTasks\nswitch report do\nnone: write \"ok\";\nsome(problem): write problem.first;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "anfitrion": {
    "grabar_y_reproducir": true
  },
  "espera": {
    "salida": "grandchild\nchild\nfailed\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C17",
  "regla": "R4",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Answer() Como Entero\nRetornar 7;\nFinSubProceso\nAlgoritmo P\nTareas\nDefinir answer Como Tarea<Entero> <- Lanzar Answer();\nEscribir Aguardar answer;\nEscribir Aguardar answer;\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Answer() as integer\nreturn 7;\nendSubroutine\nalgorithm P\ntasks\ndefine answer as task<integer> <- spawn Answer();\nwrite await answer;\nwrite await answer;\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "7\n7\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C18",
  "regla": "R5",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Answer() Como Entero\nRetornar 7;\nFinSubProceso\nAlgoritmo P\nTareas\nDefinir answer Como Tarea<Entero> <- Lanzar Answer();\nEscribir Aguardar answer;\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Answer() as integer\nreturn 7;\nendSubroutine\nalgorithm P\ntasks\ndefine answer as task<integer> <- spawn Answer();\nwrite await answer;\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "7\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C19",
  "regla": "R8",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Wait() Como Resultado<Entero, Cadena>\nSegun SolicitarTemporizador() Hacer\nExito(timer):\nDefinir limit Como Entero <- 100;\nSegun Aguardar timer.Esperar(limit) Hacer\nExito(value): Retornar Exito(value);\nError(problem): Retornar Error(\"timer\");\nFinSegun\nError(problem): Retornar Error(\"request\");\nFinSegun\nRetornar Error(\"unreachable\");\nFinSubProceso\nSubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Wait();\nLanzar Fail();\nFinTareas\nDescartar failureReport;\nFinAlgoritmo\n",
    "en": "subroutine suspendable Wait() as result<integer, string>\nswitch requestTimer() do\nsuccess(timer):\ndefine limit as integer <- 100;\nswitch await timer.wait(limit) do\nsuccess(value): return success(value);\nfailure(problem): return failure(\"timer\");\nendSwitch\nfailure(problem): return failure(\"request\");\nendSwitch\nreturn failure(\"unreachable\");\nendSubroutine\nsubroutine suspendable Fail() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Wait();\nspawn Fail();\nendTasks\ndiscard failureReport;\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "anfitrion": {
    "grabar_y_reproducir": true
  },
  "espera": {
    "salida": "",
    "terminacion": "completed",
    "anfitrion_observado": {
      "efectos": [
        {
          "effect_seq": 1,
          "capability_kind": "timer",
          "operation": "request_timer",
          "outcome": "committed"
        },
        {
          "effect_seq": 2,
          "capability_kind": "timer",
          "operation": "timer_wait",
          "outcome": "abandoned"
        }
      ]
    }
  }
}
```

```caso
{
  "id": "C20",
  "regla": "R9",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Wait() Como Resultado<Entero, Cadena>\nDiferir\nEscribir \"cleanup\";\nFinDiferir\nSegun SolicitarTemporizador() Hacer\nExito(timer):\nDefinir limit Como Entero <- 100;\nSegun Aguardar timer.Esperar(limit) Hacer\nExito(value): Retornar Exito(value);\nError(problem): Retornar Error(\"timer\");\nFinSegun\nError(problem): Retornar Error(\"request\");\nFinSegun\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Wait();\nFinTareas\nDescartar failureReport;\nFinAlgoritmo\n",
    "en": "subroutine suspendable Wait() as result<integer, string>\ndefer\nwrite \"cleanup\";\nendDefer\nswitch requestTimer() do\nsuccess(timer):\ndefine limit as integer <- 100;\nswitch await timer.wait(limit) do\nsuccess(value): return success(value);\nfailure(problem): return failure(\"timer\");\nendSwitch\nfailure(problem): return failure(\"request\");\nendSwitch\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Wait();\nendTasks\ndiscard failureReport;\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "cancelacion": 3,
  "anfitrion": {
    "grabar_y_reproducir": false
  },
  "espera": {
    "salida": "",
    "terminacion": "cancelled"
  },
  "sujetos": [
    "engine"
  ]
}
```

```regla
{
  "id": "R11",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "Una tarea falible falla cuando retorna Error(e). El primer fallo se determina por orden de terminación en la agenda, nunca por identidad de tarea.",
  "verificacion": [
    "C23",
    "C24",
    "C25"
  ]
}
```

```regla
{
  "id": "R12",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "El primer fallo solicita cancelar las demás hijas vivas por identidad y el cuerpo del ámbito dueño, que salta a la unión ejecutando las limpiezas abiertas dentro del bloque.",
  "verificacion": [
    "C24",
    "C26"
  ]
}
```

```regla
{
  "id": "R13",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "Los errores posteriores anteriores a surtir efecto la cancelación se conservan en Asociados por orden de terminación; los éxitos posteriores se descartan. Canceladas cuenta las hijas terminadas cancelled.",
  "verificacion": [
    "C24",
    "C25"
  ]
}
```

```regla
{
  "id": "R14",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "Todas las hijas falibles de un ámbito comparten el mismo E exacto, transferible; las infracciones producen taskScopeErrorTypeMismatch y taskErrorNotTransferable.",
  "verificacion": [
    "C27",
    "C28"
  ]
}
```

```regla
{
  "id": "R15",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "El vínculo inmutable del ámbito, visible tras FinTareas, tiene tipo Opcional<FalloTareas<E>>. Vale Nada sin fallos y Algo con Primero: E, Asociados: Inmutable<Vector<E>> y Canceladas: Entero si falló. Un ámbito falible sin vínculo produce taskScopeFailureUnbound; un vínculo sin hijas falibles produce taskScopeFailureUnused. El vínculo se debe consumir como una obligación de resultado.",
  "verificacion": [
    "C23",
    "C24",
    "C29",
    "C30",
    "C31",
    "C32"
  ]
}
```

```regla
{
  "id": "R16",
  "fuerza": "DEBE",
  "clase": "ejecucion",
  "texto": "Una trampa en cualquier hija termina globalmente como failed sin ejecutar limpiezas pendientes.",
  "verificacion": [
    "C35"
  ]
}
```

```caso
{
  "id": "C23",
  "regla": "R15",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Resultado<Entero, Cadena>\nRetornar Exito(1);\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Work();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir \"ok\";\nAlgo(problem): Escribir problem.Primero;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as result<integer, string>\nreturn success(1);\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Work();\nendTasks\nswitch failureReport do\nnone: write \"ok\";\nsome(problem): write problem.first;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "ok\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C24",
  "regla": "R11",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Work();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir \"ok\";\nAlgo(problem): Escribir problem.Primero, problem.Asociados.Longitud, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Work();\nendTasks\nswitch failureReport do\nnone: write \"ok\";\nsome(problem): write problem.first, problem.associated.length, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "failed00\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C25",
  "regla": "R13",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Receive(stream Como Canal<Entero>)\nSegun Aguardar stream.Recibir() Hacer\nAlgo(receivedValue): Escribir receivedValue;\nNada: Escribir 0;\nFinSegun\nFinSubProceso\nSubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nDefinir stream Como Canal<Entero> <- Canal(1);\nTareas failureReport\nLanzar Receive(stream);\nLanzar Fail();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Receive(stream as channel<integer>)\nswitch await stream.receive() do\nsome(receivedValue): write receivedValue;\nnone: write 0;\nendSwitch\nendSubroutine\nsubroutine suspendable Fail() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ndefine stream as channel<integer> <- channel(1);\ntasks failureReport\nspawn Receive(stream);\nspawn Fail();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "failed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C26",
  "regla": "R12",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nDefinir child Como Tarea<Entero> <- Lanzar Work();\nEscribir Aguardar child;\nFinTareas\nSegun failureReport Hacer\nNada: Escribir \"ok\";\nAlgo(problem): Escribir problem.Primero;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\ndefine child as task<integer> <- spawn Work();\nwrite await child;\nendTasks\nswitch failureReport do\nnone: write \"ok\";\nsome(problem): write problem.first;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "failed\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C27",
  "regla": "R14",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible First() Como Resultado<Entero, Cadena>\nRetornar Error(\"failure\");\nFinSubProceso\nSubProceso Suspendible Second() Como Resultado<Entero, Entero>\nRetornar Error(1);\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar First();\nLanzar Second();\nFinTareas\nDescartar failureReport;\nFinAlgoritmo\n",
    "en": "subroutine suspendable First() as result<integer, string>\nreturn failure(\"failure\");\nendSubroutine\nsubroutine suspendable Second() as result<integer, integer>\nreturn failure(1);\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn First();\nspawn Second();\nendTasks\ndiscard failureReport;\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskScopeErrorTypeMismatch",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C28",
  "regla": "R14",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Resultado<Entero, Vector<Entero>>\nRetornar Error(Vector());\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Work();\nFinTareas\nDescartar failureReport;\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as result<integer, vector<integer>>\nreturn failure(vector());\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Work();\nendTasks\ndiscard failureReport;\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskErrorNotTransferable",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C29",
  "regla": "R15",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Work() Como Resultado<Entero, Cadena>\nRetornar Exito(1);\nFinSubProceso\nAlgoritmo P\nTareas\nLanzar Work();\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Work() as result<integer, string>\nreturn success(1);\nendSubroutine\nalgorithm P\ntasks\nspawn Work();\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskScopeFailureUnbound",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C30",
  "regla": "R15",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "Algoritmo P\nTareas failureReport\nFinTareas\nFinAlgoritmo\n",
    "en": "algorithm P\ntasks failureReport\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskScopeFailureUnused",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C31",
  "regla": "R15",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Fail();\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Fail() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Fail();\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "taskScopeFailureUnused",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C32",
  "regla": "R15",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "analyze",
  "programas": {
    "es": "SubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo Main\nTareas failureReport\nLanzar Fail();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): problem.Asociados.Agregar(\"extra\");\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Fail() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm Main\ntasks failureReport\nspawn Fail();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): problem.associated.append(\"extra\");\nendSwitch\nendAlgorithm\n"
  },
  "espera": {
    "arbol": "presente",
    "diagnosticos": [
      {
        "codigo": "immutableValueWrite",
        "severidad": "error"
      }
    ]
  }
}
```

```caso
{
  "id": "C33",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Hold(stream Como Canal<Entero>)\nDiferir\nEscribir \"cleanup-first\";\nFinDiferir\nDiferir\nEscribir \"cleanup-second\";\nFinDiferir\nSegun Aguardar stream.Recibir() Hacer\nAlgo(value): Escribir value;\nNada: Escribir \"closed\";\nFinSegun\nFinSubProceso\nSubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nDefinir stream Como Canal<Entero> <- Canal(1);\nTareas problem\nLanzar Hold(stream);\nLanzar Fail();\nFinTareas\nSegun problem Hacer\nNada: Escribir \"ok\";\nAlgo(report): Escribir report.Primero;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Hold(stream as channel<integer>)\ndefer\nwrite \"cleanup-first\";\nendDefer\ndefer\nwrite \"cleanup-second\";\nendDefer\nswitch await stream.receive() do\nsome(value): write value;\nnone: write \"closed\";\nendSwitch\nendSubroutine\nsubroutine suspendable Fail() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ndefine stream as channel<integer> <- channel(1);\ntasks problem\nspawn Hold(stream);\nspawn Fail();\nendTasks\nswitch problem do\nnone: write \"ok\";\nsome(report): write report.first;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "cleanup-second\ncleanup-first\nfailed\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C34",
  "regla": "R1",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Contar(desde Como Entero)\n  Escribir desde;\n  Escribir desde + 1;\nFinSubProceso\n\nAlgoritmo Equipo\n  Tareas\n    Lanzar Contar(10);\n    Lanzar Contar(20);\n  FinTareas\n  Escribir 0;\nFinAlgoritmo\n",
    "en": "Subroutine Suspendable Count(start As Integer)\n  Write start;\n  Write start + 1;\nEndSubroutine\n\nAlgorithm Team\n  Tasks\n    Spawn Count(10);\n    Spawn Count(20);\n  EndTasks\n  Write 0;\nEndAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "10\n11\n20\n21\n0\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C35",
  "regla": "R16",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Idle()\nDefinir quiet Como Entero <- 1;\nFinSubProceso\nSubProceso Suspendible Crash()\nDiferir\nEscribir \"cleanup\";\nFinDiferir\nDefinir value Como Entero <- 5 % 0;\nFinSubProceso\nAlgoritmo P\nTareas\nLanzar Idle();\nLanzar Crash();\nFinTareas\nFinAlgoritmo\n",
    "en": "subroutine suspendable Idle()\ndefine quiet as integer <- 1;\nendSubroutine\nsubroutine suspendable Crash()\ndefer\nwrite \"cleanup\";\nendDefer\ndefine value as integer <- 5 % 0;\nendSubroutine\nalgorithm P\ntasks\nspawn Idle();\nspawn Crash();\nendTasks\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "",
    "terminacion": "failed"
  }
}
```

```caso
{
  "id": "C36",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 5000 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Exito(total);\nFinSubProceso\nSubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Spin();\nLanzar Fail();\nFinTareas\nDefinir buffer Como Cadena <- \"\";\nPara k <- 1 Hasta 20000 Hacer\nbuffer <- buffer + \"a\";\nFinPara\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas, \" \", Longitud(buffer);\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Spin() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 5000 do\ntotal <- total + 1;\nendFor\nreturn success(total);\nendSubroutine\nsubroutine suspendable Fail() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Spin();\nspawn Fail();\nendTasks\ndefine buffer as string <- \"\";\nfor k <- 1 to 20000 do\nbuffer <- buffer + \"a\";\nendFor\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled, \" \", length(buffer);\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "failed1 20000\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C37",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Spin() Como Entero\nDiferir\nEscribir \"cleanup\";\nFinDiferir\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 5000 Hacer\ntotal <- total + 1;\nFinPara\nRetornar total;\nFinSubProceso\nSubProceso Suspendible Fail() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Spin();\nLanzar Fail();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Spin() as integer\ndefer\nwrite \"cleanup\";\nendDefer\ndefine total as integer <- 0;\nfor i <- 1 to 5000 do\ntotal <- total + 1;\nendFor\nreturn total;\nendSubroutine\nsubroutine suspendable Fail() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Spin();\nspawn Fail();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "cleanup\nfailed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C38",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Inner() Como Entero\nDiferir\nEscribir \"inner\";\nFinDiferir\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar total;\nFinSubProceso\nSubProceso Suspendible Outer() Como Resultado<Entero, Cadena>\nDiferir\nEscribir \"outer\";\nFinDiferir\nDefinir value Como Entero <- Aguardar Inner();\nPara k <- 1 Hasta 5000 Hacer\nvalue <- value + 1;\nFinPara\nRetornar Exito(value);\nFinSubProceso\nSubProceso Suspendible Slow() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Outer();\nLanzar Slow();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Inner() as integer\ndefer\nwrite \"inner\";\nendDefer\ndefine total as integer <- 0;\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nreturn total;\nendSubroutine\nsubroutine suspendable Outer() as result<integer, string>\ndefer\nwrite \"outer\";\nendDefer\ndefine value as integer <- await Inner();\nfor k <- 1 to 5000 do\nvalue <- value + 1;\nendFor\nreturn success(value);\nendSubroutine\nsubroutine suspendable Slow() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Outer();\nspawn Slow();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "inner\nouter\nfailed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C39",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nSi total = 0 Entonces\nDiferir\nEscribir \"cleanup\";\nFinDiferir\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nFinSi\nPara k <- 1 Hasta 5000 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Exito(total);\nFinSubProceso\nSubProceso Suspendible Slow() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Spin();\nLanzar Slow();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Spin() as result<integer, string>\ndefine total as integer <- 0;\nif total = 0 then\ndefer\nwrite \"cleanup\";\nendDefer\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nendIf\nfor k <- 1 to 5000 do\ntotal <- total + 1;\nendFor\nreturn success(total);\nendSubroutine\nsubroutine suspendable Slow() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Spin();\nspawn Slow();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "cleanup\nfailed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C40",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Inner() Como Entero\nRetornar 1;\nFinSubProceso\nSubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nSi total = 0 Entonces\nDiferir\nEscribir \"cleanup\";\nFinDiferir\ntotal <- Aguardar Inner();\nFinSi\nPara k <- 1 Hasta 5000 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Exito(total);\nFinSubProceso\nSubProceso Suspendible Slow() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Spin();\nLanzar Slow();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Inner() as integer\nreturn 1;\nendSubroutine\nsubroutine suspendable Spin() as result<integer, string>\ndefine total as integer <- 0;\nif total = 0 then\ndefer\nwrite \"cleanup\";\nendDefer\ntotal <- await Inner();\nendIf\nfor k <- 1 to 5000 do\ntotal <- total + 1;\nendFor\nreturn success(total);\nendSubroutine\nsubroutine suspendable Slow() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Spin();\nspawn Slow();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "cleanup\nfailed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C41",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nSi total = 0 Entonces\nDiferir\nEscribir \"first\";\nFinDiferir\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nFinSi\nDiferir\nEscribir \"second-start\";\nDefinir spin Como Entero <- 0;\nPara j <- 1 Hasta 5000 Hacer\nspin <- spin + 1;\nFinPara\nEscribir \"second-end\";\nFinDiferir\nRetornar Exito(total);\nFinSubProceso\nSubProceso Suspendible Slow() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Spin();\nLanzar Slow();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Spin() as result<integer, string>\ndefine total as integer <- 0;\nif total = 0 then\ndefer\nwrite \"first\";\nendDefer\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nendIf\ndefer\nwrite \"second-start\";\ndefine spin as integer <- 0;\nfor j <- 1 to 5000 do\nspin <- spin + 1;\nendFor\nwrite \"second-end\";\nendDefer\nreturn success(total);\nendSubroutine\nsubroutine suspendable Slow() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Spin();\nspawn Slow();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "first\nsecond-start\nsecond-end\nfailed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C42",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDiferir\nEscribir \"outer\";\nFinDiferir\nDefinir total Como Entero <- 0;\nSi total = 0 Entonces\nDiferir\nEscribir \"inner-start\";\nDefinir spin Como Entero <- 0;\nPara j <- 1 Hasta 5000 Hacer\nspin <- spin + 1;\nFinPara\nEscribir \"inner-end\";\nFinDiferir\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nFinSi\nEscribir \"after\";\nRetornar Exito(total);\nFinSubProceso\nSubProceso Suspendible Slow() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Spin();\nLanzar Slow();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Spin() as result<integer, string>\ndefer\nwrite \"outer\";\nendDefer\ndefine total as integer <- 0;\nif total = 0 then\ndefer\nwrite \"inner-start\";\ndefine spin as integer <- 0;\nfor j <- 1 to 5000 do\nspin <- spin + 1;\nendFor\nwrite \"inner-end\";\nendDefer\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nendIf\nwrite \"after\";\nreturn success(total);\nendSubroutine\nsubroutine suspendable Slow() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Spin();\nspawn Slow();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "inner-start\ninner-end\nouter\nfailed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C43",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara k <- 1 Hasta 1 Hacer\nDiferir\nEscribir \"cleanup\";\nFinDiferir\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nFinPara\nPara k <- 1 Hasta 5000 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Exito(total);\nFinSubProceso\nSubProceso Suspendible Slow() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Spin();\nLanzar Slow();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Spin() as result<integer, string>\ndefine total as integer <- 0;\nfor k <- 1 to 1 do\ndefer\nwrite \"cleanup\";\nendDefer\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nendFor\nfor k <- 1 to 5000 do\ntotal <- total + 1;\nendFor\nreturn success(total);\nendSubroutine\nsubroutine suspendable Slow() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Spin();\nspawn Slow();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "cleanup\nfailed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C44",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Suspendible Spin() Como Resultado<Entero, Cadena>\nDiferir\nEscribir \"start\";\nDefinir spin Como Entero <- 0;\nPara j <- 1 Hasta 5000 Hacer\nspin <- spin + 1;\nFinPara\nEscribir \"end\";\nFinDiferir\nRetornar Exito(0);\nFinSubProceso\nSubProceso Suspendible Slow() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 1500 Hacer\ntotal <- total + 1;\nFinPara\nRetornar Error(\"failed\");\nFinSubProceso\nSubProceso Suspendible Group() Como Resultado<Entero, Cadena>\nTareas failureReport\nLanzar Spin();\nLanzar Slow();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nRetornar Exito(0);\nFinSubProceso\nSubProceso Suspendible Busy() Como Resultado<Entero, Cadena>\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 40000 Hacer\ntotal <- total + 1;\nFinPara\nEscribir \"busy\";\nRetornar Exito(0);\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Group();\nLanzar Busy();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine suspendable Spin() as result<integer, string>\ndefer\nwrite \"start\";\ndefine spin as integer <- 0;\nfor j <- 1 to 5000 do\nspin <- spin + 1;\nendFor\nwrite \"end\";\nendDefer\nreturn success(0);\nendSubroutine\nsubroutine suspendable Slow() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 1500 do\ntotal <- total + 1;\nendFor\nreturn failure(\"failed\");\nendSubroutine\nsubroutine suspendable Group() as result<integer, string>\ntasks failureReport\nspawn Spin();\nspawn Slow();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nreturn success(0);\nendSubroutine\nsubroutine suspendable Busy() as result<integer, string>\ndefine total as integer <- 0;\nfor i <- 1 to 40000 do\ntotal <- total + 1;\nendFor\nwrite \"busy\";\nreturn success(0);\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Group();\nspawn Busy();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "start\nend\nfailed1\nbusy\n0\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C45",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Burn()\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 3000 Hacer\ntotal <- total + 1;\nFinPara\nFinSubProceso\nSubProceso Suspendible Pause() Como Entero\nRetornar 1;\nFinSubProceso\nSubProceso Suspendible Prints() Como Resultado<Entero, Cadena>\nDefinir items Como Vector<Entero> <- Vector();\nitems.Agregar(1);\nDiferir\nEscribir \"cleanup\";\nFinDiferir\nBurn();\nEscribir items;\nRetornar Exito(0);\nFinSubProceso\nSubProceso Suspendible Fails() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Prints();\nLanzar Fails();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine Burn()\ndefine total as integer <- 0;\nfor i <- 1 to 3000 do\ntotal <- total + 1;\nendFor\nendSubroutine\nsubroutine suspendable Pause() as integer\nreturn 1;\nendSubroutine\nsubroutine suspendable Prints() as result<integer, string>\ndefine items as vector<integer> <- vector();\nitems.append(1);\ndefer\nwrite \"cleanup\";\nendDefer\nBurn();\nwrite items;\nreturn success(0);\nendSubroutine\nsubroutine suspendable Fails() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Prints();\nspawn Fails();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "cleanup\nfailed1\n",
    "terminacion": "completed"
  }
}
```

```caso
{
  "id": "C46",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "SubProceso Burn()\nDefinir total Como Entero <- 0;\nPara i <- 1 Hasta 3000 Hacer\ntotal <- total + 1;\nFinPara\nFinSubProceso\nSubProceso Suspendible Pause() Como Entero\nRetornar 1;\nFinSubProceso\nSubProceso Suspendible Prints() Como Resultado<Entero, Cadena>\nDefinir items Como Vector<Entero> <- Vector();\nitems.Agregar(1);\nDefinir total Como Entero <- 0;\nSi total = 0 Entonces\nDiferir\nEscribir \"cleanup\";\nFinDiferir\ntotal <- Aguardar Pause();\nFinSi\nBurn();\nEscribir items;\nRetornar Exito(0);\nFinSubProceso\nSubProceso Suspendible Fails() Como Resultado<Entero, Cadena>\nRetornar Error(\"failed\");\nFinSubProceso\nAlgoritmo P\nTareas failureReport\nLanzar Prints();\nLanzar Fails();\nFinTareas\nSegun failureReport Hacer\nNada: Escribir 0;\nAlgo(problem): Escribir problem.Primero, problem.Canceladas;\nFinSegun\nFinAlgoritmo\n",
    "en": "subroutine Burn()\ndefine total as integer <- 0;\nfor i <- 1 to 3000 do\ntotal <- total + 1;\nendFor\nendSubroutine\nsubroutine suspendable Pause() as integer\nreturn 1;\nendSubroutine\nsubroutine suspendable Prints() as result<integer, string>\ndefine items as vector<integer> <- vector();\nitems.append(1);\ndefine total as integer <- 0;\nif total = 0 then\ndefer\nwrite \"cleanup\";\nendDefer\ntotal <- await Pause();\nendIf\nBurn();\nwrite items;\nreturn success(0);\nendSubroutine\nsubroutine suspendable Fails() as result<integer, string>\nreturn failure(\"failed\");\nendSubroutine\nalgorithm P\ntasks failureReport\nspawn Prints();\nspawn Fails();\nendTasks\nswitch failureReport do\nnone: write 0;\nsome(problem): write problem.first, problem.cancelled;\nendSwitch\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "salida": "cleanup\nfailed1\n",
    "terminacion": "completed"
  }
}
```
