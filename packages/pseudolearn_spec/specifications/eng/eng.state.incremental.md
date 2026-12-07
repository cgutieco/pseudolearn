---
{
  "formato": "see/1",
  "id": "ENG.STATE.INCREMENTAL",
  "titulo": "Estado incremental",
  "dominio": "motor",
  "estado": "estable",
  "version": "1.1.0",
  "duenos": [
    "responsable-motor"
  ],
  "sujetos": [
    "engine"
  ],
  "resumen": "Cambios de estado por evento y consulta de eventos pasados.",
  "depende_de": [
    {
      "id": "ENG.STATE.SNAPSHOT",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "usa"
    }
  ],
  "titulo_en": "Incremental state",
  "cambio": {
    "clase": "aclaracion",
    "impacto_usuarios": "Un cambio de estado también puede retirar un objeto cuando la vista deja de alcanzarlo, y consultar un evento pasado devuelve los mismos objetos que en su momento aunque la memoria se haya recuperado después.",
    "impacto_implementaciones": "Los cambios de objetos incluyen retiradas, y la consulta retrospectiva debe calcular objetos sobre la vista publicada y no sobre los bloques que el montón reconstruido conserve; un sujeto que liste memoria no recuperada falla C1 o C2.",
    "justificacion": "ENG.STATE.SNAPSHOT 1.1.0 precisa que objetos es el cierre de la vista publicada. C1 esperaba un arreglo al que ningún marco publicado hacía referencia, y faltaba un caso que fijara la consulta retrospectiva cuando el montón tiene memoria sin recuperar.",
    "revisado_por": "César Antonio Gutiérrez Contreras"
  },
  "revisado_por": [
    "César Antonio Gutiérrez Contreras"
  ]
}
---

# Estado incremental

```regla
{
  "id": "R1",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Cada evento puede llevar el cambio de estado respecto del evento anterior: variables escritas, celdas y campos modificados, objetos que entran en la vista o dejan de ser alcanzables desde ella y marcos apilados o retirados.",
  "verificacion": [
    "P1"
  ]
}
```

```propiedad
{
  "id": "P1",
  "regla": "R1",
  "generador": {
    "programas": "casos trace del corpus"
  },
  "propiedad": "Cada cambio menciona solo elementos cuyo valor difiere entre los estados consecutivos.",
  "oraculo": "Diferencia calculada entre las vistas completas de ENG.STATE.SNAPSHOT.",
  "justificacion": "La ejecuta el sujeto engine en R5."
}
```

```regla
{
  "id": "R2",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "El estado reconstruido acumulando los cambios desde el inicio es igual al estado completo en todo evento.",
  "verificacion": [
    "P2"
  ]
}
```

```propiedad
{
  "id": "P2",
  "regla": "R2",
  "generador": {
    "programas": "casos trace del corpus y programas generados con arreglos, objetos y llamadas"
  },
  "propiedad": "Para todo evento k, aplicar los cambios 0..k al estado inicial produce la vista completa del evento k.",
  "oraculo": "Vista completa de ENG.STATE.SNAPSHOT.",
  "justificacion": "La ejecuta el sujeto engine en R5."
}
```

```regla
{
  "id": "R3",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Consultar el estado de un evento pasado, una vez avanzada la ejecución, da el mismo resultado que haberlo consultado en su momento.",
  "verificacion": [
    "C1",
    "C2",
    "P3"
  ]
}
```

```caso
{
  "id": "C1",
  "regla": "R3",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "3\n",
    "terminacion": "completed",
    "estado_en": {
      "evento": 2,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "a": {
                "ref": 1
              }
            }
          }
        ],
        "objetos": {
          "1": {
            "arreglo": {
              "dimensiones": [
                1
              ],
              "celdas": [
                {
                  "sin_valor": true
                }
              ]
            }
          }
        }
      }
    }
  },
  "programa": "Algoritmo P\nDimension a[1] Como Entero;\na[0] <- 3;\nEscribir a[0];\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```propiedad
{
  "id": "P3",
  "regla": "R3",
  "generador": {
    "programas": "casos trace del corpus",
    "consultas": "cada evento después de terminar"
  },
  "propiedad": "La vista consultada al final para el evento k es igual a la vista entregada en el evento k.",
  "oraculo": "Vistas registradas durante la ejecución observada.",
  "justificacion": "La ejecuta el sujeto engine en R5."
}
```

```caso
{
  "id": "C2",
  "regla": "R3",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "api",
  "api": {
    "calls": [
      {
        "operation": "create_analysis",
        "arguments": {}
      },
      {
        "operation": "start",
        "arguments": {
          "observe": "events",
          "seed": 42
        },
        "resource_from": 0
      },
      {
        "operation": "advance",
        "arguments": {
          "batch_size": 1000
        },
        "resource_from": 1
      },
      {
        "operation": "query_state",
        "arguments": {
          "event": 10
        },
        "resource_from": 1
      }
    ]
  },
  "espera": {
    "api": {
      "results": [
        {
          "value": {}
        },
        {
          "value": {}
        },
        {
          "value": {
            "termination": {
              "kind": "completed"
            }
          }
        },
        {
          "value": {
            "marcos": [
              {
                "unidad": "P",
                "variables": {
                  "i": {
                    "valor": "2"
                  },
                  "a": {
                    "ref": 2
                  }
                }
              }
            ],
            "objetos": {
              "2": {
                "arreglo": {
                  "dimensiones": [
                    2
                  ],
                  "celdas": [
                    {
                      "valor": "2"
                    },
                    {
                      "sin_valor": true
                    }
                  ]
                }
              }
            }
          }
        }
      ]
    }
  },
  "sujetos": [
    "engine"
  ],
  "programa": "Algoritmo P\nPara i <- 1 Hasta 3 Con Paso 1 Hacer\nDimension a[2] Como Entero;\na[0] <- i;\nFinPara\nEscribir 1;\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```
