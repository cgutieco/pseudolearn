---
{
  "formato": "see/1",
  "id": "ENG.STATE.SNAPSHOT",
  "titulo": "Estado observable",
  "dominio": "motor",
  "estado": "estable",
  "version": "1.1.0",
  "duenos": [
    "responsable-motor"
  ],
  "sujetos": [
    "engine"
  ],
  "resumen": "Máquina nocional de marcos, variables, arreglos y objetos.",
  "depende_de": [
    {
      "id": "ENG.TRACE.EVENTS",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "usa"
    },
    {
      "id": "MEM.IDENTITY",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "usa"
    },
    {
      "id": "LANG.IO.VALUE-FORMAT",
      "version": ">=1.0.0, <2.0.0",
      "tipo": "usa"
    }
  ],
  "titulo_en": "Observable state",
  "cambio": {
    "clase": "aclaracion",
    "impacto_usuarios": "La vista de estado deja de listar objetos que ningún valor publicado alcanza, como los que el programa ya abandonó o los elementos retenidos en un canal, y su contenido ya no cambia con el límite de celdas ni con el momento en que se recupera la memoria.",
    "impacto_implementaciones": "Un sujeto debe calcular objetos como el cierre de las referencias publicadas en la vista, partiendo de los marcos de la tarea en ejecución, y presentar las claves en orden creciente de identidad; uno que liste los bloques aún no recuperados falla C7 a C10. El destino de un parámetro por referencia se publica también cuando es una celda o un campo y cuando el parámetro se llama igual que la variable que recibe.",
    "justificacion": "D1 ya exigía identidades alcanzables desde los marcos, pero no decía desde qué valores ni qué hacer con los canales, y C2 esperaba un arreglo al que ningún marco publicado hacía referencia. Además, la vista dependía de la recuperación de memoria, lo que MEM.MANAGED.UNOBSERVABLE prohíbe.",
    "revisado_por": "César Antonio Gutiérrez Contreras"
  },
  "revisado_por": [
    "César Antonio Gutiérrez Contreras"
  ]
}
---

# Estado observable

```definicion
{
  "id": "D1",
  "termino": "vista de estado",
  "texto": "Objeto con marcos y objetos. marcos lista los marcos activos de la tarea en ejecución del exterior al interior; cada uno tiene unidad (nombre del algoritmo, del subprograma o Clase.método), receptor para métodos y variables por nombre, incluidos los parámetros. Un valor es {valor: representación de LANG.IO.VALUE-FORMAT}, {sin_valor: true}, {ref: identidad} para arreglos y objetos o {alias: destino} para un parámetro por referencia, cuyo destino es {marco, variable}, {ref, indice}, con indice como posición desde cero en las celdas por filas, o {ref, campo}. objetos asocia exactamente cada identidad alcanzable desde la vista publicada con {clase, campos} o {arreglo: {dimensiones, celdas}}, celdas en orden por filas. La vista publicada parte de las variables y los receptores de esos marcos y de los destinos de alias, y sigue solo las referencias {ref} que la propia vista publica en campos, celdas y elementos o entradas de colección; los elementos retenidos en un canal no forman parte de ella. Las claves de objetos aparecen en orden creciente de identidad."
}
```

```regla
{
  "id": "R1",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "El estado en un evento es el de la máquina nocional inmediatamente después de producirse ese evento, con la forma de D1. Contiene todos los marcos activos y sus variables declaradas.",
  "verificacion": [
    "C1"
  ]
}
```

```caso
{
  "id": "C1",
  "regla": "R1",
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
      "evento": 3,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "x": {
                "valor": "3"
              }
            }
          }
        ],
        "objetos": {}
      }
    }
  },
  "programa": "Algoritmo P\nDefinir x Como Entero <- 0;\nx <- 3;\nEscribir x;\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```regla
{
  "id": "R2",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Una variable declarada y nunca asignada aparece con sin_valor; el estado nunca inventa un valor por defecto.",
  "verificacion": [
    "C2"
  ]
}
```

```caso
{
  "id": "C2",
  "regla": "R2",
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
              "x": {
                "sin_valor": true
              }
            }
          }
        ],
        "objetos": {}
      }
    }
  },
  "programa": "Algoritmo P\nDefinir x Como Entero;\nx <- 3;\nEscribir x;\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```regla
{
  "id": "R3",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Un arreglo aparece en objetos con sus dimensiones y todas sus celdas; una celda sin asignar aparece con sin_valor.",
  "verificacion": [
    "C3"
  ]
}
```

```caso
{
  "id": "C3",
  "regla": "R3",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "",
    "terminacion": "completed",
    "estado_en": {
      "evento": 3,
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
                2
              ],
              "celdas": [
                {
                  "valor": "5"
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
  },
  "programa": "Algoritmo P\nDimension a[2] Como Entero;\na[0] <- 5;\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```regla
{
  "id": "R4",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Los objetos alcanzables forman un grafo identificado por MEM.IDENTITY; un ciclo aparece una sola vez como referencias entre identidades.",
  "verificacion": [
    "C4"
  ]
}
```

```caso
{
  "id": "C4",
  "regla": "R4",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "",
    "terminacion": "completed",
    "estado_en": {
      "evento": 3,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "n": {
                "ref": 1
              }
            }
          }
        ],
        "objetos": {
          "1": {
            "clase": "Nodo",
            "campos": {
              "siguiente": {
                "ref": 1
              }
            }
          }
        }
      }
    }
  },
  "programa": "Clase Nodo\nPublico Definir siguiente Como Nodo;\nFinClase\nAlgoritmo P\nDefinir n Como Nodo <- Nuevo Nodo();\nn.siguiente <- n;\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```regla
{
  "id": "R5",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Un parámetro por referencia aparece como alias de su destino y no como copia de su valor.",
  "verificacion": [
    "C5",
    "C11",
    "C12",
    "C13"
  ]
}
```

```caso
{
  "id": "C5",
  "regla": "R5",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "",
    "terminacion": "completed",
    "estado_en": {
      "evento": 6,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "x": {
                "valor": "1"
              }
            }
          },
          {
            "unidad": "inc",
            "variables": {
              "v": {
                "alias": {
                  "marco": 0,
                  "variable": "x"
                }
              }
            }
          }
        ],
        "objetos": {}
      }
    }
  },
  "programa": "SubProceso inc(v Como Entero Por Referencia)\nv <- v + 1;\nFinSubProceso\nAlgoritmo P\nDefinir x Como Entero <- 0;\nx <- 1;\ninc(x);\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```caso
{
  "id": "C11",
  "regla": "R5",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "",
    "terminacion": "completed",
    "estado_en": {
      "evento": 6,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "a": {
                "ref": 1
              }
            }
          },
          {
            "unidad": "fijar",
            "variables": {
              "v": {
                "alias": {
                  "ref": 1,
                  "indice": 2
                }
              }
            }
          }
        ],
        "objetos": {
          "1": {
            "arreglo": {
              "dimensiones": [
                2,
                2
              ],
              "celdas": [
                {
                  "sin_valor": true
                },
                {
                  "sin_valor": true
                },
                {
                  "valor": "4"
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
  },
  "programa": "SubProceso fijar(v Como Entero Por Referencia)\nv <- 9;\nFinSubProceso\nAlgoritmo P\nDimension a[2, 2] Como Entero;\na[1, 0] <- 4;\nfijar(a[1, 0]);\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```caso
{
  "id": "C12",
  "regla": "R5",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "",
    "terminacion": "completed",
    "estado_en": {
      "evento": 6,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "c": {
                "ref": 1
              }
            }
          },
          {
            "unidad": "fijar",
            "variables": {
              "v": {
                "alias": {
                  "ref": 1,
                  "campo": "valor"
                }
              }
            }
          }
        ],
        "objetos": {
          "1": {
            "clase": "C",
            "campos": {
              "valor": {
                "valor": "4"
              }
            }
          }
        }
      }
    }
  },
  "programa": "Clase C\nPublico Definir valor Como Entero;\nFinClase\nSubProceso fijar(v Como Entero Por Referencia)\nv <- 9;\nFinSubProceso\nAlgoritmo P\nDefinir c Como C <- Nuevo C();\nc.valor <- 4;\nfijar(c.valor);\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```caso
{
  "id": "C13",
  "regla": "R5",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "",
    "terminacion": "completed",
    "estado_en": {
      "evento": 6,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "x": {
                "valor": "1"
              }
            }
          },
          {
            "unidad": "inc",
            "variables": {
              "x": {
                "alias": {
                  "marco": 0,
                  "variable": "x"
                }
              }
            }
          }
        ],
        "objetos": {}
      }
    }
  },
  "programa": "SubProceso inc(x Como Entero Por Referencia)\nx <- x + 1;\nFinSubProceso\nAlgoritmo P\nDefinir x Como Entero <- 0;\nx <- 1;\ninc(x);\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```regla
{
  "id": "R6",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "El marco de un método muestra su receptor.",
  "verificacion": [
    "C6"
  ]
}
```

```caso
{
  "id": "C6",
  "regla": "R6",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "",
    "terminacion": "completed",
    "estado_en": {
      "evento": 5,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "c": {
                "ref": 1
              }
            }
          },
          {
            "unidad": "C.poner",
            "variables": {
              "cantidad": {
                "valor": "4"
              }
            },
            "receptor": {
              "ref": 1
            }
          }
        ],
        "objetos": {
          "1": {
            "clase": "C",
            "campos": {
              "valor": {
                "valor": "4"
              }
            }
          }
        }
      }
    }
  },
  "programa": "Clase C\nPublico Definir valor Como Entero;\nMetodo poner(cantidad Como Entero)\nEste.valor <- cantidad;\nFinMetodo\nFinClase\nAlgoritmo P\nDefinir c Como C <- Nuevo C();\nc.poner(4);\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```regla
{
  "id": "R7",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Una vista de estado es inmutable: avanzar la ejecución no modifica una vista ya entregada.",
  "verificacion": [
    "P1"
  ]
}
```

```propiedad
{
  "id": "P1",
  "regla": "R7",
  "generador": {
    "programas": "casos trace del corpus",
    "consultas": "cada evento"
  },
  "propiedad": "Una vista entregada en el evento k es igual antes y después de avanzar hasta el final.",
  "oraculo": "Copia profunda de la vista en el momento de entregarla.",
  "justificacion": "La ejecuta el sujeto engine en R5."
}
```

```regla
{
  "id": "R8",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "objetos contiene solo identidades alcanzables desde la vista publicada de D1: una identidad que ningún valor publicado alcanza no aparece aunque su memoria siga sin recuperarse, y un elemento retenido solo por un canal tampoco. El contenido de la vista no depende del límite de celdas ni de cuándo ni si se recupera memoria.",
  "verificacion": [
    "C7",
    "C8",
    "C9",
    "C10"
  ]
}
```

```caso
{
  "id": "C7",
  "regla": "R8",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "1\n",
    "terminacion": "completed",
    "estado_en": {
      "evento": 3,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "c": {
                "ref": 2
              }
            }
          }
        ],
        "objetos": {
          "2": {
            "clase": "C",
            "campos": {
              "valor": {
                "sin_valor": true
              }
            }
          }
        }
      }
    }
  },
  "programa": "Clase C\nPublico Definir valor Como Entero;\nFinClase\nAlgoritmo P\nDefinir c Como C <- Nuevo C();\nc <- Nuevo C();\nEscribir 1;\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```caso
{
  "id": "C8",
  "regla": "R8",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "1\n",
    "terminacion": "completed",
    "estado_en": {
      "evento": 10,
      "estado": {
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
  },
  "programa": "Algoritmo P\nPara i <- 1 Hasta 3 Con Paso 1 Hacer\nDimension a[2] Como Entero;\na[0] <- i;\nFinPara\nEscribir 1;\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```caso
{
  "id": "C9",
  "regla": "R8",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "limites": {
    "celdas": 4
  },
  "espera": {
    "salida": "1\n",
    "terminacion": "completed",
    "estado_en": {
      "evento": 10,
      "estado": {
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
  },
  "programa": "Algoritmo P\nPara i <- 1 Hasta 3 Con Paso 1 Hacer\nDimension a[2] Como Entero;\na[0] <- i;\nFinPara\nEscribir 1;\nFinAlgoritmo\n",
  "perfil_base": "es"
}
```

```caso
{
  "id": "C10",
  "regla": "R8",
  "perfiles": [
    "es",
    "en"
  ],
  "origen": "derivado",
  "operacion": "trace",
  "espera": {
    "salida": "1\n",
    "terminacion": "completed",
    "estado_en": {
      "evento": 10,
      "estado": {
        "marcos": [
          {
            "unidad": "P",
            "variables": {
              "buzon": {
                "canal": {
                  "identidad": 1,
                  "capacidad": 1,
                  "abierto": true,
                  "en_cola": 1
                }
              },
              "valores": {
                "ref": 2
              }
            }
          }
        ],
        "objetos": {
          "2": {
            "vector": {
              "longitud": 1,
              "elementos": [
                {
                  "valor": "7"
                }
              ]
            }
          }
        }
      }
    }
  },
  "programas": {
    "es": "Algoritmo P\nDefinir buzon Como Canal<Inmutable<Vector<Entero>>> <- Canal(1);\nDefinir valores Como Vector<Entero> <- Vector();\nvalores.Agregar(7);\nAguardar buzon.Enviar(Instantanea(valores));\nEscribir 1;\nFinAlgoritmo\n",
    "en": "algorithm P\ndefine buzon as channel<immutable<vector<integer>>> <- channel(1);\ndefine valores as vector<integer> <- vector();\nvalores.append(7);\nawait buzon.send(snapshot(valores));\nwrite 1;\nendAlgorithm\n"
  }
}
```
