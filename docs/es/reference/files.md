---
title: Archivos y almacenamiento
description: Dónde guarda SQL Studio las preferencias, las conexiones guardadas, los archivos cifrados del historial de chats y de consultas y sus entradas del almacén de credenciales en Windows, macOS y Linux, qué está cifrado y cómo restablecer cada cosa.
---

# Archivos y almacenamiento

SQL Studio guarda pocos datos en tu equipo: las preferencias de la interfaz, los perfiles de conexión guardados, tus fragmentos, dos archivos de historial cifrados y algunas entradas en el almacén de credenciales del sistema operativo. No guarda nada en ningún servidor propio. Esta página indica cada ubicación y cómo restablecer cada elemento.

## Resumen

| Datos | Archivo o entrada | Cifrado | Restablecer |
| --- | --- | --- | --- |
| Preferencias | `settings.json` | No: no contiene secretos | Borra el archivo |
| Conexiones guardadas | `connections.json` | No: no contiene contraseñas ni tokens | **Eliminar conexión…** en la aplicación, o borra el archivo |
| Tus fragmentos | `snippets.json` | No: no guardes secretos en fragmentos | **Eliminar** en el selector de fragmentos, o borra el archivo |
| Contraseñas SQL guardadas | Almacén de credenciales, una entrada por perfil | Por el sistema operativo | **Eliminar conexión…**, o quita la entrada |
| Historial de chats de IA | `chat-history-v1.bin` | Sí, XChaCha20-Poly1305 | **×** en cada conversación, o borra el archivo |
| Historial de consultas | `query-history-v1.bin` | Sí, XChaCha20-Poly1305 | **Consulta → Historial… → Borrar todo…**, o borra el archivo |
| Claves de los historiales | Almacén de credenciales, `chat-history-v1` y `query-history-v1` | Por el sistema operativo | Quita la entrada junto con su archivo |

## Carpetas por sistema operativo

SQL Studio usa las carpetas estándar por usuario del identificador de aplicación `com.stescobedo92.SqlStudio`. En Windows, los ajustes viven en el perfil móvil (roaming), mientras que las conexiones y el historial se quedan en este equipo.

| Datos | Windows | macOS | Linux |
| --- | --- | --- | --- |
| `settings.json` | `%APPDATA%\stescobedo92\SqlStudio\config` | `~/Library/Application Support/com.stescobedo92.SqlStudio` | `~/.config/sqlstudio` |
| `connections.json`, `snippets.json` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\config` | `~/Library/Application Support/com.stescobedo92.SqlStudio` | `~/.config/sqlstudio` |
| `chat-history-v1.bin`, `chat-history.lock` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` | `~/Library/Application Support/com.stescobedo92.SqlStudio` | `~/.local/share/sqlstudio` |
| `query-history-v1.bin`, `query-history.lock` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` | `~/Library/Application Support/com.stescobedo92.SqlStudio` | `~/.local/share/sqlstudio` |

En Linux, `$XDG_CONFIG_HOME/sqlstudio` sustituye a `~/.config/sqlstudio` y `$XDG_DATA_HOME/sqlstudio` sustituye a `~/.local/share/sqlstudio` cuando esas variables están definidas. En macOS, los cinco archivos comparten una sola carpeta.

::: tip Abre la carpeta rápido
En Windows, pega `%LOCALAPPDATA%\stescobedo92\SqlStudio` o `%APPDATA%\stescobedo92\SqlStudio` en la barra de direcciones del Explorador de archivos. En macOS, usa **Ir → Ir a la carpeta…** en el Finder con `~/Library/Application Support/com.stescobedo92.SqlStudio`.
:::

## settings.json

Tus preferencias de la interfaz, escritas como JSON sin cifrar cada vez que cambias alguna:

```json
{
  "language": "en",
  "theme": "light",
  "preview_rows": 100,
  "limit_simple": true,
  "save_history": true
}
```

| Clave | Menú | Predeterminado |
| --- | --- | --- |
| `language` | **Ver → English** / **Español** (`en` o `es`) | `en` |
| `theme` | **Ver → Tema claro** / **Tema oscuro** (`light` o `dark`) | `light` |
| `preview_rows` | **Consulta → Vista previa de 20 / 100 / 1000 filas** | `100` |
| `limit_simple` | **Consulta → Limitar SELECT \* simple** | `true` |
| `save_history` | **Consulta → Guardar historial de consultas** | `true` |

Una clave que falta toma su valor predeterminado, y un archivo que no se puede leer da los valores predeterminados. **Para restablecer tus preferencias**, cierra SQL Studio y borra `settings.json`.

## connections.json

Cada conexión que se abrió con éxito se guarda aquí, para que la lista sobreviva a un reinicio. El archivo es un arreglo JSON de perfiles sin cifrar:

```json
[
  {
    "auth": "demo",
    "server": "SQLite",
    "database": "",
    "user": "",
    "trust": false,
    "remember_password": false
  },
  {
    "auth": "sql",
    "server": "db.example.com",
    "database": "Reports",
    "user": "report_reader",
    "trust": false,
    "remember_password": true,
    "environment": "production"
  }
]
```

| Campo | Significado |
| --- | --- |
| `auth` | `windows`, `sql`, `entra`, `azure`, o `demo` para el ejemplo |
| `server`, `database`, `user` | Tal como se escribieron en el diálogo de conexión. `user` es el inicio de sesión SQL o la cuenta de Entra opcional. |
| `trust` | **Confiar en certificado del servidor**. Nunca se permite con Entra ni con Azure SQL. |
| `remember_password` | **Guardar contraseña**, solo con autenticación SQL |
| `environment` | `development`, `test` o `production`. Solo se escribe cuando hay una etiqueta. |

El archivo nunca contiene una contraseña, un token de Entra ni una cadena de conexión. Los archivos de versiones anteriores, sin `environment`, se cargan sin cambios.

SQL Studio revisa el archivo al iniciar. Un campo desconocido, un servidor vacío, un inicio de sesión duplicado, `trust` en un perfil de Entra o un entorno desconocido hacen que rechace el archivo entero, muestre **No se pudieron cargar las conexiones. Revisa connections.json.** y arranque con un espacio de trabajo vacío. Después se niega a sobrescribir el archivo dañado, así que no pierdes nada mientras lo corriges.

| Estado del archivo | Qué ves |
| --- | --- |
| No existe | Solo **Ejemplo local (SQLite)**. Así se ve el primer inicio. |
| `[]` | Ninguna conexión: también eliminaste el ejemplo. **Conexión → Abrir ejemplo local** lo recupera. |
| Dañado | El error de arriba y un espacio de trabajo vacío. |

**Para restablecer tus conexiones**, elimínalas en la aplicación con **Eliminar conexión…**, que además borra cada contraseña guardada. Si borras `connections.json` con SQL Studio cerrado, la lista vuelve a tener solo el ejemplo, pero las contraseñas guardadas siguen en el almacén de credenciales: quítalas como se explica abajo.

## snippets.json

Los fragmentos que guardas con **Editar → Guardar selección como fragmento…**. Consulta [Fragmentos](/es/editor/snippets). Los fragmentos integrados forman parte de la aplicación y no están en este archivo. El archivo es un array JSON sin cifrar:

```json
[
  {
    "title": "Marcar pedidos como enviados",
    "prefix": "ship",
    "body": "UPDATE ${1:dbo.Orders}\nSET Status = 'Shipped'\nWHERE ${2:Id = 0};"
  }
]
```

| Campo | Significado |
| --- | --- |
| `title` | El título en el selector. Una línea de hasta 80 caracteres. |
| `prefix` | Lo que escribes antes de **Ctrl+Espacio**: de 1 a 32 letras, dígitos o guiones bajos, único sin distinguir mayúsculas |
| `body` | El SQL, hasta 64 KiB, con sus marcadores |

- **Límites:** 200 fragmentos. Cada fragmento se comprueba igual que uno que guardas desde la aplicación.
- **Sin cifrar:** no guardes contraseñas ni otros secretos en tus fragmentos.
- **Cuándo se lee:** la primera vez que abres el selector de fragmentos (**Ctrl+J**), la paleta de comandos o la lista de sugerencias.

SQL Studio rechaza el archivo entero cuando no puede leerlo, cuando tiene más de 200 fragmentos, un campo desconocido, un fragmento no válido o dos fragmentos con el mismo prefijo. Entonces muestra **No se pudo cargar snippets.json. Corrígelo o elimínalo para guardar fragmentos.**, conserva solo los fragmentos integrados y nunca sobrescribe el archivo.

**Para eliminar un fragmento**, haz clic en **Eliminar** sobre él en **Editar → Insertar fragmento…**. **Para eliminarlos todos**, cierra SQL Studio y borra `snippets.json`.

## Entradas del almacén de credenciales

SQL Studio usa el almacén de credenciales del sistema operativo para los secretos: el **Administrador de credenciales de Windows**, el **llavero de macOS** o un proveedor **Secret Service** en Linux, como GNOME Keyring o KWallet. Todas las entradas usan el nombre de servicio `com.stescobedo92.sqlstudio`.

| Cuenta | Contenido | Se crea cuando |
| --- | --- | --- |
| Un nombre hexadecimal de 64 caracteres | La contraseña SQL de un perfil | Te conectas con autenticación SQL y **Guardar contraseña** marcado |
| `chat-history-v1` | La clave aleatoria de 256 bits del historial de chats | Se guarda la primera conversación |
| `query-history-v1` | La clave aleatoria de 256 bits del historial de consultas | Se registra la primera ejecución del editor |

El nombre de cuenta de una contraseña es un hash SHA-256 del servidor, la base de datos, el usuario y el ajuste **Confiar en certificado del servidor** del perfil. Por eso, editar `connections.json` para que un perfil apunte a otro servidor nunca le entrega la contraseña guardada a ese servidor: la búsqueda no encuentra nada y SQL Studio te pide la contraseña. La etiqueta de entorno no forma parte del hash.

| Sistema | Dónde ver las entradas |
| --- | --- |
| Windows | **Panel de control → Administrador de credenciales → Credenciales de Windows**. Cada una es una credencial genérica llamada `<cuenta>.com.stescobedo92.sqlstudio`, por ejemplo `chat-history-v1.com.stescobedo92.sqlstudio`. |
| macOS | **Acceso a Llaveros** (Keychain Access), llavero de inicio de sesión: contraseñas cuyo nombre es `com.stescobedo92.sqlstudio`. |
| Linux | Tu gestor de Secret Service, como **Contraseñas y claves** (Seahorse) para GNOME Keyring: elementos del servicio `com.stescobedo92.sqlstudio`. |

Si el almacén está bloqueado o no está disponible, SQL Studio sigue funcionando: escribes la contraseña SQL al reconectar, y los paneles de historial avisan de que los cambios solo están en memoria.

## Historial de chats: chat-history-v1.bin

Las preguntas y respuestas de IA completadas, guardadas por conexión y base de datos. Consulta [Configurar el asistente](/es/ai/) y [Controlar el acceso a tus datos](/es/ai/privacy).

- **Contenido:** de cada conversación, la pregunta inicial, los intercambios, el proveedor, el modelo, el modo y la hora. Las conversaciones se agrupan por un hash del método de inicio de sesión, el servidor, el usuario y la base de datos.
- **Excluido:** los adjuntos de SQL, de planes y de errores, las cuadrículas de resultados, las autorizaciones, las credenciales de la cuenta y los ajustes de API.
- **Límites:** 50 conversaciones y 8 MiB de texto en total; 100 intercambios y 1 MiB por conversación. Las entradas más antiguas caducan primero.
- **Cifrado:** XChaCha20-Poly1305 con un nonce aleatorio nuevo en cada escritura, usando la clave `chat-history-v1`. Las escrituras van a un archivo temporal que sustituye el archivo de una vez. `chat-history.lock` ordena el acceso entre ventanas y procesos.

**Para borrar una conversación**, abre **Chat IA → Historial** y haz clic en **×** en su fila. **Para restablecer todo el historial de chats**, cierra SQL Studio y borra `chat-history-v1.bin`. También puedes quitar la entrada de credenciales `chat-history-v1`, pero nunca quites solo la clave: sin ella, el archivo existente no se puede leer, y SQL Studio nunca sustituye un archivo que no puede verificar.

## Historial de consultas: query-history-v1.bin

Los scripts que ejecutaste desde el editor con **F5**, **Ctrl+Enter** o **Ejecutar**. Consulta [Historial de consultas](/es/run/history).

- **Contenido:** el SQL exactamente como se ejecutó, la hora local de inicio, los nombres del servidor y la base de datos, la duración, los recuentos de filas y la primera línea de cualquier error. Nunca un inicio de sesión, una contraseña, un token ni una cadena de conexión, salvo que los hayas escrito en el propio SQL.
- **No se registra:** las vistas previas del explorador, los informes, las consultas de metadatos, los planes estimados ni las consultas del chat o del agente.
- **Límites:** 500 entradas y 4 MiB de texto. Un script de más de 256 KiB conserva su principio y la marca `-- [SQL Studio history: script truncated]` (esta marca siempre está en inglés), así que se puede copiar pero no volver a abrir.
- **Cifrado:** el mismo esquema que el historial de chats, con su propia clave, `query-history-v1`, y su propio archivo de bloqueo, `query-history.lock`.

**Para dejar de registrar**, desmarca **Consulta → Guardar historial de consultas**; las entradas guardadas se quedan hasta que las borres. **Para borrar una entrada**, selecciónala en **Consulta → Historial…** y haz clic en **Eliminar**. **Para borrarlo todo**, haz clic en **Borrar todo…** y confirma, o cierra SQL Studio y borra `query-history-v1.bin`.

## Lo que no se guarda en disco

| Datos | Dónde viven |
| --- | --- |
| Claves API escritas en **Ajustes** | Solo en memoria, hasta que cierras la aplicación. Usa `OPENAI_API_KEY` o `ANTHROPIC_API_KEY` para no escribirlas cada vez. |
| IDs de modelo personalizados escritos en **Ajustes** | Solo en memoria |
| Sesiones de suscripción de ChatGPT y Claude | Las gestionan los clientes oficiales (Codex CLI y Claude Code). |
| Inicio de sesión de Microsoft Entra | Lo gestionan los componentes de inicio de sesión de Microsoft, que pueden conservar su propio estado de sesión. SQL Studio no guarda tokens. |
| Respuestas a **¿Confiar en este repositorio?** | Solo en memoria, hasta que cierras la aplicación |
| Elementos elegidos hace poco en la [paleta de comandos](/es/editor/palette) | Solo en memoria, hasta que cierras la aplicación |
| Pestañas abiertas y su texto | Solo en memoria. Guarda los scripts con **Ctrl+S**. Al iniciar, SQL Studio restaura las conexiones guardadas, nunca sus pestañas ni sus scripts. |
| Resultados, planes y mensajes | Solo en memoria, hasta la siguiente ejecución o hasta que cierras la pestaña |

## Archivos que eliges tú

Los scripts guardados con **Guardar como…**, las exportaciones CSV, los archivos `.sqlplan` y los scripts generados con **Generar script de tabla → Archivo…** van adonde los guardes. SQL Studio no les hace seguimiento.

## Restablecer todo

1. En SQL Studio, elimina tus conexiones guardadas con **Eliminar conexión…** para borrar sus contraseñas guardadas. Borra el historial de consultas y las conversaciones del chat si quieres que desaparezcan de inmediato.
2. Cierra SQL Studio.
3. Borra las carpetas que aparecen en [Carpetas por sistema operativo](#carpetas-por-sistema-operativo).
4. Quita las entradas de credenciales que queden para `com.stescobedo92.sqlstudio`.
5. En Linux, si agregaste SQL Studio al menú de aplicaciones como describe el README, quita `com.stescobedo92.sqlstudio.desktop` de `~/.local/share/applications`, su icono de `~/.local/share/icons/hicolor/512x512/apps` y el enlace `~/.local/bin/sql-studio`.

El siguiente inicio es como el primero: inglés, tema claro y solo la conexión **Ejemplo local (SQLite)**.
