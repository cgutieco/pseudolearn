---
{
  "formato": "see/1",
  "id": "DIAG.MODEL",
  "titulo": "Modelo de diagnóstico",
  "dominio": "lenguaje",
  "estado": "estable",
  "version": "1.1.0",
  "duenos": [
    "responsable-lenguaje"
  ],
  "sujetos": [
    "engine"
  ],
  "resumen": "Modelo de diagnóstico.",
  "edicion": {
    "introducida_en": "2027"
  },
  "depende_de": [],
  "cambio": {
    "clase": "aclaracion",
    "impacto_usuarios": "Ninguno; los diagnósticos no cambian.",
    "impacto_implementaciones": "Ninguno; un motor ya informaba la clase interna en sus fallos internos.",
    "justificacion": "DIAG.CATALOG ya asignaba la clase interna al fallo interno del motor, pero R1 enumeraba solo las otras cuatro.",
    "revisado_por": "César Antonio Gutiérrez Contreras"
  },
  "revisado_por": [
    "César Antonio Gutiérrez Contreras"
  ]
}
---

# Modelo de diagnóstico

```regla
{
  "id": "R1",
  "fuerza": "DEBE",
  "clase": "semantica",
  "texto": "Un diagnóstico contiene código estable, clase léxica/sintáctica/semántica/ejecución/interna, severidad, tramo principal, tramos relacionados y argumentos tipados de lexema/token/tipo/término/número. No contiene texto de mensaje ni idioma. Lexema conserva texto del usuario; tokens y tipos se resuelven con vocabulario, términos con idioma de interfaz. Los tramos proceden de la fuente original.",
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
    "es",
    "en"
  ],
  "programas": {
    "es": "Algoritmo P\nEscribir 1 / 0;\nFinAlgoritmo\n",
    "en": "algorithm P\nwrite 1 / 0;\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "execute",
  "espera": {
    "fallo": {
      "codigo": "divisionByZero"
    }
  }
}
```

```caso
{
  "id": "C2",
  "regla": "R1",
  "perfiles": [
    "es",
    "en"
  ],
  "programas": {
    "es": "Algoritmo P\nEscribir 1;\nFinAlgoritmo\n",
    "en": "algorithm P\nwrite 1;\nendAlgorithm\n"
  },
  "origen": "derivado",
  "operacion": "analyze",
  "espera": {
    "arbol": "presente",
    "diagnosticos": []
  }
}
```
