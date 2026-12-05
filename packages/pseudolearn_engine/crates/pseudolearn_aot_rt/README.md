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
| Memoria y datos | `memory`, `access`, `cells`, `cell_frames`, `collections`, `text`, `snapshot`, `inline_allocation` | Asignación, acceso a campos y elementos, celdas, texto y colecciones                                    |
| Numérico        | `math`, `random`, `format`, `quoted_text`, `input`, `output`                                       | Matemática, aleatoriedad sembrada, formato y E/S                                                        |
| Tareas          | `task_*`                                                                                           | Planificador, canales, bloqueo, interbloqueo y aterrizaje                                               |
| Efectos         | `effect*`, `physical_provider`                                                                     | `EffectChannel`, `AotHostProvider` y el proveedor físico sobre `host`                                   |
| Fallos          | `fault`, `trap`                                                                                    | `FaultRecord`, `render_fault` y `rt_aot_fault`                                                          |

### Invariantes de `unsafe`

| Función        | Invariante                                                                                                                                                                                   | Garantía                                                                                                                                     |
|----------------|----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|----------------------------------------------------------------------------------------------------------------------------------------------|
| `open_entry`   | El puntero de contexto es nulo o apunta a un `AotRuntimeContext` vivo creado por `AotSession`, sin otra referencia activa; `engine_state` es nulo o apunta al `AotEngine` de la misma sesión | Convierte ambos en referencias exclusivas solo si no son nulos; si alguno lo es, no se toca memoria y la entrada devuelve el estado de fallo |
| `borrow_slice` | Con `count > 0`, el puntero es nulo o apunta a `count` elementos inicializados que no se modifican durante la llamada                                                                        | Con `count == 0` devuelve el segmento vacío sin leer; con puntero nulo devuelve `None`; en otro caso construye el segmento de solo lectura   |

## Reglas que conviene saber

- Es uno de los tres únicos crates con `unsafe` (`unsafe_allowed`); el `unsafe` vive en `guard.rs` y cada función tiene
  su fila en la tabla de arriba.
- Dos características, ambas desactivadas por omisión: `test-host` y `telemetry`, que reenvían a las de `runtime`.
- `architecture.yaml` prohíbe `aot_rt` en el grafo de `api` y `wasm` para `wasm32`; solo entra por la característica
  `native` de `api`.
- Las entradas que asignan construyen las raíces (pila sombra, celdas y tareas) solo si
  `Heap::may_collect_within(cota)` dice que alguna de sus asignaciones podría recolectar; la cota suma todas las
  asignaciones de la entrada y nunca puede quedar por debajo de lo asignado, porque una recolección con raíces vacías
  liberaría valores vivos. Sin cota barata (clonado de colección, instantánea, tareas, respuestas JSON o de bytes) se
  construyen siempre. Las operaciones locales que no son vista JSON vuelven antes de construir raíces
  (`effect_local.rs`).
- Las entradas hoja (`run_leaf_entry`: matemática y azar) no tocan el montículo ni las celdas, así que no asientan la
  ventana de asignación en línea ni la republican al terminar: la ventana publicada sigue siendo válida porque el
  montículo no cambió. Solo un fallo asienta la ventana antes de construir el diagnóstico, que sí lee el montículo. En
  un bucle de redondeos esto reduce a la mitad las instrucciones ejecutadas; una entrada que asigne o lea valores del
  montículo no puede ser hoja.
- Códigos de salida del proceso: `0` completado, `3` fallo del programa, `4` límite alcanzado, `5` fallo interno u
  opciones inválidas, `6` fallo del canal de efectos (`EXIT_*` en `process.rs`).

## Comandos útiles

| Para qué                       | Comando                                                                                    |
|--------------------------------|--------------------------------------------------------------------------------------------|
| Tests del crate                | `cargo test -p pseudolearn_aot_rt`                                                         |
| Conformidad del backend nativo | `cargo run -p see_cli --bin see -- conform --subject aot` (en `packages/pseudolearn_spec`) |
| Verificación completa          | `cargo xtask verify`                                                                       |

Se ejecutan desde `packages/pseudolearn_engine`, salvo la conformidad.
