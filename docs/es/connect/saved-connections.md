---
title: Conexiones guardadas
description: Cómo guarda SQL Studio los perfiles de conexión, cómo reconecta al iniciar, cómo recuerda las contraseñas de SQL en el almacén de credenciales del sistema y la diferencia entre Desconectar y Eliminar.
---

# Conexiones guardadas

SQL Studio recuerda en este equipo cada conexión que se completa, como un perfil. En el siguiente inicio los muestra en el Explorador de objetos y abre sesiones nuevas en segundo plano, para que sigas donde lo dejaste sin volver a escribir nada.

**Lo que aprenderás**

- Qué contiene un perfil y dónde se guarda.
- Cómo funciona la reconexión al iniciar y cuando tú la pides.
- Cómo usa **Guardar contraseña** el almacén de credenciales del sistema.
- Cuándo usar **Desconectar** y cuándo **Eliminar conexión…**.

![El Explorador de objetos con dos conexiones guardadas: el ejemplo local y un servidor LocalDB conectado a master](/screenshots/es/explorer-connections.png)

## Qué guarda SQL Studio

Un perfil se crea cuando una conexión se completa. Contiene:

| Se guarda en el perfil | Nunca se guarda en el perfil |
| --- | --- |
| Servidor, base de datos y cuenta o inicio de sesión de SQL | Contraseñas de SQL |
| Método de inicio de sesión | Tokens de Microsoft Entra |
| Las opciones **Confiar en certificado del servidor** y **Guardar contraseña** | Scripts o resultados de la sesión anterior |
| [Etiqueta de entorno](/es/connect/environments) | |

Los perfiles viven en `connections.json`:

| Sistema | Carpeta |
| --- | --- |
| Windows | `%LOCALAPPDATA%\stescobedo92\SqlStudio\config` |
| macOS | `~/Library/Application Support/com.stescobedo92.SqlStudio` |
| Linux | `~/.config/sqlstudio` |

Los archivos de versiones anteriores se cargan sin cambios. Un perfil creado antes de que existieran las conexiones guardadas debe conectarse una vez para guardarse.

::: warning Editar connections.json a mano
Si no se puede leer el archivo, SQL Studio muestra **No se pudieron cargar las conexiones. Revisa connections.json.** y se niega a sobrescribirlo, para que puedas repararlo. Cada perfil debe tener un servidor, y la misma combinación de servidor, base de datos, inicio de sesión y método solo puede aparecer una vez.
:::

## Reconectar al iniciar

Al iniciar, SQL Studio restaura la lista y abre una sesión nueva para cada perfil en segundo plano:

- Abre como máximo tres conexiones a la vez y solo muestra un inicio de sesión de Microsoft cada vez.
- Nunca repite scripts de una sesión anterior. Tus pestañas nuevas empiezan con `SELECT @@SERVERNAME AS ServerName, DB_NAME() AS DatabaseName;`, que espera a que pulses **F5**.
- La autenticación de Windows usa tu identidad actual. Entra ID y Azure SQL pueden pedirte que vuelvas a iniciar sesión o a completar MFA.
- Un perfil de autenticación de SQL Server sin contraseña recordada se queda desconectado hasta que lo abras.
- El ejemplo local ejecuta su consulta de ventas en cuanto se conecta, siempre que no la hayas cambiado.

Una conexión que falla al iniciar muestra su error en **Mensajes** de esa conexión. Las demás conexiones siguen adelante.

## Reconectar cuando quieras

| Para | Haz esto |
| --- | --- |
| Reconectar un servidor | Haz doble clic en él en el Explorador de objetos. |
| Reconectar la conexión seleccionada | **Conexión → Reconectar**. |
| Reconectar desde el menú contextual | Haz clic derecho en el servidor y elige **Conectar**. |

Un solo clic selecciona un perfil o despliega sus bases de datos. Solo el doble clic reconecta.

Si un perfil de autenticación de SQL Server no tiene contraseña recordada, o la contraseña guardada no está disponible, se abre el formulario de conexión con el perfil ya rellenado y el cursor en **Contraseña**.

## Guardar contraseña

**Guardar contraseña** aparece en la pestaña **SQL Server** y está marcada de forma predeterminada. Cuando está marcada, SQL Studio guarda la contraseña en el almacén de credenciales del sistema tras una conexión correcta:

| Sistema | Almacén de credenciales |
| --- | --- |
| Windows | Administrador de credenciales de Windows |
| macOS | Llavero |
| Linux | Un proveedor de Secret Service, como GNOME Keyring |

Conviene saber:

- La contraseña guardada está ligada al servidor, la base de datos, el inicio de sesión y la opción **Confiar en certificado del servidor** del perfil. Si cambias cualquiera de ellos, SQL Studio vuelve a pedir la contraseña y nunca envía la anterior a otro destino.
- macOS y algunos llaveros de Linux pueden pedir permiso. SQL Studio muestra **Actualizando el almacén de credenciales…** mientras espera.
- Si el almacén está bloqueado o no está disponible, la conexión se abre igualmente y SQL Studio indica **Conectado, pero no se guardó la contraseña. Escríbela la próxima vez.**
- Para dejar de recordar una contraseña, desconecta el servidor, abre el formulario con el mismo servidor, base de datos e inicio de sesión, desmarca **Guardar contraseña** y conecta. SQL Studio borra la contraseña guardada.
- La autenticación de Windows, Entra ID y Azure SQL nunca guardan una contraseña.

## Desconectar o Eliminar

| | **Desconectar** | **Eliminar conexión…** |
| --- | --- | --- |
| Termina la sesión | Sí | Sí |
| Mantiene el perfil en el Explorador de objetos | Sí | No |
| Mantiene las pestañas y su texto | Sí | No, se borran las pestañas y los cambios sin guardar |
| Borra la contraseña de SQL guardada | No | Sí |
| Toca el servidor remoto o sus bases de datos | No | No |
| Confirmación | **Desconectar servidor** · **Se cerrará la sesión. Las pestañas seguirán abiertas.** | **¿Eliminar conexión?** · **Se borrarán el perfil, las pestañas y los cambios.** |

Puedes desconectar desde **Conexión → Desconectar**, con el botón de desconexión de la parte superior del Explorador de objetos o con clic derecho en el servidor. **Eliminar conexión…** está en el menú **Conexión** y en el menú contextual del servidor.

::: danger Peligro
**Eliminar conexión…** borra las pestañas de esa conexión, incluidos los scripts sin guardar. Guarda antes con **Ctrl+S** cualquier script que quieras conservar.
:::

Si hay una transacción abierta en la sesión, ambas acciones preguntan primero si quieres confirmarla o revertirla. Consulta [Transacciones](/es/run/transactions).

Si SQL Studio no puede borrar la contraseña guardada porque el almacén de credenciales está bloqueado, muestra **Desbloquea el almacén de credenciales e intenta eliminar de nuevo.** y conserva el perfil.

## El ejemplo local

**Ejemplo local (SQLite)** también es un perfil. Usa una base de datos en memoria que se reconstruye cada vez que se abre su sesión, y al cerrar la sesión se descartan tus cambios.

- Para recuperarlo después de eliminarlo, elige **Conexión → Abrir ejemplo local**.
- El ejemplo no admite etiqueta de entorno y nunca pide confirmación antes de ejecutar.

## Siguientes pasos

- [Entornos](/es/connect/environments)
- [Transacciones](/es/run/transactions)
- [Archivos y almacenamiento](/es/reference/files)
