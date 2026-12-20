---
title: Transacciones
description: Descubre cuándo queda una transacción abierta, confírmala o reviértela desde el distintivo de la barra de estado y mira cómo pregunta SQL Studio antes de Desconectar, Eliminar conexión y Salir. Incluye ejemplos con BEGIN TRAN, transacciones anidadas y puntos de guardado.
---

# Transacciones

Una transacción que queda abierta mantiene bloqueos, puede bloquear a otros usuarios y desaparece con sus cambios si la sesión termina. SQL Studio la vigila: después de cada ejecución en SQL Server lee `@@TRANCOUNT` en la misma sesión, muestra un distintivo mientras hay una transacción abierta y pregunta antes de cualquier cosa que terminaría esa sesión.

**Lo que aprenderás**

- Cómo funciona el distintivo **Transacción abierta**.
- Cómo confirmar o revertir desde el distintivo y qué ejecuta SQL Studio al hacerlo.
- Qué acciones preguntan antes: **Desconectar**, **Eliminar conexión…** y **Salir**.
- Cómo se ven las transacciones anidadas y los puntos de guardado, con ejemplos completos.

## Cómo sigue SQL Studio las transacciones

Después de cada ejecución en SQL Server, también de una que cancelaste, SQL Studio envía esta consulta fija en su propio comando y en la misma sesión:

```sql
SELECT @@TRANCOUNT
```

`@@TRANCOUNT` es el nivel de anidamiento de transacciones de la sesión: `BEGIN TRAN` suma uno, `COMMIT` resta uno y `ROLLBACK` lo deja en cero. Si no se puede leer el valor, SQL Studio mantiene el último estado conocido. El ejemplo local con SQLite siempre indica que no hay transacción abierta.

Como todas las pestañas de una conexión comparten una sesión, una transacción abierta en una pestaña está abierta en todas las pestañas de esa conexión.

## El distintivo Transacción abierta

Mientras `@@TRANCOUNT` es mayor que cero:

- La barra de estado muestra **Transacción abierta**, o **Transacciones abiertas (2)** cuando hay transacciones anidadas.
- La fila del servidor en el Explorador de objetos muestra un candado.

![La barra de estado con el distintivo Transacción abierta junto al texto de estado](/screenshots/es/open-transaction.png)

Haz clic en el distintivo para decidir qué hacer. El diálogo **¿Terminar la transacción abierta?** indica el servidor y la base de datos, y dice **Confirmar guarda los cambios. Revertir los descarta.** y **La sesión sigue abierta en ambos casos.**

![El diálogo Terminar la transacción abierta con el distintivo, el servidor y la base de datos, y los botones Cancelar, Revertir transacción y Confirmar transacción](/screenshots/es/transaction-dialog.png)

| Botón | SQL Studio ejecuta | Resultado |
| --- | --- | --- |
| **Confirmar transacción** | `WHILE @@TRANCOUNT > 0 COMMIT;` | Confirma todos los niveles de anidamiento. La barra de estado indica **Transacción confirmada**. |
| **Revertir transacción** | `IF @@TRANCOUNT > 0 ROLLBACK;` | Revierte la transacción completa. La barra de estado indica **Transacción revertida**. |
| **Cancelar** | Nada | La transacción sigue abierta. |

Son instrucciones fijas, que solo se envían cuando pulsas el botón y con un tiempo de espera de 60 segundos. Mientras se ejecuta una consulta en la conexión, el diálogo indica **Espera a que termine la consulta en curso.** y los botones están desactivados.

## Acciones que preguntan antes

SQL Studio nunca termina sin preguntar una sesión que tenga una transacción abierta.

| Acción | Diálogo | Después de elegir |
| --- | --- | --- |
| **Desconectar** | **¿Desconectar con una transacción abierta?** | **Confirmar transacción** o **Revertir transacción**, y después **Después SQL Studio cierra la sesión.** |
| **Eliminar conexión…** | **¿Eliminar con una transacción abierta?** | **Confirmar transacción** o **Revertir transacción**, y después **Después podrás confirmar la eliminación.** |
| **Salir** | **¿Revertir las transacciones abiertas?** · **1 conexión tiene una transacción abierta.** · **SQL Studio descarta sus cambios sin confirmar y se cierra.** | **Revertir y salir** revierte cada sesión libre con una transacción abierta y después cierra la aplicación. Una sesión que sigue ejecutando una consulta termina al cerrar SQL Studio, y el servidor la revierte. **Cancelar** mantiene SQL Studio abierto. |

Si vuelves a conectarte con el mismo servidor, base de datos e inicio de sesión mientras esa conexión tiene una transacción abierta, SQL Studio conserva la sesión existente y abre el diálogo de la transacción en lugar de sustituirla.

::: danger Cerrar una sesión bloqueada
Pulsar **Esc** dos veces cierra una sesión que no responde a la cancelación. El servidor revierte entonces lo que estuviera abierto. Si quieres conservar los cambios y la sesión aún responde, confírmalos antes.
:::

## Ejemplos completos

Estos ejemplos usan la tabla `dbo.Notes` del [ejemplo de LocalDB](/es/connect/#ejemplo-localdb). Ejecuta cada script con **F5** y observa la barra de estado.

### 1. Revisar antes de confirmar

```sql
BEGIN TRAN;

UPDATE dbo.Notes
SET Body = UPPER(Body)
WHERE Id = 1;

SELECT Id, Body FROM dbo.Notes WHERE Id = 1;
```

La cuadrícula muestra la fila cambiada y la barra de estado muestra **Transacción abierta**. Otras sesiones que intenten leer esa fila pueden quedarse esperando a tu transacción. Revisa el resultado, haz clic en el distintivo y elige **Confirmar transacción** o **Revertir transacción**. También puedes escribir tú la instrucción en cualquier pestaña de la misma conexión:

```sql
ROLLBACK;
```

El distintivo desaparece tras la ejecución.

### 2. Transacciones anidadas

SQL Server no tiene transacciones internas independientes. Un `COMMIT` interno solo baja el contador; un `ROLLBACK` sin nombre de punto de guardado deshace todo hasta el `BEGIN TRAN` más externo.

```sql
BEGIN TRAN;                                        -- @@TRANCOUNT = 1
INSERT INTO dbo.Notes (Body) VALUES (N'Externa');

BEGIN TRAN;                                        -- @@TRANCOUNT = 2
INSERT INTO dbo.Notes (Body) VALUES (N'Interna');

SELECT @@TRANCOUNT AS Level;
```

`Level` vale 2 y el distintivo dice **Transacciones abiertas (2)**. Ahora ejecuta:

```sql
COMMIT;
SELECT @@TRANCOUNT AS Level;
```

`Level` vale 1 y el distintivo dice **Transacción abierta**. Todavía no hay nada permanente: el commit interno solo bajó el contador. Por último:

```sql
ROLLBACK;
SELECT COUNT(*) AS Notes FROM dbo.Notes WHERE Body IN (N'Externa', N'Interna');
```

`Notes` vale 0: la reversión deshizo las dos inserciones, también la de la transacción interna "confirmada". El distintivo desaparece.

::: tip Confirmar desde el distintivo tiene en cuenta el anidamiento
**Confirmar transacción** en el diálogo del distintivo ejecuta `COMMIT` hasta que `@@TRANCOUNT` llega a cero, así que un solo clic hace permanentes todos los niveles.
:::

### 3. Puntos de guardado

Un punto de guardado te permite deshacer parte de una transacción sin terminarla:

```sql
BEGIN TRAN;
INSERT INTO dbo.Notes (Body) VALUES (N'Consérvame');

SAVE TRANSACTION BeforeCleanup;
DELETE FROM dbo.Notes WHERE Body <> N'Consérvame';

ROLLBACK TRANSACTION BeforeCleanup;   -- deshace solo el DELETE

SELECT @@TRANCOUNT AS Level, COUNT(*) AS Notes FROM dbo.Notes;
```

Volver a un punto de guardado no cambia `@@TRANCOUNT`, así que `Level` sigue valiendo 1 y el distintivo se mantiene. Confirma desde el distintivo para conservar la fila insertada.

### 4. Transacciones implícitas

Con `IMPLICIT_TRANSACTIONS` activado, instrucciones como `INSERT`, `UPDATE` y `DELETE` inician una transacción sin `BEGIN TRAN`. El distintivo lo hace visible:

```sql
SET IMPLICIT_TRANSACTIONS ON;
UPDATE dbo.Notes SET Body = Body WHERE Id = 1;
SELECT @@TRANCOUNT AS Level;
```

`Level` vale 1 y aparece **Transacción abierta**, aunque el script nunca dijo `BEGIN TRAN`. `SET ANSI_DEFAULTS ON` también activa las transacciones implícitas. Desactiva la opción con `SET IMPLICIT_TRANSACTIONS OFF;` después de confirmar o revertir.

### 5. Todo o nada con TRY…CATCH

Para cambios que deben salir bien juntos, deja que decida el script:

```sql
SET XACT_ABORT ON;

BEGIN TRY
    BEGIN TRAN;
    INSERT INTO dbo.Notes (Body) VALUES (N'Paso 1');
    INSERT INTO dbo.Notes (Body) VALUES (NULL);   -- falla: Body es NOT NULL
    COMMIT;
END TRY
BEGIN CATCH
    IF @@TRANCOUNT > 0 ROLLBACK;
    THROW;
END CATCH;
```

La segunda inserción falla, el bloque `CATCH` revierte la primera y `THROW` muestra el error en **Mensajes**. No queda ningún distintivo.

## En una conexión de Producción

`BEGIN TRAN`, `COMMIT` y `ROLLBACK` escritos en un script no son instrucciones de solo lectura, así que en una conexión etiquetada como **Producción** el script pide confirmación antes de ejecutarse. Los botones **Confirmar transacción** y **Revertir transacción** del distintivo no pasan por esa comprobación: son decisiones explícitas que tomas en su propio diálogo. Consulta [La protección de Producción](/es/run/production).

## Siguientes pasos

- [La protección de Producción](/es/run/production)
- [Ejecutar consultas](/es/run/)
- Tutorial: [Lotes y transacciones](/es/tutorials/batches-transactions)
