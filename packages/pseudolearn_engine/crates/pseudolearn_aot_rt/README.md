# pseudolearn_aot_rt

Runtime que acompaña al código nativo generado por `codegen`: expone la frontera `extern "C"` con la que el
ejecutable pide memoria, texto, matemática, aleatoriedad, entrada y salida, tareas, canales y efectos, y es dueño del
estado de ejecución (`AotSession`, `AotEngine`, contexto, raíces, fallos). Se enlaza como biblioteca estática en el
ejecutable final, lee sus metadatos incrustados, interpreta los argumentos del proceso y traduce el resultado a un
código de salida.

**No hace:** generar código (eso es `codegen`), analizar el programa ni observar la ejecución paso a paso.

## Dónde encaja

```mermaid
flowchart BT
    SRC["source<br/>crates/pseudolearn_source"]
    ABI["abi<br/>crates/pseudolearn_abi"]
    DIA["diagnostics<br/>crates/pseudolearn_diagnostics"]
    RT["runtime<br/>crates/pseudolearn_runtime"]
    LIB["library<br/>crates/pseudolearn_library"]
    HOST["host<br/>crates/pseudolearn_host"]
    AOT["<b>pseudolearn_aot_rt</b><br/>crates/pseudolearn_aot_rt"]

    subgraph USERS["Lo usan"]
        COD["codegen"]
        API["api (feature native)"]
        NP["native_probe"]
    end

    SRC & ABI & DIA & RT & LIB & HOST --> AOT
    AOT --> COD & API & NP
```

## Arquitectura

Importa `source`, `abi`, `diagnostics`, `runtime`, `library` y `host`; las externas son `serde` y `serde_json`. Los
archivos se agrupan por dominio.

| Grupo           | Archivos                                                                                           | Responsabilidad                                                                                         |
|-----------------|----------------------------------------------------------------------------------------------------|---------------------------------------------------------------------------------------------------------|
| Entrada         | `entry`, `process`, `process_options`, `metadata`, `metadata_codec`                                | `pseudolearn_aot_main`, opciones (`--semilla`, `--effects-in`, `--effects-out`) y metadatos incrustados |
| Estado          | `session`, `engine`, `context`, `config`, `guard`                                                  | `AotSession`, `AotEngine`, `AotConfig` y la conversión de punteros                                      |
| Memoria y datos | `memory`, `access`, `cells`, `cell_frames`, `retention_ledger`, `collections`, `text`, `snapshot`, `inline_allocation` | Asignación, acceso a campos y elementos, celdas, libro de retenciones, texto (incluidas ranuras de literales y formato directo de enteros) y colecciones |
| Numérico        | `math`, `random`, `format`, `quoted_text`, `input`, `output`                                       | Matemática, aleatoriedad sembrada, formato y E/S                                                        |
| Tareas          | `task_*`                                                                                           | Planificador, canales, bloqueo, interbloqueo y aterrizaje                                               |
| Efectos         | `effect*`, `library_calls`, `physical_provider`, `physical_clock_reply`                            | `EffectChannel`, `AotHostProvider`, operaciones puras de biblioteca y el proveedor físico sobre `host`  |
| Fallos          | `fault`, `trap`                                                                                    | `FaultRecord`, `render_fault` y `rt_aot_fault`                                                          |

### Invariantes de `unsafe`

| Función        | Invariante                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | Garantía                                                                                                                                                                                                                                                                                         |
|----------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `open_entry`   | El puntero de contexto es nulo o apunta a un `AotRuntimeContext` vivo que solo usa su propio hilo: el de `AotSession` para la tarea principal o el que `run_task` crea para cada tarea. `engine_state` es nulo o apunta al único `AotEngine` de la sesión. Solo abre entradas el hilo cuya tarea posee el testigo (`Baton`); entregarlo es su último acceso al motor, y un hilo despedido o terminado no vuelve a abrir entradas (ver «Tareas en hilos»). `AotSession` solo toca el motor antes de llamar al punto de entrada o después de que regrese | Convierte ambos en referencias exclusivas solo si no son nulos; si alguno lo es, no se toca memoria y la entrada devuelve el estado de fallo. No comprueba el testigo: la exclusividad entre hilos depende del protocolo de `Baton`, cuyo `Mutex` ordena los accesos de un poseedor al siguiente |
| `borrow_slice` | Con `count > 0`, el puntero es nulo o apunta a `count` elementos inicializados que no se modifican durante la llamada                                                                                                                                                                                                                                                                                                                                                                                                                                  | Con `count == 0` devuelve el segmento vacío sin leer; con puntero nulo devuelve `None`; en otro caso construye el segmento de solo lectura                                                                                                                                                       |
| `borrow_slice_mut` | Con `count > 0`, el puntero es nulo o apunta a `count` elementos inicializados con acceso exclusivo y sin solapamiento durante la llamada                                                                                                                                                                                                                                                                                                                                                                                                              | Con `count == 0` devuelve el segmento mutable vacío sin leer ni escribir; con puntero nulo devuelve `None`; en otro caso construye el segmento mutable exclusivo                                                                                                                                 |
| `ignore_broken_pipe_before_threads_start` | Se llama como primera sentencia de `pseudolearn_aot_main`, antes de crear hilos de tareas o de red. `signal` es la de la biblioteca C del sistema con firma `int, void (*)(int)`; SIGPIPE vale 13 y SIG_IGN vale 1 en los destinos unix compatibles, y el manejador cabe en `usize` en los destinos de 64 bits | Solo cambia la disposición de SIGPIPE a ignorar, para todo el proceso y sin tocar memoria del programa; una escritura en una tubería o un socket sin lector devuelve EPIPE en vez de terminar el proceso. En destinos no unix la función está vacía |

### Tareas en hilos

Cada tarea corre en su propio hilo (`task_threads.rs`), con su propio `AotRuntimeContext` y su propia pila de raíces;
el `AotEngine` es único y compartido. La dirección del motor cruza de hilo como entero: `hand_to` la expone con
`expose_provenance` desde el `engine_state` del contexto que entrega, y el hilo nuevo la recupera con
`with_exposed_provenance_mut`. Esas dos funciones son seguras; el `unsafe` sigue en `guard.rs` y en `signal_disposition.rs`.

El testigo (`task_baton.rs`) serializa el acceso al motor:

- Solo ejecuta la tarea que lo posee. `Baton::hand_to` lo entrega bajo un `Mutex` y despierta a los hilos;
  `wait_for` devuelve `Turn::Run` al poseedor y `Turn::Exit` a una tarea despedida (`Baton::dismiss`).
- Entregar el testigo es el último acceso al motor de quien lo suelta. `switch_away` clona el testigo antes del
  traspaso, y `hand_to` crea el hilo de una tarea que aún no ha empezado antes de entregarle el testigo, así que un
  fallo de `spawn` (`executionResourcesExhausted`) se produce cuando el hilo que falla todavía es el poseedor. El hilo
  nuevo espera su turno en `wait_for`.
- Cada tarea lanzada tiene su hilo, así que un anfitrión con pocos hilos puede agotarlos antes de las 4 096 tareas
  vivas por omisión: el nativo falla entonces con `executionResourcesExhausted` donde la VM completa. Es la divergencia
  que admite ENG.LIMITS R15 para el agotamiento de recursos de la ejecución.
- Al terminar el código de una tarea, `run_task` comprueba `Baton::holds` antes de abrir otra entrada para cerrarla.
  Una tarea despedida (`schedule_cleanup` cancela así a una tarea suspendida sin punto de cancelación registrado) o
  terminada por un fallo (`terminate` entrega el testigo a la principal) ya no lo posee y su hilo sale sin tocar el
  motor. Ninguna tarea vuelve a recibir el testigo después de terminar.
- Un hilo despedido sale de `block_current` con `STATUS_UNWIND` y `unwind_depth = 0`; el código nativo se propaga
  entonces hasta el punto de entrada de la tarea sin llamar al runtime (lo garantiza `codegen`). Si `codegen` añadiera
  llamadas al runtime en esa propagación, el hilo despedido volvería a abrir el motor mientras otro lo usa. Al
  despedirlo se liberan sus marcos suspendidos, incluido el búfer al que apunta su `roots_pointer`, que ese
  desenrollado no toca.
- `rt_aot_task_return` borra el punto de cancelación del marco que retorna normalmente, como hace la VM al salir de
  una llamada. Sin eso, el punto de una unidad aguardada que cedió por cuanto sobrevivía a su retorno y la cancelación
  posterior del llamador aterrizaba en un marco que ya no existe, sin ejecutar sus limpiezas.
- Durante una limpieza, `rt_aot_task_return` borra primero el punto de la profundidad que retorna y después encadena
  el del marco llamador (`task_cleanup_check::next_point`). Un punto en esa profundidad se registró después de aplicar
  su aterrizaje, al ceder dentro del cuerpo de `Diferir` que la tarea estaba terminando, y encadenarlo repetiría la
  limpieza. La VM hace lo mismo en `finish_call`.
- `rt_aot_task_cleanup_check` responde en `result_word` si la cancelación quedó diferida en el marco actual: la tarea
  está en limpieza y su profundidad de limpieza es la del marco. En ese caso borra el punto del marco y el código nativo
  salta al aterrizaje de las limpiezas exteriores; si no, devuelve cero y continúa.

### Flujos estándar

- El `main` del ejecutable lo emite el generador en C y llama a `pseudolearn_aot_main`; no pasa por el arranque de Rust,
  que es el que ignora SIGPIPE. Por eso `pseudolearn_aot_main` la ignora como primera sentencia: sin ello, escribir en
  una tubería cuyo lector cerró (`./programa | head -1`) mata el proceso por una señal y no da ningún código de salida.
- Un fallo al escribir la salida del programa es agotamiento de un recurso del anfitrión: `executionResourcesExhausted`
  con código 3. La salida va a un búfer de 8 KiB, así que el fallo se atribuye a la escritura cuyo vaciado lo detecta;
  el vaciado final se atribuye al último `Escribir` (`last_output_site`). Si el programa ya había fallado, se conserva
  ese primer fallo, y un programa sin salida no puede fallar al vaciar.
- El búfer se vacía antes de cada lectura y de cada efecto externo (`output::publish_output`), porque ningún efecto
  puede ocurrir después de una salida perdida; el fallo también se atribuye al último `Escribir`. Como consecuencia, la
  pregunta que precede a un `Leer` ya está en pantalla cuando el programa espera. `console_write` y el código de salida
  no vacían: solo tocan la propia salida.
- Una ejecución terminada por agotamiento de recursos deja la cinta de efectos incompleta (`process::ends_reproducibly`):
  repetirla en otra máquina no reproduce el agotamiento.
- El diagnóstico se intenta escribir en la salida de error y, si también falla, se descarta.

## Reglas que conviene saber

- Es uno de los tres únicos crates con `unsafe` (`unsafe_allowed`); el `unsafe` vive en `guard.rs` y en
  `signal_disposition.rs`, y cada función tiene su fila en la tabla de arriba.
- Dos características, ambas desactivadas por omisión: `test-host` y `telemetry`, que reenvían a las de `runtime`.
- Cada combinación de características prueba el proveedor de anfitrión que compila: sin `test-host`, el físico
  (`physical_provider_tests.rs`, `effect_document_physical_host_tests.rs`); con `test-host`, el de memoria
  (`effect_document_memory_host_tests.rs`). Lo que no depende del proveedor vive en `effect_document_tests.rs`. No se
  usa una dependencia de desarrollo del crate sobre sí mismo con `test-host`, porque dejaría sin tests el proveedor
  físico, que es el que usan los binarios nativos de la CLI. Como `cargo test --workspace` unifica `test-host` a
  través de `bench_worker`, `cargo xtask verify` añade una ejecución de este crate sin características.
- `architecture.yaml` prohíbe `aot_rt` en el grafo de `api` y `wasm` para `wasm32`; solo entra por la característica
  `native` de `api`.
- Las entradas que asignan construyen las raíces (pila sombra, celdas y tareas) solo si
  `Heap::may_collect_within(cota)` dice que alguna de sus asignaciones podría recolectar; la cota suma todas las
  asignaciones de la entrada y nunca puede quedar por debajo de lo asignado, porque una recolección con raíces vacías
  liberaría valores vivos. La instantánea toma su cota del plan de copia del runtime, que suma las celdas del grafo
  antes de copiar. Sin cota barata (clonado de colección, tareas o respuestas sin cota conocida) se construyen siempre.
  Las operaciones puras entran por `rt_aot_library_call` (`library_calls.rs`), separada de `rt_aot_effect_call` para que
  los programas sin efectos de anfitrión no alcancen el proveedor físico; `perform_effect` delega en ella cuando la
  operación es pura. En ambas entradas, un identificador de celda de resultado igual a `0` indica que el resultado
  escalar se escribe directamente en esa posición del búfer de llamada.
- Las entradas hoja (`run_leaf_entry`: matemática y azar) no tocan el montículo ni las celdas, así que no asientan la
  ventana de asignación en línea ni la republican al terminar: la ventana publicada sigue siendo válida porque el
  montículo no cambió. Solo un fallo asienta la ventana antes de construir el diagnóstico, que sí lee el montículo. En
  un bucle de redondeos esto reduce a la mitad las instrucciones ejecutadas; una entrada que asigne o lea valores del
  montículo no puede ser hoja.
- Códigos de salida del proceso: `0` completado, `3` fallo del programa, `4` límite alcanzado, `5` fallo interno u
  opciones inválidas, `6` fallo del canal de efectos (`EXIT_*` en `process.rs`).
- Los errores de memoria se traducen con `trap::memory_code`, tipado con `DiagnosticCode`: un nombre fuera del
  catálogo no compila. `MemoryError::Resource`, un fallo al crear el hilo de una tarea o al escribir en los flujos
  estándar dan `executionResourcesExhausted` y salida `3`; solo `MemoryError::Internal` da `internalFault`.
- Los errores de la biblioteca se traducen con `trap::library_code`, también tipado: `LibraryError::PrecisionExhausted`
  da `executionResourcesExhausted` y solo `LibraryError::InvariantViolated` da `internalFault`.
- El informe de un fallo por límite (`process_report.rs`) añade el valor configurado como argumento `limit` antes de
  presentar el mensaje, igual que la VM, así que `cellLimitExceeded` muestra la cifra y el argumento no se repite.
- El documento de `--effects-out` (`EffectOutput`) presta la cinta de efectos sin clonarla, solo se construye cuando se
  solicitó salida de efectos y se escribe en flujo mediante `BufWriter`.
- Las operaciones `clock_now` y `clock_local_now` del proveedor físico van por una ruta tipada
  (`physical_clock_reply.rs`) que llama directamente al reloj y a la zona local de `pseudolearn_host` sin construir
  `serde_json::Value`, conservando la cancelación prioritaria y la traducción a fallo tipado.
- `Escribir` formatea los operandos directamente sobre `console_line` sin cadenas intermedias y graba la salida en la
  cinta sin copias adicionales; cuando la cinta está sellada reutiliza la capacidad de `console_line`.
- **Libro de retenciones** (`retention_ledger.rs`, `cells.rs`): `rt_aot_cell_transport` marca las celdas de referencia
  reutilizadas con `retains = true`; al sobrescribirlas en `store_word`, el asa anterior distinta de cero y del nuevo
  valor se registra en `retention_ledger` asociada a su ranura dueña, se incluye en `roots()` y se guarda con las tareas
  suspendidas. `rt_aot_cell_release` y `rt_aot_task_land` purgan las entradas con dueño `>= base`, preservando el mismo
  conjunto de raíces que una celda nueva por evaluación con 8 B por entrada retenida en vez de 48 B.
- **Ranuras de literales y formato directo de enteros** (`text.rs`, `context.rs`): `literal_handles` en `AotEngine`
  (publicado en el contexto como `literal_slots_pointer` y `literal_slots_length` en cada `refresh`) almacena el asa de
  cada literal por ordinal; `rt_aot_text_literal_slot` la llena perezosamente en la primera evaluación sin añadir código
  `unsafe`. `rt_aot_text_format` formatea enteros en un búfer de pila `[u8; 20]` mediante `new_ascii_text`.
- **Perfil `aot-runtime` e instaladores de capacidad** (`capabilities.rs`, `physical_provider.rs`, `physical_clock_reply.rs`):
  el archivo estático se compila con el perfil `aot-runtime` (`panic = "abort"`, `opt-level = "s"` en crates de terceros;
  el perfil `release` compartido conserva desenrollado porque `pseudolearn_api` usa `catch_unwind`, y fat LTO se descartó
  por regresión en ordenación). `rt_aot_enable_network` y `rt_aot_enable_local_zone` fijan `OnceLock` globales con los
  transportes reales de red y zona horaria (sin `unsafe`); el código generado los invoca antes de `pseudolearn_aot_main`
  solo cuando el programa usa `network_send` o `clock_local_now`, permitiendo a LTO y `-dead_strip` descartar red, TLS y
  `jiff` en programas que no los necesitan.
- **Encogimiento de celdas** (`cell_frames.rs`): `rt_aot_cell_release` aplica `shrink_to(len.max(65_536))` cuando la
  capacidad es al menos `65_536` y la longitud baja a un cuarto o menos de la capacidad (histéresis 4×), republicando
  puntero y longitud en el contexto al salir de la entrada.
- **Pendiente declarado:** la caché de asignaciones grandes de `malloc` en macOS permanece como residual del RSS pico.

## Comandos útiles

| Para qué                          | Comando                                                                                    |
|-----------------------------------|--------------------------------------------------------------------------------------------|
| Tests con el anfitrión físico     | `cargo test -p pseudolearn_aot_rt`                                                         |
| Tests con el anfitrión en memoria | `cargo test -p pseudolearn_aot_rt --features test-host`                                    |
| Conformidad del backend nativo    | `cargo run -p see_cli --bin see -- conform --subject aot` (en `packages/pseudolearn_spec`) |
| Verificación completa             | `cargo xtask verify`                                                                       |

Se ejecutan desde `packages/pseudolearn_engine`, salvo la conformidad.
