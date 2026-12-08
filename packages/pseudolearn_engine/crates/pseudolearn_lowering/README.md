# pseudolearn_lowering

Baja el modelo semántico (`HirModule`) a la representación intermedia: construye las clases y las funciones de la RI
instrucción por instrucción, con sus bloques, sus puntos de suspensión y su tabla de orígenes hacia la fuente. Cubre
sentencias, expresiones, registros, variantes, colecciones, cierres, tareas y canales, efectos y la limpieza al salir
de un ámbito.

**No hace:** analizar ni tipar el programa (eso es `semantic`), verificar la RI resultante (`ir`) ni ejecutarla.

## Dónde encaja

```mermaid
flowchart BT
    SRC["source<br/>crates/pseudolearn_source"]
    DIA["diagnostics<br/>crates/pseudolearn_diagnostics"]
    SEM["semantic<br/>crates/pseudolearn_semantic"]
    IR["ir<br/>crates/pseudolearn_ir"]
    LOW["<b>pseudolearn_lowering</b><br/>crates/pseudolearn_lowering"]
    API["api<br/>crates/pseudolearn_api"]
    SRC & DIA & SEM & IR --> LOW
    LOW --> API
```

## Arquitectura

Importa `source`, `semantic`, `ir` y `diagnostics`; no tiene dependencias externas. Los archivos se agrupan por
prefijo.

| Familia de archivos                                                 | Responsabilidad                                                                             |
|---------------------------------------------------------------------|---------------------------------------------------------------------------------------------|
| `lib`, `functions`, `classes`, `builder`, `environment`             | `lower_module`, `lower_project`, `lower_function`, `FunctionBuilder` y entorno de variables |
| `statements*`, `loop_exits`, `cleanup_*`                            | Una pieza por sentencia, la limpieza al salir y su comprobación de cancelación diferida     |
| `expressions*`, `places`, `expression_values`                       | Expresiones, operadores y lugares asignables                                                |
| `records*`, `variant_*`, `collections`, `collection_*`              | Registros, variantes y colecciones                                                          |
| `task_*`, `channel_operations`, `suspension_points`, `yield_*`      | Tareas, canales, puntos de suspensión y cesiones por cuanto                                 |
| `effect_*`, `closure_values`, `indirect_calls`                      | Efectos, cierres y llamadas indirectas                                                      |
| `spans`, `lexical_origins`                                          | Tabla de orígenes enlazada con la fuente                                                    |

## Flujo principal

Flujo de datos, no dependencias.

```mermaid
flowchart LR
    HIR["HirModule"] --> CL["lower_classes"]
    HIR --> FN["lower_function por función"]
    SRC["SourceText"] --> FN
    CL & FN --> MOD["ir::Module + OriginTable"]
```

## Reglas que conviene saber

- Solo importa `source`, `semantic`, `ir` y `diagnostics`; no conoce la VM ni el backend nativo.
- Falla con `LoweringError` (descripción en texto) si una función no tiene fuente asociada; no lanza excepciones.
- Sin `unsafe`; la salida es determinista.
- **Toda `cell.local`, `cell.field` y `task.yield_check` lleva posición**: crear una celda o ceder el turno a una tarea
  cuyo hilo aún no existe puede agotar los recursos de la ejecución, así que la RI bien formada les exige una posición
  como a cualquier instrucción que falla. La celda con la que se promueve un parámetro por valor
  cuya dirección se toma lleva la posición de la declaración del parámetro; las celdas internas sin construcción
  propia toman la posición generada del constructor (`generated_span`).
- **Cesión por cuanto con limpieza pendiente**: `yield_points` inserta `task.yield_check` en cada arista de retorno de
  bucle de una unidad suspendible. Si la unidad puede ejecutarse como tarea cancelable (suspendible y distinta del
  algoritmo principal, cuya tarea nunca se cancela), `yield_landings` clasifica cada arista (`YieldLanding`) para que
  el punto de cancelación del marco refleje siempre el sitio donde está suspendido. Las demás suspensiones ya
  registran un punto propio (`suspension_points`), así que solo los puentes de cuanto podían dejar vigente un punto
  anterior y repetir una limpieza ya ejecutada al cancelar. El bucle que `collection_output` emite para dar formato a
  una colección en `Escribir` también es una arista de la unidad y pasa por `yield_landings::jump_back`. Hay tres clases de puente:
  - **Limpieza**: con limpiezas `Diferir` pendientes o ámbitos `Tareas` abiertos, el puente registra el mismo
    aterrizaje que prepara `suspension_points`: un bloque que une los ámbitos abiertos, ejecuta las limpiezas en orden
    inverso y retorna.
  - **Vacío**: sin limpiezas ni ámbitos, el puente registra un bloque que solo retorna, pero únicamente si la función
    ya tiene algún otro punto de cancelación; así sustituye al punto de un ámbito ya cerrado. Una función sin puntos
    conserva el puente simple (`task.yield_check` y el salto), porque no tiene nada obsoleto que sustituir y porque un
    aterrizaje obligaría al backend nativo a declarar variables en toda la función.
  - **En el sitio**: dentro del cuerpo de un `Diferir` que se está ejecutando, el puente registra un bloque que repite
    su propio salto de retorno. La cancelación surte efecto al terminar el cuerpo en curso, antes de otra sentencia
    fuera de `Diferir` (LANG.TASK.SCOPE#R6): la tarea pasa a limpieza y sigue ejecutando ese cuerpo. Sus
    `task.yield_check` siguientes no ceden, porque una tarea en limpieza ya no se puede suspender
    (`TaskAgenda::may_yield`).
- **Comprobación al cerrar limpiezas**: si un cuerpo de `Diferir` emitido al cerrar un bloque o al salir de un bucle
  tuvo un puente en el sitio (`CleanupScopes::in_place_pending`), tras el cuerpo más externo se emite
  `task.cleanup_check` (`cleanup_checks`). Si la cancelación quedó diferida en ese marco, desvía a un aterrizaje con
  las limpiezas de los ámbitos exteriores, que retorna; si no, la ejecución continúa. `Retornar` y `Propagar` no la
  necesitan, porque tras sus limpiezas el marco retorna y la cancelación sigue por el marco llamador.
- **Sin registros dentro de los aterrizajes**: los cuerpos emitidos como aterrizaje de cancelación
  (`CleanupScopes::landings_in_progress`) no registran puntos ni emiten comprobaciones; la tarea ya está en limpieza.
  Los bucles de esos aterrizajes tampoco reciben puente, porque el aterrizaje no es alcanzable cuando se calcula la
  dominancia.
- La VM registra el punto de un puente solo cuando la cesión va a ocurrir (`vm`, cancelación guardada); el backend
  nativo lo aplaza a la rama fría en la que de verdad cede (`codegen`, `lower_yield`).
- **Ordenación sintetizada en SSA** (`collection_sort`, `collection_merge`): los contadores de anchura, inicio,
  izquierda, derecha y destino se transportan como parámetros de bloque en lugar de `cell.local`, y los valores cargados
  para la comparación se pasan directamente al bloque de escritura para evitar una tercera carga por elemento. Se
  conserva el `collection.commit` por pasada para mantener el mismo consumo observable de versiones.

## Comandos útiles

| Para qué              | Comando                              |
|-----------------------|--------------------------------------|
| Tests del crate       | `cargo test -p pseudolearn_lowering` |
| Verificación completa | `cargo xtask verify`                 |

Se ejecutan desde `packages/pseudolearn_engine`.
