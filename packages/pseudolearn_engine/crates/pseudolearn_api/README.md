# pseudolearn_api

API pública única del motor. Une análisis, ejecución, observación, edición, traducción y compilación nativa detrás de
operaciones totales sobre recursos del núcleo: `ApiSession::call(operación, argumentos)` recibe y devuelve JSON, y las
funciones de Rust (`execute_analyze`, `execute_program`, `compile_source_to_ir`, `equivalent_code`…) dan acceso
directo. Negocia versión, edición (2027) y capacidades, y define el formato de intercambio y de eventos (JSON y
binario).

**No hace:** definir el comportamiento del lenguaje (eso es del corpus), dibujar interfaz ni conocer a sus consumidores:
la CLI, la app, el módulo Wasm y los verificadores solo ven esta superficie.

## Dónde encaja

```mermaid
flowchart BT
    DEPS["source, project, abi, diagnostics, lexicon, syntax, semantic,<br/>lowering, ir, bytecode, runtime, vm, timeline, service, transpiler"]
    NAT["codegen + aot_rt<br/>(solo con la feature native)"]
    API["<b>pseudolearn_api</b><br/>crates/pseudolearn_api"]

    subgraph USERS["Lo usan"]
        WASM["wasm"]
        CONF["conformance"]
        BW["bench_worker"]
        TRC["vm_tracer"]
        NP["native_probe"]
        CLI["CLI<br/>apps/pseudolearn_cli"]
        APP["Puente de la app<br/>apps/pseudolearn_app/native"]
        REF["reference_engine<br/>packages/pseudolearn_reference"]
    end

    DEPS --> API
    NAT -.-> API
    API --> WASM & CONF & BW & TRC & NP & CLI & APP & REF
```

## Arquitectura

Importa `source`, `project`, `abi`, `diagnostics`, `lexicon`, `syntax`, `semantic`, `lowering`, `ir`, `bytecode`,
`runtime`, `vm`, `timeline`, `service` y `transpiler`; con `native`, también `codegen` y `aot_rt`. Las externas son
`serde`, `serde_json` y `sha2`.

| Grupo                         | Archivos                                                                           | Responsabilidad                                                           |
|-------------------------------|------------------------------------------------------------------------------------|---------------------------------------------------------------------------|
| Sesión y negociación          | `resources`, `negotiation`, `versioning`, `errors`                                 | `ApiSession`, versión, edición y capacidades; `ApiError`                  |
| Análisis                      | `analyze`, `program_view*`, `inspection_*`                                         | Diagnósticos, tokens y vistas del programa                                |
| Ejecución y depuración        | `execution*`, `stepping`, `history_operations`, `state_*`, `debug_*`, `recording*` | Ejecución con límites, entrada, efectos, paso a paso y consulta de estado |
| Proyecto                      | `project_*`, `manifest_*`, `lock_*`                                                | `analyze_project`, `execute_project`, manifiesto y bloqueo                |
| Edición y traducción          | `service*`, `lsp_operations`, `equivalent_code`, `locale_operations`               | Autocompletado, ayuda, LSP y código equivalente                           |
| Formato de intercambio        | `wire`, `model`, `event_*`, `tape_wire`                                            | Serialización y códec de eventos (JSON y binario)                         |
| Nativo (feature `native`)     | `native_*`                                                                         | `build_native_object`, ejecución nativa de programas y proyectos          |
| Pruebas (feature `test-host`) | `fake_host`                                                                        | `FakeHostProvider`                                                        |

## Flujo principal

Flujo de datos, no dependencias.

```mermaid
flowchart LR
    TXT["texto fuente"] --> SYN["syntax"] --> SEM["semantic"] --> LOW["lowering"] --> IR["ir"]
    IR --> BYT["bytecode"] --> VM["vm"] --> RES["resultado + eventos"]
    VM --> TL["timeline"] --> ST["estado por instante"]
    IR -.->|" feature native "| COD["codegen"] --> OBJ["objeto nativo"]
    SEM --> TRA["transpiler"] --> EQ["código equivalente"]
    SEM --> SVC["service"] --> ED["edición, LSP"]
```

## Reglas que conviene saber

- Es la única puerta pública del motor para análisis, ejecución y traducción; la CLI y el puente de la app consumen
  además `host` para atender efectos reales.
- Features: `default` vacío; `native` suma `codegen` y `aot_rt`; `test-host` activa el anfitrión en memoria de
  `runtime`. `architecture.yaml` prohíbe ambos y las dependencias de red nativa en el grafo `wasm32` de `api`.
- `negotiate` declara la edición 2027 y solo anuncia capacidades implementadas (`supported_capabilities`).
- `ApiSession::call` responde `{"value": …}` o un fallo tipado (`ApiError`); un pánico interno se captura y se
  informa como `internalFault`.
- La terminación `failed`, el evento `failure` y el diagnóstico de una ejecución usan el mismo `trap.code`, que la VM
  ya normalizó al catálogo en `VmTrap::new`; la API solo lo resuelve a `DiagnosticCode` para presentar el mensaje.
- `objetos` de la vista de estado es el cierre de lo publicado, no la lista de bloques del montón (`state_objects`).
  Parte de las variables y receptores de los marcos de la tarea en ejecución, más el dueño de cada celda de arreglo o
  campo a la que apunta un parámetro por referencia, y sigue solo las referencias que la vista
  muestra como `{ref}`: campos, celdas, elementos y entradas de colección. Las claves van en orden creciente de
  identidad. Así la vista no depende del límite de celdas ni de cuándo recolecta el montón, que puede reutilizar
  direcciones de basura ya barrida. No se reutiliza el marcado del recolector por dos motivos: publicaría elementos
  retenidos en canales, tareas y continuaciones, y sus raíces dependen de la vivacidad que calcula el compilador.
- Un parámetro por referencia publica su destino: `{marco, variable}`, `{ref, indice}` (posición por filas) o
  `{ref, campo}`. `query_frame`, `query_variables` y las páginas de variables añaden junto a `alias` el valor actual y su
  `tipo`, para que un depurador lo muestre sin otra consulta; el estado completo lleva solo el destino.
- Las consultas por identidad (`query_object`, `query_array_slice` y `query_page` sobre `array_cells` u
  `object_fields`) solo resuelven identidades de ese conjunto en el evento y la tarea pedidos; cualquier otra es un
  error de uso. Cada consulta busca la identidad a lo ancho desde las raíces y se detiene al encontrarla: no construye
  las vistas de los marcos (`state_roots` lee solo los registros de referencia), y el objeto buscado nunca se recorre
  por dentro, así que paginar una colección visible no depende de su tamaño. El peor caso es O(marcos + referencias
  publicadas). Una colección solo se recorre si su clave o su valor puede ser un objeto, y un arreglo, si su elemento es
  una referencia.
- **Despacho directo, avance por lotes e historial opcional** (`resources`, `execution_response`, `event_payload_wire`, `execution_setup`, `execution_bulk`, `execution_host_batch`, `console_execution`):
  - `ApiSession::call`, `advance_response` y `event_payload_wire` construyen `serde_json::Value` y mapas ordenados directamente sin rondas intermedias de serialización y análisis.
  - `execution_setup` analiza el historial requerido (`HistoryNeeds`): cuando no hace falta consultar estados pasados (solo salida, traza en vivo o ejecución directa), desactiva la línea temporal y los puntos de control; además usa el gemelo `Fast` de la VM cuando no se piden eventos ni límites de sondeo.
  - `drive_bulk` avanza mediante `Machine::run_to_boundary` entre fronteras observables (salida, entrada, efectos pendientes, fin o límite de eventos) y `ReservationSync` sincroniza reservas solo cuando cambia la generación de efectos pendientes de la VM (`effect_set_generation`).
  - `ConsoleExecution` expone pasos tipados (`ConsoleStep` y `ConsoleTermination`) para consumidores de consola que no necesitan JSON por paso.
- Sin `unsafe`; la salida es determinista.

## Comandos útiles

| Para qué                               | Comando                                                                          |
|----------------------------------------|----------------------------------------------------------------------------------|
| Tests del crate                        | `cargo test -p pseudolearn_api`                                                  |
| Conformidad de análisis (desde `spec`) | `cargo run -p see_cli --bin see -- conform --subject engine --operation analyze` |
| Verificación completa                  | `cargo xtask verify`                                                             |

Se ejecutan desde `packages/pseudolearn_engine`, salvo la conformidad (`packages/pseudolearn_spec`).
