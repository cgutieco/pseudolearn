# pseudolearn_codegen

Backend nativo: traduce una RI verificada a un objeto de máquina con Cranelift para el destino elegido (`TargetConfig`),
incluidos los símbolos de entrada, los metadatos incrustados, las tablas de fallos y clases, la pila
sombra de raíces, el desenrollado de tareas y el arranque en Windows. El objeto invoca las funciones `rt_aot_*` de
`pseudolearn_aot_rt`.

**No hace:** enlazar el ejecutable, ejecutarlo ni definir la semántica de las operaciones: lo que cada llamada a runtime
hace está en `aot_rt` y en `runtime`.

## Dónde encaja

```mermaid
flowchart BT
    IR["ir<br/>crates/pseudolearn_ir"]
    DIA["diagnostics<br/>crates/pseudolearn_diagnostics"]
    AOT["aot_rt<br/>crates/pseudolearn_aot_rt"]
    COD["<b>pseudolearn_codegen</b><br/>crates/pseudolearn_codegen"]
    API["api (feature native)<br/>crates/pseudolearn_api"]
    IR & DIA & AOT --> COD
    COD --> API
```

## Arquitectura

Importa `ir`, `diagnostics` y `aot_rt`; las externas son `cranelift-codegen`, `cranelift-frontend`,
`cranelift-module`, `cranelift-object`, `target-lexicon` y `object`. Los archivos se agrupan por papel.

| Grupo             | Archivos                                                                                                            | Responsabilidad                                                                                                         |
|-------------------|---------------------------------------------------------------------------------------------------------------------|-------------------------------------------------------------------------------------------------------------------------|
| Puntos de entrada | `lib`, `object_emitter`, `target`, `entry_point`, `error`                                                           | `compile_module_to_object`, `compile_module_to_executable_object`, `compile_module_to_benchmark_object`, `TargetConfig` |
| Bajada a código   | `function_compiler`, `lowering`, `lower_*`, `instruction_dispatch`                                                  | Una pieza por familia de instrucciones de la RI                                                                         |
| Análisis previo   | `liveness`, `dominators`, `dominated_facts`, `block_*`, `defined_producers`                                         | Vida de valores, dominancia y orden de bloques                                                                          |
| Memoria y raíces  | `shadow_stack`, `borrowed_roots`, `lexical_roots`, `memory_regions`, `inline_memory`, `object_*`, `array_fast_path` | Asignación en línea, raíces y accesos                                                                                   |
| Celdas            | `cell_frames`, `transport_cells`, `snapshot_cells`, `lower_cells`                                                   | Marco de celdas por llamada, celdas de transporte reutilizadas y celdas de instantánea liberadas tras leerse            |
| Tareas            | `task_dispatch`, `task_unwinding`, `lower_yield`, `lower_cleanup_check`                                             | Suspensión, cesión por cuanto, desenrollado de tareas y comprobación de cancelación diferida al cerrar limpiezas        |
| ABI y destino     | `abi_signatures`, `context_layout`, `type_mapping`, `windows_startup`                                               | Símbolos, firmas, disposición del contexto y arranque por plataforma                                                    |

## Flujo principal

Flujo de datos, no dependencias.

```mermaid
flowchart LR
    MOD["ir::Module"] --> VER["verify_module"] --> EMIT["emit_module (Cranelift)"]
    TGT["TargetConfig"] --> EMIT
    EMIT --> OBJ["CompiledObject"]
    OBJ -.->|" se enlaza con "| RT["aot_rt (biblioteca estática)"]
```

## Reglas que conviene saber

- Solo importa `ir`, `diagnostics` y `aot_rt`; `architecture.yaml` lo prohíbe en el grafo `wasm32` de `api` y `wasm`
  (junto con `cranelift-*`).
- Rechaza una RI que no pase `verify_module` (`CodegenError::InvalidModule`) antes de emitir.
- `compile_module_to_benchmark_object` emite el objeto sin punto de entrada que `api` usa para las mediciones nativas.
- Sin `unsafe` (`unsafe_allowed: false`); la salida es determinista.
- **Celdas de transporte**: el runtime libera las celdas solo al salir de la función (`cell_frames`). Una
  `cell.local` que solo usan `effect_call` (sus celdas de salida) y `cell.load_raw` se crea una vez al entrar a la
  función y se reutiliza (`transport_cells`). Sin eso, cada efecto dentro de un bucle añadía celdas que vivían
  hasta el retorno, y cada operación que construye raíces (texto, JSON, efectos) recorría una lista que crecía con
  cada iteración. No se aplica a funciones suspendibles ni a celdas que pasan por parámetros de bloque, `call`,
  `cell.store` o `cell.load`. Cuando además la celda almacena un tipo escalar, la escribe una sola `effect_call` (nunca
  `effect.await`) y solo la leen `cell.load_raw` posteriores del mismo bloque, `lower_effects` escribe `0` en su
  posición del búfer de pila, no emite `cell.local` y `lower_cells` baja `cell.load_raw` a `stack_load` de esa ranura
  (funciona también en funciones suspendibles porque `effect_call` no suspende). Las celdas de referencia siguen siendo
  ranuras de `engine.cells` para mantener su condición de raíces.
- **Entrada separada para operaciones puras** (`lower_effects`, `abi_signatures`): según la clasificación de
  `LIB.MODEL#D2` (`effect_operation_is_pure`), `effect_call` selecciona `rt_aot_library_call` para operaciones puras y
  `rt_aot_effect_call` solo para efectos de anfitrión; si ningún `effect_call` del módulo usa efectos de anfitrión,
  `rt_aot_effect_call` ni siquiera se declara como símbolo importado en el objeto.
- **Celdas de `Instantanea`** (`snapshot_cells`): la RI de una instantánea crea una `cell.local` por hoja
  referencial, las llena con `snapshot.copy` y las lee con `cell.load` justo después. Como esas celdas son raíces hasta
  el retorno, un bucle de instantáneas retenía todas sus copias: fallaba con `cellLimitExceeded` mucho antes que la VM
  y cada copia construía raíces sobre una lista de celdas que crecía. Si ese tramo es contiguo y cada celda solo la
  usan su `snapshot.copy` y una `cell.load`, tras la última lectura se llama a `CellRelease` con la primera celda
  menos uno: las celdas forman una pila por tarea, el asa de una celda es su posición más uno y en ese tramo no se
  crea ninguna otra. Funciona también en funciones suspendibles, porque la copia no cede. La copia queda viva
  en SSA y la protegen las raíces de los puntos seguros siguientes.
- **Puntos seguros**: toda operación cuya entrada del runtime puede recolectar figura en `SAFE_POINTS`
  (`liveness`) y su bajada envuelve la llamada con `push_roots`/`pop_roots`; `snapshot.copy` incluida. Una referencia
  que solo vive en un registro y falta en esa pila se libera durante la llamada y su bloque se reutiliza.
- **Aterrizaje de una cesión por cuanto** (`lower_yield`, `task_unwinding`): cuando un `task.cancel_point` precede
  inmediatamente a un `task.yield_check`, la llamada que registra el aterrizaje se emite en la rama fría, justo antes
  de `rt_aot_task_yield`, y no en cada vuelta del bucle. Es equivalente a registrarlo en cada paso: el aterrizaje solo
  se consulta mientras la tarea está suspendida, y cualquier otra suspensión del mismo marco o de uno más profundo
  pasa antes por su propio `task.cancel_point`, que lo sustituye (la bajada a la RI registra un punto en todos los
  puentes de las funciones que tienen alguno).
- **Comprobación de cancelación diferida** (`lower_cleanup_check`): `task.cleanup_check` se baja a una llamada a
  `rt_aot_task_cleanup_check` seguida de un `brif` sobre `result_word` hacia el aterrizaje o la instrucción siguiente.
  Es una rama ordinaria, no un desenrollado, así que no pasa por `emit_landing_check`.
- **Desenrollado de tareas**: con `unwind_depth = 0` el código nativo se propaga hasta el punto de entrada de la tarea
  sin llamar al runtime (`propagate_if_failed` y `emit_landing_check` solo llaman a `rt_aot_task_land` cuando la
  profundidad coincide, y la de cualquier marco es al menos uno). `aot_rt` depende de ello: un hilo de tarea despedido
  se desenrolla sin volver a tocar el motor.
- **Retorno sin valor en una función con resultado**: lo emiten los aterrizajes de limpieza, cuyo resultado nadie lee;
  devuelve el cero del tipo (`emit_return_zero`) para respetar la firma de la función.

## Comandos útiles

| Para qué                       | Comando                                                                                    |
|--------------------------------|--------------------------------------------------------------------------------------------|
| Tests del crate                | `cargo test -p pseudolearn_codegen`                                                        |
| Conformidad del backend nativo | `cargo run -p see_cli --bin see -- conform --subject aot` (en `packages/pseudolearn_spec`) |
| Verificación completa          | `cargo xtask verify`                                                                       |

Se ejecutan desde `packages/pseudolearn_engine`, salvo la conformidad.
