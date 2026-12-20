---
title: Autocompletado
description: Recibe sugerencias de tablas, vistas, procedimientos, esquemas, columnas, palabras clave y funciones mientras escribes o con Ctrl+Espacio, incluidas las columnas que hay detrás de un alias.
---

# Autocompletado

SQL Studio sugiere nombres en la posición del cursor: tablas y vistas después de `FROM`, procedimientos después de `EXEC` y las columnas de una tabla después de su alias y un punto. Las sugerencias salen del catálogo cargado de la conexión y de una consulta de metadatos de solo lectura. Aceptar una sugerencia solo inserta texto y nunca ejecuta nada.

**Lo que aprenderás**

- Cuándo se abre sola la lista de sugerencias y cuándo pulsar **Ctrl+Espacio**.
- Cómo encuentra SQL Studio la tabla que hay detrás de un alias.
- Cómo se ponen entre comillas los nombres al insertarlos.
- Cómo se cargan y se guardan en caché las listas de columnas, y qué no cubre el autocompletado.

## Abrir la lista

| Cómo | Cuándo |
| --- | --- |
| **Ctrl+Espacio** | En cualquier parte del editor, fuera de cadenas y comentarios. Ofrece todo lo que encaja en esa posición, incluidas palabras clave y funciones habituales. |
| Escribe `.` después de un nombre | Abre las columnas de la tabla o del alias, o los objetos de un esquema. |
| Escribe un nombre después de `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING` o `APPLY`, o de una coma en una lista `FROM` | Abre tablas y vistas. |
| Escribe un nombre después de `EXEC` o `EXECUTE` | Abre procedimientos almacenados. |

En otros sitios la lista no se abre sola; pulsa **Ctrl+Espacio**.

![La lista de sugerencias tras escribir FROM S en el ejemplo local, con la vista Sales y otros nombres etiquetados por tipo](/screenshots/es/completion-tables.png)

## Elegir una sugerencia

| Teclas | Acción |
| --- | --- |
| **Arriba** / **Abajo** | Recorren la lista. Al llegar a un extremo vuelve al otro. |
| **Re Pág** / **Av Pág** | Saltan ocho filas. |
| **Intro** o **Tab** | Insertan el nombre seleccionado. |
| **Esc** | Cierra la lista. No vuelve a abrirse sola en el mismo sitio. |
| Clic con el ratón | Inserta el nombre pulsado. |

La lista muestra ocho filas a la vez y hasta 200 sugerencias. Cada fila lleva una etiqueta: **columna**, **tabla**, **vista**, **proc.**, **esquema**, **función**, **clave** o **fragmento**. Si la lista es lo bastante ancha, a la derecha aparece el esquema de un objeto o el tipo de datos de una columna.

**Esc** cierra la lista antes de hacer cualquier otra cosa, así que nunca cancela una consulta mientras la lista está abierta. Con la lista cerrada, **Tab** e **Intro** funcionan como siempre. **Ctrl+Enter** siempre ejecuta el script, aunque la lista esté abierta.

### Cómo se ordenan las sugerencias

1. Primero van los nombres que **empiezan** por lo que escribiste y después los que lo **contienen**. No se distinguen mayúsculas.
2. Dentro de cada grupo van primero las columnas y después tablas, vistas, procedimientos, esquemas, funciones, palabras clave y fragmentos.
3. Los nombres del mismo tipo se ordenan alfabéticamente.

Al escribir `ord` aparece `OrderDate` (una columna) antes que `ORDER` (una palabra clave), y ambos antes que `CustomerOrders` (una tabla que solo contiene `ord`).

### Fragmentos en la lista

Donde puede ir cualquier palabra, la lista también ofrece los [fragmentos](/es/editor/snippets) cuyo prefijo coincide con lo que escribiste, con la etiqueta **fragmento** y su título a la derecha. Van después de los nombres y las palabras clave que empiezan igual, así que `upd` e **Intro** siguen dando `UPDATE`. Elige el fragmento para insertar su plantilla y seleccionar su primer marcador. Después de `FROM`, `EXEC`, un `.` o un `[` o `"` de apertura, la lista se limita a nombres y no ofrece fragmentos.

## Columnas detrás de un alias

Después de `alias.` o `tabla.`, SQL Studio lee las cláusulas `FROM` y `JOIN` del lote actual para saber a qué tabla se refiere el calificador y muestra las columnas de esa tabla.

![La lista de sugerencias después del alias s y un punto, con las columnas de la vista Sales](/screenshots/es/completion-columns.png)

Pruébalo en el ejemplo local. Escribe primero la cláusula `FROM`, vuelve atrás y escribe `c.` después de `SELECT`:

```sql
SELECT c.
FROM Customers AS c
JOIN Orders AS o ON o.CustomerId = c.Id;
```

La lista ofrece `Id`, `Name` y `City`. Cambia `c.` por `o.` y ofrece las seis columnas de `Orders`.

En SQL Server funciona igual, con esquemas y nombres entre corchetes:

```sql
SELECT o.OrderDate, l.
FROM sales.Orders AS o
JOIN [dbo].[Order Lines] AS l ON l.OrderId = o.Id;
```

Lo que entiende el analizador:

- `AS` es opcional: `FROM dbo.Orders o` funciona.
- Nombres entre corchetes y entre comillas dobles, como `[Order Lines]` y `"Order Lines"`.
- Nombres de dos partes (`esquema.tabla`) y de tres partes en la base actual, como `Shop.dbo.Orders` o `Shop..Orders`. El nombre de la base coincide sin importar las mayúsculas, los corchetes ni las comillas.
- Listas separadas por comas después de `FROM`, como `FROM Orders o, Customers c`.
- Orígenes de `UPDATE … FROM`, `MERGE … USING` y `CROSS APPLY`.
- El nombre de una tabla usado como su propio calificador: `Orders.` muestra las columnas de `Orders`.
- Se ignoran los nombres dentro de cadenas y comentarios.
- Solo cuenta el lote actual. No se usan los alias definidos en otro lote, al otro lado de una línea `GO`.
- Si dos orígenes del lote usan el mismo alias, gana el más cercano al cursor.

Una tabla sin esquema se busca en el catálogo. Si no aparece, SQL Studio supone `dbo` en SQL Server y `main` en el ejemplo.

## Cómo se insertan los nombres

SQL Studio pone un nombre entre comillas solo cuando hace falta: cuando no es un identificador normal o es una palabra reservada.

| Nombre en el catálogo | Se inserta en SQL Server | Se inserta en el ejemplo |
| --- | --- | --- |
| `Orders` | `Orders` | `Orders` |
| `Order Date` | `[Order Date]` | `"Order Date"` |
| `select` | `[select]` | `"select"` |
| `1st` | `[1st]` | `"1st"` |
| `a]b` | `[a]]b]` | `"a]b"` |

En SQL Server, una tabla elegida después de `FROM` o `JOIN` se inserta con su esquema, como `dbo.Orders`. Después de `esquema.` solo se inserta el nombre del objeto. Si empiezas un nombre con `[` o `"`, la sugerencia se inserta como un nombre completo entre comillas.

## Cómo se cargan las listas de columnas

Las tablas, vistas y procedimientos salen del catálogo que SQL Studio carga al conectar. Las listas de columnas se piden cuando hacen falta:

- SQL Studio ejecuta una consulta de metadatos de solo lectura con SQL fijo y los nombres como parámetros: `sys.all_columns` en SQL Server, que también cubre vistas del sistema como `sys.objects`, y `pragma_table_info` en el ejemplo.
- Solo hace la consulta mientras la conexión está libre, un objeto cada vez. Mientras tanto la lista indica **Cargando columnas…**.
- Mientras se ejecuta una consulta, solo aparecen las columnas ya cargadas, y la lista indica **Más columnas al quedar libre la conexión.**
- Si inicias un script durante una consulta de columnas, esta se detiene y tu script empieza justo después. En una conexión de Producción, el script sigue pasando por la [comprobación de Producción](/es/run/production).
- Los resultados se guardan en caché por conexión, base de datos y objeto. **Conexión → Actualizar catálogo**, un cambio de base de datos y una reconexión vacían la caché.
- Una consulta de columnas que falla guarda una lista vacía para ese objeto hasta la siguiente actualización.
- Las listas de columnas se quedan en este equipo.

::: tip Después de cambiar el esquema
¿Creaste una tabla o añadiste una columna? Elige **Conexión → Actualizar catálogo** para que el Explorador de objetos y el autocompletado la vean.
:::

## Limitaciones

| No se sugiere | Por qué o qué hacer |
| --- | --- |
| Columnas de tablas temporales (`#t`) y variables de tabla (`@t`) | No tienen entrada en el catálogo. |
| Columnas de expresiones de tabla comunes y tablas derivadas (`FROM (SELECT …) AS x`) | El analizador solo sigue nombres de tablas y vistas. |
| Objetos creados antes en el mismo script | El catálogo no los tiene hasta que ejecutas el script y actualizas el catálogo. |
| Columnas de objetos de otras bases de datos o de servidores vinculados, y las tablas después de `FROM Archive.dbo.` | El catálogo y la consulta de columnas solo describen la base de datos actual de la conexión. SQL Studio no ofrece nada para `Archive.dbo.Orders` en lugar de las columnas de `dbo.Orders` de la base actual. Cambia a esa base de datos para ver sus nombres. |
| Parámetros de procedimientos | Solo se sugieren los nombres de los procedimientos. |
| Nada dentro de cadenas o comentarios | La lista no se abre ahí. |

En scripts muy largos, SQL Studio solo lee las líneas que están a unos 256 KiB del cursor para buscar alias, así la escritura sigue siendo rápida. Las sugerencias no comprueban la sintaxis; eso lo hace el servidor al ejecutar el script.

## Siguientes pasos

- [Formato y edición de líneas](/es/editor/formatting)
- [Buscar y reemplazar](/es/editor/find-replace)
- Tutorial: [Escribir joins con autocompletado](/es/tutorials/joins-autocomplete)
