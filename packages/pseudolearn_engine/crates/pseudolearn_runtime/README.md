# pseudolearn_runtime

Servicios de ejecución compartidos por la VM, el backend nativo y la línea temporal: el montón de palabras con
recolección (`Heap`, `MemoryOptions`), objetos, arreglos, texto, vectores, diccionarios, bytes, JSON y aritmética
comprobada; la agenda de tareas, canales y alcances; la sesión de efectos de anfitrión con su validación, límites de
red y política de secretos; y la cinta de efectos que permite grabar y reproducir una ejecución.

**No hace:** ejecutar bytecode, conocer el lenguaje fuente ni atender efectos reales: define la interfaz del anfitrión
(`HostEffectProvider`) y quien lo implementa vive fuera (`host`, o el anfitrión en memoria de pruebas).
 
## Dónde encaja

```mermaid
flowchart BT
    ABI["abi<br/>crates/pseudolearn_abi"]
    DIA["diagnostics<br/>crates/pseudolearn_diagnostics"]
    RT["<b>pseudolearn_runtime</b><br/>crates/pseudolearn_runtime"]

    subgraph USERS["Lo usan"]
        LIB["library"]
        VM["vm"]
        TL["timeline"]
        AOT["aot_rt"]
        API["api"]
    end

    ABI & DIA --> RT
    RT --> LIB & VM & TL & AOT & API
```

## Arquitectura

Importa `abi` y `diagnostics`; las externas son `serde`, `serde_json`, `sha2` y `hmac`.

| Grupo           | Archivos                                                                  | Responsabilidad                                                              |
|-----------------|---------------------------------------------------------------------------|------------------------------------------------------------------------------|
| Memoria         | `heap/`, `text/`, `array/`, `object`, `cell`, `vector`, `dictionary`, `bytes_buffer`, `snapshot*`, `delta/` | Montón, asignación, recolección, estructuras de datos y diferenciales entre estados |
| Valores         | `value`, `arithmetic`, `json_document`, `date_time_values`, `http_values`, `random` | Tipos de valor, errores de memoria y aritmética, JSON y estado aleatorio |
| Tareas          | `task_*`, `channel_*`, `wait_queue`                                       | Agenda cooperativa, cuántos, cancelación, interbloqueo y canales             |
| Anfitrión       | `host_*`, `host_session_record`, `effect_*`, `network_*`, `secret_policy`, `environment_*` | Contrato `HostEffectProvider`, autoridad de efectos, validación y límites    |
| Cinta de efectos | `effect_tape`, `tape_*`, `tape_fields`, `tape_writers`, `hex_digits`      | `EffectTape`, codificación, entrega, reproducción (`TapeReplayProvider`) y privacidad |
| Pruebas         | `memory_host*` (solo con `test-host`)                                     | Anfitrión en memoria para tests y conformidad                                |

## Reglas que conviene saber

- Solo importa `abi` y `diagnostics`; sus propias pruebas activan `test-host` mediante una dependencia de desarrollo
  sobre sí mismo.
- Fallas esperables son valores (`MemoryError`, `ArithmeticError`, `HostFailure`), no excepciones.
- Dos características: `test-host` activa el anfitrión en memoria y `telemetry` expone `HeapStatistics`.
  `architecture.yaml` prohíbe `pseudolearn_runtime/test-host` en el grafo de `api` y `wasm` para `wasm32`.
- Sin `unsafe`; la salida es determinista.
- **Ajuste de recolección y retroceso del *bump*** (`heap/tuning.rs`, `heap/sweep.rs`, `heap/free_lists.rs`):
  `HeapTuning` permite fijar un factor multiplicador saturante para `collection_threshold` (`collection_growth`, 1 por
  omisión) y activar el retroceso del puntero `used` (`bump_retreat`, desactivado en VM/API y activo en AOT). Tras el
  barrido, si `bump_retreat` está activo, las lápidas contiguas al final del registro se descartan, `used` retrocede al
  fin del último bloque vivo, las listas libres se recortan por debajo de `used` y `words` se encoge con histéresis 4×
  respetando `MINIMUM_SLACK_WORDS` y el suelo de `65_536` palabras.
- **Margen fijo de la ventana en línea** (`heap/inline_window.rs`): `ensure_slack` extiende `words` únicamente hasta
  `used + MINIMUM_SLACK_WORDS` y delega el crecimiento geométrico amortizado en `try_reserve`, evitando escribir ceros
  en páginas no usadas que aumentarían la memoria residente.
- **El registro de bloques conserva lápidas** (`heap/registry.rs`): un bloque liberado queda en su posición con
  `cells == RELEASED_CELLS` en lugar de salir del vector ordenado. Como los bloques no se parten ni se fusionan, toda
  dirección libre ya tiene su lápida: reutilizarla sobrescribe un registro (exige el mismo tamaño físico) y asignar
  por encima del último hace `push`. Antes, cada reutilización desplazaba el vector entero y era la mayor parte del
  coste de una petición CRUD nativa. Se descartaron una tabla de indirección y guardar el tamaño en la cabecera
  porque cambiarían el ABI de asas y el diseño de cabecera. Coste: las lápidas no encogen, así que el registro crece
  hasta el máximo de bloques simultáneos. Todo lector filtra lápidas (`block`, `live_blocks`, listados de
  `snapshot.rs`, `collection::cells`), y `marked_cells` sigue siendo O(alcanzable) mediante búsqueda binaria por asa.
  `delta/` difiere el registro por posición, de modo que una reutilización solo cambia un tramo.
- **Listas libres con máscara incremental** (`heap/free_lists.rs`): cada clase de tamaño es un `Vec` descendente
  (`pop` da la dirección más baja, la misma política «más baja de tamaño exacto, si no al final»), las clases vacías se
  eliminan y la máscara de tamaños libres se mantiene en cada cambio, con el bit `min(tamaño, 63)` por clase no vacía.
  `inline_window` la publica al final de cada entrada nativa y la vía en línea del código generado la lee: debe ser
  idéntica al recorrido de las clases. Tras revertir o avanzar un delta se recalcula con `rebuild`.
- **La recolección barre una sola vez** (`heap/sweep.rs`): una pasada por el registro marca lápidas en los muertos,
  reúne los textos vivos y suelta sus índices de migas (un índice compartido o ya liberado en la misma pasada no se
  suelta dos veces); después fusiona las listas libres y compacta el arena de texto en tiempo lineal con los textos
  reunidos. Un literal inalcanzable conserva su texto aunque su índice se libere.
- Con `CollectionPolicy::Disabled` la asignación solo recorre el grafo cuando `vivas + asignadas + celdas` supera el
  presupuesto: por debajo, el fallo por límite es imposible.
- `may_collect_within(celdas)` es una cota conservadora de «alguna asignación de esta operación podría recolectar»
  para operaciones que suman como mucho esas celdas; la usan quienes construyen raíces solo si hacen falta
  (`text_cells`, `concat_cells` y `reply_cells_bound` dan las cotas).
- **Instantánea en dos pasos** (`snapshot_copy.rs`): `plan_snapshot` recorre el grafo una vez y suma las celdas de
  cada bloque que copiará, contando una sola vez los alias; `snapshot_copy_planned` copia ese mismo grafo. La suma es
  exactamente lo que asigna la copia, así que sirve de cota para `may_collect_within` y el runtime nativo construye
  raíces solo si la copia podría recolectar. `snapshot_copy_many` encadena ambos pasos para la VM.
- Los contadores de `telemetry` no forman parte de la igualdad de `Heap`.
- **Clasificación de `MemoryError`**: `CellLimit` cubre todo exceso del presupuesto de celdas, incluida una cuenta
  que no cabe en `u64` (ENG.LIMITS R4). `Resource` queda para lo que la implementación no puede obtener aunque la
  operación quepa en los límites: memoria del anfitrión (`try_reserve`), el techo de 2³² palabras de las asas `u32` y
  otras capacidades de la representación, como las 255 dimensiones que caben en la cabecera de un arreglo. VM y nativo lo informan como `executionResourcesExhausted` (ENG.LIMITS
  R15), nunca como `internalFault`. `Internal` es solo una invariante rota, como un arreglo sin dimensiones.
- **Presupuesto antes que tamaño físico** (`array.rs`, `heap/allocate.rs`): `new_array` cuenta las celdas en `u64`
  exacto (desbordar es `CellLimit`), llama a `prepare` y solo después calcula elementos en `usize`, máscaras y
  cabecera, que pasa a `allocate_admitted` sin volver a admitir. Así un tamaño que desborda un cálculo físico o
  `usize` en wasm32 da el mismo `cellLimitExceeded` que en 64 bits. Los contadores que solo deciden si recolectar
  (`asignadas`, la suma de vivas) saturan: desbordarlos obliga a recolectar, y la comparación final de `vivas +
  celdas` contra el presupuesto se hace con suma comprobada.
- **Operaciones en bloque de colecciones** (`collection/bulk.rs`, `collection/reorder.rs`, `vector.rs`, `dictionary/rebuild.rs`):
  `vector_commit`, `vector_reverse`, `grow`, los desplazamientos de `vector_insert`/`vector_remove` y `copy_entry` copian
  o intercambian rangos de palabras directamente en `heap.words` sin construir `Vec<u64>` por elemento. `vector_clone`
  reserva una sola vez el total de celdas del búfer (`prepare(n·w')` tras la cabecera, equivalente a la reserva
  incremental porque las celdas lógicas crecen de forma monótona) y copia los bancos en bloque dejando versión y
  capacidad en `n`. `dictionary_remove` omite la lectura del valor descartado y compacta in situ en los búferes
  existentes cuando la capacidad es mayor que cero, poniendo a cero la cola `[destino, used)` para no retener raíces
  muertas y reconstruyendo el índice con la misma capacidad.
- **Ordenación natural nativa** (`collection/sort.rs`): `vector_sort_natural` reproduce el protocolo `begin_sort`,
  dos clones reales (mismas celdas y umbral de presupuesto), fusión ascendente estable con el mismo predicado `<=` por
  tipo (incluido `0.0 <= -0.0`), avance de versión del clon por número de pasadas, `check` y `commit` final, alternando
  origen y destino entre ambos clones sin copiar de vuelta en cada pasada.
- **Texto sin copias ni decodificación redundante** (`text/parts.rs`, `text/create.rs`, `text/mod.rs`): `concat_parts`
  comprueba el rango en `arena.text` y copia con `extend_from_within` sin revalidar UTF-8; `new_ascii_text` crea textos
  ASCII usando directamente su longitud en bytes; `compare_text` compara bytes UTF-8 directamente porque para UTF-8
  válido el orden lexicográfico de bytes coincide con el orden de puntos de código.
- **JSON sin recursión del anfitrión y operaciones directas sobre el bloque** (`json_document/reader.rs`, `flat.rs`, `render.rs`, `scalar.rs`, `splice.rs`, `subtree_builder.rs`, `query.rs`, `text_words.rs`): el documento compacto se
  aplana con una pila explícita de contenedores y se vuelve a escribir con otra en una sola pasada sobre `Vec<u8>` (`json_document_text_into`), sin tope de profundidad propio. La
  profundidad la acota `max_json_depth` al analizar, con un máximo efectivo de 4096 (`MAXIMUM_JSON_DEPTH`) que la
  biblioteca aplica recortando; un tope fijo aquí convertía documentos aceptados con un límite configurado mayor en un
  fallo. Los constructores escalares (`new_json_scalar`), el empalme de campos y elementos (`json_with_field`, `json_with_element`) y las consultas (`json_kind`, `json_as_*`, `json_length`, `json_keys`) operan directamente sobre `JsonBlock`/`JsonView` empaquetando y leyendo el texto por palabras de 64 bits (`text_words.rs`). La disposición (nodos en preorden, nombre antes que valor en el área de texto, `name_offset` al cursor actual en nodos sin nombre y `value_offset = 0` en `null`, arreglos y objetos) es la invariante que garantiza bloques y celdas idénticos al análisis desde texto.
- **Límite del diccionario según su longitud** (`dictionary/rebuild.rs`, `dictionary/capacity.rs`): la inserción que
  deja n entradas falla con `CollectionLimit` solo si n o el almacenamiento exacto `n·(ancho + 3) + I(n)` superan el
  presupuesto, donde `I(n)` es la menor potencia de dos, no menor que 8, con `4·n ≤ 3·I(n)`. Los huecos de borrado y
  un índice heredado mayor no cuentan: si con ellos el almacenamiento no cabe, la reconstrucción compacta y vuelve a
  `I(n)`. Así VM y nativo fallan en el mismo n sin importar el historial, como fija LANG.TYPES.DICTIONARY R3.
- **Techo de capacidad calculado una vez** (`capacity::entry_ceiling`): al crecer, la capacidad duplicada se recorta
  al mayor número de entradas cuyo almacenamiento exacto cabe en el presupuesto. La alternativa anterior, reconstruir
  con la capacidad justa, reconstruía en cada inserción junto al límite (coste y memoria cuadráticos); con el techo
  hay O(log n) reconstrucciones hasta el límite real y la capacidad reservada nunca excede el presupuesto. Vector no
  necesita techo: `vector::next_capacity` ya acota la duplicación al máximo que cabe.
- **Búferes reemplazados se sueltan al confirmar** (`heap/discard.rs`): los búferes auxiliares de un vector o
  diccionario tienen un único dueño (la instantánea copia los bancos y solo comparte texto, canal y JSON), así que al
  publicar los nuevos `discard_auxiliary` devuelve los anteriores a su clase libre con `FreeLists::release_one` y deja
  una lápida. Sin esto, la rotación de borrado e inserción en el techo y las compactaciones por borrado, que no pasan
  por `prepare`, acumulan copias completas que el disparador por celdas lógicas no ve. Para no pagar O(k) por
  inserción, una clase con 64 direcciones o más solo acepta la dirección más baja (O(1)); las demás quedan para la
  recolección. Se descartó sumar palabras físicas al disparador: los borrados no tienen raíces y no pueden recolectar.
  Invariante: ningún código, del runtime ni nativo, guarda asas de búfer entre llamadas ni las comparte entre
  colecciones; si una instantánea llegara a compartir búferes, soltarlos sería un uso tras liberación.
- **Índices de posiciones de texto acotados** (`text/indexed.rs`): consultar un carácter de un texto no ASCII ubica su
  bloque de 64 puntos de código con un índice de migas, que es un bloque auxiliar de cero celdas más una entrada del
  mapa del arena. No lleva celdas porque ENG.LIMITS solo cobra al crear valores y consultar no crea ninguno (R2, casos
  C51 a C54). Las posiciones del primer bloque empiezan en el byte 0 y no publican índice. El índice crece por
  duplicación: para p puntos ocupa entre dos recolecciones menos de 4·⌈p/64⌉ palabras más un término logarítmico, del
  orden de la mitad de las ⌈p/8⌉ + 1 celdas que el texto cobró al crearse. El bloque reemplazado al crecer queda
  inalcanzable y lo reclama la recolección siguiente. Cada recolección suelta los índices de los textos vivos y vacía
  el mapa, y los literales se internan una vez (la VM al cargar, el nativo por contenido). Así, un bucle que crea,
  indexa y descarta textos mantiene constantes las palabras y el registro: el disparador por celdas recolecta los
  textos y con ellos sus índices, y las clases libres de tamaño exacto reutilizan las direcciones. A diferencia de los
  búferes de vector y diccionario, el bloque reemplazado no se suelta al crecer: los textos que comparten inicio por
  concatenación en el sitio comparten índice, y otro dueño puede seguir apuntando al anterior.

- **Cinta de efectos sin búferes intermedios y con representación compacta** (`tape_writers.rs`, `tape_fields.rs`,
  `hex_digits.rs`, `host_session_record.rs`):
  - `entry_bytes` y `encoded_size` miden el tamaño con `ByteCounter` sobre `serde_json::to_writer`, y los hashes de
    identidad, entrada y petición (cuando la política de secretos no inspecciona bytes) escriben directamente sobre
    `DigestWriter`, de modo que el tamaño y los resúmenes coinciden por construcción con la serialización compacta.
  - Cuando la cinta está sellada por presupuesto (`NonReproducibleTruncated`, consultado con
    `EffectTape::accepts_entries`), la grabación omite serializar argumentos, calcular resúmenes y construir entradas;
    la guarda lee el estado en cada llamada para mantenerse coherente con `append`.
  - Un efecto de anfitrión síncrono (`perform_host_effect`) no empuja ni saca una entrada «requested»: comprueba si
    cabría con la misma fórmula de presupuesto (`tape_accounting::requested_fits`) para conservar el punto exacto de
    sellado, añade una sola entrada resuelta y devuelve la respuesta tipada original sin redecodificarla. Los efectos
    asíncronos y las cancelaciones siguen usando `begin_host_effect` y registrando la entrada «requested».
  - `RootSource` (`heap/root_source.rs`) difiere la recopilación de raíces vivas en asignación, texto, respuestas de anfitrión y ordenación natural (`vector_sort_natural_with_roots`) hasta el momento en que realmente va a ocurrir una recolección o se inspecciona memoria.
- `TaskQuantum::expired` (`task_quantum.rs`) comprueba si el cuanto expiró antes de consultar la cola de tareas listas en la agenda.
- `TapeEntry` usa etiquetas estáticas o propias (`TapeLabel`), resúmenes binarios de 32 bytes (`TapeDigest`, con
    respaldo textual para cadenas que no sean 64 dígitos hexadecimales en minúscula) y `Option<Box<str>>` para
    referencias de secretos, preservando bytes exportados y validación idénticos.
  - **Pendiente declarado:** `EffectSession::abort` llama a `mark_incomplete`, que sustituye `NonReproducibleTruncated`
    por `Incomplete` y hace que `append` vuelva a aceptar entradas; la guarda de sellado conserva ese comportamiento
    mientras no se resuelva si el sellado por presupuesto debe prevalecer sobre `Incomplete`.

## Comandos útiles

| Para qué              | Comando                                              |
|-----------------------|------------------------------------------------------|
| Tests del crate       | `cargo test -p pseudolearn_runtime`                  |
| Verificación completa | `cargo xtask verify`                                 |

Se ejecutan desde `packages/pseudolearn_engine`.
