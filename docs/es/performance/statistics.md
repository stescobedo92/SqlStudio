---
title: Estadísticas de E/S y tiempo
description: Activa SET STATISTICS IO y TIME para las ejecuciones de una pestaña, lee los informes en Mensajes y compara una consulta antes y después de agregar un índice.
---

# Estadísticas de E/S y tiempo

Los planes de ejecución te dicen lo que SQL Server *planea* hacer. Las estadísticas de E/S y tiempo te dicen lo que *costó* una ejecución: cuántas páginas leyó cada tabla y cuánto tiempo de CPU y tiempo transcurrido usó cada instrucción. Son la forma más simple de comprobar si un cambio, como un índice nuevo, de verdad ayudó.

**Requisitos previos**

- Una conexión a SQL Server o Azure SQL Database. El ejemplo SQLite no tiene estadísticas: ahí la opción sigue desactivada y la barra de estado muestra *Las estadísticas de E/S y tiempo requieren SQL Server.*
- Permiso para ejecutar las instrucciones. Según la documentación de Microsoft, estas opciones no necesitan el permiso `SHOWPLAN`.

## Activar las estadísticas

1. Abre la pestaña cuyas ejecuciones quieres medir.
2. Elige **Consulta → Estadísticas de E/S y tiempo**. La opción del menú muestra una marca y la barra de estado dice **Estadísticas de E/S y tiempo activadas: aparecen en Mensajes**.
3. Ejecuta la consulta con **F5**, **Ctrl+Enter** o **Ejecutar**.
4. Abre la pestaña **Mensajes**, junto a **Resultados**, para leer los informes.

Vuelve a elegir la opción del menú para desactivarla (**Estadísticas de E/S y tiempo desactivadas**). Igual que **Incluir plan real**, el ajuste pertenece a la pestaña: las demás pestañas conservan el suyo.

![Mensajes con los informes STATISTICS IO y TIME de una ejecución](/screenshots/es/messages.png)

### Qué hace SQL Studio

En cada ejecución de la pestaña, SQL Studio envía `SET STATISTICS IO, TIME ON;` antes de tus lotes y `SET STATISTICS IO, TIME OFF;` después, cada uno en su propio comando. Tu script no cambia y el historial lo registra exactamente como lo escribiste. La instrucción `OFF` también se envía después de un error o una cancelación. Si falla, SQL Studio cierra la sesión en lugar de dejar las opciones activadas, y tienes que volver a conectar.

Una ejecución con estadísticas es una ejecución normal: ejecuta tu script, espera la confirmación **Ejecutar en Producción** cuando corresponde y se registra en el [historial de consultas](/es/run/history). Puedes combinarla con **Incluir plan real** (**Ctrl+M**) para obtener el plan y las estadísticas de la misma ejecución.

## Leer los informes

SQL Server devuelve los informes como mensajes informativos. **Mensajes** los muestra en orden, mezclados con cualquier otro mensaje de la ejecución, como la salida de `PRINT`. Los textos vienen de SQL Server, no de SQL Studio; los ejemplos de esta página los muestran en inglés.

### STATISTICS TIME

```text
SQL Server parse and compile time:
   CPU time = n ms, elapsed time = n ms.

 SQL Server Execution Times:
   CPU time = n ms,  elapsed time = n ms.
```

| Línea | Significado |
| --- | --- |
| Parse and compile time | Tiempo dedicado a construir el plan. Suele ser 0 cuando SQL Server reutiliza un plan en caché. |
| Execution Times, **CPU time** | Tiempo de procesador que usó la instrucción. |
| Execution Times, **elapsed time** | Tiempo de reloj, incluidas las esperas por disco, por bloqueos y por el envío de filas a SQL Studio. |

Cuando el tiempo transcurrido es mucho mayor que el de CPU, la instrucción pasó la mayor parte del tiempo esperando.

### STATISTICS IO

Una línea por cada tabla que tocó la instrucción:

```text
Table 'Orders'. Scan count n, logical reads n, physical reads n, page server reads n,
read-ahead reads n, page server read-ahead reads n, lob logical reads n, lob physical reads n,
lob page server reads n, lob read-ahead reads n, lob page server read-ahead reads n.
```

| Contador | Significado |
| --- | --- |
| **Scan count** | Cuántas búsquedas o recorridos empezaron en la tabla. |
| **logical reads** | Páginas de 8 KB leídas de memoria. Es el número más útil para comparar: no depende de lo que estuviera en caché. |
| **physical reads**, **read-ahead reads** | Páginas que primero tuvieron que venir del disco. Bajan cuando repites la misma consulta y las páginas ya están en caché. |
| **lob …** | Los mismos contadores para valores grandes como `nvarchar(max)` y `varbinary(max)`. |
| **page server …** | Lecturas de los servidores de páginas en Azure SQL Database Hyperscale. En cualquier otro caso son cero. |

Una línea `Table 'Worktable'` o `Table 'Workfile'` viene de estructuras temporales que SQL Server construyó en `tempdb` para un sort, un hash o un spool.

::: tip Compara lecturas lógicas, no milisegundos
Los tiempos varían con la carga del servidor y con la caché. Las lecturas lógicas son las mismas para el mismo plan y los mismos datos, así que muestran con claridad el efecto de un cambio. Ejecuta cada versión dos veces y compara la segunda ejecución.
:::

## Comparar antes y después de un índice

Estos pasos usan las tablas de práctica de [Planes de ejecución](/es/performance/plans#a-practice-database).

### 1. Mide una búsqueda

```sql
SELECT Name, City
FROM dbo.Customers
WHERE CustomerId = 42;
```

Con las estadísticas activadas, **Mensajes** muestra una línea `Table 'Customers'` con un scan count de 1 y muy pocas lecturas lógicas: una búsqueda toca unas pocas páginas.

### 2. Mide un recorrido

```sql
SELECT OrderId, Total
FROM dbo.Orders
WHERE OrderDate >= '2026-11-01';
```

Ejecútala dos veces. Anota las **logical reads** de la línea `Table 'Orders'` de la segunda ejecución. Como ningún índice empieza por `OrderDate`, SQL Server lee todas las páginas de la tabla.

### 3. Agrega un índice y vuelve a medir

```sql
CREATE NONCLUSTERED INDEX IX_Orders_OrderDate
ON dbo.Orders (OrderDate)
INCLUDE (Total);
```

Vuelve a ejecutar la consulta del paso 2, dos veces. Las lecturas lógicas de `Table 'Orders'` bajan a una fracción de la cifra anterior, porque ahora SQL Server busca directamente la primera fecha que coincide y lee solo las filas que coinciden. Pulsa **Ctrl+L** para confirmar que el plan usa `IX_Orders_OrderDate`.

### 4. Mide una combinación

```sql
SELECT c.City, COUNT_BIG(*) AS Orders, SUM(o.Total) AS Revenue
FROM dbo.Orders AS o
JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
WHERE o.OrderDate >= '2026-11-01'
GROUP BY c.City
ORDER BY Revenue DESC;
```

Ahora **Mensajes** muestra una línea por cada tabla y, quizá, una línea `Worktable` para la agregación o el sort. Suma las lecturas lógicas para comparar versiones de la consulta.

### 5. Combínalo con el plan real

Activa también **Incluir plan real** (**Ctrl+M**) y vuelve a ejecutar la combinación. La pestaña **Plan** muestra qué operador leyó cada tabla, y **Mensajes** muestra cuánto costó cada tabla. Juntos te dicen dónde mirar primero.

### Limpieza

Para volver al punto de partida, elimina el índice:

```sql
DROP INDEX IX_Orders_OrderDate ON dbo.Orders;
```

::: warning Servidores compartidos
No vacíes las cachés del servidor para obtener cifras "en frío" en un servidor que usan otras personas. Compara lecturas lógicas.
:::

## Solución de problemas

| Problema | Qué revisar |
| --- | --- |
| **Mensajes** no tiene estadísticas | La opción es por pestaña. Revisa **Consulta → Estadísticas de E/S y tiempo** en la pestaña que ejecutaste. |
| La opción del menú no hace nada y la barra de estado dice *Las estadísticas de E/S y tiempo requieren SQL Server.* | Estás en el ejemplo SQLite. Las estadísticas, igual que los planes, requieren SQL Server. |
| Hay más líneas de las que esperabas | Cada instrucción informa, incluidas las de los procedimientos que llamas. |
| La sesión se cerró después de ejecutar | SQL Studio no pudo desactivar las opciones y cerró la sesión a propósito. Vuelve a conectar. |
| Los tiempos cambian mucho entre ejecuciones | Es normal. Compara lecturas lógicas y ejecuta cada versión más de una vez. |

## Próximos pasos

- Lee el [plan de ejecución](/es/performance/plans) de una instrucción lenta.
- [Explica un plan con el asistente](/es/performance/explain).
- Sigue el tutorial [Optimizar una consulta lenta](/es/tutorials/tune-query).
