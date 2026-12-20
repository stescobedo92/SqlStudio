---
title: Comparar planes
description: Fija un plan de ejecución como referencia, obtén otro plan después de un cambio y compara ambos lado a lado, operador por operador, con las diferencias en filas y costo, las advertencias que aparecen o desaparecen, y el tiempo y las lecturas de la ejecución.
---

# Comparar planes

Cuando optimizas una consulta, la pregunta siempre es la misma: ¿el cambio ayudó? **Comparar planes** la responde en la pestaña **Plan**. Fija el plan que tienes como **referencia**, cambia la consulta, un índice o una opción, obtén otro plan y compara ambos lado a lado.

**Lo que aprenderás**

- Cómo fijar una referencia, comparar con ella un plan posterior y quitarla.
- Cómo alinea SQL Studio los dos planes y qué significa cada columna y cada marca.
- Cómo incluir en la comparación el tiempo transcurrido y las lecturas lógicas.

**Requisitos previos**

- Una conexión a SQL Server o Azure SQL Database, con planes como se describe en [Planes de ejecución](/es/performance/plans). El ejemplo SQLite no tiene planes.

::: info Comparar no ejecuta nada
Fijar, comparar y quitar trabajan con planes que ya están en memoria. Nunca envían nada al servidor, y la referencia nunca se guarda: dura hasta que la quitas o cierras SQL Studio.
:::

## Comparar dos planes

1. Obtén el primer plan: **Ctrl+L** para un plan estimado, o activa **Consulta → Incluir plan real** (**Ctrl+M**) y ejecuta la consulta.
2. En la pestaña **Plan**, elige **Fijar como referencia**. La barra de estado confirma qué tipo de plan fijaste.
3. Cambia algo: reescribe la consulta, agrega un índice, actualiza las estadísticas o abre otra pestaña con una variante de la consulta.
4. Obtén el nuevo plan de la misma forma.
5. Elige **Comparar con la referencia**. La pestaña **Plan** muestra ambos planes lado a lado.
6. Elige **Volver al plan** para regresar al plan actual. La referencia sigue fijada hasta que eliges **×** (**Quitar referencia**).

![La pestaña Plan después de fijar una referencia, con Fijar como referencia y Comparar con la referencia en su barra](/screenshots/es/plan-baseline.png)

Hay una sola referencia a la vez, compartida por todas las pestañas, así que puedes fijar un plan en una pestaña y comparar con él el plan de otra. Volver a elegir **Fijar como referencia** la reemplaza.

Para obtener el resultado más claro, compara planes del mismo tipo: un plan real con un plan real, un plan estimado con un plan estimado.

## Leer la comparación

![Comparar con la referencia: el resumen de costos, tiempo y lecturas, y luego ambos planes alineados fila por fila](/screenshots/es/plan-compare.png)

### El resumen

Las dos líneas sobre las filas resumen el cambio:

| Elemento | Qué muestra |
| --- | --- |
| **Costo estimado** | El costo estimado de todas las instrucciones, antes → después, y el cambio en porcentaje. |
| **Transcurrido** | El tiempo transcurrido que informó SQL Server, sumado entre las instrucciones. Se muestra cuando las ejecuciones tenían activadas las **Estadísticas de E/S y tiempo**. |
| **Lecturas lógicas** | Las lecturas lógicas que informó SQL Server, sumadas entre las tablas. Se muestran cuando las ejecuciones tenían activadas las **Estadísticas de E/S y tiempo**. |
| **Referencia** y **Actual** | El tipo de cada plan y la pestaña de la que vino la referencia. |

Un porcentaje verde es una mejora; uno rojo, un retroceso.

### Filas

Las instrucciones se comparan en orden: la primera instrucción de la referencia con la primera del plan actual, y así sucesivamente. Una instrucción que solo tiene uno de los lados aparece como agregada o quitada.

Dentro de cada instrucción, SQL Studio alinea los árboles de operadores:

- Un operador con el mismo operador físico y lógico, objeto e índice, en el mismo lugar, se alinea con su equivalente.
- Un operador insertado, como un nuevo **Sort** sobre un recorrido, aparece como agregado, y el recorrido de debajo sigue alineado.
- Los operadores que quedan en el mismo lugar del árbol se emparejan y se marcan como cambiados, por ejemplo un **Clustered Index Scan** que pasó a ser un **Index Seek**.
- Lo que solo tiene uno de los lados, con todo lo que cuelga de él, aparece como agregado o quitado.

| Marca | Significado |
| --- | --- |
| (ninguna) | El mismo operador en ambos planes. Sus números pueden diferir. |
| **~** | Cambiado: otro operador, objeto o índice en el mismo lugar, o una instrucción cuyo texto cambió. |
| **+** | Agregado: solo en el plan actual. Su nombre aparece en verde. |
| **−** | Quitado: solo en la referencia. Su nombre aparece en rojo. |

### Columnas

| Columna | Significado |
| --- | --- |
| **Referencia** / **Actual** | El operador de cada lado, con la sangría de su árbol. |
| **Filas est.** | Filas estimadas para todas las ejecuciones, antes → después. |
| **Filas reales** | Filas que produjo el operador, en los planes reales. |
| **Costo** | La parte propia del operador en el costo estimado de su instrucción, antes → después. Se oculta cuando el panel es estrecho. |
| **Subárbol** | El costo estimado del subárbol, antes → después, y el cambio en porcentaje, en verde cuando bajó y en rojo cuando subió. |
| **Advertencias** | Las advertencias que aparecieron (**+**, en rojo) o desaparecieron (**−**, en verde): conversión implícita, índice faltante, volcado a tempdb, sin predicado de combinación y estimación errónea. |

Un número que no cambió se muestra una sola vez. Pasa el puntero sobre una fila para leer en la barra de estado cada valor con su diferencia y su porcentaje exactos.

## Incluir tiempo y lecturas

Los costos son estimaciones. Para comparar lo que el servidor hizo de verdad, activa **Consulta → Estadísticas de E/S y tiempo** en ambas ejecuciones. SQL Studio suma el *elapsed time* de cada informe *SQL Server Execution Times* y las *logical reads* de cada informe *Table* de **Mensajes**, y los muestra en el resumen. Consulta [Estadísticas de E/S y tiempo](/es/performance/statistics).

## Ejemplo: corregir una conversión implícita y una estimación errónea

Este ejemplo usa la base de práctica de [Planes de ejecución](/es/performance/plans#a-practice-database).

1. Abre una pestaña, activa **Incluir plan real** (**Ctrl+M**) y **Estadísticas de E/S y tiempo**, y ejecuta:

   ```sql
   DECLARE @since date = '2026-11-25', @code nvarchar(20) = N'C-00042';

   SELECT o.OrderId, o.Total
   FROM dbo.Orders AS o
   JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
   WHERE o.OrderDate >= @since AND c.Code = @code;
   ```

2. En la pestaña **Plan**, elige **Fijar como referencia**.
3. Corrige los dos problemas: da a `@code` el tipo de la columna, `varchar(20)`, y deja que SQL Server compile con los valores de las variables:

   ```sql
   DECLARE @since date = '2026-11-25', @code varchar(20) = 'C-00042';

   SELECT o.OrderId, o.Total
   FROM dbo.Orders AS o
   JOIN dbo.Customers AS c ON c.CustomerId = o.CustomerId
   WHERE o.OrderDate >= @since AND c.Code = @code
   OPTION (RECOMPILE);
   ```

4. Ejecútala y elige **Comparar con la referencia**. El operador que lee `Customers` pierde **Conversión implícita**, las estimaciones se acercan a las filas reales y el resumen muestra el cambio en costo, tiempo y lecturas.

Tus planes pueden diferir de estos, según la versión del servidor, su configuración y sus estadísticas.

## Solución de problemas

| Lo que ves | Qué significa |
| --- | --- |
| No aparece **Comparar con la referencia** | Todavía no hay una referencia fijada. Elige antes **Fijar como referencia**. |
| No aparece **Fijar como referencia** | La pestaña **Plan** no tiene plan. Obtén uno con **Ctrl+L**, o con **Ctrl+M** y una ejecución. |
| La barra muestra menos botones | La ventana es demasiado estrecha para toda la barra. **Consulta → Fijar plan como referencia**, **Comparar plan con la referencia** y **Quitar la referencia del plan** hacen lo mismo, también desde la paleta de comandos (**Ctrl+Shift+P**). |
| Faltan **Transcurrido** y **Lecturas lógicas** | Las ejecuciones tenían desactivadas las **Estadísticas de E/S y tiempo**. Actívalas y vuelve a ejecutar. |
| Casi todas las filas son **+** y **−** | Los planes difieren demasiado para alinearlos operador por operador, por ejemplo los planes de dos consultas distintas. |

## Siguientes pasos

- [Planes de ejecución](/es/performance/plans)
- [Estadísticas de E/S y tiempo](/es/performance/statistics)
- [Optimizar una consulta lenta](/es/tutorials/tune-query)
