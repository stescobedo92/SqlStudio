---
title: Lotes y transacciones
description: Un tutorial intermedio en SQL Server. Divide un script con GO y GO 3, usa tablas temporales compartidas por todas las pestañas de una conexión, y abre, anida, revierte y confirma transacciones con la insignia Transacción abierta.
---

# Lotes y transacciones

<Badge type="warning" text="Intermedio" /> · 30 minutos

Ejecutas un script formado por varios lotes, repites uno con `GO 3`, guardas datos en una tabla temporal que ven todas las pestañas de la conexión y después trabajas con transacciones: abres una, observas la insignia **Transacción abierta**, anidas un segundo nivel, reviertes, confirmas y ves qué pregunta SQL Studio antes de desconectar o salir.

| | |
| --- | --- |
| **Necesitas** | Una conexión a un SQL Server de **pruebas**, como la conexión de LocalDB de [Conectarse a LocalDB](/es/tutorials/localdb). |
| **Tendrás** | Una idea clara de cómo envía SQL Studio los lotes, qué conserva una sesión entre ejecuciones y cómo terminar una transacción con seguridad. |
| **Motor** | SQL Server. En el ejemplo SQLite, `GO` no es un separador y la insignia nunca aparece. |

Todo el tutorial usa una tabla temporal `#Events`, así que no deja nada al desconectarte.

## Contexto: una sesión por conexión

Cada conexión del Explorador de objetos tiene exactamente una sesión de base de datos, en su propio proceso de controlador.

- Todas las pestañas de una conexión comparten esa sesión: la base de datos activa, las tablas temporales, las opciones `SET` y la transacción abierta.
- Solo se ejecuta una operación por conexión a la vez. Una segunda conexión te da una segunda sesión independiente.
- **Esc** pide al servidor que cancele el lote en curso. Si vuelves a pulsar **Esc** mientras la cancelación está pendiente, se cierra la sesión.

## Paso 1: Escribe un script con GO y GO 3

Abre una pestaña nueva en la conexión de LocalDB (**Ctrl+N**) y pega:

```sql
-- Lote 1: una tabla temporal para esta sesión
CREATE TABLE #Events (
    Id        int IDENTITY(1,1) PRIMARY KEY,
    Label     nvarchar(40) NOT NULL,
    CreatedAt datetime2(0) NOT NULL DEFAULT SYSDATETIME()
);
GO
-- Lote 2: se ejecuta tres veces
INSERT INTO #Events (Label) VALUES (N'tick');
GO 3
-- Lote 3: una variable solo vive en su propio lote
DECLARE @count int = (SELECT COUNT(*) FROM #Events);
PRINT CONCAT(N'Events so far: ', @count);
SELECT Id, Label FROM #Events ORDER BY Id;
```

![Un script dividido en lotes por líneas GO](/screenshots/es/editor-batches.png)

Una línea `GO` aislada termina un lote. SQL Studio divide el script por su cuenta y envía cada lote al servidor por separado, en orden. `GO 3` envía tres veces el lote anterior. El editor ignora `GO` dentro de cadenas, identificadores entre comillas y comentarios.

## Paso 2: Ejecútalo y lee los resultados

Pulsa **F5**.

**Deberías ver** una cuadrícula con tres filas, `1 tick`, `2 tick` y `3 tick`. Cambia a la pestaña **Mensajes**: muestra la salida del `PRINT`.

```text
Events so far: 3
Consulta ejecutada correctamente
```

![La pestaña Mensajes con los mensajes del servidor y el estado de la ejecución](/screenshots/es/messages.png)

::: info Resultados y mensajes
Cada instrucción que devuelve filas añade un conjunto de resultados, hasta 32 por ejecución. La salida de `PRINT` y los mensajes informativos del servidor van a **Mensajes**. Cuando una ejecución falla, SQL Studio cambia a **Mensajes** para mostrar el error.
:::

## Paso 3: Comprueba dónde termina un lote

Las variables no sobreviven a `GO`. Ejecuta esto en la misma pestaña:

```sql
SELECT 1 AS first;
GO
SELECT @count;
GO
SELECT 3 AS third;
```

**Deberías ver** en **Mensajes**:

```text
SQL Server · 137 · línea 3
Must declare the scalar variable "@count".
Error en la operación
```

con un botón **Ir a la línea 3**. El texto del error lo envía SQL Server y suele estar en inglés. El primer lote se ejecutó y su resultado sigue en **Resultados**, pero el tercero no: cuando un lote falla, SQL Studio se detiene y no envía nada más.

::: warning Error frecuente: GO con texto de más
`GO` debe ir solo en su línea, opcionalmente seguido de un número positivo como `GO 3` y de un comentario. `GO;` o `GO 0` detienen la ejecución antes de enviar nada, con **GO incorrecto en la línea N. Usa GO o GO seguido de un entero positivo.**
:::

## Paso 4: Comparte una tabla temporal entre pestañas

Abre una segunda pestaña en la **misma** conexión y ejecuta:

```sql
SELECT COUNT(*) AS EventsVisibleHere FROM #Events;
```

**Deberías ver** `3`. Las dos pestañas comparten una sesión, así que comparten sus tablas temporales. Una pestaña de otra conexión fallaría con `Invalid object name '#Events'.`

## Paso 5: Abre una transacción

Vuelve a la primera pestaña y ejecuta:

```sql
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'pending change');
SELECT COUNT(*) AS EventsInsideTransaction FROM #Events;
```

**Deberías ver** `4` en la cuadrícula y una insignia naranja **Transacción abierta** en la barra de estado. La fila del servidor en el Explorador de objetos muestra un candado.

![La insignia Transacción abierta en la barra de estado](/screenshots/es/open-transaction.png)

Después de cada ejecución en SQL Server, SQL Studio lee `@@TRANCOUNT` en la misma sesión con una consulta fija aparte. La insignia sigue ese número. Pertenece a la conexión, así que la muestran todas sus pestañas.

## Paso 6: Anida un segundo nivel

Ejecuta:

```sql
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'nested');
SELECT @@TRANCOUNT AS Depth;
```

**Deberías ver** `Depth` `2`, y la insignia dice ahora **Transacciones abiertas (2)**.

::: info Transacciones anidadas en SQL Server
Un `BEGIN TRANSACTION` anidado solo aumenta `@@TRANCOUNT`. Un `COMMIT` interno lo reduce en uno y no hace nada permanente. Solo el `COMMIT` más externo conserva el trabajo, y un `ROLLBACK` en cualquier nivel deshace todo hasta el primer `BEGIN TRANSACTION`.
:::

## Paso 7: Un error no termina la transacción

Ejecuta una instrucción que falla:

```sql
INSERT INTO #Events (Label) VALUES (NULL);
```

**Deberías ver** el error 515, `Cannot insert the value NULL into column 'Label'…`, en **Mensajes**, y la insignia sigue diciendo **Transacciones abiertas (2)**. Que un error termine o no una transacción depende del error y de `SET XACT_ABORT`. SQL Studio no adivina: muestra lo que informa `@@TRANCOUNT` después de la ejecución.

## Paso 8: Revierte con la insignia

Haz clic en la insignia. Un cuadro de diálogo pregunta **¿Terminar la transacción abierta?** Indica el servidor y la base de datos y vuelve a mostrar la insignia.

![El cuadro de diálogo Terminar la transacción abierta con Cancelar, Revertir transacción y Confirmar transacción](/screenshots/es/transaction-dialog.png)

| Botón | Qué ejecuta SQL Studio | Resultado |
| --- | --- | --- |
| **Cancelar** | Nada | La transacción sigue abierta. |
| **Revertir transacción** | `IF @@TRANCOUNT > 0 ROLLBACK` | Se deshacen todos los niveles. |
| **Confirmar transacción** | `WHILE @@TRANCOUNT > 0 COMMIT` | Se confirman todos los niveles. |

En ambos casos la sesión sigue abierta. Haz clic en **Revertir transacción**.

**Deberías ver** **Transacción revertida** en la barra de estado y la insignia desaparece. Ejecuta `SELECT COUNT(*) FROM #Events;`: el recuento vuelve a ser `3`, porque se deshicieron las dos inserciones. La tabla temporal se creó antes de la transacción, así que sigue ahí.

## Paso 9: Confirma una transacción anidada

Ejecuta este script. Termina con un `COMMIT` interno, así que queda un nivel abierto:

```sql
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'kept');
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'kept too');
COMMIT;
```

**Deberías ver** **Transacción abierta**: `@@TRANCOUNT` pasó de 2 a 1. Haz clic en la insignia y elige **Confirmar transacción**. **Deberías ver** **Transacción confirmada** y la insignia desaparece. `SELECT COUNT(*) FROM #Events;` devuelve ahora `5`.

::: tip También puedes confirmar en tu script
Siempre puedes terminar una transacción en SQL con `COMMIT` o `ROLLBACK`. La insignia es una red de seguridad para cuando un script deja una abierta por error, por ejemplo después de un fallo.
:::

## Paso 10: Desconectar, eliminar o salir con una transacción abierta

Vuelve a abrir una transacción:

```sql
BEGIN TRANSACTION;
INSERT INTO #Events (Label) VALUES (N'before disconnect');
```

Ahora intenta irte:

| Eliges | SQL Studio pregunta | Tus opciones |
| --- | --- | --- |
| **Desconectar** (clic derecho en el servidor, o **Conexión → Desconectar**) | **¿Desconectar con una transacción abierta?** | **Revertir transacción** o **Confirmar transacción**, y después SQL Studio cierra la sesión. **Cancelar** lo deja todo como está. |
| **Eliminar conexión…** | **¿Eliminar con una transacción abierta?** | **Revertir transacción** o **Confirmar transacción**, y después confirmas la eliminación. |
| **Archivo → Salir** o cerrar la ventana | **¿Revertir las transacciones abiertas?**, con el número de conexiones que tienen una | **Revertir y salir** descarta sus cambios sin confirmar y cierra la aplicación. **Cancelar** te deja dentro. |

Elige **Desconectar** y después **Revertir transacción**. La sesión se cierra, y con ella la tabla `#Events`.

::: warning Cerrar una sesión atascada
Si un lote se cuelga, pulsa **Esc** una vez para pedir la cancelación. Si vuelves a pulsar **Esc** mientras la cancelación está pendiente, se cierra la sesión. El servidor revierte entonces por su cuenta cualquier transacción abierta. Cancelar nunca deshace trabajo ya confirmado.
:::

## Errores frecuentes

| Síntoma | Causa y solución |
| --- | --- |
| `Invalid object name '#Events'` en una pestaña nueva | La pestaña pertenece a otra conexión, o una desconexión cerró la sesión. Las tablas temporales viven lo que dura la sesión. |
| `Must declare the scalar variable` | La variable se declaró en un lote anterior. Declárala después del último `GO` anterior a su uso. |
| La insignia siguió después de `COMMIT` | La transacción estaba anidada. Cada `COMMIT` quita un nivel. Haz clic en la insignia y elige **Confirmar transacción** para terminar todos los niveles. |
| Otras sesiones esperan por tus tablas | Una transacción abierta mantiene sus bloqueos hasta que termina. Confirma o revierte en cuanto hayas comprobado el resultado. |
| Un script largo se detuvo a la mitad | Falló un lote. SQL Studio no ejecuta los lotes posteriores a uno que falla. Corrígelo y ejecuta el resto seleccionándolo. |
| `GO` no hace nada en el ejemplo | El ejemplo usa SQLite y recibe todo el script de una vez. |

## Siguientes pasos

- [Transacciones](/es/run/transactions) resume la insignia y todas las confirmaciones.
- [Trabajar con seguridad en Producción](/es/tutorials/production) combina una transacción con la protección de Producción.
- [Ejecutar scripts](/es/run/) detalla todo lo que ocurre cuando pulsas **F5**.
