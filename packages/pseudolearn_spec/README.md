# pseudolearn_spec

Sistema de Especificaciones Ejecutables (SEE): el corpus normativo de PseudoLearn en formato `see/1`
y la herramienta `see` que lo valida, ancla, exporta y contrasta contra cada implementación. El corpus
dice qué debe hacer el lenguaje; `see` comprueba que el corpus sea íntegro y que los sujetos lo cumplan.

**No hace:** no implementa el lenguaje (eso es del motor), no se despliega ni se publica a un registro,
y registrar un vínculo regla–código no cuenta como evidencia de que se cumple.

## Dónde encaja

```mermaid
flowchart BT
    checks["packages/pseudolearn_rust_checks"] --> spec
    engine_s["packages/pseudolearn_engine (sujetos engine y service)"] --> spec
    cli_s["apps/pseudolearn_cli (sujetos cli y aot)"] --> spec
    app_s["apps/pseudolearn_app (sujeto app)"] --> spec
    spec["packages/pseudolearn_spec"]
    spec --> engine["packages/pseudolearn_engine"]
    spec --> reference["packages/pseudolearn_reference"]
    spec --> bench["packages/pseudolearn_benchmarks"]
    spec --> cli["apps/pseudolearn_cli"]
    spec --> app["apps/pseudolearn_app"]
    spec --> web["apps/pseudolearn_web"]
    spec --> vscode["apps/pseudolearn_vscode"]
```

Aquí las flechas indican qué provee a qué: los verificadores y los sujetos alimentan la conformidad, y
los consumidores leen `specifications/export.json` (el motor lo lee en sus `build.rs`) o las fichas de
agente generadas. El paquete no declara dependencias de otros miembros en `Cargo.toml`.

## Arquitectura

Un workspace Cargo con un crate por capa. Cada flecha va de la dependencia a quien la usa; se omiten
las aristas hacia `see_model`, que todos importan salvo `see_oracles`, y las de `see_graph`, `see_change`
y `see_translation` hacia `see_cli`. `see_format` solo es dependencia de producción de `see_cli`; en los
demás crates se usa en los tests.

```mermaid
flowchart BT
    fmt["see_format"] --> cli["see_cli"]
    grf["see_graph"] --> val["see_validation"]
    chg["see_change"] --> val
    chg --> exp["see_export"]
    trn["see_translation"] --> gen["see_generators"]
    trn --> conf["see_conformance"]
    gen --> conf
    orc["see_oracles"] --> conf
    val --> cli
    conf --> cli
    exp --> cli
    rep["see_report"] --> cli
```

| Crate             | Responsabilidad                                                                  |
|-------------------|----------------------------------------------------------------------------------|
| `see_model`       | Entidades de los contratos                                                       |
| `see_format`      | Lectura de Markdown y YAML                                                       |
| `see_oracles`     | Oráculos independientes de enteros, racionales y celdas                          |
| `see_graph`       | Dependencias e impacto entre especificaciones                                    |
| `see_change`      | Hash canónico y clasificación de cambios                                         |
| `see_validation`  | Integridad del corpus: esquema, referencias, ciclo de vida, cobertura y recursos |
| `see_translation` | Reimpresión léxica entre perfiles                                                |
| `see_generators`  | Programas bien tipados por semilla e índice                                      |
| `see_conformance` | Protocolo con los sujetos, peticiones por operación y comparación                |
| `see_export`      | Exportación de los contratos y sus recursos                                      |
| `see_report`      | Matriz de conformidad, cobertura de RI, estados y características                |
| `see_cli`         | La orden `see`: orquesta todo lo anterior                                        |
| `xtask`           | Puerta local `cargo xtask verify`                                                |

Los datos viven fuera de los crates: `specifications/` (el corpus), `schemas/`, `fixtures/` (violaciones
deliberadas), `results/` (evidencia generada, ignorada por git) y `agents/` (selección editorial de la ficha
para agentes). Los vínculos de cada sujeto con el corpus están en sus archivos `conformance*.yaml`.

## Flujo principal

Flujo de datos de `see conform`, no de dependencias:

```mermaid
flowchart LR
    corpus["specifications/"] --> validate["Validar y anclar"]
    validate --> cases["Casos y propiedades"]
    cases --> session["Sesión JSON por línea"]
    session --> subject["Sujeto"]
    subject --> compare["Comparar"]
    oracle["Esperado del corpus"] --> compare
    compare --> matrix["Matriz y evidencia"]
```

Los sujetos activos son `engine`, `aot`, `service`, `cli` y `app`; cada uno se lanza como un proceso aparte
(`subject_adapters.rs`). Un sujeto cuyo manifiesto declara `estado: retirado` conserva su historial, no se lanza y pedir su ejecución produce `SEE-SUBJECT-RETIRED`.

## Reglas que conviene saber

- Cada capa solo importa las capas listadas en `architecture.yaml`; `xtask` no importa ningún crate del
  producto y `see_oracles` no depende de ningún otro.
- Límites por archivo y función: 300 líneas por archivo, 40 por función, 4 parámetros posicionales y 3
  niveles de anidación.
- Sin `unsafe` en ningún crate (`unsafe_code = "forbid"`), y Clippy deniega `unwrap`, `expect`, `panic`,
  indexado y aritmética implícita y conversiones con `as`.
- Un artefacto generado desde el corpus (`export.json`, las fichas de agente, la gramática del editor)
  se regenera, nunca se edita a mano. Las verificaciones fallan con `SEE-STALE` o `SEE-HASH` si hay desfase.
- `specifications/specifications.lock` se versiona con el corpus y ancla la última publicación, no el commit anterior:
  así la protección de versionado no depende del historial de Git, que puede reescribirse. Un cambio normativo sin
  subir la versión y declarar `cambio` falla con `SEE-HASH`; se subirá una vez por especificación y publicación, y
  `see lock` actualiza el ancla al publicar.
- Los sujetos solo se alcanzan por proceso: un sujeto bloqueado es un error operativo, nunca cumplimiento.
- `see conform` compila el adaptador del sujeto con `cargo build` antes de abrir la sesión y lanza el ejecutable que
  Cargo informa. Así, una recompilación nunca consume el tiempo de espera del saludo y un árbol desactualizado falla al
  principio, con la salida de Cargo visible. Cada invocación compila una vez por sujeto.
- En `--operation properties`, el oráculo del motor de las propiedades nativas se abre una sola vez por sesión del
  sujeto, antes del primer vínculo, y los ejecutores de artefactos usan el `pseudo` recién compilado del sujeto, nunca
  una ruta fija de `target/`.
- Si una corrida de propiedades falla a mitad, los informes terminados se guardan en `<salida>.partial.json` con el
  error al final de `stderr`. Ese archivo nunca alimenta la matriz. Una corrida restringida (`--only`, `--property`,
  `--sample`, `--samples` o `--seed`) exige `--output`, para no sustituir la evidencia completa del sujeto.
- `--workers <n>` (por defecto 1) reparte los vínculos entre `n` sesiones del sujeto, cada una con su oráculo si lo
  necesita, y exige que todas anuncien la misma `subject_version`. Los vínculos que no son nativos y cuyo coste supera el
  total entre `4n` se dividen en fragmentos contiguos con tantas muestras como quepan en ese límite, y al menos una
  muestra por fragmento; el coste cuenta las peticiones de cada muestra. Al fusionar, si todos cumplen se suman;
  si alguno incumple, gana el contraejemplo de menor muestra, con lo que el informe coincide con el de una corrida en
  serie. Con `n = 1` el orden y el resultado son los de siempre.
- Las propiedades `LIB.TIME#P1` (ida y vuelta ISO de `FechaHora`) y `LIB.CORE.CONVERSION#P1` (ida y vuelta de
  `Decimales` sobre reales diádicos sembrados) tienen generador propio (`time_iso_roundtrip` y `decimals_roundtrip`) y
  comparan contra un oráculo derivado de la regla, no contra la salida del motor.
- La ayuda de la CLI (`cliMessages`: `helpCommands`, `helpOptions`) y los casos que la fijan viven en el corpus; cambiar
  las órdenes u opciones de `pseudo` obliga a actualizar ahí el texto y los casos.

## Comandos útiles

Se ejecutan desde `packages/pseudolearn_spec`. `see` es `cargo run -p see_cli --bin see --`.

| Para qué                                   | Comando                                                              |
|--------------------------------------------|----------------------------------------------------------------------|
| Verificación completa del paquete          | `cargo xtask verify`                                                 |
| Validar el corpus                          | `see validate`                                                       |
| Crear un borrador de especificación        | `see new <ID> --domain <dominio>`                                    |
| Ver o comprobar los anclajes               | `see lock` · `see lock --check`                      |
| Comparar contra una revisión de Git        | `see diff <rev>`                                                     |
| Ver el impacto de una especificación       | `see impact <ID>`                                                    |
| Grafo de dependencias                      | `see graph [--focus ID] [--dot]`                                     |
| Contrastar un sujeto                       | `see conform --subject <engine\|aot\|service\|cli\|app> [--only ID]` |
| Contrastar sus propiedades                 | `see conform --subject engine --operation properties`                |
| Propiedades AOT en paralelo                | `see conform --subject aot --operation properties --workers <n>`     |
| Matriz regla × sujeto                      | `see matrix`                                                         |
| Regenerar o comprobar la exportación       | `see export [--check]`                                               |
| Regenerar o comprobar las fichas de agente | `see agent-sheet [--check]`                                          |

`cargo xtask verify` ejecuta formato, Clippy estricto, tests, `cargo-deny`, los verificadores de
`pseudolearn_rust_checks`, `see validate`, `export --check`, `agent-sheet --check` y la conformidad del
motor. Todas las órdenes de `see` admiten `--root <directorio>`.

Requisitos: Rust `1.99.1` con rustfmt y Clippy (`rust-toolchain.toml`) y `cargo-deny`. Los sujetos `cli`,
`aot` y `app` necesitan además lo que pida su propio miembro (Dart y su biblioteca nativa para `app`).
