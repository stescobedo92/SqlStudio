---
title: Azure SQL y Entra ID
description: Inicia sesión en SQL Server y Azure SQL Database con Microsoft Entra ID y MFA, trabaja con una base de datos por conexión y crea bases de datos en Azure.
---

# Azure SQL y Entra ID

SQL Studio inicia sesión con Microsoft Entra ID de forma interactiva: Microsoft se encarga de la contraseña, de MFA y de cualquier otro desafío, y SQL Studio nunca ve tu contraseña de Microsoft. Dos pestañas del formulario de conexión lo usan.

| Pestaña | Úsala para | Qué hace SQL Studio |
| --- | --- | --- |
| **Microsoft Entra ID** | Un servidor configurado para la autenticación de Entra | Se conecta al servidor que escribes con inicio de sesión interactivo de Entra. |
| **Azure SQL** | Un servidor lógico de Azure SQL Database | Construye el punto de conexión completo a partir del nombre del servidor, usa TCP cifrado y exige una base de datos de destino. |

**Requisitos previos**

- Tu equipo llega al punto de conexión SQL del servidor. En Azure SQL Database, normalmente una regla de firewall del servidor o un punto de conexión privado tiene que permitir tu red.
- Tu identidad de Microsoft Entra tiene acceso a la base de datos que quieres abrir.

## Conectar a Azure SQL Database

1. Abre el formulario con **Conectar** y selecciona la pestaña **Azure SQL**. El título del formulario pasa a ser **Azure SQL con Microsoft Entra ID**.
2. En **Servidor**, escribe el nombre del servidor lógico, como `example`, o su nombre completo, `example.database.windows.net`.
3. En **Base de datos**, escribe la base que quieres abrir, o `master`. Este campo es obligatorio.
4. Si quieres, escribe tu cuenta en **Cuenta (opcional)**, por ejemplo `usuario@empresa.com`. Es una pista de inicio de sesión que preselecciona la cuenta.
5. Si quieres, elige una etiqueta de **Entorno**. Consulta [Entornos](/es/connect/environments).
6. Elige **Conectar** y completa el inicio de sesión de Microsoft.

![El formulario de conexión en la pestaña Azure SQL, con el título Azure SQL con Microsoft Entra ID los campos de servidor, base de datos y cuenta opcional, y Producción elegido en la fila Entorno](/screenshots/es/connect-entra.png)

### Cómo interpreta SQL Studio el nombre del servidor

| Escribes | SQL Studio se conecta a |
| --- | --- |
| `example` | `tcp:example.database.windows.net,1433` |
| `example.database.windows.net` | `tcp:example.database.windows.net,1433` |
| `example.database.windows.net,1444` | `tcp:example.database.windows.net,1444` |

Un nombre sin punto recibe el sufijo `.database.windows.net`. También funcionan los nombres completos de los dominios `database.usgovcloudapi.net`, `database.chinacloudapi.cn` y `database.cloudapi.de`. Cualquier otra cosa muestra **Usa el nombre del servidor Azure SQL o su DNS completo.**

::: tip Consejo
Si escribes un servidor de Azure SQL en la pestaña **Microsoft Entra ID**, SQL Studio cambia el perfil a **Azure SQL** por ti.
:::

## Conectar con Microsoft Entra ID

Usa la pestaña **Microsoft Entra ID** con instancias de SQL Server y otros servidores que acepten la autenticación de Entra.

1. Selecciona **Microsoft Entra ID**.
2. Escribe el **Servidor** y, si quieres, la **Base de datos**.
3. Si quieres, escribe tu cuenta como pista de inicio de sesión.
4. Elige **Conectar** y completa el inicio de sesión.

## Inicio de sesión y MFA

| Sistema | Qué ocurre |
| --- | --- |
| Windows | Se abre la ventana de cuentas de Windows con la ventana de SQL Studio como propietaria. El formulario indica **Inicia sesión con Microsoft en la ventana de Windows.** |
| macOS, Linux | Tu navegador abre la página de inicio de sesión de Microsoft. El formulario indica **Inicia sesión con Microsoft en tu navegador.** |

Completa la contraseña, MFA y cualquier otro desafío que exija tu organización. SQL Studio da hasta 120 segundos a una conexión con Entra. Los servicios de inicio de sesión de Microsoft pueden mantener su propia sesión, así que una conexión posterior puede completarse sin pedirte nada.

Las conexiones con Entra siempre se cifran y siempre validan el certificado del servidor. En estas pestañas no aparece **Confiar en certificado del servidor**, y **Guardar contraseña** no se aplica, porque SQL Studio nunca maneja tu contraseña de Microsoft.

Al iniciar, SQL Studio reconecta los perfiles guardados de Entra de uno en uno, así que nunca verás dos ventanas de Microsoft a la vez. Cada uno puede pedirte que vuelvas a iniciar sesión o a completar MFA.

## Una base de datos por conexión

Azure SQL Database [no cambia de base de datos con `USE`](https://learn.microsoft.com/es-es/sql/t-sql/language-elements/use-transact-sql). SQL Studio sigue ese modelo:

- La conexión abre la base que escribiste en **Base de datos**.
- El selector de base de datos de la barra de herramientas solo muestra esa base, más **Abrir otra base de datos…**.
- **Abrir otra base de datos…** abre el formulario con el mismo servidor y la misma cuenta y con el campo **Base de datos** vacío. Al conectar se crea una segunda conexión para la otra base.

```sql
-- En Azure SQL Database, esto falla en lugar de cambiar de base:
USE OtherDatabase;
```

Ejecuta esta consulta en cada conexión para ver dónde estás:

```sql
SELECT @@SERVERNAME AS ServerName,
       DB_NAME() AS DatabaseName,
       SUSER_SNAME() AS SignedInAs;
```

SQL Studio reconoce Azure SQL Database por la edición del motor que informa el servidor, no solo por el nombre que escribiste.

## Crear una base de datos en Azure

1. Conéctate al servidor lógico. Sirve cualquier base de datos, incluida `master`.
2. Haz clic derecho en el servidor o en **Bases de datos** del Explorador de objetos y elige **Nueva base de datos Azure**.
3. Revisa el servidor que aparece en el cuadro de diálogo. El diálogo indica **Usa master y valores de Azure. Puede generar cargos.**
4. Escribe el **Nombre de la base** y elige **Crear**.

SQL Studio ejecuta `CREATE DATABASE` a través de una conexión aparte a `master`. La nueva base recibe el nivel de servicio predeterminado de Azure, que puede generar cargos. Tu identidad necesita permiso para crear bases de datos. La creación puede tardar, y SQL Studio le da hasta 180 segundos.

Para abrir la base nueva, elige **Abrir otra base de datos…** en el selector de base de datos y escribe su nombre.

::: warning Costes
Una base de datos nueva de Azure SQL se factura con el nivel de servicio predeterminado de Azure hasta que la cambies o la elimines. Revisa los precios de tu suscripción antes de crearla.
:::

En instancias de SQL Server, el mismo menú muestra **Nueva base de datos**. Consulta [Bases de datos](/es/explore/databases).

## Solución de problemas

| Síntoma | Qué probar |
| --- | --- |
| **Indica la base de datos de destino o master.** | Escribe una base en **Base de datos**. La pestaña **Azure SQL** la exige. |
| **Usa el nombre del servidor Azure SQL o su DNS completo.** | Escribe `nombre` o `nombre.database.windows.net`, con un `,puerto` opcional. |
| Se agota el tiempo o no se alcanza el servidor | Añade una regla de firewall para la dirección de tu equipo, o conéctate desde la red privada que admite el servidor. |
| El inicio de sesión funciona pero se rechaza el acceso | Tu identidad de Entra no tiene usuario en esa base. Pide a un administrador que lo cree, o conéctate a una base en la que tengas acceso. |
| La ventana de inicio de sesión no aparece en Windows | Trae la ventana de SQL Studio al frente y vuelve a intentarlo. Si aparece **No se encontró la ventana de SQL Studio para el inicio de sesión. Vuelve a intentarlo desde la aplicación.**, reconecta desde SQL Studio. |
| Se canceló o falló el inicio de sesión | Abre **Detalles** en el formulario. Los errores de inicio de sesión de Microsoft incluyen su código de error. |
| `USE` falla | Es lo esperado en Azure SQL Database. Usa **Abrir otra base de datos…**. |

## Siguientes pasos

- [Conexiones guardadas](/es/connect/saved-connections)
- [Entornos](/es/connect/environments)
- [Ejecutar consultas](/es/run/)
