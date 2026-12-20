---
title: Planes de ejecución
description: Muestra el plan estimado de un script sin ejecutarlo (Ctrl+L), captura los planes reales de las ejecuciones de una pestaña (Ctrl+M), lee la pestaña Plan columna por columna, actúa sobre sus advertencias y guarda planes como .sqlplan.
---

# Planes de ejecución

Un plan de ejecución muestra cómo SQL Server ejecuta una consulta: qué índices lee, cómo combina las tablas, cuántas filas espera en cada paso y dónde se va el costo. SQL Studio muestra dos tipos de planes en la pestaña **Plan**, junto a **Mensajes**:

| Plan | Atajo | ¿Ejecuta tu SQL? | Confirmación de Producción | Historial de consultas |
| --- | --- | --- | --- | --- |
| **Estimado** | **Ctrl+L** (**Consulta → Mostrar plan estimado**) | No. SQL Server solo lo compila. | No hace falta | No se registra |
| **Real** | **Ctrl+M** (**Consulta → Incluir plan real**) y luego **F5** | Sí. Es una ejecución normal. | Se aplica | Se registra |

**Requisitos previos**

- Una conexión a SQL Server o Azure SQL Database. El ejemplo SQLite no tiene planes de ejecución: su pestaña **Plan** dice *Los planes de ejecución requieren SQL Server*.
- Según la documentación de Microsoft, el permiso `SHOWPLAN` en cada base de datos a la que hace referencia la consulta, además de los permisos para ejecutar las propias instrucciones.

![La pestaña Plan con un plan estimado, sus operadores, estimaciones y advertencias](/screenshots/es/plan-estimated.png)

## Una base de datos de práctica {#a-practice-database}

Los ejemplos de esta página usan dos tablas con suficientes filas como para que SQL Server tome decisiones reales. Primero crea una base de datos de pruebas (por ejemplo `PlanLab`; consulta [Crear bases de datos](/es/explore/databases)), actívala y ejecuta este script una sola vez con **F5**. Nunca lo ejecutes en un servidor de producción.

```sql
CREATE TABLE dbo.Customers (
    CustomerId int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Customers PRIMARY KEY,
    Name nvarchar(100) NOT NULL,
    City nvarchar(60) NOT NULL,
    Code varchar(20) NOT NULL
);

CREATE TABLE dbo.Orders (
    OrderId int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId int NOT NULL CONSTRAINT FK_Orders_Customers REFERENCES dbo.Customers (CustomerId),
    OrderDate date NOT NULL,
    Total decimal(12, 2) NOT NULL
);
GO

WITH n AS (
    SELECT TOP (2000) ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) AS i
    FROM sys.all_columns AS a CROSS JOIN sys.all_columns AS b
)
INSERT INTO dbo.Customers (Name, City, Code)
SELECT CONCAT(N'Customer ', i),
       CHOOSE(CAST(i % 5 AS int) + 1, N'Monterrey', N'Puebla', N'Mérida', N'León', N'Toluca'),
       CONCAT('C-', RIGHT(CONCAT('0000', i), 5))
FROM n;

WITH n AS (
    SELECT TOP (200000) ROW_NUMBER() OVER (ORDER BY (SELECT NULL)) AS i
    FROM sys.all_columns AS a CROSS JOIN sys.all_columns AS b
)
INSERT INTO dbo.Orders (CustomerId, OrderDate, Total)
SELECT CAST(i % 2000 AS int) + 1,
       DATEADD(day, -CAST(i % 730 AS int), CAST('2026-12-01' AS date)),
       CAST(i % 500 AS decimal(12, 2)) * 3.75 + 10
FROM n;
GO
```

Después elige **Conexión → Actualizar catálogo** para que las tablas aparezcan en el **Explorador de objetos**.

## Planes estimados (Ctrl+L)

1. Escribe o selecciona el SQL que quieres examinar. Si hay una selección, solo cuenta la selección. Si no, cuenta todo el script.
2. Pulsa **Ctrl+L** o elige **Consulta → Mostrar plan estimado**.
3. Se abre la pestaña **Plan**. La barra de estado dice **Plan estimado listo · no se ejecutó nada**.

### Por qué un plan estimado no ejecuta nada {#why-an-estimated-plan-runs-nothing}

SQL Server tiene una opción de sesión, `SET SHOWPLAN_XML ON`. Mientras está activa, el servidor compila cada instrucción que recibe y devuelve su plan como XML **sin ejecutarla**. La opción sigue activa hasta que una instrucción la desactiva. Ahí está el riesgo: si tu script tuviera `SET SHOWPLAN_XML OFF`, todo lo que viniera después se ejecutaría de verdad.

Por eso SQL Studio revisa todo el script antes de tocar tu sesión:

1. **Divide el script en cada `GO`** y analiza cada lote con el analizador de T-SQL en tu equipo. En este paso no se envía nada al servidor.
2. **Rechaza el script** si algún lote no se puede analizar o si alguna instrucción cambia `SHOWPLAN_ALL`, `SHOWPLAN_TEXT`, `SHOWPLAN_XML`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` o `FMTONLY`. La revisión encuentra esas instrucciones en cualquier lugar, también dentro de un `IF`, de un bloque `TRY`, de un bucle o del cuerpo de un `CREATE PROCEDURE`. Los comentarios y las cadenas que solo contienen esas palabras no son problema.
3. **Activa el modo de plan en su propio comando**: `SET SHOWPLAN_XML ON;` se envía solo, nunca mezclado con tu texto.
4. **Envía cada lote una vez.** Un contador como `GO 3` se ignora, porque el plan es el mismo. Cada lote tiene un límite de 60 segundos. En modo de plan, un lote solo puede devolver planes: si el servidor devolviera filas, SQL Studio se detendría con *El servidor devolvió filas en lugar de un plan. SQL Studio se detuvo.*
5. **Desactiva el modo de plan** con `SET SHOWPLAN_XML OFF;` en un paso `finally`, así que también ocurre después de un error o de que pulses **Esc**. Solo entonces lee `@@TRANCOUNT`.
6. **Si no puede desactivar el modo de plan**, cierra la sesión en lugar de dejarla en ese modo, con el mensaje *SQL Studio no pudo desactivar SHOWPLAN_XML y cerró la sesión. Vuelve a conectar para continuar.*

Como no se ejecuta nada, un plan estimado no necesita la confirmación **Ejecutar en Producción** y no se registra en el [historial de consultas](/es/run/history).

### Cuando SQL Studio rechaza un script {#when-sql-studio-refuses-a-script}

Un script rechazado indica la línea en **Mensajes**, con **Ir a la línea**, y nada llega al servidor. Por ejemplo, este script intenta desactivar el modo de plan a mitad de camino:

```sql
SELECT COUNT_BIG(*) FROM dbo.Orders;
GO
SET SHOWPLAN_XML OFF;
GO
DELETE FROM dbo.Orders;
```

**Ctrl+L** responde con:

```text
Plan estimado rechazado · línea 3
El script cambia SHOWPLAN_XML, lo que podría ejecutar los lotes siguientes. Quita esa
instrucción: SQL Studio activa y desactiva SHOWPLAN_XML por sí mismo. No se envió nada al servidor.
```

Un script con un error de sintaxis se rechaza igual, con **Error de sintaxis · línea N**, el mensaje del analizador y *El plan estimado requiere un script sin errores de sintaxis. No se envió nada al servidor.*

::: info Objetos que el script crearía
En modo de plan no se ejecuta nada, así que una tabla que el script crea todavía no existe. Una instrucción posterior que la use puede fallar al compilar, por ejemplo con `Invalid object name '#Work'`. Crea el objeto primero o examina las instrucciones por separado.
:::

## Planes reales (Ctrl+M)

Un plan real sale de una ejecución de verdad, con el número de filas que produjo cada operador.

1. Pulsa **Ctrl+M** o elige **Consulta → Incluir plan real**. La opción del menú muestra una marca y la barra de estado dice **Plan real activado: las ejecuciones de esta pestaña devuelven su plan**. El ajuste pertenece solo a esta pestaña.
2. Ejecuta la consulta con **F5**, **Ctrl+Enter** o **Ejecutar**.
3. Los resultados aparecen como siempre. Los planes salen de los conjuntos de resultados y pasan a la pestaña **Plan**. Si la ejecución no devolvió conjuntos de resultados, la pestaña **Plan** se abre sola.
4. Vuelve a pulsar **Ctrl+M** para dejar de incluir planes (**Plan real desactivado**).

![La pestaña Plan de un plan real, con filas estimadas y reales lado a lado](/screenshots/es/plan-actual.png)

::: warning Un plan real es una ejecución de verdad
Con **Incluir plan real** activado, tu script se ejecuta completo: los inserts insertan y los deletes borran. Pasa por la [protección de Producción](/es/run/production), se registra en el [historial de consultas](/es/run/history) y SQL Studio lee `@@TRANCOUNT` después, como tras cualquier ejecución. Usa **Ctrl+L** cuando solo quieras mirar.
:::

Alrededor de la ejecución, SQL Studio envía `SET STATISTICS XML ON;` antes de tus lotes y `SET STATISTICS XML OFF;` después, cada uno en su propio comando, también después de un error o una cancelación. Si esa última instrucción falla, SQL Studio cierra la sesión en lugar de dejarla capturando planes, y tienes que volver a conectar.

Un plan estimado devuelve un plan por lote. Un plan real devuelve un plan por cada instrucción que se ejecutó, así que un script con varias instrucciones muestra varios planes.

## Leer la pestaña Plan

La pestaña **Plan** muestra cada instrucción y sus operadores como filas con sangría. La sangría dibuja el árbol: las entradas de un operador quedan un nivel por debajo de él.

### Tipos de fila

| Fila | Qué muestra |
| --- | --- |
| **Plan** | `Plan 2 de 5 · real`. Aparece cuando hay varios planes, o cuando un plan no se pudo mostrar o se recortó. |
| Instrucción (en negrita) | El tipo de instrucción y su texto en una línea, por ejemplo `SELECT · SELECT Name, City FROM dbo.Customers …`, con sus filas estimadas y su costo de subárbol. |
| Nota | Un detalle de la instrucción de arriba: una conversión implícita que informó SQL Server, una sugerencia de **Índice faltante** o los **Parámetros**. |
| Operador | Un paso del plan, con sangría bajo el operador que consume sus filas. |

### Columnas

| Columna | Significado |
| --- | --- |
| **Operador** | El operador físico, seguido del lógico entre paréntesis cuando son distintos, por ejemplo `Hash Match (Inner Join)`. Los nombres de operador vienen de SQL Server y están en inglés. |
| **Objeto o índice** | La tabla, el índice después de un punto y el alias después de un espacio, por ejemplo `[dbo].[Orders].[PK_Orders] [o]`. |
| **Filas est.** | Filas estimadas **para todas las ejecuciones**: las filas por ejecución multiplicadas por el número estimado de ejecuciones. Así se pueden comparar con las filas reales. |
| **Filas reales** | Solo en planes reales: las filas que produjo el operador, sumadas en todos los hilos y ejecuciones. |
| **Costo** | La parte propia del operador en el costo estimado de su instrucción, en porcentaje: su costo de subárbol menos los costos de subárbol de sus entradas. |
| **Subárbol** | El costo estimado del subárbol: este operador más todo lo que hay debajo. |
| **Advertencias** | Las advertencias encontradas en el operador. |

Todos los costos son estimaciones de SQL Server, también en un plan real. Cuando el panel es estrecho, se ocultan **Subárbol** y luego el texto de **Advertencias**. Las filas con advertencias siguen coloreadas y marcadas con un **!** rojo, y al pasar el puntero sobre una fila la barra de estado nombra sus advertencias.

Desplázate con la rueda del ratón o las flechas. Haz clic en una fila para seleccionarla: la selección decide qué plan usan **Copiar XML** y **Guardar .sqlplan**.

### Parámetros

En una instrucción parametrizada, una nota de **Parámetros** lista cada parámetro con el valor para el que SQL Server **compiló** el plan y, en un plan real, el valor **en ejecución**, por ejemplo `@c compilado (7) · en ejecución (7)`. Una diferencia entre los dos puede explicar un plan que le va bien a un valor pero no a otro.

## Advertencias

SQL Studio resalta cinco problemas. Cada uno tiene una causa y una solución típicas.

| Advertencia | Dónde | Qué significa | Qué probar |
| --- | --- | --- | --- |
| **Conversión implícita** | Operador, o una nota bajo la instrucción | Un predicado compara valores de tipos distintos, así que SQL Server convierte una columna (`CONVERT_IMPLICIT`). Eso puede impedir una búsqueda por índice y distorsionar las estimaciones. | Compara con un valor o variable del tipo exacto de la columna. |
| **Índice faltante** | Nota bajo la instrucción | El optimizador de SQL Server sugiere un índice que podría ayudar a esta instrucción, con su impacto estimado. | Revísalo con **Insertar en pestaña**. Nunca se ejecuta solo. |
| **Volcado a tempdb** | Operador | Un sort o un hash se quedó sin su concesión de memoria y escribió en `tempdb`. | Revisa las estimaciones que lo alimentan, reduce las filas o columnas que maneja o agrega un índice que lo apoye. |
| **Sin predicado de combinación** | Operador de combinación | Dos entradas se combinan sin condición, lo que multiplica las filas. | Agrega la condición `ON` que falta. |
| **Estimación errónea** | Operador, solo en planes reales | Las filas estimadas y las reales difieren 10× o más (cero cuenta como uno); se muestra como `Estimación errónea (est. 60000, real 1850)`. | Actualiza las estadísticas, evita ocultarle valores al optimizador o recompila con el valor real. |

El texto de las advertencias es rojo. Una fila cuya única advertencia es una estimación errónea se muestra en dorado.

### Sugerencias de índice faltante

Una nota de **Índice faltante** muestra la sugerencia como una instrucción `CREATE INDEX` con todos los nombres entre corchetes. Su botón **Insertar en pestaña** abre una pestaña nueva, como `Indice3.sql`, con un texto parecido a este:

```sql
-- Índice sugerido por SQL Server. Impacto estimado: 87.5%
CREATE NONCLUSTERED INDEX [IX_Orders_OrderDate]
ON [PlanLab].[dbo].[Orders] ([OrderDate])
INCLUDE ([Total]);
```

SQL Studio nunca lo ejecuta. Es texto para que lo revises: la sugerencia considera una sola instrucción, ignora el costo de mantener el índice en las escrituras y puede solaparse con un índice que ya tienes. Cámbiale el nombre, ajusta las columnas y ejecútalo tú si tiene sentido. En una conexión de **Producción**, ejecutarlo pregunta antes **¿Ejecutar en Producción?**.

## Copiar XML y Guardar .sqlplan

Los botones a la derecha de la pestaña **Plan** actúan sobre el plan de la fila seleccionada:

| Botón | Qué hace |
| --- | --- |
| **Explicar** | Abre el chat de IA con este plan adjunto. Consulta [Explicar un plan con el asistente](/es/performance/explain). |
| **Copiar XML** (o **Ctrl+C**) | Copia el XML de showplan del plan. |
| **Guardar .sqlplan** | Guarda el XML como archivo `.sqlplan` (el nombre predeterminado es `PlanDeEjecucion.sqlplan`). SQL Server Management Studio abre estos archivos como planes gráficos. |
| **Fijar como referencia**, **Comparar con la referencia**, **×** | Conservan este plan en memoria, comparan con él un plan posterior lado a lado y lo quitan. No se ejecuta nada. Consulta [Comparar planes](/es/performance/compare-plans). |

SQL Studio lee el XML de los planes con un analizador que rechaza DTD y entidades externas. Conserva hasta 256 planes por ejecución, 8 MiB por plan y 32 MiB en total. Un plan más grande muestra una fila **Plan** con **plan demasiado grande para mostrarlo (más de 8 MiB, o 32 MiB en total)** y no tiene XML que copiar. Un plan con más de 2000 instrucciones o 20 000 operadores muestra **solo las primeras instrucciones y operadores**.

## Ejemplos, de lo simple a lo complejo

Ejecuta cada ejemplo en la base de datos de práctica. Tus planes pueden variar en detalles según la versión del servidor, la configuración y las estadísticas.

### 1. Una búsqueda de una sola fila

```sql
SELECT Name, City
FROM dbo.Customers
WHERE CustomerId = 42;
```

Pulsa **Ctrl+L**. El plan tiene un solo operador: `Clustered Index Seek` sobre `[dbo].[Customers].[PK_Customers]`, con una estimación de 1 fila. Es la forma más barata de leer una fila. SQL Server puede parametrizar una consulta tan simple y, en ese caso, una nota de **Parámetros** muestra el valor para el que compiló.

### 2. Un recorrido que sugiere un índice

```sql
SELECT OrderId, Total
FROM dbo.Orders
WHERE OrderDate >= '2026-11-01';
```

Ningún índice empieza por `OrderDate`, así que SQL Server lee toda la tabla con un `Clustered Index Scan` y suele agregar una nota de **Índice faltante** para un índice sobre `OrderDate` que incluye `Total`. Ten presente esta sugerencia para el ejemplo 4.

### 3. Una conversión implícita

`Code` es `varchar`, pero esta consulta lo compara con un literal `nvarchar` (el prefijo `N`):

```sql
SELECT CustomerId, Name
FROM dbo.Customers
WHERE Code = N'C-00042';
```

El operador que lee `Customers` muestra **Conversión implícita**, porque SQL Server convierte cada valor de `Code` a `nvarchar` antes de comparar. Quita la `N` para que los dos lados tengan el mismo tipo:

```sql
SELECT CustomerId, Name
FROM dbo.Customers
WHERE Code = 'C-00042';
```

La advertencia desaparece. Con un índice sobre `Code`, la consulta corregida puede buscar en lugar de recorrer:

```sql
CREATE INDEX IX_Customers_Code ON dbo.Customers (Code);
```

### 4. Una combinación con un índice faltante

```sql
SELECT c.City, COUNT_BIG(*) AS Orders, SUM(o.Total) AS Revenue
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
WHERE o.OrderDate >= '2026-11-01'
GROUP BY c.City
ORDER BY Revenue DESC;
```

El plan estimado suele mostrar una combinación (por ejemplo `Hash Match (Inner Join)`), una agregación, un sort y un recorrido de `[dbo].[Orders]` con alias `[o]` que se lleva la mayor parte del **Costo**. Una nota de **Índice faltante** propone un índice sobre `OrderDate` que incluye `CustomerId` y `Total`.

1. Haz clic en **Insertar en pestaña** en la nota.
2. Lee la sugerencia y ponle el nombre que prefieras.
3. Ejecútala con **F5** en esa pestaña.
4. Vuelve a la consulta y pulsa **Ctrl+L** otra vez. El recorrido de `Orders` se convierte en un `Index Seek` sobre el nuevo índice y el costo de subárbol de la instrucción baja.

Para medir la diferencia en lugar de leer estimaciones, consulta [Estadísticas de E/S y tiempo](/es/performance/statistics).

### 5. Filas estimadas frente a filas reales

Una variable local le oculta su valor al optimizador, que entonces adivina:

```sql
DECLARE @since date = '2026-11-25';

SELECT OrderId, Total
FROM dbo.Orders
WHERE OrderDate >= @since;
```

1. Pulsa **Ctrl+M** para incluir el plan real y luego **F5**.
2. En la pestaña **Plan**, compara **Filas est.** y **Filas reales** en el operador que lee `Orders`. La suposición suele quedar lejos del conteo real, y SQL Studio marca el operador con **Estimación errónea**.
3. Agrega `OPTION (RECOMPILE)`, que permite a SQL Server compilar con el valor actual de la variable, y vuelve a ejecutar:

   ```sql
   DECLARE @since date = '2026-11-25';

   SELECT OrderId, Total
   FROM dbo.Orders
   WHERE OrderDate >= @since
   OPTION (RECOMPILE);
   ```

Ahora la estimación sigue al valor y la advertencia desaparece.

### 6. Parámetros en un plan real

```sql
EXEC sys.sp_executesql
    N'SELECT OrderId, Total FROM dbo.Orders WHERE CustomerId = @c',
    N'@c int',
    @c = 7;
```

Con **Incluir plan real** activado, la instrucción muestra una nota de **Parámetros** con los valores compilado y en ejecución de `@c`. Si después la ejecutas con otro valor mientras se reutiliza el plan en caché, los dos valores pueden diferir.

### 7. Una combinación sin predicado

Las combinaciones al estilo antiguo, separadas por comas, facilitan olvidar una condición:

```sql
SELECT COUNT_BIG(*)
FROM dbo.Customers AS c, dbo.Orders AS o
WHERE o.OrderDate = '2026-11-30';
```

Mírala solo con **Ctrl+L**. La combinación entre `c` y `o` no tiene condición, y SQL Server suele marcarla con **Sin predicado de combinación**. Cada cliente se empareja con cada pedido que coincide. La solución es la condición que falta:

```sql
SELECT COUNT_BIG(*)
FROM dbo.Customers AS c
JOIN dbo.Orders AS o ON o.CustomerId = c.CustomerId
WHERE o.OrderDate = '2026-11-30';
```

## Solución de problemas

| Mensaje o problema | Qué significa |
| --- | --- |
| **Plan estimado rechazado · línea N** | El script cambia una opción de plan. Quita esa instrucción; SQL Studio gestiona `SHOWPLAN_XML` por sí mismo. |
| **Error de sintaxis · línea N** | Un lote no se puede analizar. Usa **Ir a la línea** para corregirlo. |
| **GO incorrecto en la línea N** | Una línea `GO` tiene después algo que no es un contador positivo. El mensaje completo es *GO incorrecto en la línea N. Usa GO o GO seguido de un entero positivo.* |
| `SHOWPLAN permission denied` | Pide el permiso `SHOWPLAN` en la base de datos. |
| `Invalid object name` con **Ctrl+L** | El script hace referencia a un objeto que crearía. Consulta la nota en [Cuando SQL Studio rechaza un script](#when-sql-studio-refuses-a-script). |
| La pestaña **Plan** está vacía después de ejecutar | **Incluir plan real** estaba desactivado en esta pestaña. Pulsa **Ctrl+M** y vuelve a ejecutar. |
| **plan demasiado grande para mostrarlo** | El plan pasa de 8 MiB, o los planes de la ejecución pasan de 32 MiB en total. Examina menos instrucciones a la vez. |
| **no se pudo leer el XML del plan** | El servidor devolvió un XML que SQL Studio no pudo analizar. |
| **Este plan no tiene XML para copiar** | El plan seleccionado era demasiado grande, así que no se guardó su XML. El mensaje completo es *Este plan no tiene XML para copiar: era demasiado grande o no está cargado.* |
| La sesión se cerró después de un plan | SQL Studio no pudo desactivar `SHOWPLAN_XML` o `STATISTICS XML` y cerró la sesión a propósito. Vuelve a conectar. |

## Próximos pasos

- Comprueba si un cambio ayudó con [Comparar planes](/es/performance/compare-plans).
- Mide lecturas y tiempo de CPU con [Estadísticas de E/S y tiempo](/es/performance/statistics).
- [Explica un plan con el asistente](/es/performance/explain).
- Sigue el tutorial [Optimizar una consulta lenta](/es/tutorials/tune-query).
