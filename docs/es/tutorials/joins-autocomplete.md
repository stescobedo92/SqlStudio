---
title: Escribir joins con autocompletado
description: Un tutorial intermedio. Escribe un JOIN de tres tablas con sugerencias de tablas y columnas, ordénalo con Formatear SQL, rómpelo a propósito y salta a la línea que falla, y luego cambia el nombre de una columna con buscar y reemplazar.
---

# Escribir joins con autocompletado

<Badge type="warning" text="Intermedio" /> · 25 minutos

Escribes un `JOIN` de tres tablas casi sin teclear un nombre completo, dejas que **Formatear SQL** lo ordene, introduces dos errores a propósito y los corriges con **Ir a la línea**, y por último cambias el nombre de una columna en todas partes con buscar y reemplazar.

| | |
| --- | --- |
| **Necesitas** | La conexión de LocalDB y la base `SqlStudioPractice` de [Conectarse a LocalDB](/es/tutorials/localdb). También sirve cualquier SQL Server de pruebas con esas tablas. |
| **Tendrás** | Un informe de ingresos formateado sobre `Orders`, `Customers` y `Products`, y la costumbre de dejar que SQL Studio complete nombres y señale errores. |
| **Motor** | SQL Server. El autocompletado también funciona en el ejemplo SQLite, pero **Formatear SQL** e **Ir a la línea** en **Mensajes** necesitan SQL Server. |

## Cómo funcionan las sugerencias

| Dónde está el cursor | Qué ofrece la lista |
| --- | --- |
| Después de `FROM`, `JOIN`, `UPDATE`, `INTO`, `USING`, `APPLY` o de una coma en una lista `FROM` | Tablas y vistas de la base activa, insertadas como `esquema.nombre`, y después nombres de esquema |
| Después de `EXEC` o `EXECUTE` | Procedimientos almacenados |
| Después de `alias.` o `tabla.` | Las columnas de ese objeto, con sus tipos de datos |
| Después de `esquema.` | Los objetos de ese esquema |
| En cualquier otro sitio, con **Ctrl+Space** | Columnas de los objetos de las cláusulas `FROM` y `JOIN` del lote, tablas y vistas, funciones comunes y palabras clave |

Primero aparecen los nombres que empiezan por lo que escribiste y después los que lo contienen, sin distinguir mayúsculas de minúsculas. Usa las flechas **arriba** y **abajo** para elegir, **Intro** o **Tab** para insertar y **Esc** para cerrar la lista. Aceptar una sugerencia solo inserta texto y nunca ejecuta nada.

## Paso 1: Abre una pestaña en la base de práctica

1. En el Explorador de objetos, haz doble clic en el servidor `(localdb)\MSSQLLocalDB` si no está conectado.
2. Abre el selector de base de datos de la barra de herramientas y elige `SqlStudioPractice`, o haz clic en el nombre de la base en el árbol.
3. Pulsa **Ctrl+N** para abrir una pestaña nueva.

**Deberías ver** `SqlStudioPractice` en el selector de base de datos. Las sugerencias de tablas salen del catálogo de esta base.

## Paso 2: Completa una tabla después de FROM

Escribe:

```sql
SELECT *
FROM Or
```

Al escribir `Or` después de `FROM`, se abre la lista de sugerencias. **Deberías ver** `Orders` marcada como **tabla**, con `dbo` como esquema.

![La lista de sugerencias después de FROM, con las vistas y tablas de la base de datos y su tipo](/screenshots/es/completion-tables.png)

Pulsa **Intro**. SQL Studio inserta `dbo.Orders`. Completa la línea para que quede así:

```sql
SELECT *
FROM dbo.Orders AS o
```

::: tip Nombres que necesitan corchetes
Un nombre que necesita comillas, como uno con un espacio, se inserta entre corchetes: `[dbo].[Order Lines]`. En el ejemplo SQLite, los nombres se insertan sin esquema y, si hace falta, entre comillas dobles.
:::

## Paso 3: Añade los joins con sugerencias de columnas

Sigue en la línea siguiente:

```sql
JOIN Cu
```

Acepta `dbo.Customers`, escribe ` AS c ON c.` y detente después del punto.

**Deberías ver** las columnas de `Customers` en orden alfabético, `City`, `CustomerId` y `Name`, cada una marcada como **columna** y seguida de su tipo de datos. La primera vez que pides las columnas de un objeto, la lista muestra **Cargando columnas…** un momento mientras SQL Studio las lee.

![La lista de columnas después de un alias y un punto, cada columna con su tipo de datos](/screenshots/es/completion-columns.png)

Elige `CustomerId`, escribe ` = o.` y vuelve a elegir `CustomerId` entre las columnas de `Orders`. Añade el join de `Products` del mismo modo. Tu cláusula `FROM` queda así:

```sql
SELECT *
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
JOIN dbo.Products  AS p ON p.ProductId  = o.ProductId
```

::: info De dónde salen las listas de columnas
SQL Studio lee las cláusulas `FROM` y `JOIN` del lote actual, incluidos los nombres entre corchetes y entre comillas, para saber qué representan `c` y `o`. Obtiene las columnas con una consulta de metadatos fija y de solo lectura sobre `sys.all_columns`, solo mientras la conexión está libre, y las guarda por conexión, base de datos y objeto hasta **Actualizar catálogo** o un cambio de base. Las tablas temporales y las variables de tabla no tienen sugerencias de columnas.
:::

## Paso 4: Completa la lista del SELECT

Sustituye `*` por las columnas del informe. Los alias funcionan antes de declararse, porque SQL Studio lee el lote completo:

1. Escribe `c.` y elige `City`.
2. Escribe `, COUNT(*) AS Orders, SUM(o.` y elige `Quantity`; luego escribe ` * p.` y elige `Price`.

Termina la consulta:

```sql
SELECT c.City, COUNT(*) AS Orders, SUM(o.Quantity * p.Price) AS Revenue
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
JOIN dbo.Products  AS p ON p.ProductId  = o.ProductId
WHERE o.Status = N'Delivered'
GROUP BY c.City
ORDER BY Revenue DESC, c.City;
```

Pulsa **F5**. **Deberías ver** cinco ciudades, desde Querétaro (`82788.00`) hasta León (`6598.80`).

::: tip Pide sugerencias en cualquier sitio
Pulsa **Ctrl+Space** en la cláusula `WHERE` después de `o.St`: la lista se reduce a `Status`. Sin nada escrito, **Ctrl+Space** ofrece las columnas de todos los objetos unidos y después tablas, funciones y palabras clave.
:::

## Paso 5: Formatea la consulta

Pega esta versión, escrita en cuatro líneas y en minúsculas, en una pestaña nueva:

```sql
select c.City, count(*) as Orders, sum(o.Quantity * p.Price) as Revenue
from dbo.Orders as o join dbo.Customers as c on c.CustomerId = o.CustomerId
join dbo.Products as p on p.ProductId = o.ProductId
where o.Status = N'Delivered' group by c.City order by Revenue desc, c.City;
```

![Una consulta antes de Formatear SQL](/screenshots/es/format-before.png)

Pulsa **Ctrl+Shift+F** (**Editar → Formatear SQL**). **Deberías ver** **SQL formateado** en la barra de estado y esta disposición:

```sql
SELECT c.City,
       count(*) AS Orders,
       sum(o.Quantity * p.Price) AS Revenue
FROM dbo.Orders AS o
     JOIN
     dbo.Customers AS c
     ON c.CustomerId = o.CustomerId
     JOIN
     dbo.Products AS p
     ON p.ProductId = o.ProductId
WHERE o.Status = N'Delivered'
GROUP BY c.City
ORDER BY Revenue DESC, c.City;
```

![La misma consulta después de Formatear SQL, con palabras clave en mayúsculas y una cláusula por línea](/screenshots/es/format-after.png)

Las palabras clave pasaron a mayúsculas y cada cláusula tiene su propia línea, con una sangría de cuatro espacios. Los identificadores, los literales como `N'Delivered'` y los nombres de función como `count` y `sum` conservan cómo los escribiste: Formatear SQL solo cambia espacios en blanco y mayúsculas de palabras clave. Un solo **Ctrl+Z** deshace todo el formato.

::: warning Los lotes con comentarios quedan como estaban
El analizador de T-SQL descarta los comentarios, así que SQL Studio deja exactamente como lo escribiste cualquier lote que tenga un comentario, y lo indica: **No hay nada que cambiar · 1 lote con comentarios queda como estaba**. Mueve el comentario a su propio lote, después de una línea `GO`, si quieres que se formatee el resto.
:::

## Paso 6: Rompe la sintaxis y deja que Formatear SQL lo encuentre

En la pestaña formateada, cambia `WHERE` por `WHER` y vuelve a pulsar **Ctrl+Shift+F**.

**Deberías ver** el script sin cambios y este mensaje en la barra de estado:

```text
Error de sintaxis · línea 11: Se esperaba WINDOW pero se encontró WHER.
```

El analizador leyó `WHER` como una palabra que no esperaba en ese punto de un `SELECT`. La descripción viene del analizador de T-SQL de SQL Server, que SQL Studio usa en el idioma de la interfaz, pero lo importante es el número de línea: la línea 11 es el `WHERE` roto. Formatear SQL nunca ejecuta el script: solo lo analiza.

Corrige `WHERE` antes de continuar.

## Paso 7: Rompe un nombre de columna y salta a él con Ir a la línea

Ahora introduce un error que solo el servidor puede detectar. En la lista del `SELECT`, cambia `c.City` de la línea 1 por `c.Cty` y pulsa **F5**.

**Deberías ver** la pestaña **Mensajes** con:

```text
SQL Server · 207 ·  línea 1
Invalid column name 'Cty'.
Error en la operación
```

y un botón **Ir a la línea 1** arriba a la derecha de **Mensajes**. El texto del error lo envía SQL Server y suele estar en inglés.

![Mensajes con el error 207 de SQL Server y el botón Ir a la línea](/screenshots/es/error-go-to-line.png)

Haz clic en **Ir a la línea 1**. El cursor va a la línea 1 del editor, donde puedes corregir `c.Cty`.

::: info Cómo se cuenta la línea
SQL Server informa la línea dentro del lote que ejecutó. SQL Studio le suma la línea donde empieza ese lote, así que el botón apunta a la línea correcta de todo el script, también después de `GO`. Cuando ejecutas una selección, la línea se cuenta desde la primera línea de la selección. Los errores dentro de un procedimiento almacenado, o dentro de SQL dinámico ejecutado con `EXEC (…)` o `sp_executesql`, cuentan las líneas de ese otro texto y no tienen botón.
:::

Para ir tú a cualquier línea, pulsa **Ctrl+G** (**Editar → Ir a la línea…**). El cuadro de diálogo indica la pestaña y su rango de líneas, como `1–13`. Escribe un número en **Número de línea** y pulsa **Intro** o haz clic en **Ir**. Un número fuera del script lleva a su primera o última línea.

![El cuadro de diálogo Ir a la línea con un número de línea](/screenshots/es/go-to-line.png)

Corrige el nombre de la columna y vuelve a ejecutar la consulta antes del paso siguiente.

## Paso 8: Encuentra todos los usos de una columna

Supón que el informe debería agrupar por nombre de cliente en lugar de por ciudad. Primero, encuentra todos los `City`:

1. Pulsa **Ctrl+F**. Se abre una barra sobre el editor. Si antes seleccionas texto en una línea, ese texto pasa a ser la búsqueda.
2. Escribe `City`.

**Deberías ver** todas las coincidencias resaltadas y un contador. Cuando la selección está en una coincidencia, el contador dice **1 de 3**; si no, **3 resultados**.

![La barra de búsqueda sobre el editor, con todas las coincidencias resaltadas y el contador 1 de 3](/screenshots/es/find-bar.png)

| Tecla o botón | Acción |
| --- | --- |
| **Intro** o **F3** | Siguiente coincidencia |
| **Mayús+Intro** o **Mayús+F3** | Coincidencia anterior |
| **Aa** | Coincidir mayúsculas y minúsculas. Por defecto la búsqueda las ignora, también en letras acentuadas como Ñ y É. |
| **ab** | Solo palabras completas, para que `City` nunca coincida dentro de un nombre más largo como `CityCode` |
| **Esc** | Cierra la barra y vuelve al editor |

## Paso 9: Reemplaza el nombre de la columna

1. Pulsa **Ctrl+H**. Aparece un campo **Reemplazar** bajo **Buscar**.
2. Activa **ab** para buscar palabras completas.
3. Escribe `Name` en **Reemplazar**.
4. Haz clic en **Reemplazar** para cambiar la coincidencia seleccionada y pasar a la siguiente, o en **Reemplazar todo** para cambiarlas todas.

![La barra de buscar y reemplazar con los campos Buscar y Reemplazar y los botones Reemplazar y Reemplazar todo](/screenshots/es/replace-bar.png)

Después de **Reemplazar todo**, **deberías ver** **3 reemplazos** en la barra de estado y esta consulta:

```sql
SELECT c.Name,
       count(*) AS Orders,
       sum(o.Quantity * p.Price) AS Revenue
FROM dbo.Orders AS o
     JOIN
     dbo.Customers AS c
     ON c.CustomerId = o.CustomerId
     JOIN
     dbo.Products AS p
     ON p.ProductId = o.ProductId
WHERE o.Status = N'Delivered'
GROUP BY c.Name
ORDER BY Revenue DESC, c.Name;
```

**Reemplazar todo** es un único paso de deshacer: un **Ctrl+Z** recupera los tres `City`. Pulsa **F5** para ver los ingresos por cliente.

## Errores frecuentes

| Síntoma | Causa y solución |
| --- | --- |
| No hay sugerencias después de `FROM` | El catálogo está vacío o desactualizado. Revisa el selector de base de datos y elige **Conexión → Actualizar catálogo**. |
| No hay columnas después de `c.` | `c` no está declarado en un `FROM` o `JOIN` del mismo lote, o es una tabla `#temp`. Revisa el alias y recuerda que `GO` empieza un lote nuevo. |
| La lista muestra solo algunas columnas | La conexión estaba ocupada, así que solo aparecen las columnas ya cargadas. Se completan cuando la conexión queda libre. |
| **Tab** insertó una sugerencia en vez de sangrar | La lista estaba abierta. Pulsa primero **Esc** y después **Tab**. |
| **Formatear SQL** dejó el script como estaba en el ejemplo | Formatear SQL solo lee T-SQL. El ejemplo SQLite conserva su script tal cual. |
| No hay botón **Ir a la línea** | El error vino de un procedimiento o de SQL dinámico, o la conexión es el ejemplo SQLite. |

## Siguientes pasos

- [Autocompletado](/es/editor/autocomplete), [Formatear SQL](/es/editor/formatting) y [Buscar, reemplazar e ir a la línea](/es/editor/find-replace) describen cada función a fondo.
- [Lotes y transacciones](/es/tutorials/batches-transactions) muestra cómo `GO` divide un script y cómo se cuentan los errores de los lotes posteriores.
