---
title: Análisis de T-SQL
description: Mientras escribes, SQL Studio analiza tu T-SQL en un proceso aparte sin conexión a la base de datos y marca UPDATE o DELETE sin WHERE, comparaciones con NULL, predicados que impiden buscar en un índice, NOLOCK y más, con un panel Problemas, un interruptor por regla y una comprobación antes de ejecutar scripts arriesgados.
---

# Análisis de T-SQL

Mientras escribes, SQL Studio lee tu T-SQL y marca las instrucciones que probablemente son un error o que impiden que SQL Server use un índice. Solo analiza: no se envía nada al servidor y no se ejecuta nada.

**Lo que aprenderás**

- Cuándo se ejecuta el análisis, dónde y qué no hace nunca.
- Cómo muestran los hallazgos las marcas de línea, el panel **Problemas** y la barra de estado.
- Cada regla, con lo que marca, lo que deja pasar y por qué.
- Cómo desactivar reglas.
- Cómo el análisis detiene un script con un `UPDATE` o `DELETE` sin `WHERE` antes de que se ejecute.

## Cómo funciona {#how-it-works}

1. Unos 600 ms después de que dejas de escribir, SQL Studio divide el script de la pestaña en lotes por las líneas `GO`, exactamente como hace una ejecución.
2. Envía los lotes a un proceso de análisis: un proceso controlador aparte que los lee con el analizador de T-SQL de Microsoft (`TSql170Parser`). Ese proceso **no tiene conexión a ninguna base de datos**, así que nada llega al servidor y nada se ejecuta.
3. Los hallazgos vuelven con su línea dentro de cada lote, y SQL Studio los coloca en las líneas del editor.

El análisis abarca todo el script de la pestaña, también cuando hay una parte seleccionada. Funciona en conexiones de SQL Server y Azure SQL, y en una pestaña cuya conexión está cerrada. No se ejecuta:

- En el **Ejemplo local (SQLite)**: sus scripts usan sintaxis SQLite, que el analizador de T-SQL no puede leer.
- En un script de más de 4 MiB.

El proceso de análisis es independiente del analizador que usan [Formatear SQL](/es/editor/formatting) y la [protección de Producción](/es/run/production), así que escribir nunca retrasa a ninguno de los dos.

## Ver los hallazgos {#see-the-findings}

![El editor con una barra roja, ámbar o azul junto a cada línea con un hallazgo, una línea de color bajo cada instrucción o expresión, y 8 problemas en la barra de estado](/screenshots/es/analysis-markers.png)

| Dónde | Qué muestra |
| --- | --- |
| Números de línea | Una barra roja (error), ámbar (advertencia) o azul (información) junto a cada línea con un hallazgo. Deja el puntero sobre ella para leer el hallazgo en la barra de estado; haz clic en ella para poner el cursor ahí. |
| Bajo el código | Una línea bajo la instrucción o la expresión a la que se refiere el hallazgo, del mismo color. |
| Barra de estado | Un distintivo como **8 problemas**, del color del hallazgo más grave. Haz clic en él para abrir **Problemas**. |
| Pestaña **Problemas** | Todos los hallazgos de la pestaña, en el orden del script. |

Las marcas siguen al texto que se analizó. Mientras escribes, se quedan donde estaban hasta el siguiente análisis, unos 600 ms después de que te detienes.

### El panel Problemas {#the-problems-panel}

Ábrelo con **Ver → Problemas**, con **Ctrl+Shift+M** o con la pestaña **Problemas**, junto a **Resultados**, **JSON**, **Mensajes** y **Plan**. Pulsa **Ctrl+Shift+M** otra vez para volver a los resultados.

![El panel Problemas con los interruptores de las reglas SQL001 a SQL008 arriba y, debajo, una fila por hallazgo con su gravedad, su regla, su mensaje y su línea](/screenshots/es/problems-panel.png)

| Columna | Contenido |
| --- | --- |
| **Gravedad** | **Error**, **Advertencia** o **Información**. |
| **Regla** | El identificador de la regla, como `SQL003`. |
| **Mensaje** | Qué hace la instrucción y cómo corregirla. |
| **Línea** | La línea del editor. Haz clic en la fila para poner el cursor en esa línea y esa columna. |

Cuando no hay nada que mostrar, el panel dice por qué: **No se encontraron problemas en esta pestaña.**, **Analizando…**, que el ejemplo no se analiza o que los scripts de más de 4 MiB no se analizan.

## Reglas {#rules}

| Regla | Gravedad | Encuentra |
| --- | --- | --- |
| [SQL000](#sql000-syntax-error) | Error | Un lote que no se puede analizar |
| [SQL001](#sql001-update-or-delete-without-where) | Error | `UPDATE` o `DELETE` sin `WHERE` |
| [SQL002](#sql002-comparison-with-null) | Advertencia | `= NULL`, `<> NULL`, `!= NULL` |
| [SQL003](#sql003-function-or-arithmetic-on-a-column) | Advertencia | Una función o aritmética sobre una columna en `WHERE` u `ON` |
| [SQL004](#sql004-nolock-or-readuncommitted) | Advertencia | Las sugerencias de tabla `NOLOCK` o `READUNCOMMITTED` |
| [SQL005](#sql005-select-in-saved-code) | Información | `SELECT *` en una vista, un procedimiento, una función o un `INSERT … SELECT` |
| [SQL006](#sql006-table-without-schema) | Información | Un nombre de tabla o de vista sin su esquema |
| [SQL007](#sql007-like-with-a-leading) | Información | `LIKE` con un patrón que empieza por `%` |
| [SQL008](#sql008-deprecated-feature) | Advertencia | `TEXT`, `NTEXT`, `IMAGE`, y `SET ROWCOUNT` antes de DML |

Cada regla informa solo de lo que demuestra el árbol de análisis. Cuando una regla no puede ser precisa con una construcción, no dice nada en lugar de adivinar; por eso los ejemplos de abajo recogen lo que cada regla deja pasar con el mismo cuidado que lo que marca.

### SQL000 Error de sintaxis {#sql000-syntax-error}

Un lote que el analizador no puede leer es un solo problema, situado en el primer error del analizador y con su mensaje: **Error de sintaxis: Incorrect syntax near 'SELEC'.** Los demás lotes se siguen analizando. Un lote con un carácter NUL y una línea `GO` incorrecta, como `GO 0`, se notifican igual. Esta regla no se puede desactivar.

### SQL001 UPDATE o DELETE sin WHERE {#sql001-update-or-delete-without-where}

**Este DELETE no tiene WHERE y cambia todas las filas de [dbo].[Orders].**

| Marca | Deja pasar |
| --- | --- |
| `UPDATE dbo.Orders SET Status = 'Shipped';` | `UPDATE dbo.Orders SET Status = 'Shipped' WHERE Id = 7;` |
| `DELETE FROM #work;` | `DELETE dbo.Orders WHERE CURRENT OF orders_cursor;` |
| `UPDATE o SET Status = 1 FROM Sales.Orders AS o;`, que el mensaje nombra como `[Sales].[Orders]` | `DELETE TOP (100) FROM dbo.Log;`: `TOP` limita las filas |
| | `DELETE FROM @rows;`: una variable de tabla solo vive en su lote |
| | `WITH old AS (SELECT * FROM dbo.Log WHERE d < @cut) DELETE FROM old;`: la expresión filtra |
| | `UPDATE o SET … FROM dbo.Orders AS o JOIN dbo.Lines AS l ON l.OrderId = o.Id;`: la combinación interna filtra |
| | `TRUNCATE TABLE dbo.Log;` y `MERGE` |

**Por qué:** una instrucción sin `WHERE` cambia todas las filas, y rara vez es lo que se pretende. Antes de que un script así se ejecute en una conexión de SQL Server, SQL Studio [pregunta primero](/es/run/production#update-or-delete-without-where). Una instrucción dentro del cuerpo de un procedimiento, una función o un desencadenador también se marca, pero solo se ejecuta cuando se ejecuta el módulo: crear el módulo no pregunta.

### SQL002 Comparación con NULL {#sql002-comparison-with-null}

**Una comparación con NULL nunca es verdadera. Usa IS NULL.**

| Marca | Deja pasar |
| --- | --- |
| `WHERE City = NULL` | `WHERE City IS NULL` |
| `WHERE NULL <> City`, con la sugerencia `IS NOT NULL` | `UPDATE dbo.t SET City = NULL WHERE …`: una asignación |
| `CASE WHEN City != NULL THEN 1 END` | `WHERE City > NULL` |

**Por qué:** con el valor predeterminado `ANSI_NULLS ON`, una comparación con `NULL` da un resultado desconocido, nunca verdadero, así que el filtro no devuelve filas y la condición nunca se cumple.

### SQL003 Función o aritmética sobre una columna {#sql003-function-or-arithmetic-on-a-column}

**YEAR(o.OrderDate) impide buscar en el índice de la columna. Compara la columna sin transformar.**

La regla lee las comparaciones, los `BETWEEN` y las listas `IN` de `WHERE` y `ON`. Marca un lado que aplica a una columna una función, `CAST`, `CONVERT`, `COALESCE`, `ISNULL`, `IIF`, `NULLIF` o aritmética (`+ - * / %`), cuando el otro lado solo contiene constantes, variables o parámetros.

| Marca | Deja pasar |
| --- | --- |
| `WHERE YEAR(OrderDate) = 2026` | `WHERE OrderDate >= '2026-01-01' AND OrderDate < '2027-01-01'` |
| `WHERE Total + 1 = @limit` | `WHERE OrderDate >= DATEADD(day, -7, @today)`: la columna está sin transformar |
| `WHERE ISNULL(Discount, 0) BETWEEN 1 AND 5` | `WHERE CAST(OrderDate AS date) = @day`: SQL Server todavía puede buscar en el índice |
| `WHERE LEFT(Code, 2) IN ('MX', 'PE')` | `ON a.Id + 1 = b.Id`: los dos lados tienen columnas |
| `ON u.Id = t.Id AND UPPER(u.Code) = 'A'` | `WHERE YEAR(d) = (SELECT MAX(y) FROM dbo.Years)`: una subconsulta |
| | `SELECT YEAR(OrderDate) …` y `HAVING SUM(Total) > 1` |

**Por qué:** un índice guarda los valores de la columna, no los resultados de la función. SQL Server tiene que calcular la expresión para cada fila y hacer un recorrido en lugar de una búsqueda en el índice.

### SQL004 NOLOCK o READUNCOMMITTED {#sql004-nolock-or-readuncommitted}

**NOLOCK lee datos sin confirmar: las filas pueden repetirse, faltar o revertirse.**

| Marca | Deja pasar |
| --- | --- |
| `FROM dbo.Orders WITH (NOLOCK)` | `FROM dbo.Orders WITH (UPDLOCK, ROWLOCK)` |
| `JOIN dbo.Lines WITH (READUNCOMMITTED)` | |

**Por qué:** una lectura sucia puede ver una fila dos veces o ninguna mientras se dividen las páginas, y puede devolver cambios que después se revierten. Considera en su lugar el aislamiento `READ COMMITTED SNAPSHOT` o `SNAPSHOT`.

### SQL005 SELECT * en código guardado {#sql005-select-in-saved-code}

**SELECT \* en una vista, procedimiento o función cambia con la tabla. Enumera las columnas.**

| Marca | Deja pasar |
| --- | --- |
| `CREATE VIEW dbo.v AS SELECT * FROM dbo.Orders` | `SELECT * FROM dbo.Orders`: una consulta puntual |
| `CREATE PROCEDURE dbo.p AS SELECT o.* FROM dbo.Orders AS o` | `… WHERE EXISTS (SELECT * FROM dbo.Lines …)`: solo pregunta si existe una fila |
| `INSERT INTO dbo.Archive SELECT * FROM dbo.Orders` | `SELECT COUNT(*) …` |

**Por qué:** una vista conserva la lista de columnas que tenía cuando se creó, y un `INSERT … SELECT *` falla o desplaza los valores cuando una de las dos tablas gana una columna.

### SQL006 Tabla sin esquema {#sql006-table-without-schema}

**[Orders] no tiene esquema. Escríbelo como esquema.nombre, por ejemplo dbo.**

| Marca | Deja pasar |
| --- | --- |
| `SELECT Id FROM Orders` | `SELECT Id FROM dbo.Orders` |
| `CREATE TABLE Orders (…)`, `DROP VIEW v`, `TRUNCATE TABLE w`, `CREATE INDEX … ON Orders (…)` | Las tablas temporales (`#work`), las variables de tabla y las expresiones de tabla comunes |
| `UPDATE o SET … FROM Orders AS o …`, en `Orders` | El propio alias `o`, e `inserted` y `deleted` en un desencadenador |

**Por qué:** un nombre sin esquema se resuelve con el esquema predeterminado de cada usuario, así que el mismo script puede llegar a otra tabla con otro inicio de sesión, y SQL Server dedica tiempo a resolverlo.

### SQL007 LIKE con % al inicio {#sql007-like-with-a-leading}

**LIKE '%son' empieza con un comodín, así que lee todas las filas.**

| Marca | Deja pasar |
| --- | --- |
| `WHERE Name LIKE '%son'` | `WHERE Name LIKE 'son%'` |
| `WHERE t.Name NOT LIKE N'%a%'` | `WHERE Name LIKE @pattern`: el patrón es desconocido |

**Por qué:** un índice puede buscar un prefijo conocido. Un patrón que empieza por `%` no tiene ninguno, así que SQL Server lee todas las filas. Para buscar palabras, considera la búsqueda de texto completo.

### SQL008 Función obsoleta {#sql008-deprecated-feature}

**TEXT está obsoleto. Usa varchar(max), nvarchar(max) o varbinary(max).**

| Marca | Deja pasar |
| --- | --- |
| `text`, `ntext` e `image` en una tabla, una variable, un parámetro o un `CAST` | `nvarchar(max)` y `varbinary(max)` |
| `SET ROWCOUNT 500;` seguido de `DELETE`, `UPDATE`, `INSERT` o `MERGE` en el lote | `SET ROWCOUNT 500;` antes de un `SELECT`, y `SET ROWCOUNT 0` antes del DML |

**Por qué:** estos tipos, y `SET ROWCOUNT` en los cambios de datos, están obsoletos y se quitarán de SQL Server. Usa los tipos `(max)` y `TOP`.

## Activar y desactivar reglas {#turn-rules-on-and-off}

La parte superior del panel **Problemas** tiene un interruptor por cada regla, de `SQL001` a `SQL008`. Haz clic en uno para desactivar su regla: sus hallazgos salen de la lista, de las marcas y del recuento. Haz clic otra vez para volver a activarla. Cuando el puntero está sobre un interruptor, la barra de estado nombra la regla y explica por qué importa.

SQL Studio guarda tu elección en `settings.json`, como `"disabled_rules": ["SQL006"]`. Los errores de sintaxis siempre se muestran.

::: warning La comprobación antes de ejecutar ignora los interruptores
Desactivar `SQL001` oculta sus marcas, pero un script con un `UPDATE` o `DELETE` sin `WHERE` sigue preguntando antes de ejecutarse. Consulta [la comprobación antes de ejecutar](/es/run/production#update-or-delete-without-where).
:::

## Límites {#limits}

| Qué | Límite |
| --- | --- |
| Script que se analiza mientras escribes | 4 MiB |
| Hallazgos por script | 500 |
| Espera tras la última edición | Unos 600 ms |

El análisis lee el texto que tiene delante. No sigue los procedimientos que llamas, no lee la definición de una vista, no ejecuta el SQL dinámico de `EXEC (…)` o `sp_executesql` y no conoce tus tablas, así que no puede saber si una columna tiene un índice. Las columnas cuentan los caracteres como lo hace el analizador de T-SQL: un carácter fuera del plano multilingüe básico, como un emoji, cuenta como dos.

## Siguientes pasos {#next-steps}

- [Protección de Producción y la comprobación de WHERE](/es/run/production)
- [Formatear SQL](/es/editor/formatting)
- [Atajos de teclado](/es/reference/shortcuts)
