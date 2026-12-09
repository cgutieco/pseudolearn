---
name: control-app
description: Maneja la app de PseudoLearn en un simulador de iPhone o en macOS sin tocarla a mano. Úsala para probar un flujo, capturar pantallas, preparar contenido o grabar tutoriales de la app.
---

# Controlar la app

La versión de demostración (`apps/pseudolearn_app`) trae un director que recibe órdenes por HTTP local. Todo se hace
desde `apps/pseudolearn_app` con `dart tool/director/director.dart`.

## Ciclo

1. `start <ios|macos> --build` la primera vez o tras cambiar código; sin `--build` reutiliza la compilación.
   `--seed estado.json` fija idioma, tema, documentos y pantalla; `--window 1440x900` solo vale en macOS.
2. `tree` lista lo que hay en pantalla con identificadores, textos y cajas.
3. `send '{"op":"tap","target":{"id":"shell.settings"}}'` ejecuta una operación; `operations` las lista.
4. `screenshot salida.png` para mirar el resultado.
5. `stop` al terminar. No dejes la app abierta.

Para usarlo como herramientas MCP: `claude mcp add pseudolearn-app -- dart <ruta>/tool/director/director.dart mcp`.

## Objetivos

Prefiere `{"id": "…"}`. Si un control no tiene identificador, `{"label": "texto exacto"}` o `{"contains": "…"}`;
`index` elige entre coincidencias y `at: [x, y]` un punto dentro de la caja. Las coordenadas `point` son el último
recurso. Si falta un identificador para un flujo que se va a repetir, añádelo en la app.

## Cosas que sorprenden

- `reset` deja un estado conocido y borra los datos de la demostración.
- El editor no sangra solo: el texto de `type` lleva su sangría.
- No hay cuenta, compras ni agente reales. No compiles la demostración con `dart_define.local.json`.
- Un control puede cambiar de identificador al cambiar de modo: al depurar, `execution.step` da paso a
  `execution.nextStatement` y compañía.

## Videos

MiTítere, un proyecto aparte, graba la app con su controlador `director`: se le indica este lanzador y la carpeta de
la app como opciones del escenario.
