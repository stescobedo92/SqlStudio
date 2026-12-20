---
title: Trabajar con resultados
description: Recorre la cuadrícula de resultados, ordena, filtra y resume las filas cargadas, copia y exporta a CSV de forma segura y lee los resultados como JSON.
---

# Trabajar con resultados

El panel de resultados muestra lo que devolvió una consulta. Puedes recorrer la cuadrícula, ordenar y filtrar las filas cargadas, totalizar un rango de celdas, copiarlas, exportar un archivo CSV o leerlas como JSON. Nada de esto vuelve a consultar el servidor.

**Lo que aprenderás**

- Cómo aparecen los valores en la cuadrícula y cómo moverte por ella.
- Cómo funcionan la ordenación, el filtro y el resumen de un rango, y por qué solo usan las filas cargadas.
- Qué producen **Copiar**, **CSV** y **Ctrl+C**, y cómo protegen a las hojas de cálculo frente a fórmulas.
- Cómo representa los tipos la vista JSON y cuáles son sus límites.

## La cuadrícula

Cada conjunto de resultados aparece como una cuadrícula. La columna `#` numera las filas en el orden en que llegaron y conserva esos números al ordenar o filtrar, así siempre sabes de dónde viene una fila.

| Valor | Cómo aparece |
| --- | --- |
| `NULL` | La palabra `NULL` en gris sobre una celda sombreada |
| Números | Tal como los devolvió el motor, con punto como separador decimal. `decimal` y `numeric` conservan todos sus dígitos. |
| `bit` | `True` o `False` |
| `datetime`, `datetime2` | `2026-12-18 14:05:00.0000000` |
| `datetimeoffset` | ISO 8601, como `2026-12-18T14:05:00.0000000-06:00` |
| Binario | Hexadecimal, como `0x1F8B08` |
| Una columna sin nombre | `Columna 1`, `Columna 2` y así sucesivamente |

Los valores largos se acortan a 8192 unidades de código UTF-16, o 4096 bytes si son binarios, y terminan en `…`. **Mensajes** indica entonces **Se acortaron valores largos en el resultado 1.**

### Moverte por la cuadrícula

| Acción | Cómo |
| --- | --- |
| Seleccionar una celda | Haz clic en ella. La cuadrícula recibe el teclado. |
| Moverte | Flechas, **Re Pág**, **Av Pág** |
| Seleccionar un rango | **Mayús**+clic, o **Mayús** con las flechas |
| Desplazarte | Rueda del ratón. **Mayús** + rueda desplaza en horizontal. |
| Ver más columnas | Las flechas junto a **Copiar** cuando las columnas no caben |
| Conjunto de resultados siguiente o anterior | Las flechas junto a la pestaña **Resultados** |
| Volver al editor | Haz clic en el editor |

## Ordenar las filas cargadas

Haz clic en el encabezado de una columna para ordenar por ella. Vuelve a hacer clic para invertir el orden y una tercera vez para volver al orden de carga. Una flecha en el encabezado indica el sentido: **↑** ascendente, **↓** descendente.

![La cuadrícula ordenada por Total de mayor a menor, con la flecha en su encabezado, y filtrada por el texto mon en el cuadro de encima](/screenshots/es/grid-sort-filter.png)

| Valores | Orden |
| --- | --- |
| Números | Por valor, incluidos decimales, negativos y exponentes: `-1.5`, `-1.25`, `0`, `9`, `10`, `1E+3` |
| Booleanos | `False` antes que `True` |
| Texto | Sin distinguir mayúsculas |
| Fechas | Como texto. Su forma `AAAA-MM-DD …` ordena por fecha. |
| `NULL` | Siempre al final, en ambos sentidos |
| Valores iguales | Mantienen su orden de carga, en ambos sentidos |

Se ordena por una columna cada vez. Para ordenar por varias columnas, usa `ORDER BY` en la consulta.

## Filtrar las filas cargadas

1. Haz clic en el cuadro **Filtrar filas cargadas** encima de la cuadrícula.
2. Escribe un texto.

La cuadrícula conserva las filas que contienen el texto en alguna columna, sin distinguir mayúsculas. El contador junto al cuadro indica cuántas coinciden, como **12 de 60 filas cargadas**. Si ninguna coincide, la cuadrícula indica **Ninguna fila cargada coincide con el filtro.**

- Las celdas `NULL` nunca coinciden, ni siquiera si escribes `null`.
- **Esc** borra el filtro. **Intro**, **Tab** o **Abajo** pasan del cuadro a la cuadrícula.
- Cada conjunto de resultados conserva su orden y su filtro hasta la siguiente ejecución.

En el ejemplo local, ejecuta `SELECT * FROM Sales;` y escribe `monitor` en el filtro: la cuadrícula conserva los 12 pedidos de monitores. Después haz clic dos veces en el encabezado **Total** para ver primero el mayor.

## Resumir un rango

Selecciona un rango de celdas con **Mayús**+clic o con **Mayús** y las flechas. La barra de encima de la cuadrícula lo resume:

![Un rango de celdas numéricas seleccionado, con Recuento, Suma, Prom., Mín. y Máx. en la barra sobre la cuadrícula](/screenshots/es/grid-summary.png)

| Dato | Significado |
| --- | --- |
| **Recuento** | Celdas no nulas del rango |
| **Suma** | Suma exacta de las celdas numéricas |
| **Prom.** | Promedio exacto, con hasta seis decimales más que los valores, redondeado alejándose de cero |
| **Mín.** / **Máx.** | Valor numérico más pequeño y más grande, tal como está escrito |

Los datos son exactos con decimales: SQL Studio suma los dígitos tal como están escritos en lugar de convertirlos a coma flotante. Una suma o un promedio de más de 38 dígitos muestra **—**. Sin celdas seleccionadas, la barra te lo recuerda: **Orden y filtro usan solo filas cargadas, sin volver a consultar**.

## Solo filas cargadas

La ordenación, el filtro y los totales trabajan sobre las filas que ya tiene la cuadrícula: como máximo 1000 por conjunto de resultados, como indica **(límite)**. Nunca vuelven a consultar el servidor. Si un resultado llegó al límite, el orden, el filtro y los totales describen las primeras 1000 filas, no la tabla completa. Para una respuesta completa, pregunta al servidor:

```sql
SELECT Status, COUNT(*) AS Orders, SUM(Total) AS Revenue
FROM Sales.Orders
GROUP BY Status;
```

## Copiar y exportar

| Acción | Qué obtienes |
| --- | --- |
| **Copiar** sobre la cuadrícula, o **Consulta → Copiar resultados** | El conjunto de resultados actual como texto separado por tabuladores, con una fila de encabezados |
| **CSV** sobre la cuadrícula, o **Consulta → Exportar a CSV…** | Un archivo CSV del conjunto de resultados actual, guardado donde elijas. El nombre predeterminado es `Resultados.csv`. |
| **Ctrl+C** sobre una celda | El valor exacto de esa celda |
| **Ctrl+C** sobre un rango | El rango como texto separado por tabuladores, con los nombres de sus columnas |

La cuadrícula, **Copiar**, **CSV** y **Ctrl+C** siguen el orden y el filtro actuales: obtienes lo que ves. Solo contienen las filas cargadas. Para escribir todas las filas que devuelve una consulta, usa [Exportar todas las filas](/es/run/export) (**Ctrl+Shift+E**).

Detalles de los formatos:

- `NULL` se escribe como `NULL`.
- En el texto separado por tabuladores, los tabuladores y saltos de línea dentro de un valor se convierten en espacios, para que cada fila quede en una línea.
- El CSV pone comillas a todos los campos y duplica las comillas internas. Las líneas terminan en CRLF y el archivo es UTF-8 sin marca de orden de bytes.
- Copiar una sola celda con **Ctrl+C** conserva su valor exacto, saltos de línea incluidos.

### Protección frente a fórmulas en hojas de cálculo

Una hoja de cálculo puede tratar como fórmula un valor pegado o importado que empieza por `=`, `+`, `-` o `@` y evaluarlo. **Copiar**, **CSV** y **Ctrl+C** sobre un rango ponen un apóstrofo delante de ese texto, así la hoja muestra el valor y nunca lo evalúa. Los espacios y comillas delante del carácter no lo ocultan. Los valores que son simplemente números, como `-32`, no se tocan.

| Valor en la cuadrícula | En el CSV |
| --- | --- |
| `=HYPERLINK("https://example.com")` | `"'=HYPERLINK(""https://example.com"")"` |
| `@SUM(A1)` | `"'@SUM(A1)"` |
| `-32` | `"-32"` |
| `a,"b"` | `"a,""b"""` |
| `NULL` | `"NULL"` |

::: tip Consejo
El apóstrofo forma parte del texto exportado. Si cargas el CSV en otra base de datos en lugar de en una hoja de cálculo, quítalo allí o exporta los datos con una consulta.
:::

## Ver los resultados como JSON

Elige **JSON** junto a **Resultados** para ver el conjunto de resultados actual como un arreglo de objetos. **Copiar JSON**, o **Ctrl+C** (**⌘C** en un Mac) con el panel JSON enfocado, copia el arreglo completo.

![La vista JSON de un conjunto de resultados con el botón Copiar JSON](/screenshots/es/json-view.png)

En el ejemplo local:

```sql
SELECT Id, Product, Price FROM Products WHERE Price > 2000;
```

```json
[
  {
    "Id": 2,
    "Product": "Monitor",
    "Price": 6899
  },
  {
    "Id": 4,
    "Product": "Camera",
    "Price": 2799
  }
]
```

Cómo se convierten los valores en JSON:

| Valor SQL | JSON |
| --- | --- |
| Números | Números JSON. Los valores `decimal` conservan sus dígitos exactos, como `98765432109876543210.0100`. |
| `bit` | `true` o `false` |
| `NULL` | `null` |
| Texto | Cadenas JSON, con escapes |
| Fechas y binarios | Su texto de presentación, como `"2026-12-18 00:00:00.0000000"` y `"0x1F8B08"` |
| Nombres de columna repetidos | Un sufijo único: el segundo `Id` pasa a ser `Id_2` |

Conviene saber:

- La vista JSON muestra las filas en su orden **de carga**. Ignora el orden y el filtro de la cuadrícula, igual que **Enviar vista previa** y los resultados del asistente.
- Solo se muestra y se copia el conjunto de resultados actual. Las flechas de conjuntos también funcionan en la vista JSON.
- Desplázate con la rueda, las flechas, **Re Pág**, **Av Pág**, **Inicio** y **Fin**. Usa **Mayús** + rueda o **Izquierda** y **Derecha** para las líneas largas.
- Una vista JSON de más de 32 MiB se rechaza con **El JSON supera 32 MiB. Selecciona menos filas.**
- Revisa el límite de filas antes de exportar: el JSON contiene como máximo las 1000 filas cargadas.

## Siguientes pasos

- [Ejecutar consultas](/es/run/)
- [Transacciones](/es/run/transactions)
- [Límites](/es/reference/limits)
