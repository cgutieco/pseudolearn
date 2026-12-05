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
| Anfitrión       | `host_*`, `effect_*`, `network_*`, `secret_policy`, `environment_*`       | Contrato `HostEffectProvider`, autoridad de efectos, validación y límites    |
| Cinta de efectos | `effect_tape`, `tape_*`                                                  | `EffectTape`, codificación, entrega, reproducción (`TapeReplayProvider`) y privacidad |
| Pruebas         | `memory_host*` (solo con `test-host`)                                     | Anfitrión en memoria para tests y conformidad                                |

## Reglas que conviene saber

- Solo importa `abi` y `diagnostics`; sus propias pruebas activan `test-host` mediante una dependencia de desarrollo
  sobre sí mismo.
- Fallas esperables son valores (`MemoryError`, `ArithmeticError`, `HostFailure`), no excepciones.
- Dos características: `test-host` activa el anfitrión en memoria y `telemetry` expone `HeapStatistics`.
  `architecture.yaml` prohíbe `pseudolearn_runtime/test-host` en el grafo de `api` y `wasm` para `wasm32`.
- Sin `unsafe`; la salida es determinista.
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
- Los contadores de `telemetry` no forman parte de la igualdad de `Heap`.
- Pendiente: cuando la capacidad duplicada de un diccionario no cabe en el presupuesto, `dictionary/rebuild.rs`
  reconstruye con la capacidad justa y vuelve a reconstruir en la inserción siguiente. Cada reconstrucción reserva
  búferes auxiliares nuevos que no adelantan el disparador de recolección y que, por crecer de una en una entrada,
  nunca encuentran una clase libre de su tamaño. Con el presupuesto por omisión esto ocurre a partir de unas 393 000
  entradas: cada inserción cuesta unos 0,1 s y 30 MB, hasta que el montículo agota el espacio de direcciones y
  `MemoryError::Resource` termina en `internalFault`. Lo esperable es completar, o `collectionLimitExceeded` pasadas
  unas 449 000 entradas. La corrección elige una sola vez la mayor capacidad que cabe y devuelve los búferes
  reemplazados; además, el corpus debe decidir qué diagnóstico corresponde al agotamiento físico del anfitrión.

## Comandos útiles

| Para qué              | Comando                                              |
|-----------------------|------------------------------------------------------|
| Tests del crate       | `cargo test -p pseudolearn_runtime`                  |
| Verificación completa | `cargo xtask verify`                                 |

Se ejecutan desde `packages/pseudolearn_engine`.
