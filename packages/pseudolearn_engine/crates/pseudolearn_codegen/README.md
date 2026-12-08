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
| Puntos de entrada | `lib`, `object_emitter`, `target`, `entry_point`, `capability_installers`, `error`                                  | `compile_module_to_object`, `compile_module_to_executable_object`, `compile_module_to_benchmark_object`, `TargetConfig` y activación de capacidades |
| Bajada a código   | `function_compiler`, `lowering`, `lower_*`, `instruction_dispatch`                                                  | Una pieza por familia de instrucciones de la RI                                                                         |
| Análisis previo   | `liveness`, `dominators`, `dominated_facts`, `block_*`, `defined_producers`                                         | Vida de valores, dominancia y orden de bloques                                                                          |
| Memoria y raíces  | `shadow_stack`, `borrowed_roots`, `lexical_roots`, `memory_regions`, `inline_memory`, `object_*`, `array_fast_path`, `collection_fast_path`, `collection_store_fast_path` | Asignación en línea, raíces y accesos rápidos a arreglos, objetos y colecciones |
| Celdas            | `cell_frames`, `transport_cells`, `result_cells`, `loop_cells`, `snapshot_cells`, `lower_cells`                     | Marco de celdas por llamada, celdas reutilizadas de transporte/resultado/bucle y celdas de instantánea liberadas tras leerse |
| Tareas            | `task_dispatch`, `task_unwinding`, `lower_yield`, `lower_cleanup_check`                                             | Suspensión, cesión por cuanto, desenrollado de tareas y comprobación de cancelación diferida al cerrar limpiezas        |
| ABI y destino     | `abi_signatures`, `abi_table`, `context_layout`, `type_mapping`, `windows_startup`                                  | Símbolos, firmas, disposición del contexto y arranque por plataforma                                                    |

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
- **Celdas de transporte, resultado y bucle**: el runtime libera las celdas al salir de la función (`cell_frames`),
  leyendo el inicio del marco en línea desde `context.cells_length` (siempre refrescado al salir de cada entrada del
  runtime y tras cambios o aterrizajes de tarea). Una `cell.local` que solo usan `effect_call` y `cell.load_raw` se
  publica una vez a la entrada con `rt_aot_cell_transport` y se reutiliza (`transport_cells`), también en funciones
  suspendibles y `@main` (porque cada tarea guarda y restaura sus celdas junto con su libro de retenciones); sigue
  excluida solo en funciones con aterrizajes de desenrollado (`variables.is_some()`, donde `rt_aot_task_land` trunca
  celdas). Cuando la celda es escalar, la escribe una sola `effect_call` y solo la leen `cell.load_raw` del mismo
  bloque, se devuelve directamente por el búfer de pila sin ocupar celda. Además, las celdas escalares de retorno
  compuesto (`result_cells`) y los locales escalares por referencia (`loop_cells`, que reinician `word` y `readable` en
  línea en su punto original) se publican una sola vez al entrar. Las celdas de referencia reutilizadas conservan el
  mismo conjunto de raíces mediante el libro de retenciones del runtime.
- **Rutas rápidas de colecciones, texto y ordenación natural** (`collection_fast_path`, `collection_store_fast_path`,
  `lower_text`, `literals`, `function_compiler`): `collection.length`, `collection.version`, `collection.check`,
  `collection.load` (vector y diccionario tras `lookup`), `collection.store` (vector verificando la bandera de
  ordenación), `text.length` y los literales de texto en caché por ranura se emiten en línea, derivando al camino lento
  del runtime con el mismo sitio ante cualquier condición fuera del caso común. Las funciones sintetizadas reconocidas
  por `natural_sort_target` conservan su envoltorio de llamada (mismo marco de profundidad y tabla de fallos del
  llamador) y despachan su cuerpo a `CollectionCommand::SortNatural`.
- **Limpiezas escalares y presupuesto en registro** (`target.rs`, `defined_producers.rs`, `inline_real_rounding.rs`,
  `statement_budget_register.rs`):
  - `build_isa` desactiva `enable_table_access_spectre_mitigation`.
  - `defined_producers` cubre las operaciones siempre definidas y propaga definición por punto fijo optimista sobre
    parámetros de bloque (sin asumir definidos los parámetros de función).
  - `real.trunc`, `real.floor` y `real.ceil` se emiten en línea con `trunc`/`floor`/`ceil`, comprobación exacta de rango
    `[-2^63, 2^63)` y `fcvt_to_sint`; `real.round` permanece en `rt_aot_math_unary` (redondea mitades lejos de cero,
    mientras que `nearest` redondea a par) y `real.min`/`real.max` permanecen en `rt_aot_math_binary` (omiten `NaN`,
    mientras que `fmin`/`fmax` lo propagan).
  - Cuando el presupuesto de sentencias está activo (`StatementCharging != Disabled`), el contador vive en una variable
    SSA y solo se vuelca a `context.instruction_remaining` antes de llamadas al runtime, llamadas de función, trampas y
    retornos (recargándose tras llamadas).
- **Instalación de capacidades en `main`** (`capability_installers.rs`, `entry_point.rs`): una tabla de datos asocia
  las operaciones `network_send` y `clock_local_now` (en `effect_call` o `effect.await`) con sus instaladores
  `rt_aot_enable_network` y `rt_aot_enable_local_zone`; `main` solo declara y llama los necesarios antes de
  `pseudolearn_aot_main`.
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
