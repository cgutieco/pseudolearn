# pseudolearn_library

Operaciones puras de la biblioteca estándar sobre valores del runtime: texto (búsqueda, partición, relleno,
mayúsculas, reemplazo), bytes, JSON (lectura, construcción y consulta), fecha y hora (construcción, formato y lectura),
conversiones, formato decimal, redondeo y matemática (raíz, funciones trascendentes con aritmética de precisión propia).
Cada operación devuelve un `LibraryError` con dominio explícito para que quien la llama atribuya el fallo.

**No hace:** efectos del anfitrión (consola, archivos, red), ejecutar bytecode ni conocer el lenguaje fuente.

## Dónde encaja

```mermaid
flowchart BT
    RT["runtime<br/>crates/pseudolearn_runtime"]
    DIA["diagnostics<br/>crates/pseudolearn_diagnostics"]
    LIB["<b>pseudolearn_library</b><br/>crates/pseudolearn_library"]

    subgraph USERS["Lo usan"]
        VM["vm"]
        AOT["aot_rt"]
        MP["math_probe<br/>(herramienta)"]
    end

    RT & DIA --> LIB
    LIB --> VM & AOT & MP
```

## Arquitectura

Importa `runtime` y `diagnostics`; la única externa es `serde_json`, que solo lee y escribe escalares y cadenas.

| Grupo        | Archivos                                                                         | Responsabilidad                                          |
|--------------|----------------------------------------------------------------------------------|----------------------------------------------------------|
| Texto        | `text_*`, `quoted_text`, `format`, `decimal*`                                    | Consultas, partición, relleno, reemplazo y formato       |
| Bytes y JSON | `bytes_operations`, `json_*`                                                     | Operaciones de bytes y documentos JSON                   |
| Fecha y hora | `civil_calendar`, `date_time_*`                                                  | Construcción, formato y lectura                          |
| Numérico     | `math`, `rounding`, `conversion`, `precision/`, `transcendental/`                | Redondeo, conversiones y funciones trascendentes         |
| Despacho     | `local_operations`, `local_operation_dispatch`, `collections`, `http_operations` | `local_operation` y `collection_operation` por solicitud |

## Reglas que conviene saber

- Solo importa `runtime` y `diagnostics`; no depende de `host`.
- Las operaciones son funciones puras sobre valores del runtime, sin acceso al anfitrión; las funciones trascendentes
  tienen implementación propia en `transcendental/`.
- Sin `unsafe`; la salida es determinista.
- Las funciones trascendentes y la potencia real deciden el redondeo correcto con intervalos, duplicando la precisión
  interna de 128 a 16384 bits (`transcendental/ziv.rs`). Un intervalo nunca decide un borde de redondeo exacto, así que
  los resultados exactos (ceros, unos, potencias exactas, potencias de 10 y de 2) se resuelven antes de entrar al bucle.
  `LibraryError::PrecisionExhausted` solo indica que la precisión máxima no bastó: es un límite de la representación
  interna, no un defecto, y el motor lo informa como `executionResourcesExhausted`. Los casos de redondeo más difíciles
  que se conocen para binary64 quedan muy por debajo de ese techo, aunque para la potencia y `atan2` no existe una
  búsqueda exhaustiva que lo demuestre. Un bucle sin techo no podría fallar, pero un caso exacto omitido colgaría la
  ejecución, que es peor que un error.
- **JSON sin recursión del anfitrión y despacho directo sobre el montículo** (`json_heap_operations.rs`, `json_local_views.rs`, `json_number_token.rs`, `json_validation*.rs`, `json_query.rs`, `json_source_scan.rs`):
  `AnalizarJson` valida con una pila explícita de contenedores abiertos y una máquina de estados, no con el
  deserializador de `serde_json`, cuyo tope interno de recursión de 128 niveles convertía en `invalidSyntax` documentos
  admitidos por un `max_json_depth` mayor. Los constructores escalares, `ConCampo`, `ConElemento`, `TextoJson` y las
  consultas (`Tipo`, `Longitud`, `Claves`, `ComoX`) se despachan en `json_heap_operations.rs` directamente sobre el
  montículo para la VM y el backend nativo (compartiendo `json_number_token.rs` para la conversión de tokens numéricos),
  mientras `json_local_views.rs` resuelve `Campo` y `Elemento` como vistas sin copia. La ruta `HostValue` de
  `local_operations.rs` queda para familias no migradas (pendiente declarado: `json_parse`, texto con resultado, bytes,
  fecha y hora, HTTP). `serde_json` solo decodifica y formatea escalares y cadenas.
- **Máximo efectivo de `max_json_depth`** (`json_parse.rs`): `parse_json` aplica `min(max_json_depth, 4096)`
  (`MAXIMUM_JSON_DEPTH` del runtime), único punto común a VM y nativo; la cinta conserva el valor pedido. Se recorta en
  vez de rechazar para que ninguna configuración aceptada antes pase a ser inválida, y 4096 (64 veces el valor
  predeterminado) acota la pila auxiliar y el coste de los casos que fijan el borde (ENG.LIMITS R12).
- **Posiciones de error estables** (`json_syntax_error.rs`, `json_positions.rs`): cada error lleva los bytes consumidos al
  detectarlo y `consumed_position` los convierte en línea y columna de puntos de código. Se conservan las posiciones que
  ya observaban los programas: un byte inesperado se informa en sí mismo; un escape `\u` inválido, tras sus cuatro
  dígitos; la clave repetida y el contenedor que excede la profundidad, tras los espacios que los siguen y, si viene a
  continuación, el cierre del contenedor (en un arreglo, la coma y sus espacios). Los tests de regresión
  (`json_parse_regression_tests.rs`) fijan esas posiciones. Un número decimal en el nivel más profundo ya no cuenta como
  un nivel más, como ocurría con el analizador anterior.
- Las demás comprobaciones (contadores y términos de las series, divisores positivos, argumentos ya reducidos,
  conversiones de exponentes en la potencia exacta) protegen invariantes que la reducción garantiza;
  `LibraryError::InvariantViolated` las señala y el motor las informa como `internalFault`.
- El corpus no lleva casos de la precisión agotada: ningún dato conocido la alcanza y el resultado esperado de un caso
  se deriva de la regla, no de una captura. La correspondencia se prueba en los tests del bucle y de los traductores de
  errores de la VM y del nativo; los bordes observables (cero con signo de `atan2` tras el desbordamiento inferior,
  potencias más allá del límite exacto, argumentos enormes) quedan como tests de este crate.

## Comandos útiles

| Para qué              | Comando                             |
|-----------------------|-------------------------------------|
| Tests del crate       | `cargo test -p pseudolearn_library` |
| Verificación completa | `cargo xtask verify`                |

Se ejecutan desde `packages/pseudolearn_engine`.
