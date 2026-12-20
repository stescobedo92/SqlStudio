---
title: Conectar a SQL Server
description: Conecta SQL Studio a SQL Server con autenticación de Windows o de SQL Server, entiende el cifrado y la opción Confiar en certificado del servidor, y resuelve los errores de conexión habituales.
---

# Conectar a SQL Server

SQL Studio se conecta a SQL Server con cuatro métodos de inicio de sesión. Esta página trata los dos que usan un inicio de sesión del servidor, **Windows** y **SQL Server**, y los ajustes de cifrado que se aplican a todos. Para Microsoft Entra ID y Azure SQL Database, consulta [Azure SQL y Entra ID](/es/connect/azure).

**Requisitos previos**

- Una instancia de SQL Server a la que tu equipo llegue por red, o una instancia local como LocalDB.
- Un inicio de sesión con acceso a la base de datos que quieras usar.

## Abrir el formulario de conexión

Usa cualquiera de estas opciones:

- **Conectar** en la barra de herramientas.
- **Conexión → Conectar a SQL Server…**.
- **Conectar** en la parte superior del Explorador de objetos.

El formulario se abre con cuatro pestañas, una por método de inicio de sesión:

| Método | Campos | Notas |
| --- | --- | --- |
| **Windows** | **Servidor**, **Base de datos** | Usa tu identidad actual de Windows. En Linux y macOS necesita Kerberos. |
| **SQL Server** | **Servidor**, **Base de datos**, **Usuario**, **Contraseña** | La instancia debe admitir la autenticación de SQL Server. |
| **Microsoft Entra ID** | **Servidor**, **Base de datos**, **Cuenta (opcional)** | Consulta [Azure SQL y Entra ID](/es/connect/azure). |
| **Azure SQL** | **Servidor**, **Base de datos**, **Cuenta (opcional)** | Consulta [Azure SQL y Entra ID](/es/connect/azure). |

![El formulario Conectar a SQL Server con la pestaña SQL Server seleccionada, sus campos de servidor, base de datos, usuario y contraseña, las opciones Confiar en certificado del servidor y Guardar contraseña, y Desarrollo elegido en la fila Entorno](/screenshots/es/connect-sql.png)

## El nombre del servidor

Escribe el servidor igual que en cualquier otro cliente de SQL Server:

| Quieres | Escribe en **Servidor** |
| --- | --- |
| La instancia predeterminada de un equipo | `sqlhost` o `sqlhost.example.com` |
| Una instancia con nombre | `sqlhost\SQLEXPRESS` |
| Un puerto TCP concreto | `sqlhost,1433` |
| LocalDB en este equipo | `(localdb)\MSSQLLocalDB` |

Deja **Base de datos** vacío para usar la base predeterminada del inicio de sesión. Puedes cambiar de base más adelante.

## Conectar con autenticación de Windows

1. Abre el formulario de conexión y selecciona la pestaña **Windows**.
2. Escribe el servidor, por ejemplo `sqlhost\SQLEXPRESS`.
3. Si quieres, escribe una base de datos, por ejemplo `Sales`.
4. Si quieres, elige una etiqueta de **Entorno**. Consulta [Entornos](/es/connect/environments).
5. Elige **Conectar**.

El formulario indica **Se usará la identidad actual de Windows o Kerberos.** La autenticación de Windows usa la cuenta con la que iniciaste sesión en tu equipo. En Linux y macOS requiere [configurar Kerberos](https://learn.microsoft.com/es-es/sql/connect/ado-net/sql/authentication-sql-server) y un ticket válido, por ejemplo uno obtenido con `kinit`.

## Conectar con autenticación de SQL Server

1. Selecciona la pestaña **SQL Server**.
2. Escribe el servidor y, si quieres, la base de datos.
3. Escribe el inicio de sesión de SQL en **Usuario** y su contraseña en **Contraseña**.
4. Deja marcada **Guardar contraseña** para guardarla en el almacén de credenciales del sistema, o desmárcala para escribirla cada vez. Consulta [Conexiones guardadas](/es/connect/saved-connections).
5. Elige **Conectar**.

SQL Studio pasa la contraseña al controlador por una tubería privada y vacía el campo al enviar el formulario. La contraseña nunca se escribe en el perfil guardado.

::: tip Teclado
**Tab** y **Mayús+Tab** recorren los campos, e **Intro** conecta.
:::

## Cifrado y Confiar en certificado del servidor

SQL Studio siempre pide una conexión cifrada y, de forma predeterminada, valida el certificado del servidor. La validación demuestra que llegaste al servidor que nombraste y no a un impostor.

Algunos servidores de pruebas usan un certificado autofirmado en el que tu equipo no confía. Solo para una instancia de pruebas conocida, marca **Confiar en certificado del servidor**. SQL Studio sigue cifrando la conexión, pero omite la validación del certificado.

| Ajuste | Cifrado | Validación del certificado |
| --- | --- | --- |
| Predeterminado | Obligatorio | Sí |
| **Confiar en certificado del servidor** marcado | Obligatorio | No |
| Microsoft Entra ID o Azure SQL | Obligatorio | Siempre. La opción no aparece. |

::: warning Atención
Deja **Confiar en certificado del servidor** sin marcar en servidores de producción y en cualquier servidor al que llegues por una red que no sea de confianza. Sin validación, un equipo intermedio podría hacerse pasar por el servidor y leer lo que envías, incluidas las contraseñas de SQL.
:::

La opción **Confiar en certificado del servidor** forma parte del perfil guardado. Una contraseña recordada está ligada al servidor, la base de datos, el inicio de sesión y esta opción, así que cambiar cualquiera de ellos vuelve a pedir la contraseña.

## Después de conectar

El servidor aparece en el Explorador de objetos con sus bases de datos y objetos. Una pestaña nueva, `Consulta1.sql`, contiene esta consulta:

```sql
SELECT @@SERVERNAME AS ServerName,
       DB_NAME() AS DatabaseName;
```

Te espera: no se ejecuta nada hasta que pulsas **F5**. Ejecútala para confirmar el servidor y la base de datos antes de ejecutar cualquier otra cosa.

El selector de base de datos de la barra de herramientas muestra la base activa. Para cambiarla:

- Abre el selector y elige otra base de datos. Queda marcada como **Activa** cuando el cambio se completa.
- Haz clic derecho en una base de datos del Explorador de objetos y elige **Nueva consulta**. SQL Studio cambia la sesión a esa base antes de abrir la pestaña.
- Ejecuta `USE` en un script:

  ```sql
  USE Sales;
  SELECT DB_NAME() AS DatabaseName;
  ```

Todas las pestañas de una conexión comparten una sesión, así que un cambio de base de datos afecta a todas las pestañas de esa conexión. Para trabajar con dos bases a la vez, conéctate al servidor una segunda vez con otra **Base de datos**.

## Ejemplo: LocalDB

LocalDB es un SQL Server ligero que se inicia bajo demanda en Windows. Es adecuado para aprender y para el desarrollo local.

1. Abre el formulario de conexión y selecciona **Windows**.
2. En **Servidor**, escribe `(localdb)\MSSQLLocalDB`.
3. Marca **Confiar en certificado del servidor**. LocalDB presenta un certificado autofirmado, y las propias pruebas de SQL Studio con LocalDB activan esta opción.
4. Elige **Conectar** y pulsa **F5** en la pestaña `Consulta1.sql`.

Crea una base de datos y una tabla para experimentar:

```sql
CREATE DATABASE StudioDemo;
GO
USE StudioDemo;
GO
CREATE TABLE dbo.Notes
(
    Id      int IDENTITY(1, 1) PRIMARY KEY,
    Body    nvarchar(200) NOT NULL,
    Created datetime2 NOT NULL DEFAULT SYSDATETIME()
);
INSERT INTO dbo.Notes (Body) VALUES (N'Primera nota'), (N'Segunda nota');
SELECT Id, Body, Created FROM dbo.Notes;
```

Después de cambiar el esquema, elige **Conexión → Actualizar catálogo** para que el Explorador de objetos y el autocompletado vean la tabla nueva. El [tutorial de LocalDB](/es/tutorials/localdb) continúa desde aquí.

## Tiempos de espera de conexión

| Método | Tiempo para conectar |
| --- | --- |
| Windows, SQL Server | 15 segundos |
| Microsoft Entra ID, Azure SQL | 120 segundos, para dar tiempo al inicio de sesión y a MFA |

## Cuando falla una conexión

El formulario sigue abierto y muestra en rojo la primera línea del error. Elige **Detalles** para leer el mensaje completo del controlador en la vista **Error de conexión**. **Copiar error** lo copia y **Volver** regresa al formulario.

::: tip Compartir un error
Quita los nombres de servidor, los inicios de sesión y otros datos identificativos antes de compartir un error copiado.
:::

Si te conectas con el mismo servidor, base de datos, inicio de sesión y método que una conexión ya abierta, SQL Studio selecciona la conexión existente en lugar de abrir otra.

## Solución de problemas

| Síntoma | Causa probable | Qué probar |
| --- | --- | --- |
| **Escribe el nombre del servidor.** | **Servidor** está vacío. | Escribe un equipo, `equipo\instancia` o `equipo,puerto`. |
| **Escribe el usuario de SQL Server.** | **Usuario** está vacío en la pestaña **SQL Server**. | Escribe el inicio de sesión de SQL. |
| Un error sobre la cadena de certificados o un certificado que no es de confianza | El certificado del servidor es autofirmado o lo emitió una entidad en la que tu equipo no confía. | Instala el certificado emisor en tu equipo. Para una instancia de pruebas conocida, marca **Confiar en certificado del servidor**. |
| Falla el inicio de sesión de un usuario | Usuario o contraseña incorrectos, un inicio de sesión deshabilitado o sin acceso a la base que escribiste. | Revisa las credenciales. Deja **Base de datos** vacío para probar la base predeterminada del inicio de sesión. |
| No se encontró el servidor o no era accesible | Nombre incorrecto, la instancia está detenida, TCP está deshabilitado, un firewall bloquea el puerto o el servicio SQL Server Browser está parado para una instancia con nombre. | Revisa el nombre, inicia la instancia, prueba `equipo,puerto` y abre el puerto. |
| Falla el inicio de sesión en la pestaña **SQL Server** aunque la contraseña es correcta | La instancia solo acepta autenticación de Windows. | Pide al administrador que active el modo de autenticación de SQL Server y Windows, o usa **Windows**. |
| La autenticación de Windows falla en Linux o macOS | No hay ticket de Kerberos. | Configura Kerberos y obtén un ticket, por ejemplo con `kinit`. |
| Se agota el tiempo de conexión | El servidor tarda en responder o no se alcanza en 15 segundos. | Revisa la ruta de red y la carga del servidor. |

## Siguientes pasos

- [Azure SQL y Entra ID](/es/connect/azure)
- [Conexiones guardadas](/es/connect/saved-connections)
- [Entornos](/es/connect/environments)
- [Ejecutar consultas](/es/run/)
