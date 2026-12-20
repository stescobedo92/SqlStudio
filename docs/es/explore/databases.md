---
title: Crear bases de datos
description: Crea una base de datos en SQL Server con Nueva base de datos, o en Azure SQL Database con Nueva base de datos Azure, y entiende la conexión a master, los permisos que necesita y los cargos que puede generar.
---

# Crear bases de datos

SQL Studio puede crear una base de datos vacía en el servidor al que estás conectado. En SQL Server la acción se llama **Nueva base de datos**. En una conexión a Azure SQL Database es **Nueva base de datos Azure**, que trabaja a través de la base `master` del servidor y puede generar cargos.

**Requisitos previos**

- Una conexión abierta a SQL Server o Azure SQL Database. El ejemplo SQLite no puede crear bases de datos de servidor.
- Permiso para crear bases de datos (consulta [Permisos](#permisos)).
- Una conexión libre. La acción espera mientras se ejecuta una consulta.

## Crea una base de datos en SQL Server

1. En el Explorador de objetos, haz clic derecho en el servidor, en la carpeta **Bases de datos** o en una base. También puedes usar el icono de base de datos de la barra del Explorador de objetos.
2. Elige **Nueva base de datos**.
3. El cuadro de diálogo dice **Crear en la instancia SQL Server seleccionada.** y muestra debajo, en azul, el nombre del servidor. Comprueba que es el servidor que quieres.
4. Escribe un nombre en **Nombre de la base** y elige **Crear**.

SQL Studio abre una pestaña de consulta nueva y ejecuta una sola instrucción en tu sesión, con el nombre entre corchetes:

```sql
CREATE DATABASE [SalesLab];
```

Si todo sale bien, **Mensajes** muestra **Base de datos creada · SalesLab** y SQL Studio actualiza el catálogo para que la base nueva aparezca en **Bases de datos**. Haz clic en ella para convertirla en la base activa.

La base recibe los valores predeterminados del servidor: SQL Server copia la base `model` y usa las ubicaciones de archivos, la intercalación y el modelo de recuperación predeterminados de la instancia. Si quieres elegir las opciones tú, escribe la instrucción en una pestaña de consulta (consulta [Crea la base con tus propias opciones](#crea-la-base-con-tus-propias-opciones)).

El cuadro de diálogo es la confirmación de esta acción. A diferencia de un script que ejecutas con **F5**, **Nueva base de datos** no pasa por la [Protección de Producción](/es/run/production) ni por el [historial de consultas](/es/run/history), así que lee el nombre del servidor en el cuadro de diálogo antes de elegir **Crear**.

::: tip Nombres con espacios o símbolos
El nombre puede tener hasta 128 caracteres, sin caracteres de control. SQL Studio lo pone entre corchetes y duplica cualquier `]`, así que `Sales Lab` o `Q1]Data` funcionan tal como los escribes.
:::

## Crea una base de datos en Azure SQL Database

En una conexión a Azure SQL Database, la opción del menú se llama **Nueva base de datos Azure**.

1. Haz clic derecho en el servidor, en **Bases de datos** o en la base y elige **Nueva base de datos Azure**.
2. Lee el cuadro de diálogo. Dice **Usa master y valores de Azure. Puede generar cargos.** y muestra el nombre del servidor lógico.
3. Escribe un nombre en **Nombre de la base** y elige **Crear**.

Azure SQL Database solo crea bases de datos desde la base `master`. Por eso SQL Studio abre una segunda conexión temporal a `master` en el mismo servidor, con el mismo método de inicio de sesión y la misma cuenta, ejecuta ahí `CREATE DATABASE` y cierra esa conexión. Tu sesión se queda en la base en la que estaba.

```sql
-- Lo que SQL Studio ejecuta en la conexión temporal a master
CREATE DATABASE [SalesLab];
```

Si todo sale bien, **Mensajes** muestra **Base de datos creada · SalesLab**. Azure SQL Database no puede cambiar de base en una sesión abierta, así que, para trabajar en la base nueva:

1. Abre el selector de base de datos de la barra de herramientas.
2. Elige **Abrir otra base de datos…**.
3. Escribe el nombre nuevo en **Base de datos** y conéctate. SQL Studio la abre como una conexión aparte.

::: warning Cargos
Sin opciones, `CREATE DATABASE` en Azure SQL Database usa la edición y el objetivo de servicio predeterminados que Azure aplica a las bases nuevas. Esa base se factura como cualquier otra de tu suscripción. Revisa el precio antes de crearla y elimina las bases que ya no necesites. Para elegir un nivel concreto, usa [tu propia instrucción](#crea-la-base-con-tus-propias-opciones).
:::

## Permisos

| Plataforma | Qué necesita tu inicio de sesión |
| --- | --- |
| SQL Server | Según la documentación de Microsoft, el permiso `CREATE DATABASE`, `CREATE ANY DATABASE` o `ALTER ANY DATABASE`, por ejemplo a través del rol de servidor `dbcreator`. |
| Azure SQL Database | Según la documentación de Microsoft, el inicio de sesión de administrador del servidor, el administrador de Microsoft Entra del servidor o un miembro del rol `dbmanager` en `master`. |

En Azure, la cuenta además tiene que poder conectarse a `master`. Un usuario de base de datos independiente (contained), que solo existe dentro de una base, no puede.

## Crea la base con tus propias opciones

**Nueva base de datos** y **Nueva base de datos Azure** siempre crean la base con los valores predeterminados. Para cualquier otra cosa, escribe la instrucción en una pestaña de consulta y ejecútala tú.

Una base con archivos explícitos en SQL Server (la carpeta tiene que existir en el servidor):

```sql
CREATE DATABASE [SalesLab]
ON PRIMARY
    (NAME = N'SalesLab', FILENAME = N'D:\SQLData\SalesLab.mdf', SIZE = 64MB, FILEGROWTH = 64MB)
LOG ON
    (NAME = N'SalesLab_log', FILENAME = N'D:\SQLLogs\SalesLab_log.ldf', SIZE = 32MB, FILEGROWTH = 32MB);
```

Una base con un nivel elegido en Azure SQL Database. Conéctate con **Base de datos** puesto en `master` y ejecuta:

```sql
CREATE DATABASE [SalesLab]
( EDITION = 'GeneralPurpose', SERVICE_OBJECTIVE = 'GP_S_Gen5_1' );
```

Para ver el nivel de una base en Azure, conéctate a ella y ejecuta:

```sql
SELECT DB_NAME() AS database_name,
       DATABASEPROPERTYEX(DB_NAME(), 'Edition') AS edition,
       DATABASEPROPERTYEX(DB_NAME(), 'ServiceObjective') AS service_objective;
```

Las instrucciones que escribes tú pasan por las comprobaciones habituales: en una conexión etiquetada como **Producción**, `CREATE DATABASE` pregunta primero **¿Ejecutar en Producción?**. Consulta [Protección de Producción](/es/run/production).

## De la base vacía a la primera tabla

Un camino corto desde una base nueva hasta tener datos con los que trabajar en SQL Server:

1. Crea la base con **Nueva base de datos**, por ejemplo `SalesLab`.
2. Haz clic en `SalesLab` dentro de **Bases de datos** para activarla.
3. Abre una pestaña con **Nueva consulta** (**Ctrl+N**) y ejecuta:

   ```sql
   CREATE TABLE dbo.Customers (
       CustomerId int IDENTITY(1, 1) PRIMARY KEY,
       Name nvarchar(100) NOT NULL,
       City nvarchar(60) NOT NULL
   );

   INSERT INTO dbo.Customers (Name, City)
   VALUES (N'Ana Torres', N'Monterrey'),
          (N'Luis Herrera', N'Guadalajara');
   ```

4. Elige **Conexión → Actualizar catálogo**. `dbo.Customers` aparece en **Tablas**.
5. Haz clic en `dbo.Customers` para previsualizar sus filas.

## Elimina una base que creaste

SQL Studio no tiene una opción de menú para eliminar una base de datos. Si creaste una por error, elimínala desde una pestaña de consulta conectada a otra base, después de revisar el nombre dos veces:

```sql
DROP DATABASE [SalesLab];
```

En Azure SQL Database, ejecútalo conectado a `master`.

::: danger
`DROP DATABASE` borra la base y todos sus datos. En SQL Studio no hay forma de deshacerlo.
:::

## Solución de problemas

| Mensaje o problema | Qué hacer |
| --- | --- |
| **Indica un valor.** | Escribe un nombre para la base. |
| **Usa hasta 128 caracteres.** | Acorta el nombre y quita los saltos de línea u otros caracteres de control. |
| `CREATE DATABASE permission denied in database 'master'` | A tu inicio de sesión le falta el permiso. Consulta [Permisos](#permisos). |
| `Database 'SalesLab' already exists` | Elige otro nombre. Actualiza el catálogo para verla. |
| La opción del menú aparece en gris | La conexión está ocupada o desconectada, o es el ejemplo SQLite. |
| La base de Azure no aparece en **Bases de datos** | Es lo esperado: las sesiones de Azure solo muestran su propia base. Usa **Abrir otra base de datos…**. |
| La instrucción agota el tiempo de espera | SQL Studio espera hasta 180 segundos. Comprueba si la base existe antes de volver a intentarlo. |

## Siguientes pasos

- Recorre la base nueva en el [Explorador de objetos](/es/explore/).
- Conéctate a una base nueva de Azure con [Azure SQL y Entra ID](/es/connect/azure).
- Etiqueta la conexión con un [entorno](/es/connect/environments).
