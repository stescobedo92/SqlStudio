---
title: Trabajar con seguridad en Producción
description: Tutorial intermedio. Etiqueta una conexión como Producción, mira cómo un SELECT de solo lectura se ejecuta al instante y un UPDATE pide Ejecutar en Producción, y sigue un flujo de vista previa, transacción, comprobación de @@ROWCOUNT y confirmación.
---

# Trabajar con seguridad en Producción

<Badge type="warning" text="Intermedio" /> · 20 minutos

SQL Studio te deja etiquetar una conexión guardada como **Desarrollo**, **Pruebas** o **Producción**. En una conexión de Producción, cada script que ejecutas desde el editor se revisa primero: si SQL Studio no puede demostrar que solo lee, te pregunta antes de enviarlo. En este tutorial etiquetas una conexión de práctica como Producción, ves la protección en acción y sigues un flujo que hace que un cambio de datos sea fácil de revisar y de deshacer.

| | |
| --- | --- |
| **Necesitas** | La conexión a LocalDB y las tablas de `SqlStudioPractice` de [Conectarse a LocalDB](/es/tutorials/localdb). El tutorial [Lotes y transacciones](/es/tutorials/batches-transactions) ayuda, pero no es obligatorio. |
| **Tendrás** | Un hábito para cambiar datos en un servidor importante: vista previa, cambio dentro de una transacción, comprobación del número de filas y luego confirmar o revertir. |
| **Motor** | SQL Server. El ejemplo SQLite no tiene etiqueta de entorno. |

::: warning Practica en una conexión de práctica
Etiquetas tu conexión de **LocalDB** como Producción solo para ver la protección. No pruebes el `UPDATE` de este tutorial en un servidor de producción real. Al final, vuelve a poner la etiqueta en **Ninguno**.
:::

## Paso 1: Etiqueta la conexión

1. En el Explorador de objetos, haz clic derecho en la fila del servidor `(localdb)\MSSQLLocalDB`.
2. Elige **Entorno** y luego **Producción**. La etiqueta actual lleva una marca de verificación.

![El submenú Entorno con Ninguno, Desarrollo, Pruebas y Producción](/screenshots/es/environment-menu.png)

El diálogo de conexión ofrece la misma elección en su fila **Entorno**, así que puedes etiquetar una conexión al crearla. La etiqueta se guarda con el perfil en `connections.json`, en este equipo. Consulta [Etiquetas de entorno](/es/connect/environments).

**Deberías ver** la etiqueta en tres sitios:

- una insignia roja **PRODUCCIÓN** a la izquierda de la barra de estado,
- una etiqueta roja **PRODUCCIÓN** al final de la fila del servidor en el Explorador de objetos,
- una línea roja debajo de cada pestaña de esa conexión.

![La insignia roja PRODUCCIÓN en la barra de estado y en la fila del servidor](/screenshots/es/production-badge.png)

| Etiqueta | Color | Confirmación extra |
| --- | --- | --- |
| **Ninguno** | Sin insignia | No |
| **Desarrollo** | Verde | No |
| **Pruebas** | Ámbar | No |
| **Producción** | Rojo | Sí, para cualquier script que no sea de solo lectura demostrable |

## Paso 2: Un SELECT de solo lectura se ejecuta al instante

Elige `SqlStudioPractice` en el selector de base de datos, abre una pestaña nueva y ejecuta:

```sql
SELECT OrderId, CustomerId, Status
FROM dbo.Orders
WHERE Status = N'Pending'
ORDER BY OrderId;
```

**Deberías ver** 15 pedidos pendientes, del `1026` al `1082`, sin ninguna pregunta.

Antes de ejecutarlo, SQL Studio analizó el script con el analizador de T-SQL de SQL Server en un proceso de trabajo aparte que no tiene conexión a ninguna base de datos. No se envió nada al servidor hasta que el analizador confirmó que cada instrucción solo lee.

## Paso 3: Un UPDATE pregunta primero

Ahora ejecuta un cambio:

```sql
UPDATE dbo.Orders
SET Status = N'Cancelled'
WHERE OrderId = 1082;
```

**Deberías ver** un diálogo titulado **¿Ejecutar en Producción?** Muestra la insignia **PRODUCCIÓN**, el destino como `servidor · base de datos` y dos líneas: **SQL Studio no pudo confirmar que este script solo lee.** y **Revisa el servidor y la base de datos antes de ejecutarlo.**

![La confirmación ¿Ejecutar en Producción? con Cancelar y Ejecutar en Producción](/screenshots/es/production-confirm.png)

Solo el botón rojo **Ejecutar en Producción** ejecuta el script. **Esc** cierra el diálogo sin ejecutar nada, e **Intro** nunca lo confirma. Por ahora haz clic en **Cancelar**: no se envió nada al servidor.

::: info Se ejecuta exactamente lo que revisaste
Cuando confirmas, SQL Studio ejecuta los lotes que revisó, nunca el texto actual del editor. Si editas el script mientras el diálogo está abierto, lo que se ejecuta no es tu edición.
:::

## Paso 4: Aprende qué cuenta como solo lectura

Un script se ejecuta al instante solo cuando **cada** instrucción de **cada** lote es una de estas:

| Se ejecuta al instante | Ejemplos |
| --- | --- |
| Un `SELECT` sin `INTO`, incluido `WITH … SELECT` | `SELECT * FROM dbo.Orders WITH (NOLOCK);` |
| `DECLARE`, incluidas las variables de tabla | `DECLARE @n int = (SELECT COUNT(*) FROM dbo.Orders);` |
| Una asignación de variable | `SET @n += 1;` |
| `PRINT` | `PRINT @n;` |
| `SET STATISTICS …` | `SET STATISTICS IO ON;` |
| `SET TRANSACTION ISOLATION LEVEL …` | `SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED;` |
| Una opción de sesión ON/OFF | `SET NOCOUNT ON;` |

Todo lo demás pregunta, por ejemplo:

| Pregunta antes de ejecutarse | Por qué |
| --- | --- |
| `INSERT`, `UPDATE`, `DELETE`, `MERGE`, `TRUNCATE TABLE` | Cambian datos, también en una variable de tabla. |
| `SELECT … INTO` | Crea una tabla. |
| `CREATE`, `ALTER`, `DROP` | Cambian el esquema. |
| `EXEC` de cualquier procedimiento | SQL Studio no puede ver qué hace el procedimiento, aunque solo lea. |
| `BEGIN TRANSACTION`, `COMMIT`, `ROLLBACK` | Cambian el estado de la transacción. |
| `IF`, `WHILE`, cursores, `USE`, `WAITFOR` | No son lecturas simples. |
| `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, el nombre de un servidor vinculado, `NEXT VALUE FOR` | Van más allá de una lectura local o cambian una secuencia. |
| `SET IMPLICIT_TRANSACTIONS`, `ANSI_DEFAULTS`, `REMOTE_PROC_TRANSACTIONS`, `DISABLE_DEF_CNST_CHK` | Inician transacciones o cambian escrituras posteriores. |
| Un error de sintaxis | Un script que no se puede analizar no se puede demostrar de solo lectura. |

::: tip Scripts mixtos
Basta una escritura en cualquier parte del script para que pregunte. Si solo quieres ejecutar el `SELECT` del principio de un script largo, selecciónalo y pulsa **F5**: solo se revisa y se ejecuta la selección.
:::

## Paso 5: Previsualiza las filas que vas a cambiar

El flujo seguro tiene cuatro partes: vista previa, cambio dentro de una transacción, comprobación y, por último, confirmar o revertir. Empieza con un `SELECT` que use exactamente la cláusula `WHERE` de tu cambio:

```sql
SELECT OrderId, CustomerId, Status
FROM dbo.Orders
WHERE OrderId = 1082
  AND Status = N'Pending';
```

**Deberías ver** exactamente una fila. Si la vista previa devuelve más filas de las que esperas, detente y corrige la condición antes de escribir el `UPDATE`.

## Paso 6: Cambia dentro de una transacción y comprueba @@ROWCOUNT

Ejecuta el cambio dentro de una transacción, con la misma condición:

```sql
BEGIN TRANSACTION;

UPDATE dbo.Orders
SET Status = N'Cancelled'
WHERE OrderId = 1082
  AND Status = N'Pending';

SELECT @@ROWCOUNT AS RowsChanged;
```

La protección pregunta: revisa el destino en el diálogo y haz clic en **Ejecutar en Producción**.

**Deberías ver**:

- `RowsChanged` `1` en la cuadrícula, leído justo después del `UPDATE`;
- la insignia **Transacción abierta** junto a **PRODUCCIÓN** en la barra de estado.

El cambio solo existe dentro de tu sesión hasta que confirmes. Otras sesiones que necesiten esas filas esperan a que termine tu transacción, así que no la dejes abierta más de lo necesario.

## Paso 7: Mira el resultado antes de confirmar

Con la transacción abierta, revisa los datos. Un `SELECT` se ejecuta al instante:

```sql
SELECT OrderId, Status
FROM dbo.Orders
WHERE OrderId = 1082;
```

**Deberías ver** `Cancelled`. Tu propia sesión ve su cambio sin confirmar.

## Paso 8: Confirma o revierte

Haz clic en la insignia **Transacción abierta**. En **¿Terminar la transacción abierta?**:

- elige **Confirmar transacción** si `RowsChanged` era lo que esperabas; SQL Studio ejecuta `WHILE @@TRANCOUNT > 0 COMMIT`;
- elige **Revertir transacción** en caso contrario; SQL Studio ejecuta `IF @@TRANCOUNT > 0 ROLLBACK` y la fila vuelve a estar en `Pending`.

El propio diálogo es la confirmación, así que los botones de la insignia no vuelven a preguntar. Si en su lugar escribes `COMMIT;` en el editor, la protección pregunta, porque `COMMIT` no es una lectura.

**Deberías ver** **Transacción confirmada** o **Transacción revertida** en la barra de estado, y la insignia desaparece.

::: tip Haz que los errores terminen la transacción
Añade `SET XACT_ABORT ON;` al principio del script. Así, un error en tiempo de ejecución en el `UPDATE` revierte toda la transacción en vez de dejarla abierta.
:::

## Paso 9: Entiende lo que no es la protección

La protección de Producción protege **tu propio trabajo** de un despiste en el teclado. No es un sistema de permisos.

- **Solo existe en SQL Studio.** Otras herramientas, scripts y compañeros se conectan al mismo servidor sin ella.
- **La etiqueta es local.** Vive en tu `connections.json`. El perfil de otra persona para el mismo servidor tiene su propia etiqueta, o ninguna.
- **Decide analizando, no por permisos.** Pregunta siempre que no puede demostrar que un script solo lee, así que algunos scripts inofensivos también preguntan, como un `EXEC` de un procedimiento de informes.
- **Solo lectura no significa inofensivo.** Un `SELECT` puede recorrer una tabla enorme, mantener bloqueos compartidos o devolver datos sensibles. Se ejecuta al instante.
- **Otros caminos tienen sus propias reglas.** Un plan estimado (**Ctrl+L**) no necesita confirmación, porque SQL Server lo compila sin ejecutar nada. El SQL que ejecuta el chat de IA pasa por su propia revisión, **¿Autorizar esta consulta?**, y las lecturas del agente se limitan a instrucciones `SELECT` verificadas.

La protección real viene del servidor: usa un inicio de sesión con solo los permisos que necesitas, como acceso de solo lectura para informes, y cuentas separadas para los cambios.

## Paso 10: Quita la etiqueta de práctica

Haz clic derecho en el servidor de LocalDB, elige **Entorno** y luego **Ninguno** (o **Desarrollo**). La insignia y las líneas rojas desaparecen.

## Errores comunes

| Síntoma | Causa y solución |
| --- | --- |
| Un `SELECT` simple pidió confirmación | Algo más en el script no es una lectura: un lote separado por `GO` más abajo, un `IF`, un `EXEC` o un error de sintaxis. Selecciona solo el `SELECT` para ejecutarlo por separado. |
| No aparece **Entorno** en el menú contextual | Hiciste clic derecho en una base de datos o un objeto, o la conexión es el ejemplo. Haz clic derecho en la fila del servidor. |
| Pulsar **Intro** no ejecutó el script | Es intencionado. Haz clic en **Ejecutar en Producción**. |
| La insignia dice **Transacciones abiertas (2)** | El script abrió un segundo nivel. Confirma o revierte con la insignia para terminar todos los niveles. |
| La etiqueta desapareció al eliminar y volver a añadir la conexión | La etiqueta pertenece al perfil guardado. Vuelve a elegirla en el diálogo de conexión. |

## Siguientes pasos

- [Protección de Producción](/es/run/production) es la referencia de las reglas de clasificación.
- [Etiquetas de entorno](/es/connect/environments) explica cómo etiquetar desde el diálogo de conexión.
- [Seguridad y privacidad](/es/security) explica qué guarda y qué envía SQL Studio.
