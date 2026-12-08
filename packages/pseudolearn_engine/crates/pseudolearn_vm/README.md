# pseudolearn_vm

Máquina virtual cooperativa que ejecuta el bytecode verificado: carga el programa (`load`), crea una `Machine`,
ejecuta con combustible y límites, emite eventos de traza, avanza paso a paso (`step_into`, `step_over`, `step_out`,
`step_to_line`), se suspende ante entrada o efectos pendientes y puede guardar y restaurar su estado (`MachineImage`,
`MachineDelta`). Gestiona tareas y canales sobre el montón de `runtime` y la biblioteca de `library`.

**No hace:** compilar el bytecode (`bytecode`), reconstruir el estado de un instante pasado (`timeline`) ni atender
efectos reales: los efectos pendientes se devuelven a quien la llama (`RunExit::AwaitingEffect`).

## Dónde encaja

```mermaid
flowchart BT
    SPEC["Corpus exportado<br/>packages/pseudolearn_spec"]
    DSP["vm_dispatch<br/>(build-dependency)"]
    BYT["bytecode<br/>crates/pseudolearn_bytecode"]
    RT["runtime<br/>crates/pseudolearn_runtime"]
    LIB["library<br/>crates/pseudolearn_library"]
    DIA["diagnostics<br/>crates/pseudolearn_diagnostics"]
    VM["<b>pseudolearn_vm</b><br/>crates/pseudolearn_vm"]

    subgraph USERS["Lo usan"]
        TL["timeline"]
        TRC["vm_tracer"]
        BW["bench_worker"]
        API["api"]
    end

    SPEC --> DSP -->|" generated_dispatch.rs "| VM
    BYT & RT & LIB & DIA --> VM
    VM --> TL & TRC & BW & API
```

## Arquitectura

Importa `bytecode`, `runtime`, `library` y `diagnostics`; en compilación, `vm_dispatch`. No tiene dependencias
externas. `build.rs` combina el corpus con `data/dispatch_forms.json` y emite `generated_dispatch.rs`, incluido desde
`dispatch.rs`.

| Módulo                 | Responsabilidad                                                                                 |
|------------------------|-------------------------------------------------------------------------------------------------|
| `load`                 | `load` y `LoadedProgram`: instrucciones, memoria, metadatos y puntos de interrupción            |
| `machine`              | `Machine`, registros, celdas, llamadas, tareas, canales, efectos e imagen/diferencial de estado |
| `dispatch`, `evaluate` | Despacho generado y evaluadores de enteros, reales, caracteres, lógica y matemática             |
| `step`                 | Depuración paso a paso                                                                          |
| `events`               | `TraceEvent`, `TraceClass` y el búfer de cambios                                                |
| `options`, `model`     | `RunOptions` (semilla, profundidad, límites, cancelación), `RunExit`, `RunResult`               |
| `trap`, `vocabulary`   | `VmTrap` y vocabulario de salida                                                                |

## Flujo principal

Flujo de datos, no dependencias.

```mermaid
flowchart LR
    BC["VerifiedBytecode"] --> LD["load"] --> LP["LoadedProgram"]
    LP --> RUN["run_with_options"]
    OPT["Fuel + RunOptions"] --> RUN
    RUN --> RES["RunResult"]
    RES --> EX["RunExit"]
    RES --> EV["eventos de traza"]
```

`run` y `run_loaded` son atajos sobre el mismo camino; `create_machine` y `resume_machine` permiten conservar la
máquina entre pausas.

## Reglas que conviene saber

- Solo importa lo que permite `architecture.yaml`: `bytecode`, `runtime`, `library`, `diagnostics` y `vm_dispatch`.
- La salida de una ejecución es determinista para un programa, una configuración, una semilla y unas entradas
  (`deterministic_output_crates`).
- El resultado es siempre un `RunExit` (`Completed`, `AwaitingInput`, `AwaitingEffect`, `Cancelled`, `LimitReached`,
  `Service`, `Trap`); los fallos de ejecución son `VmTrap`, no excepciones.
- `VmTrap::new` es el único punto que fija el código de un fallo: un nombre que no está en el catálogo de
  diagnósticos (por ejemplo `invalidBytecode`, que señala una invariante del bytecode) se convierte ahí en
  `internalFault`. La terminación, el evento `failure` y el diagnóstico leen ese mismo `code`, así que ningún nombre
  interno llega al cable. Los fallos físicos de memoria, ventanas de registros, celdas y salida, y la precisión agotada
  de las funciones matemáticas, usan `executionResourcesExhausted`.
- `RunOptions::twin_mode` elige entre `Fast`, `Probed` y `Differential`.
- **Puntos de cancelación guardados por el cuanto**: un `task.cancel_point` seguido de `task.yield_check` se decodifica
  como `GuardedCancelPoint`, que solo captura el punto cuando `TaskQuantum::would_yield` anuncia que la cesión va a
  ocurrir. Es equivalente a registrarlo en cada vuelta, porque el punto solo se consulta mientras la tarea está
  suspendida, y evita copiar la continuación en las vueltas sin cesión. Tras reanudar, la masa vale cero y el mismo
  puente no vuelve a ceder.
- **Retorno durante una limpieza**: `finish_call` borra el punto de cancelación de la profundidad que retorna antes de
  encadenar la limpieza del marco llamador. Un punto en esa profundidad se registró después de aplicar su aterrizaje
  (por ejemplo, al ceder dentro del propio cuerpo de `Diferir`) y aplicarlo repetiría la limpieza.
- **`task.cleanup_check`**: si la tarea está en limpieza y la cancelación se aplicó en este mismo marco
  (`cleanup_depths`), borra el punto del marco y salta a su destino; si no, continúa. Así una cancelación recibida
  dentro de un cuerpo de `Diferir` termina ese cuerpo y luego ejecuta las limpiezas exteriores.
- **Ordenación natural marcada y búfer fijo de colección** (`machine/calls.rs`, `machine/collections.rs`): al invocar una función con `natural_sort`, la VM ejecuta `vector_sort_natural_with_roots` con raíces perezosas y avanza a la continuación del llamador sin empujar marco ni emitir eventos adicionales; las operaciones de colección leen sus argumentos en un búfer de pila de hasta 8 palabras antes de recurrir a asignación dinámica.
- **Raíces perezosas, frontera observable, profundidad visible O(1) y rutas rápidas** (`load/`, `machine/`):
  - `RootTable` indexa rangos precalculados de vivacidad y `RootSource` (`machine/lazy_roots.rs`) solo materializa raíces cuando el montón anuncia recolección o `inspect_memory` está activo.
  - `Machine::run_to_boundary` y `BoundaryState` (`machine/boundary.rs`) permiten avanzar varios pasos sin volver a la API hasta salida, entrada, efectos pendientes o el límite de eventos pedido.
  - `LoadedFunction::is_collection_helper` y `Machine::visible_depth` (`machine/collection_frames.rs`) mantienen la profundidad visible en O(1) durante llamadas y retornos, recalculándola al restaurar imágenes o cambiar de tarea.
  - Si un módulo no usa primitivas de concurrencia distintas de `task.yield_check`, ni `call.suspendible` ni `effect.await`, el cargador desactiva el runtime de tareas y sustituye `task.yield_check` por `CompactOp::ElidedYield`; cuando el runtime de tareas está activo, `VmTasks::current_running` mantiene en O(1) el estado de la tarea actual para `task_preflight` y `yield_task` comprueba `quantum.expired` antes de consultar `agenda.may_yield`.
  - `apply_moves` y `pass_arguments` leen cada `Move` por índice sin clonar `Arc<LoadedFunction>`, y `EffectSite::operation` pre-resuelve la referencia `&'static EffectOperation` al cargar el programa.
- Sin `unsafe`.

## Comandos útiles

| Para qué              | Comando                        |
|-----------------------|--------------------------------|
| Tests del crate       | `cargo test -p pseudolearn_vm` |
| Verificación completa | `cargo xtask verify`           |

Se ejecutan desde `packages/pseudolearn_engine`; la compilación necesita el corpus exportado.
