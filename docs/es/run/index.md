---
title: Ejecutar consultas
description: Ejecuta scripts con F5 o Ctrl+Enter, mira cómo llegan las filas, cancela con Esc, lee varios conjuntos de resultados, mensajes y errores, y conoce los tiempos de espera y límites de SQL Studio.
---

# Ejecutar consultas

Esta página explica qué ocurre entre que pulsas **F5** y ves los resultados: qué se ejecuta, cómo llegan las filas, cómo detener una consulta, dónde van los mensajes y los errores, y qué límites se aplican.

**Lo que aprenderás**

- Las formas de ejecutar un script y por qué la primera consulta de una conexión nueva te espera.
- Cómo transmite SQL Studio las filas y cómo limita las consultas `SELECT *` simples.
- Cómo cancelar y qué no puede deshacer una cancelación.
- Cómo se muestran los conjuntos de resultados, los mensajes y los errores.
- Los tiempos de espera y los límites de tamaño.

## Ejecutar un script

| Cómo | Notas |
| --- | --- |
| **F5** | Ejecuta la selección, o el script completo si no hay nada seleccionado. |
| **Ctrl+Enter** | Igual que **F5**. |
| **Ejecutar** en la barra de herramientas | Igual que **F5**. Aparece en gris mientras la conexión está ocupada o cerrada. |
| **Consulta → Ejecutar** | Igual que **F5**. |

SQL Studio pasa tus instrucciones al motor conectado. Lo que se acepta depende del motor, de su versión y de tus permisos:

- En SQL Server y Azure SQL, escribe T-SQL: consultas, DML, DDL, procedimientos almacenados, transacciones, permisos y órdenes de administración. Una línea `GO` separa lotes. Consulta [Lotes con GO](/es/editor/#lotes-con-go).
- En el ejemplo local, escribe SQLite. El script completo va a SQLite de una vez.

::: info La primera consulta te espera
Al conectarte a un servidor, la pestaña nueva contiene `SELECT @@SERVERNAME AS ServerName, DB_NAME() AS DatabaseName;`. No se ejecuta hasta que pulsas **F5**, así puedes comprobar antes el servidor y la base de datos. Reconectar al iniciar tampoco repite nunca un script. Solo el ejemplo local ejecuta automáticamente su consulta de ventas.
:::

### Antes de que se ejecute el script

Según la conexión y tus ajustes, SQL Studio hace antes algunas cosas:

1. Revisa cada línea `GO`. Una no válida detiene la ejecución con **GO incorrecto en la línea N**.
2. Si el script usa `@variables` que nunca declara, pide un tipo y un valor para cada una y los envía como parámetros. Consulta [Parámetros de consulta](/es/run/parameters).
3. En una conexión etiquetada como **Producción**, comprueba si el script solo lee. Si no puede demostrarlo, pregunta antes de ejecutar. Consulta [La protección de Producción](/es/run/production).
4. Con **Consulta → Guardar historial de consultas** activado, registra el script en el [historial de consultas](/es/run/history).
5. Con **Consulta → Incluir plan real** o **Estadísticas de E/S y tiempo** activados en la pestaña, rodea la ejecución con las instrucciones `SET` correspondientes. Consulta [Planes de ejecución](/es/performance/plans) y [Estadísticas de E/S y tiempo](/es/performance/statistics).

## Ver llegar los resultados

SQL Studio muestra las primeras filas del primer conjunto de resultados mientras el resto de la consulta sigue ejecutándose. La cuadrícula se llena tras unas 16 filas o 150 milisegundos, lo que ocurra antes. Mientras tanto:

- La barra de estado indica **Cargando filas restantes…**.
- El contador de filas termina en puntos suspensivos, como **16 filas…**.
- El botón **Ejecutar** está en gris y el botón de cancelar en rojo.

Cuando termina la consulta, la barra de estado muestra **Consulta ejecutada correctamente**, el tiempo en milisegundos y el número de filas del conjunto actual.

### Limitar SELECT * simple

**Consulta → Limitar SELECT \* simple** está activado de forma predeterminada. Así, una consulta independiente de SQL Server con exactamente esta forma:

```sql
SELECT * FROM Sales.Orders;
```

se envía como `SELECT TOP (1001) * FROM Sales.Orders;`. La cuadrícula muestra como máximo 1000 filas de todos modos, y la fila extra le dice a SQL Studio si había más. Cuando las había, **Mensajes** indica **SQL Studio limitó la consulta. Consulta → Limitar SELECT \* simple.**

Solo cumple las condiciones la instrucción más sencilla: un único `SELECT * FROM` sobre un nombre de una, dos o tres partes, sin nada más en el script, ni siquiera un comentario. Estas se ejecutan tal cual:

```sql
SELECT * FROM Sales.Orders WHERE Status = N'Open';  -- tiene filtro
SELECT TOP (50) * FROM Sales.Orders;                 -- ya está acotada
SELECT o.* FROM Sales.Orders AS o;                   -- no es SELECT *
```

Desactiva la opción cuando importe la instrucción exacta, por ejemplo para medir cuánto tarda el recorrido completo. Las vistas costosas pueden tardar igualmente en devolver su primera fila. La opción no se aplica al ejemplo local.

## Cancelar una consulta

| Cómo | Efecto |
| --- | --- |
| **Esc** | Pide la cancelación. La barra de estado muestra **Cancelando…** y después **Consulta cancelada**. |
| El botón de cancelar (cuadrado rojo) de la barra de herramientas o del Explorador de objetos | Igual que **Esc**. |
| **Consulta → Cancelar ejecución** | Igual que **Esc**. |
| **Esc** otra vez mientras la cancelación está pendiente | Cierra la sesión. Úsalo cuando el servidor no responde a la cancelación. |

Después de cerrar la sesión, haz doble clic en la conexión para reconectar. El servidor revierte cualquier transacción que estuviera abierta en la sesión cerrada.

::: warning Cancelar no deshace el trabajo confirmado
Cancelar detiene la instrucción actual. Los cambios ya confirmados, por una instrucción o un lote anteriores, siguen confirmados. Dentro de una transacción explícita, la transacción puede seguir abierta tras cancelar. SQL Studio lee `@@TRANCOUNT` después de la cancelación y muestra el distintivo si es así; consulta [Transacciones](/es/run/transactions).
:::

**Esc** solo cancela cuando nada más lo reclama: antes cierra un menú o un diálogo abierto, la lista de sugerencias, una barra de búsqueda con el foco y el filtro de resultados.

## Varios conjuntos de resultados

Cada instrucción que devuelve filas produce un conjunto de resultados. Cuando una ejecución devuelve más de uno, el panel de resultados muestra flechas y un contador como **1/3** junto a las pestañas. Haz clic en las flechas para moverte entre ellos.

```sql
SELECT TOP (5) name, create_date FROM sys.databases ORDER BY create_date DESC;
SELECT COUNT(*) AS Tables FROM sys.tables;
EXEC sp_who;
```

![El panel de resultados mostrando el segundo de tres conjuntos de resultados, con el contador y las flechas para moverse entre ellos](/screenshots/es/results-sets.png)

Cada conjunto de resultados conserva su propio desplazamiento, orden y filtro hasta la siguiente ejecución. Consulta [Trabajar con resultados](/es/run/results).

## Mensajes y errores

Cuando una ejecución no devuelve filas, como un `UPDATE`, SQL Studio abre la pestaña **Mensajes**. Cuando devuelve filas, se abre la cuadrícula; elige **Mensajes** para leer el resto.

**Mensajes** reúne, en orden:

- Los mensajes informativos de SQL Server, como la salida de `PRINT` y de `RAISERROR` con gravedad baja.
- Notas de SQL Studio, como **Se alcanzó el límite de resultados visibles.**, **Se acortaron valores largos en el resultado 2.** o la nota de **Limitar SELECT \* simple**.
- El error, si la ejecución falló.
- Una línea de estado final, como **Consulta completada · 15 filas afectadas** o **Consulta ejecutada correctamente**.

```sql
PRINT 'Starting cleanup';
UPDATE dbo.Notes SET Body = LTRIM(Body) WHERE Body LIKE ' %';
PRINT 'Done';
```

El botón de copiar, a la derecha de **Mensajes**, copia todo su contenido.

![La pestaña Mensajes tras un UPDATE dentro de una transacción, con la salida de PRINT y la línea de estado al final](/screenshots/es/messages.png)

### Cuando falla una instrucción

- La barra de estado se vuelve roja y muestra **Error en la operación**.
- **Mensajes** se abre con el error. Un error de SQL Server empieza por `SQL Server`, el número de error y, cuando se conoce, la línea, seguidos del mensaje del servidor.
- Cuando SQL Studio puede situar el error en una línea de tu script, **Mensajes** ofrece **Ir a la línea**. Consulta [Ir a la línea de un error de SQL Server](/es/editor/find-replace#ir-a-la-linea-de-un-error-de-sql-server).
- **Explicar con el asistente** abre el chat de IA con el error y el SQL ejecutado adjuntos. No se envía nada hasta que pulsas **Enviar**. Consulta [Explicar un error](/es/ai/explain-error).
- SQL Studio no envía los lotes posteriores al que falló. Los conjuntos de resultados que llegaron antes del error siguen disponibles en **Resultados**.

## Una operación por conexión

Cada conexión tiene una sesión. Sus pestañas comparten la base de datos activa, las tablas temporales y el estado de las transacciones, y solo se ejecuta una operación a la vez:

- Mientras se ejecuta una consulta, **Ejecutar** está en gris y pulsar **F5** en otra pestaña de la misma conexión no hace nada.
- Las demás conexiones son independientes: puedes ejecutar a la vez una consulta en otro servidor.
- Hacer clic en otra tabla del Explorador de objetos cancela una vista previa automática que siga en curso, pero nunca un script que hayas iniciado tú.
- Las consultas de columnas en segundo plano del [autocompletado](/es/editor/autocomplete) dejan paso a tu script.

Después de cada ejecución en SQL Server, SQL Studio lee `@@TRANCOUNT` en la misma sesión y muestra un distintivo mientras haya una transacción abierta. Consulta [Transacciones](/es/run/transactions).

## Tiempos de espera y límites

| Qué | Límite |
| --- | --- |
| Cada lote en SQL Server, y cada repetición de `GO n` | 60 segundos |
| Cada instrucción en el ejemplo SQLite | Sin límite. Pulsa **Esc** para detenerla. |
| Cada lote de un plan estimado | 60 segundos |
| Confirmar o revertir desde el distintivo de transacción | 60 segundos |
| Conectar con autenticación de Windows o de SQL Server | 15 segundos |
| Conectar con Microsoft Entra ID o Azure SQL | 120 segundos |
| Crear una base de datos | 180 segundos |
| Conjuntos de resultados por ejecución | 32 |
| Filas por conjunto de resultados | 1000 |
| Columnas por conjunto de resultados | 256 |
| Texto cargado por ejecución | Unos cuatro millones de caracteres, compartidos por todos los conjuntos |
| Una celda de texto | 8192 unidades de código UTF-16; después se acorta con `…` |
| Una celda binaria | 4096 bytes, mostrados en hexadecimal; después se acorta |
| Mensajes por ejecución | 250, cada uno de hasta 4096 caracteres |

Cuando un límite recorta un resultado, **Mensajes** lo indica y el contador de filas muestra **(límite)**. Para leer más filas, pagina los datos en SQL:

```sql
DECLARE @Page int = 2, @PageSize int = 1000;

SELECT Id, OrderDate, Status
FROM Sales.Orders
ORDER BY Id
OFFSET (@Page - 1) * @PageSize ROWS
FETCH NEXT @PageSize ROWS ONLY;
```

## Solución de problemas

| Síntoma | Qué hacer |
| --- | --- |
| **No hay SQL para ejecutar** | El editor o la selección están vacíos. |
| **Abre una conexión para continuar.** | La conexión está cerrada. Haz doble clic en ella en el Explorador de objetos. |
| Un error de tiempo de espera a los 60 segundos | Haz la consulta más barata o divide el trabajo en lotes más pequeños. |
| **Ejecutar** sigue en gris | Hay otra operación en curso en esta conexión. Espera o pulsa **Esc**. |
| Solo 1000 filas de una tabla grande | La cuadrícula carga como máximo 1000 filas por conjunto. Filtra o pagina en SQL. |

## Siguientes pasos

- [Trabajar con resultados](/es/run/results)
- [Parámetros de consulta](/es/run/parameters)
- [Transacciones](/es/run/transactions)
- [La protección de Producción](/es/run/production)
- [Historial de consultas](/es/run/history)
