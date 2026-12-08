# pseudolearn_cli

El binario `pseudo`: la línea de comandos de PseudoLearn. Comprueba, ejecuta, compila a nativo, formatea,
traduce e inspecciona programas, y habla con editores y asistentes mediante un servidor de lenguaje (LSP), un
adaptador de depuración (DAP) y un servidor MCP.

**No hace:** no define la semántica del lenguaje ni analiza o ejecuta por su cuenta (todo pasa por la API pública
del motor), no tiene interfaz gráfica y no lee configuración ejecutable.

## Dónde encaja

```mermaid
flowchart BT
    host["packages/pseudolearn_engine (pseudolearn_host)"] --> cli
    api["packages/pseudolearn_engine (pseudolearn_api)"] --> cli
    spec["packages/pseudolearn_spec (export.json)"] --> cli
    cli["apps/pseudolearn_cli"]
    cli --> vscode["apps/pseudolearn_vscode"]
    cli --> specsubj["packages/pseudolearn_spec (sujetos cli y aot)"]
    cli --> bench["packages/pseudolearn_benchmarks"]
```

La CLI importa el motor solo por su API pública con la feature `native` y por `pseudolearn_host` (ver `Cargo.toml`).
La exportación del corpus alimenta su catálogo de mensajes y sus pruebas. La extensión de VS Code empaqueta `pseudo`
y `pseudolearn_spec` lo ejecuta como sujeto de conformidad.

## Arquitectura

Un solo crate (`src/`) que funciona como borde: parsea argumentos, lee archivos y entorno, llama a la API y
presenta el resultado. Cada flecha va de la dependencia a quien la usa.

```mermaid
flowchart BT
    api["API del motor"]
    host["pseudolearn_host"] --> io["E/S física"]
    api --> cmds["Comandos"]
    api --> servers["Servidores de protocolo"]
    api --> adapters["Adaptadores SEE"]
    api --> native["Compilación nativa"]
    io --> cmds
    io --> servers
    files["Lectura confinada"] --> cmds
    files --> servers
    native --> cmds
    native --> adapters
    opts["Opciones, idioma y mensajes"] --> cmds
    cmds --> main["main.rs"]
    servers --> main
    adapters --> main
```

| Pieza                       | Módulos                                                                                                                           | Papel                                                                                       |
|-----------------------------|-----------------------------------------------------------------------------------------------------------------------------------|---------------------------------------------------------------------------------------------|
| Opciones, idioma y mensajes | `options`, `locale_resolution`, `messages`, `preferences_command`                                                                 | Argumentos con alias es/en, idioma de interfaz y catálogo generado por `build.rs`           |
| Flujos estándar             | `standard_streams`, `program_output`, `output_streams`                                                                            | Escriben en stdout y stderr sin pánico y deciden qué hacer si el lector cerró el flujo      |
| Comandos                    | `check_command`, `run_command`, `console_run`, `build_command`, `format_command`, `translate_command`, `ir_command`, `lock_command`, `project_*` | Una orden por módulo; las de proyecto usan `--proyecto`, y `console_run` atiende la vía directa de consola sin trazas ni JSON |
| Lectura confinada           | `confined_sources`, `project_files`                                                                                               | Abre cada raíz con `cap-std` y entrega los bytes a la API                                   |
| E/S física                  | `physical_host`, `physical_session`, `tape_files`, `tape_window`                                                                  | Atiende los efectos pendientes con `pseudolearn_host`; lee, escribe y recorta tramos de cintas |
| Servidores de protocolo     | `lsp_*`, `dap_*`, `mcp_*`, `editor_*`                                                                                             | LSP, DAP, MCP y el modo `ejecutar --editor`, cada uno por stdio                             |
| Compilación nativa          | `native_*`, `linker_*`, `runtime_archive`                                                                                         | Enlaza con LLD, que descarga a la caché del usuario, y el runtime incrustado por `build.rs` |
| Adaptadores SEE             | `adapter`, `aot_adapter`, `aot_project_adapter`                                                                                   | `pseudo --see-adapter [aot]` para la conformidad                                            |

`xtask/` contiene el tooling (`verify`, `check-lock`, `http-test-server`) y no se enlaza a `pseudo`. Se omiten
las aristas hacia el catálogo de mensajes, que casi todos los módulos usan.

## Flujo principal

Flujo de `pseudo compilar`, no de dependencias:

```mermaid
flowchart LR
    args["Argumentos"] --> read["Leer y analizar"]
    read --> object["Objeto nativo"]
    object --> link["Enlazar con LLD"]
    runtime["Runtime incrustado"] --> link
    link --> out["Ejecutable"]
```

Con diagnósticos de usuario se sale con código 1 sin enlazar; si el enlace falla, la salida previa no se
sobrescribe. El enlazador se busca junto a `pseudo`, luego en la caché del usuario y, si falta, se descarga.

## Órdenes

| Orden (alias)                  | Qué hace                                                                         |
|--------------------------------|----------------------------------------------------------------------------------|
| `comprobar` (`check`)          | Analiza archivos o un proyecto                                                   |
| `ejecutar` (`run`)             | Ejecuta en la VM; `--nativo`, `--editor`, `--grabar-cinta`, `--reproducir-cinta` |
| `compilar` (`build`)           | Genera un ejecutable nativo para un destino de la lista cerrada                  |
| `formatear` (`format`)         | Estilo canónico; `--verificar`, `--escribir`                                     |
| `traducir` (`translate`)       | Traduce al perfil de `--hacia`                                                   |
| `ri` (`ir`)                    | Imprime la representación intermedia                                             |
| `bloquear` (`lock`)            | Escribe `pseudolearn.lock` de un proyecto                                        |
| `preferencias` (`preferences`) | Fija el idioma de interfaz                                                       |
| `lsp`, `dap`, `mcp`            | Servidores por stdio                                                             |

Destinos de `compilar`: `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-musl` y
`x86_64-pc-windows-msvc`. El código de salida y los límites por orden son los de `TOOL.CLI.*` en el corpus.

## Reglas que conviene saber

- Solo hay dos dependencias de ruta permitidas: `pseudolearn_api` y `pseudolearn_host`. Los crates internos del
  motor están prohibidos.
- La feature `test-host` solo existe para conformidad: `architecture.yaml` la prohíbe en los destinos de
  distribución, así que un binario distribuido nunca embebe dobles de prueba.
- Los mensajes salen del catálogo que `build.rs` genera desde el corpus, y la ficha del lenguaje de `generated/` la
  produce `see agent-sheet`: ninguno se edita a mano.
- Una orden de archivo o de proyecto lee cada ruta por su raíz concedida (`cap-std`); no se comprueban prefijos
  sobre rutas absolutas.
- Límites: 300 líneas por archivo, 40 por función, 4 parámetros posicionales y 3 niveles de anidación. Sin
  `unsafe` ni pánicos explícitos.
- **La ayuda lista todo lo que `pseudo` acepta** (`TOOL.CLI.CONVENTIONS#R2`): órdenes con su alias, incluidas
  `bloquear`, `formatear`, `traducir`, `lsp`, `dap` y `mcp`, y las opciones `--salida`, `--proyecto` y `--entrada`. El
  texto sale del corpus (`cliMessages`).
- **El lock registra paquetes locales**: `TOOL.CLI.CONVENTIONS#R9` lo fija así. `locked` (con digest y archivos) es una
  forma de `API.PROJECT.LOCK` para anfitriones que entregan el contenido; el manifiesto de un proyecto de disco no puede
  declararla, por eso la CLI no la lee ni la escribe.
- **Nativo**: el ejecutable escribe la salida de error en el flujo de error del proceso y usa el anfitrión físico de
  `pseudolearn_aot_rt`; los tramos `error_ranges` pertenecen al flujo unido de la VM.
  `tests/aot_language_constructs_parity.rs` ejecuta en nativo los programas de aceptación de construcciones (registros,
  genéricos, variantes y liberación por ámbito).
- **La caché de ejecutables nativos reutiliza las ranuras**: guarda 32 programas, cifra que solo alcanza una sesión
  larga de `--see-adapter aot` (`ejecutar --nativo` crea una caché por ejecución). Al expulsar el más antiguo, enlaza el
  nuevo en un archivo provisional y reescribe sus bytes sobre la ruta y el inodo de la ranura. En macOS, el primer
  lanzamiento de un ejecutable nunca visto cuesta 110–150 ms, y relanzar un inodo ya lanzado, entre 4,5 y 8,3 ms; con
  ranuras nuevas, cada programa distinto pagaba ese primer lanzamiento. Si el enlace falla, la ranura se borra y ninguna
  entrada apunta a bytes viejos. `pseudo compilar` no usa esta caché: conserva copia y renombrado para no dejar a medias
  la salida de la persona. Solo se midió en macOS arm64.
- **Canales en la vista Variables**: la API publica un canal como `{"canal":{identidad,capacidad,abierto,en_cola}}` y el
  adaptador DAP lo muestra como `canal(<identidad>) <en_cola>/<capacidad> abierto|cerrado`
  (`dap_variables::display_value`); antes caía en el JSON crudo. La variable se llama `stream`, no `stream.identity`. El
  LSP no presenta variables de ejecución y el MCP devuelve el JSON de la API sin reformatear, así que no cambian. Solo
  se publica la cantidad de elementos en cola, no los elementos: exigiría conocer el tipo del canal y manejar
  referencias, y ninguna regla lo pide (`SCOPE-YAGNI`).
- **Flujos cerrados** (`TOOL.CLI.CONVENTIONS#R11`): ninguna orden escribe con `print!` ni `eprint!`, que hacen
  pánico (código 101) si el lector de una tubería la cerró; `main.rs` lo impide con
  `#![deny(clippy::print_stdout, clippy::print_stderr)]` y lo que no es un protocolo pasa por `standard_streams`. Hay cuatro casos:
  - La salida del programa que no se puede escribir termina la ejecución con `executionResourcesExhausted` y código 1,
    sin guardar la cinta ni atender más efectos. Se informa con la plantilla `diagnosticErrorWithoutPosition`, sin
    línea ni columna, porque `advance` entrega la salida por lotes sin el sitio de cada escritura y el contrato de la
    API no se cambia por esto. El ejecutable nativo sí la sitúa en el `Escribir` cuyo vaciado la detecta.
  - La salida propia de la orden (ayuda, informes, listados, diagnósticos de `comprobar`, el JSON de `--json`) deja de
    escribirse en silencio si el lector cerró el flujo, y la orden termina con el código que ya le correspondía: un 0
    fijo haría que `pseudo comprobar malo.pseudo | head` ocultara sus errores, contra `R5`. Cualquier otro fallo de
    escritura es un error operativo (código 3).
  - Las órdenes que hablan un protocolo por los flujos (`lsp`, `dap`, `mcp` y `ejecutar --editor`) tratan la salida
    cerrada como la desconexión del interlocutor: terminan sin mensajes con código 1. No escriben el diagnóstico de
    salida perdida porque quien lo leería es el mismo interlocutor que se fue.
  - Lo que no se puede escribir en la salida de error se descarta.
  `tests/standard_streams.rs` lo verifica con una tubería sin lector, porque un caso `cli` del corpus no puede cerrar
  los flujos, y `tests/build_closed_streams.rs` hace lo mismo con el ejecutable compilado.
- **Enlace nativo, perfil y frameworks**:
  - El archivo estático `pseudolearn_aot_rt` se compila en `build.rs` con el perfil `aot-runtime` (`panic = "abort"` y
    `opt-level = "s"` en dependencias de terceros, sin alterar el perfil `release` compartido que usa `catch_unwind`).
  - Los ejecutables Mach-O se enlazan con `-x -S -exported_symbol _main` (exportan solo `_main`, sin símbolos locales
    ni STABS, lo que reduce el tamaño y hace reproducible la salida). ELF usa `--strip-all --build-id=none` y COFF usa
    `/Brepro /debug:none` (no medidos en Linux ni Windows).
  - La tabla de símbolos indefinidos del archivo Mach-O se genera en `build.rs` y se embebe en el binario del CLI para
    evitar analizar el archivo en cada compilación; no se edita a mano. En macOS no se aplica `strip -S` sobre el
    archivo estático porque la herramienta de Apple elimina los sufijos `.llvm.<hash>` de los símbolos `private external`
    de ThinLTO y provoca colisiones de símbolos duplicados en LLD; en Linux se mantiene `strip --strip-debug`.
  - En macOS, los *stubs* de `Security` y `CoreFoundation` solo se enlazan si `program.o` referencia
    `_rt_aot_enable_network`. Sin red, los símbolos de framework del archivo se pasan con `-U` (porque
    `-dead_strip_dylibs` no evita que LLD fije dylibs al resolver) y tras el enlace se verifica el ejecutable con
    `object`; si quedara alguna dependencia de framework o símbolo sin resolver de esos prefijos, se reenlaza con los
    *stubs* completos.
  - **Pendientes declarados:** Linux y Windows no están medidos para estas banderas de enlace; el respaldo con `cc`
    frente a `RT.LINKING#R5` queda pendiente de resolución.
- Las reglas `TOOL.DAP` están en `cumple` en `conformance.yaml`: sus casos se miden contra `pseudo dap`.
- **Ejecución VM de consola y cinta incremental** (`run_command`, `console_run`, `physical_session`, `tape_window`):
  - Cuando `ejecutar` corre en VM sin `--json`, `--traza`, `--editor` ni `--nativo`, usa la sesión tipada `ConsoleExecution` de la API para recibir salida y errores sin serializar respuestas ni construir objetos JSON intermedios.
  - Al resolver efectos físicos fuera de `--editor`, el bucle espera el resultado del trabajador bloqueándose en `HostWorker::wait` (expuesto vía `EffectHost::wait_completed`) en lugar de sondear con `sleep`.
  - Con `--grabar-cinta`, cada paso solicita solo las entradas nuevas mediante `effect_tape_from` y reconstruye la cinta en memoria con `TapeWindow` usando el hash prefijo de cada entrada para emitir el mismo archivo final.
- Solo se ejecutaron localmente los programas de aceptación en macOS arm64; Linux y Windows se verifican en sus propias
  máquinas.

## Comandos útiles

Se ejecutan desde `apps/pseudolearn_cli`.

| Para qué                               | Comando                                                                                       |
|----------------------------------------|-----------------------------------------------------------------------------------------------|
| Verificación completa del miembro      | `cargo xtask verify`                                                                          |
| Comprobar que `Cargo.lock` está al día | `cargo xtask check-lock`                                                                      |
| Compilar `pseudo`                      | `cargo build --release`                                                                       |
| Pruebas                                | `cargo test`                                                                                  |
| Pruebas de los sujetos nativos         | `cargo test --features test-host --test aot_adapter_tests --test aot_effect_parity`           |
| Servidor HTTP de pruebas en loopback   | `cargo xtask http-test-server [--bind <dirección>] [--tls-certificate <variante>]`            |
| Conformidad del sujeto `cli`           | `cargo run -p see_cli --bin see -- conform --subject cli` (desde `packages/pseudolearn_spec`) |
| Conformidad del sujeto `aot`           | `cargo run -p see_cli --bin see -- conform --subject aot` (desde `packages/pseudolearn_spec`) |

Requisitos: Rust `1.99.1` (`rust-toolchain.toml`), `cargo-deny` y la exportación del corpus generada antes de
compilar (`see export --root .` en `packages/pseudolearn_spec`; `cargo xtask verify` ya la ejecuta). En Linux, el
destino `x86_64-unknown-linux-musl` y `musl-gcc`. La primera compilación nativa descarga el enlazador y necesita red.
