# pseudolearn_host

Anfitrión físico: atiende los efectos reales que un programa pide por el formato JSON de ejecución, es decir consola,
argumentos, reloj, zona horaria, variables de entorno, temporizadores, archivos y directorios (incluidos los
confinados con `cap-std`) y red HTTP/HTTPS con TLS. Cada solicitud devuelve un resultado JSON tipado; los fallos son
valores, no excepciones.

**No hace:** interpretar el lenguaje, validar capacidades ni llevar la agenda o la cinta de efectos (eso es del
runtime): solo ejecuta solicitudes ya identificadas.

## Dónde encaja

```mermaid
flowchart BT
    HOST["<b>pseudolearn_host</b><br/>crates/pseudolearn_host"]

    subgraph USERS["Lo usan"]
        AOT["aot_rt<br/>crates/pseudolearn_aot_rt"]
        CLI["CLI<br/>apps/pseudolearn_cli"]
        APP["Puente de la app<br/>apps/pseudolearn_app/native"]
    end

    HOST --> AOT
    HOST --> CLI
    HOST --> APP
```

## Arquitectura

Sin dependencias internas. Las externas son las de transporte, serialización y sistema declaradas en
`architecture.yaml` (`cap-std`, `hyper`, `tokio`, `rustls`, `rustls-platform-verifier`, `jiff`, `getrandom`, entre
otras).

| Pieza                                                                                | Responsabilidad                                                                                |
|--------------------------------------------------------------------------------------|------------------------------------------------------------------------------------------------|
| `PhysicalHost`                                                                       | `perform` despacha una solicitud por su nombre de operación y cancela con un indicador atómico |
| `HostTransports`                                                                     | Inyecta los transportes opcionales de red y zona horaria local (`HostTransports::complete()` para anfitriones completos y vacíos por omisión para el runtime AOT) |
| `HostWorker`                                                                         | Hilo propio con cola acotada a 32 solicitudes; `submit` envía, `poll` recoge sin bloquear y `wait` bloquea hasta la siguiente respuesta |
| `physical_files`, `physical_directory_ops`, `physical_file_append`, `physical_paths` | Archivos y directorios, con rutas ambientales o confinadas                                     |
| `physical_network*`, `NetworkPolicy`, `TlsConfiguration`                             | Resolución, transporte HTTP/1, cuerpos y verificación TLS                                      |
| `download_to_file`                                                                   | Descarga a archivo con `DownloadRequest` y `DownloadError`                                     |
| `physical_console`, `physical_environment`, `physical_local_zone`                    | Consola, entorno por nombre y zona horaria del sistema (`local_offset_seconds` pública para lectura tipada) |
| `wall_clock_nanos`, `entropy_seed`                                                   | Lectura tipada del reloj del sistema para el runtime nativo y semilla de entropía              |

## Flujo principal

Flujo de datos de una solicitud, no dependencias.

```mermaid
flowchart LR
    REQ["solicitud JSON"] --> PERF["PhysicalHost.perform"]
    PERF -->|" network_send "| NET["transporte de red cancelable"]
    PERF -->|" resto "| DIS["dispatch por operación"]
    DIS --> FS["archivos y directorios"]
    DIS --> SYS["consola, reloj, entorno, temporizador"]
    NET & FS & SYS --> REP["resultado JSON tipado"]
```

## Reglas que conviene saber

- Capa hoja: `may_import` vacío; no conoce al motor ni a sus tipos.
- Sin `unsafe`.
- Un error del sistema se convierte en un `HostError` con respuesta JSON tipada; `perform` no propaga fallos.
- Una vez activada la cancelación, toda operación responde `INTERRUPTED` y el temporizador la comprueba cada 5 ms.
- TLS confía en el almacén del sistema. En Android ese almacén lo gestiona el `TrustManager` del sistema, que no
  admite raíces adicionales: `TlsConfiguration` con raíces adicionales responde `CERTIFICATE_INVALID` en vez de
  conectar con una confianza distinta de la pedida. Antes de la primera conexión, la app debe inicializar el
  verificador con el `Context` de Android (lo hace el puente de `apps/pseudolearn_app`).
- La zona local sale de la zona del sistema. Android no tiene `/usr/share/zoneinfo`: guarda las zonas en un archivo
  `tzdata` concatenado, que `jiff` lee con la feature `tzdb-concatenated`. Sin ella, `AhoraLocal` cae a UTC.

## Comandos útiles

| Para qué              | Comando                                                         |
|-----------------------|-----------------------------------------------------------------|
| Tests del crate       | `cargo test -p pseudolearn_host`                                |
| Clippy del crate      | `cargo clippy -p pseudolearn_host --all-targets -- -D warnings` |
| Verificación completa | `cargo xtask verify`                                            |

Se ejecutan desde `packages/pseudolearn_engine`. Las pruebas de red usan loopback y certificados de
`tests/fixtures/tls`;
no necesitan Internet.
