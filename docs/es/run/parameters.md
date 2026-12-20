---
title: Parámetros de consulta
description: Ejecuta un script que usa @variables que nunca declara. SQL Studio pide un tipo y un valor para cada una, los comprueba y los envía al servidor como parámetros reales, nunca como texto SQL.
---

# Parámetros de consulta

Un script puede usar `@variables` sin declararlas, igual que un procedimiento almacenado usa sus parámetros. Cuando ejecutas un script así, SQL Studio pide un tipo y un valor para cada variable, comprueba los valores y los envía al servidor como parámetros reales. Un valor nunca pasa a formar parte del texto SQL.

**Lo que aprenderás**

- Qué variables pide SQL Studio y cuáles deja tal como están.
- Cómo sugiere un tipo.
- Cómo llegan los valores al servidor y dónde se guardan.
- Cómo funcionan los parámetros con la protección de Producción, el historial de consultas y las transacciones.

## Ejecutar un script con parámetros

1. Escribe un script que use variables que no declara. Las capturas ejecutan este en LocalDB, sobre las tablas temporales `#Orders` y `#Customers` que creó un script anterior de la misma sesión:

   ```sql
   -- Mejores clientes para un estado de pedido desde una fecha
   SELECT TOP (@top) c.Name, c.City, COUNT(*) AS Orders, SUM(o.Total) AS Revenue
   FROM #Orders AS o
   JOIN #Customers AS c ON c.Id = o.CustomerId
   WHERE o.Status = @status
     AND o.OrderDate >= @since
     AND (@city IS NULL OR c.City = @city)
   GROUP BY c.Name, c.City
   ORDER BY Revenue DESC;
   ```

2. Pulsa **F5**, **Ctrl+Enter** o **Ejecutar**. En SQL Server la barra de estado dice **Buscando parámetros…** un momento mientras SQL Studio lee el script.
3. Se abre **Parámetros de la consulta** con una fila por variable, en el orden en que el script las usa. Todavía no se ha ejecutado nada.
4. Para cada variable, revisa el **Tipo**, escribe un **Valor** o marca **NULL**.
5. Haz clic en **Ejecutar** o pulsa **Intro**.

![El diálogo Parámetros de la consulta con @top, @status, @since y @city, sus tipos, sus valores y un NULL](/screenshots/es/parameters-dialog.png)

Después la ejecución sigue el camino normal: en SQL Server la [barrera de ejecución](/es/run/production#update-or-delete-without-where), en Producción la [protección de Producción](/es/run/production), el [historial de consultas](/es/run/history) y la comprobación de [transacciones](/es/run/transactions), exactamente igual que con cualquier script.

![Los resultados de la ejecución con los cinco mejores clientes](/screenshots/es/parameters-result.png)

**Cancelar** o **Esc** cierra el diálogo y no ejecuta nada. La barra de estado dice **No se ejecutó nada.**

### Teclas en el diálogo

| Tecla | Acción |
| --- | --- |
| **Tab** / **Mayús+Tab** | Campo siguiente o anterior: el tipo, el valor y **NULL** de cada fila |
| **Arriba** / **Abajo** en un tipo | Recorre los tipos de la lista |
| **Arriba** / **Abajo** en otro campo | Fila anterior o siguiente |
| **Espacio** en **NULL** | Marca o desmarca **NULL** |
| **Intro** | **Ejecutar**. Con la lista de tipos abierta, elige el tipo resaltado. |
| **Esc** | Cierra la lista de tipos, o **Cancelar** |
| **Ctrl+A**, **Ctrl+C**, **Ctrl+X**, **Ctrl+V** | Seleccionar, copiar, cortar y pegar en el campo |

La flecha junto a un tipo abre la lista de tipos. Escribir un valor desmarca **NULL**.

## Qué variables pide

### En SQL Server y Azure SQL

Un proceso analizador aparte, el mismo que usan la protección de Producción y **Formatear SQL**, lee cada lote con el analizador de T-SQL de Microsoft. No tiene conexión a ninguna base de datos y nunca ejecuta nada. Enumera las variables que cada lote usa sin declararlas, y deja tal como están:

- las funciones `@@`, como `@@ROWCOUNT` y `@@SPID`,
- las variables que el mismo lote declara con `DECLARE`, esté donde esté la declaración, incluidas las variables de tabla,
- los parámetros y variables de un `CREATE` o `ALTER` `PROCEDURE`, `FUNCTION` o `TRIGGER` del script,
- las variables de tabla en `FROM`, `INSERT INTO` y lugares parecidos,
- los nombres de parámetros de procedimientos en `EXEC dbo.Report @year = …`, donde solo cuenta el valor tras el `=`,
- el texto de literales de cadena, comentarios y nombres entre comillas, incluido el SQL dentro de una cadena de `sp_executesql`.

Una variable solo vive en su lote. Si se declara antes de un `GO` y se usa después, se pide en el lote posterior:

```sql
DECLARE @limit int = 10;          -- declarada en el lote 1
SELECT TOP (@limit) * FROM dbo.t; -- no se pide
GO
SELECT @limit;                    -- se pide: el lote 2 nunca la declara
```

Si el analizador no puede leer el script, por ejemplo por un error de sintaxis, SQL Studio lo ejecuta tal como está y SQL Server informa del problema como siempre.

### En el ejemplo SQLite

SQLite no tiene `DECLARE`, así que cada `@nombre` fuera de cadenas, comentarios y nombres entre comillas es un parámetro. Los nombres se comparan exactamente, como los enlaza SQLite: `@City` y `@city` son dos parámetros.

```sql
SELECT Customer, City, Total
FROM Sales
WHERE City = @city AND Total >= @min
ORDER BY Total DESC
LIMIT @n;
```

## El tipo sugerido

Cada tipo sale de lo primero de esta lista que se aplique. **de …** bajo el nombre indica de dónde salió.

1. El tipo y el valor que diste a la misma variable antes en esta pestaña.
2. Lo que dice el propio script:
   - una columna de una tabla que el script crea con `CREATE TABLE` o `DECLARE @t TABLE`, cuando la variable se compara con ella, se le asigna con `UPDATE … SET` o se inserta en ella con una lista de columnas de `INSERT`,
   - un literal con el que se compara la variable: `5` da `int`, `3000000000` da `bigint`, `1.5` da `decimal(18,2)`, `'2026-12-01'` da `date`, `N'x'` da `nvarchar(4000)`,
   - `TOP`, `OFFSET`, `FETCH` y, en el ejemplo, `LIMIT` dan `int`. `LIKE` da texto.
3. Una columna de una tabla o vista del catálogo, cuando la variable se compara con ella. SQL Studio lee los tipos de las columnas con la misma consulta fija de metadatos que el [autocompletado](/es/editor/autocomplete), un objeto cada vez y mientras la conexión está libre. Una tabla temporal no tiene entrada en el catálogo.
4. Si no, `nvarchar(4000)`, el tamaño que el propio ADO.NET declara para el texto, así que cualquier valor cabe.

El diálogo ofrece nueve tipos. Escribe otro tamaño o precisión en el campo cuando lo necesites, como `varchar(12)` o `decimal(10,2)`.

| Tipo | Valor aceptado |
| --- | --- |
| `int` | Un número entero de -2147483648 a 2147483647 |
| `bigint` | Un número entero de -9223372036854775808 a 9223372036854775807 |
| `decimal(p,s)` | Hasta `p - s` dígitos antes del punto y `s` después, como `-1234.50`. `numeric(p,s)` significa lo mismo. Precisión de 1 a 38. |
| `nvarchar(n)` | Hasta `n` caracteres (unidades de código UTF-16), `n` de 1 a 4000, o `nvarchar(max)` |
| `varchar(n)` | Hasta `n` caracteres, `n` de 1 a 8000, o `varchar(max)` |
| `date` | `AAAA-MM-DD`, un día real del calendario |
| `datetime2` | `AAAA-MM-DD`, `AAAA-MM-DD HH:MM`, `AAAA-MM-DD HH:MM:SS` o con hasta siete decimales, con un espacio o una `T` antes de la hora |
| `bit` | `1`, `0`, `true` o `false` |
| `uniqueidentifier` | `6F9619FF-8B86-D011-B42D-00C04FC964FF`, opcionalmente entre llaves |

## Los valores se comprueban antes de ejecutar nada

**Ejecutar** comprueba cada valor con su tipo. El primero que no encaja se queda en el diálogo con el motivo en rojo, como **@n: Escribe un número entero de -2147483648 a 2147483647.**, y no se ejecuta nada. El controlador vuelve a comprobar cada valor antes de que empiece el primer lote, así que un script nunca se queda a medias por un valor.

- Un valor de texto va exactamente como lo escribes, con sus espacios. Los demás valores ignoran los espacios de alrededor.
- **NULL** envía `NULL` con el tipo elegido.
- Un valor ocupa una línea, hasta 64 KiB.

## Cómo llegan los valores al servidor

Los valores viajan al controlador junto al SQL, nunca dentro de él. El controlador los añade como parámetros al comando de cada lote que los usa. Los lotes que no usan una variable se ejecutan como siempre.

- **SQL Server y Azure SQL:** cada valor es un `SqlParameter` con su tipo, longitud, precisión y escala. SqlClient envía un lote con parámetros mediante `sp_executesql`, que mantiene separados el texto SQL y los valores. Un valor como `'; DROP TABLE x; --` llega al servidor como texto en un parámetro, nunca como SQL.
- **El ejemplo SQLite:** cada valor es un `SqliteParameter` con el `@nombre`. Los enteros y `bit` van como enteros, `decimal` como número real, y las fechas, `uniqueidentifier` y el texto como texto.

::: warning Un lote con parámetros se ejecuta con sp_executesql
En SQL Server, una tabla temporal que crea ese lote desaparece cuando el lote termina, y un `USE` o una opción `SET` dentro de él solo duran hasta entonces. Crea las tablas temporales, cambia de base de datos y ajusta opciones en un lote sin parámetros, antes de un `GO`. Las tablas temporales que ya existen en la sesión funcionan como siempre.
:::

## Dónde se guardan los valores

- En la pestaña, en memoria, hasta que cierras SQL Studio. La siguiente ejecución de la pestaña rellena el diálogo con ellos. Nunca se escriben en disco.
- El [historial de consultas](/es/run/history) registra el SQL tal como lo escribiste, con los `@nombres`, nunca los valores.
- Ningún valor va a un proveedor de IA. [Explicar con el asistente](/es/ai/explain-error) adjunta el SQL con sus `@nombres`.

## Con la barrera de ejecución y la protección de Producción

Primero va el diálogo. Después, en SQL Server y Azure SQL, la [barrera de ejecución](/es/run/production#update-or-delete-without-where) lee los lotes, y en una conexión etiquetada como **Producción** la [protección de Producción](/es/run/production) los revisa a continuación. Las dos leen solo el texto SQL, así que un parámetro nunca hace que un script sea seguro o de solo lectura, ni al revés:

- `SELECT Name FROM dbo.People WHERE Id = @id;` se ejecuta al momento.
- `UPDATE dbo.People SET Name = @name WHERE Id = @id;` pregunta antes **¿Ejecutar en Producción?**.
- `UPDATE dbo.People SET Active = @active;` pregunta **¿Ejecutar sin WHERE?** y después, en Producción, **¿Ejecutar en Producción?**.

La ejecución que pasa las dos ejecuta exactamente los lotes que revisaron, en la pestaña desde la que la lanzaste, con los valores que diste. **Cancelar** en cualquiera de las dos preguntas no ejecuta nada y descarta los valores de esa ejecución. El diálogo los sigue recordando en la pestaña. Una ejecución que la barrera o la protección descartan sin preguntar, porque había otro diálogo abierto, tampoco deja valores atrás: la siguiente ejecución siempre trae los suyos.

## Exportar todas las filas y Actualizar {#export-all-rows-and-refresh}

- **Exportar todas las filas** de un script con parámetros abre antes el diálogo. La exportación espera con su ejecución, escribe solo las filas que eligen tus valores, y los valores llegan al servidor como parámetros, igual que con **Ejecutar**. **Cancelar** en el diálogo termina las dos: no se ejecuta nada y no se escribe ningún archivo. Consulta [Exportar todas las filas](/es/run/export).
- **Actualizar** después de [editar la cuadrícula](/es/run/edit-data) vuelve a ejecutar la consulta que cargó la cuadrícula, así que abre otra vez el diálogo, con los últimos valores que diste. Nunca los reutiliza sin preguntar.

## Limitaciones

- Un plan estimado (**Ctrl+L**) no pide parámetros. Declara las variables en el script para ver su plan.
- Los valores solo entran. Un `SET @x = …` o `SELECT @x = …` sobre un parámetro no vuelve al diálogo.
- Hasta 100 parámetros por ejecución.
- Las vistas previas de tablas, las lecturas del Agente y las demás consultas que genera SQL Studio nunca usan parámetros.

## Solución de problemas

| Problema | Qué hacer |
| --- | --- |
| El diálogo no se abre y SQL Server dice **Must declare the scalar variable** | El analizador no pudo leer el script. Corrige el error de sintaxis que indica SQL Server, o declara la variable. |
| **Revisando el script. Vuelve a intentarlo en un momento.** | El analizador estaba formateando o revisando otro script. Pulsa **F5** otra vez. |
| Una tabla temporal desapareció tras un lote con parámetros | Créala en un lote sin parámetros. Consulta el aviso de arriba. |
| El tipo sugerido es `nvarchar(4000)` | Nada le indicó el tipo a SQL Studio. Elige uno de la lista, sobre todo para números y fechas, para que el servidor compare valores del mismo tipo. |
| **No se ejecutó nada: cambió la pestaña o se abrió un diálogo. Vuelve a ejecutar.** | Otra pestaña u otro diálogo tomó el control mientras SQL Studio leía el script. Pulsa **F5** otra vez. |

## Siguientes pasos

- [La protección de Producción](/es/run/production)
- [Historial de consultas](/es/run/history)
- [Seguridad y privacidad](/es/security#query-parameters)
