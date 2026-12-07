---
{
  "formato": "see/1",
  "id": "TOOL.CLI.MESSAGES",
  "titulo": "Mensajes de la CLI",
  "dominio": "herramienta",
  "estado": "estable",
  "version": "1.1.0",
  "duenos": [
    "responsable-herramientas"
  ],
  "cambio": {
    "clase": "ampliacion",
    "impacto_usuarios": "Un error de ejecución que el anfitrión detecta sin sitio en la fuente, como no poder escribir la salida del programa, se informa con una línea sin posición: {path}: error: {message} [{code}].",
    "impacto_implementaciones": "El catálogo añade la plantilla diagnosticErrorWithoutPosition, que se escribe sin marcador.",
    "justificacion": "Un diagnóstico de ejecución que el anfitrión detecta sin sitio en la fuente necesitaba una línea de plantilla sin posición.",
    "revisado_por": "César Antonio Gutiérrez Contreras"
  },
  "sujetos": [
    "cli"
  ],
  "resumen": "Catálogo bilingüe de toda la prosa de la CLI.",
  "depende_de": [
    {
      "id": "TOOL.CLI.CONVENTIONS",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "usa"
    },
    {
      "id": "DIAG.MESSAGES",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "usa"
    }
  ],
  "titulo_en": "CLI messages",
  "revisado_por": [
    "César Antonio Gutiérrez Contreras"
  ]
}
---

# Mensajes de la CLI

```definicion
{
  "id": "D1",
  "termino": "cliMessages",
  "texto": "Plantillas bilingües de la CLI con argumentos tipados. lexema no se traduce nunca; numero se escribe en decimal; texto es prosa ya presentada en el idioma de interfaz.",
  "valor": {
    "usageLine": {
      "mensajes": {
        "es": "Uso: pseudo <orden> [opciones] <archivo>...",
        "en": "Usage: pseudo <command> [options] <file>..."
      },
      "argumentos": [],
      "tipos_argumentos": {}
    },
    "helpCommands": {
      "mensajes": {
        "es": "Órdenes: comprobar (check), ejecutar (run), compilar (build), formatear (format), traducir (translate), ri (ir), bloquear (lock), preferencias (preferences), lsp, dap, mcp",
        "en": "Commands: check (comprobar), run (ejecutar), build (compilar), format (formatear), translate (traducir), ir (ri), lock (bloquear), preferences (preferencias), lsp, dap, mcp"
      },
      "argumentos": [],
      "tipos_argumentos": {}
    },
    "helpOptions": {
      "mensajes": {
        "es": "Opciones: --ayuda (--help), --idioma (--language), --vocabulario (--vocabulary), --traza (--trace), --semilla (--seed), --profundidad (--depth), --sentencias (--statements), --celdas (--cells), --salida (--output), --proyecto (--project), --entrada (--entry), --json",
        "en": "Options: --help (--ayuda), --language (--idioma), --vocabulary (--vocabulario), --trace (--traza), --seed (--semilla), --depth (--profundidad), --statements (--sentencias), --cells (--celdas), --output (--salida), --project (--proyecto), --entry (--entrada), --json"
      },
      "argumentos": [],
      "tipos_argumentos": {}
    },
    "missingCommand": {
      "mensajes": {
        "es": "pseudo: falta la orden; use pseudo --ayuda",
        "en": "pseudo: missing command; use pseudo --help"
      },
      "argumentos": [],
      "tipos_argumentos": {}
    },
    "unknownCommand": {
      "mensajes": {
        "es": "pseudo: orden desconocida «{command}»",
        "en": "pseudo: unknown command '{command}'"
      },
      "argumentos": [
        "command"
      ],
      "tipos_argumentos": {
        "command": "lexema"
      }
    },
    "unknownOption": {
      "mensajes": {
        "es": "pseudo: opción desconocida «{option}»",
        "en": "pseudo: unknown option '{option}'"
      },
      "argumentos": [
        "option"
      ],
      "tipos_argumentos": {
        "option": "lexema"
      }
    },
    "invalidOptionValue": {
      "mensajes": {
        "es": "pseudo: valor no válido «{value}» para {option}",
        "en": "pseudo: invalid value '{value}' for {option}"
      },
      "argumentos": [
        "value",
        "option"
      ],
      "tipos_argumentos": {
        "value": "lexema",
        "option": "lexema"
      }
    },
    "missingInput": {
      "mensajes": {
        "es": "pseudo: falta el archivo de entrada",
        "en": "pseudo: missing input file"
      },
      "argumentos": [],
      "tipos_argumentos": {}
    },
    "buildSucceeded": {
      "mensajes": {
        "es": "pseudo: ejecutable generado: {path}",
        "en": "pseudo: executable generated: {path}"
      },
      "argumentos": [
        "path"
      ],
      "tipos_argumentos": {
        "path": "lexema"
      }
    },
    "linkerFailed": {
      "mensajes": {
        "es": "pseudo: el enlace del ejecutable falló",
        "en": "pseudo: linking the executable failed"
      },
      "argumentos": [],
      "tipos_argumentos": {}
    },
    "linkerCacheUnavailable": {
      "mensajes": {
        "es": "pseudo: no se puede obtener el enlazador incluido: no hay carpeta de caché del usuario",
        "en": "pseudo: cannot obtain the bundled linker: no user cache directory"
      },
      "argumentos": [],
      "tipos_argumentos": {}
    },
    "linkerDownloadFailed": {
      "mensajes": {
        "es": "pseudo: no se puede obtener el enlazador incluido: falló la descarga de {url}",
        "en": "pseudo: cannot obtain the bundled linker: the download of {url} failed"
      },
      "argumentos": [
        "url"
      ],
      "tipos_argumentos": {
        "url": "lexema"
      }
    },
    "linkerChecksumMismatch": {
      "mensajes": {
        "es": "pseudo: no se puede obtener el enlazador incluido: la suma SHA-256 de {url} no coincide",
        "en": "pseudo: cannot obtain the bundled linker: the SHA-256 checksum of {url} does not match"
      },
      "argumentos": [
        "url"
      ],
      "tipos_argumentos": {
        "url": "lexema"
      }
    },
    "nativeTargetUnavailable": {
      "mensajes": {
        "es": "pseudo: el destino nativo {target} no está disponible; destinos admitidos: {targets}",
        "en": "pseudo: native target {target} is unavailable; supported targets: {targets}"
      },
      "argumentos": [
        "target",
        "targets"
      ],
      "tipos_argumentos": {
        "target": "lexema",
        "targets": "lexema"
      }
    },
    "nativeTargetRuntimeMissing": {
      "mensajes": {
        "es": "pseudo: este binario pseudo no incluye el runtime del destino {target}",
        "en": "pseudo: this pseudo binary does not include the runtime for target {target}"
      },
      "argumentos": [
        "target"
      ],
      "tipos_argumentos": {
        "target": "lexema"
      }
    },
    "unreadableInput": {
      "mensajes": {
        "es": "pseudo: no se puede leer {path}",
        "en": "pseudo: cannot read {path}"
      },
      "argumentos": [
        "path"
      ],
      "tipos_argumentos": {
        "path": "lexema"
      }
    },
    "missingEntry": {
      "mensajes": {
        "es": "pseudo: falta la entrada del proyecto (--entrada)",
        "en": "pseudo: missing project entry (--entry)"
      },
      "argumentos": [],
      "tipos_argumentos": {}
    },
    "projectError": {
      "mensajes": {
        "es": "{path}: error de proyecto [{code}]",
        "en": "{path}: project error [{code}]"
      },
      "argumentos": [
        "path",
        "code"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "code": "lexema"
      }
    },
    "manifestError": {
      "mensajes": {
        "es": "{path}:{line}:{column}: error de manifiesto: {field} [{code}]",
        "en": "{path}:{line}:{column}: manifest error: {field} [{code}]"
      },
      "argumentos": [
        "path",
        "line",
        "column",
        "field",
        "code"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "column": "numero",
        "field": "lexema",
        "code": "lexema"
      }
    },
    "lockMismatch": {
      "mensajes": {
        "es": "pseudo: el lock no coincide con el proyecto [{code}]",
        "en": "pseudo: the lock does not match the project [{code}]"
      },
      "argumentos": [
        "code"
      ],
      "tipos_argumentos": {
        "code": "lexema"
      }
    },
    "lockWritten": {
      "mensajes": {
        "es": "pseudo: lock escrito: {path}",
        "en": "pseudo: lock written: {path}"
      },
      "argumentos": [
        "path"
      ],
      "tipos_argumentos": {
        "path": "lexema"
      }
    },
    "unwritableOutput": {
      "mensajes": {
        "es": "pseudo: no se puede escribir {path}",
        "en": "pseudo: cannot write {path}"
      },
      "argumentos": [
        "path"
      ],
      "tipos_argumentos": {
        "path": "lexema"
      }
    },
    "diagnosticError": {
      "mensajes": {
        "es": "{path}:{line}:{column}: error: {message} [{code}]",
        "en": "{path}:{line}:{column}: error: {message} [{code}]"
      },
      "argumentos": [
        "path",
        "line",
        "column",
        "message",
        "code"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "column": "numero",
        "message": "texto",
        "code": "lexema"
      }
    },
    "diagnosticErrorWithoutPosition": {
      "mensajes": {
        "es": "{path}: error: {message} [{code}]",
        "en": "{path}: error: {message} [{code}]"
      },
      "argumentos": [
        "path",
        "message",
        "code"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "message": "texto",
        "code": "lexema"
      }
    },
    "diagnosticWarning": {
      "mensajes": {
        "es": "{path}:{line}:{column}: advertencia: {message} [{code}]",
        "en": "{path}:{line}:{column}: warning: {message} [{code}]"
      },
      "argumentos": [
        "path",
        "line",
        "column",
        "message",
        "code"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "column": "numero",
        "message": "texto",
        "code": "lexema"
      }
    },
    "diagnosticInfo": {
      "mensajes": {
        "es": "{path}:{line}:{column}: información: {message} [{code}]",
        "en": "{path}:{line}:{column}: info: {message} [{code}]"
      },
      "argumentos": [
        "path",
        "line",
        "column",
        "message",
        "code"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "column": "numero",
        "message": "texto",
        "code": "lexema"
      }
    },
    "inputExhausted": {
      "mensajes": {
        "es": "{path}: la entrada estándar terminó mientras el programa esperaba un valor",
        "en": "{path}: standard input ended while the program was waiting for a value"
      },
      "argumentos": [
        "path"
      ],
      "tipos_argumentos": {
        "path": "lexema"
      }
    },
    "preferenceSaved": {
      "mensajes": {
        "es": "pseudo: idioma de interfaz guardado: {language}",
        "en": "pseudo: interface language saved: {language}"
      },
      "argumentos": [
        "language"
      ],
      "tipos_argumentos": {
        "language": "lexema"
      }
    },
    "traceStatementEntered": {
      "mensajes": {
        "es": "{path}:{line}  entra en sentencia  {source}",
        "en": "{path}:{line}  enters statement  {source}"
      },
      "argumentos": [
        "path",
        "line",
        "source"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "source": "lexema"
      }
    },
    "traceStatementExited": {
      "mensajes": {
        "es": "{path}:{line}  sale de sentencia  {source}",
        "en": "{path}:{line}  exits statement  {source}"
      },
      "argumentos": [
        "path",
        "line",
        "source"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "source": "lexema"
      }
    },
    "traceDecisionAffirmative": {
      "mensajes": {
        "es": "{path}:{line}  decisión  rama afirmativa",
        "en": "{path}:{line}  decision  affirmative branch"
      },
      "argumentos": [
        "path",
        "line"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero"
      }
    },
    "traceDecisionNegative": {
      "mensajes": {
        "es": "{path}:{line}  decisión  rama negativa",
        "en": "{path}:{line}  decision  negative branch"
      },
      "argumentos": [
        "path",
        "line"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero"
      }
    },
    "traceDecisionCase": {
      "mensajes": {
        "es": "{path}:{line}  decisión  caso {index}",
        "en": "{path}:{line}  decision  case {index}"
      },
      "argumentos": [
        "path",
        "line",
        "index"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "index": "numero"
      }
    },
    "traceDecisionDefault": {
      "mensajes": {
        "es": "{path}:{line}  decisión  rama por omisión",
        "en": "{path}:{line}  decision  default branch"
      },
      "argumentos": [
        "path",
        "line"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero"
      }
    },
    "traceDecisionNone": {
      "mensajes": {
        "es": "{path}:{line}  decisión  ningún caso",
        "en": "{path}:{line}  decision  no case"
      },
      "argumentos": [
        "path",
        "line"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero"
      }
    },
    "traceCall": {
      "mensajes": {
        "es": "{path}:{line}  llama a {name}",
        "en": "{path}:{line}  calls {name}"
      },
      "argumentos": [
        "path",
        "line",
        "name"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "name": "lexema"
      }
    },
    "traceReturn": {
      "mensajes": {
        "es": "{path}:{line}  vuelve de {name}",
        "en": "{path}:{line}  returns from {name}"
      },
      "argumentos": [
        "path",
        "line",
        "name"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "name": "lexema"
      }
    },
    "traceOutput": {
      "mensajes": {
        "es": "{path}:{line}  escribe  {text}",
        "en": "{path}:{line}  writes  {text}"
      },
      "argumentos": [
        "path",
        "line",
        "text"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "text": "lexema"
      }
    },
    "traceInputRequested": {
      "mensajes": {
        "es": "{path}:{line}  pide un valor",
        "en": "{path}:{line}  requests a value"
      },
      "argumentos": [
        "path",
        "line"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero"
      }
    },
    "traceInputReceived": {
      "mensajes": {
        "es": "{path}:{line}  recibe  {text}",
        "en": "{path}:{line}  receives  {text}"
      },
      "argumentos": [
        "path",
        "line",
        "text"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "text": "lexema"
      }
    },
    "traceFailure": {
      "mensajes": {
        "es": "{path}:{line}  falla  {code}",
        "en": "{path}:{line}  fails  {code}"
      },
      "argumentos": [
        "path",
        "line",
        "code"
      ],
      "tipos_argumentos": {
        "path": "lexema",
        "line": "numero",
        "code": "lexema"
      }
    }
  }
}
```

```regla
{
  "id": "R1",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Toda la prosa de la CLI (ayuda, errores de uso, errores operativos, líneas de diagnóstico, progreso y narración de --traza) sale del catálogo D1, en el idioma de interfaz. Ningún literal destinado a una persona vive en el código. Cada plantilla existe en español e inglés con los mismos argumentos.",
  "verificacion": [
    "C1",
    "C2"
  ]
}
```

```caso
{
  "id": "C1",
  "regla": "R1",
  "perfiles": [
    "es"
  ],
  "origen": "derivado",
  "operacion": "cli",
  "espera": {
    "codigo_salida": 0,
    "salida": "Usage: pseudo <command> [options] <file>...\nCommands: check (comprobar), run (ejecutar), build (compilar), format (formatear), translate (traducir), ir (ri), lock (bloquear), preferences (preferencias), lsp, dap, mcp\nOptions: --help (--ayuda), --language (--idioma), --vocabulary (--vocabulario), --trace (--traza), --seed (--semilla), --depth (--profundidad), --statements (--sentencias), --cells (--celdas), --output (--salida), --project (--proyecto), --entry (--entrada), --json\n",
    "salida_error": ""
  },
  "cli": {
    "argumentos": [
      "--ayuda",
      "--idioma",
      "en"
    ],
    "entorno": {}
  }
}
```

```caso
{
  "id": "C2",
  "regla": "R1",
  "perfiles": [
    "es"
  ],
  "origen": "derivado",
  "operacion": "cli",
  "espera": {
    "codigo_salida": 3,
    "salida": "",
    "salida_error": "pseudo: cannot read falta.pseudo\n"
  },
  "cli": {
    "argumentos": [
      "comprobar",
      "--idioma",
      "en",
      "falta.pseudo"
    ],
    "entorno": {}
  }
}
```

```regla
{
  "id": "R2",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Los fragmentos de programa citados en la prosa conservan los lexemas del archivo y la salida del programa nunca se traduce: un argumento lexema se escribe tal como aparece en la fuente o en la salida.",
  "verificacion": [
    "C3"
  ]
}
```

```caso
{
  "id": "C3",
  "regla": "R2",
  "perfiles": [
    "es"
  ],
  "origen": "derivado",
  "operacion": "cli",
  "espera": {
    "codigo_salida": 0,
    "salida": "Verdadero\n",
    "salida_error": ""
  },
  "cli": {
    "argumentos": [
      "ejecutar",
      "--idioma",
      "en",
      "p.pseudo"
    ],
    "entorno": {},
    "archivos": {
      "p.pseudo": "Algoritmo P\nEscribir Verdadero;\nFinAlgoritmo\n"
    }
  }
}
```

```regla
{
  "id": "R3",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Cada diagnóstico de texto de la CLI se escribe como su línea de plantilla seguida de un marcador de dos líneas, que no se traduce: «    {n} | {fuente}» y «{5 + dígitos(n) espacios}| {k espacios}^». n es el número decimal, sin relleno, de la línea donde empieza el tramo; fuente es el texto de esa línea sin su fin de línea y solo se muestra esa línea aunque el tramo cruce varias; k es la columna de inicio menos uno medida sobre la fuente con cada tabulador expandido a cuatro espacios. Si la línea expandida supera 80 columnas se muestra una ventana de 80 columnas centrada en la marca cuando es posible, y cada extremo recortado sustituye su última columna visible por «…». Si el diagnóstico no pertenece a ninguna línea de la fuente, o la fuente no está disponible, solo se escribe la línea de plantilla. Un diagnóstico sin posición en la fuente se escribe con diagnosticErrorWithoutPosition y sin marcador. La salida --json no cambia.",
  "verificacion": [
    "C4",
    "C5",
    "C6"
  ]
}
```

```caso
{
  "id": "C4",
  "regla": "R3",
  "perfiles": [
    "es"
  ],
  "origen": "derivado",
  "operacion": "cli",
  "espera": {
    "codigo_salida": 1,
    "salida": "p.pseudo:2:11: error: Se esperaba un punto y coma al final de la sentencia [missingStatementTerminator]\n    2 | Escribir 1\n      |           ^\n",
    "salida_error": ""
  },
  "cli": {
    "argumentos": [
      "comprobar",
      "p.pseudo"
    ],
    "entorno": {},
    "archivos": {
      "p.pseudo": "Algoritmo P\nEscribir 1\nFinAlgoritmo\n"
    }
  }
}
```

```caso
{
  "id": "C5",
  "regla": "R3",
  "perfiles": [
    "es"
  ],
  "origen": "derivado",
  "operacion": "cli",
  "espera": {
    "codigo_salida": 1,
    "salida": "p.pseudo:2:12: error: Se esperaba un punto y coma al final de la sentencia [missingStatementTerminator]\n    2 |     Escribir 1\n      |               ^\n",
    "salida_error": ""
  },
  "cli": {
    "argumentos": [
      "comprobar",
      "p.pseudo"
    ],
    "entorno": {},
    "archivos": {
      "p.pseudo": "Algoritmo P\n\tEscribir 1\nFinAlgoritmo\n"
    }
  }
}
```

```caso
{
  "id": "C6",
  "regla": "R3",
  "perfiles": [
    "es"
  ],
  "origen": "derivado",
  "operacion": "cli",
  "espera": {
    "codigo_salida": 1,
    "salida": "p.pseudo:2:112: error: Se esperaba un punto y coma al final de la sentencia [missingStatementTerminator]\n    2 | …aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n      |                                                                                 ^\n",
    "salida_error": ""
  },
  "cli": {
    "argumentos": [
      "comprobar",
      "p.pseudo"
    ],
    "entorno": {},
    "archivos": {
      "p.pseudo": "Algoritmo P\nEscribir \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\nFinAlgoritmo\n"
    }
  }
}
```
