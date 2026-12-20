---
title: Preguntas frecuentes y solución de problemas
description: Respuestas a preguntas y problemas habituales con SQL Studio, desde la instalación, el primer inicio en macOS y las fuentes en Linux hasta los errores de inicio de sesión y de certificados, los proveedores de IA, Ollama, la confianza en repositorios Git, la protección de Producción, los planes en SQLite y cómo restablecer los ajustes.
---

# Preguntas frecuentes y solución de problemas

Busca tu pregunta en la lista. Cada respuesta dice qué ves, por qué pasa y qué hacer. Si tu problema no está aquí, [abre una incidencia](https://github.com/stescobedo92/SqlStudio/issues) y quita la información que te identifique, como nombres de servidores y cuentas, de cualquier mensaje que pegues.

## Instalación e inicio

### SQL Studio no arranca en Windows o Linux y menciona .NET

Los paquetes de Windows y Linux necesitan el [runtime de .NET 10](https://dotnet.microsoft.com/download/dotnet/10.0) o una versión mayor más reciente. Instálalo y vuelve a abrir SQL Studio. Si falta el runtime, la conexión falla con **No se pudo iniciar .NET 10 o superior**, y una sesión en curso puede terminar con **El controlador terminó. Comprueba la instalación de .NET.**

Los paquetes de macOS incluyen .NET y el controlador de base de datos, así que no necesitan nada más.

### «Falta el controlador en …»

La carpeta `driver` tiene que quedarse junto al ejecutable (`sql-studio.exe` o `sql-studio`). Extrae el archivo **completo** y mantén sus carpetas juntas. En macOS, **Falta el controlador integrado. Vuelve a instalar SQL Studio.** significa que el paquete de la aplicación está incompleto: vuelve a copiarlo desde la imagen de disco.

### ¿Cómo compruebo que mi descarga es auténtica?

Compara el resumen SHA-256 del archivo con la línea correspondiente de `SHA256SUMS` en la misma versión. Las versiones posteriores a v0.6.1 también llevan una atestación de procedencia de la compilación que puedes comprobar con la [CLI de GitHub](https://cli.github.com/):

```sh
gh attestation verify sql-studio-v1.0.0-windows-x64.zip --repo stescobedo92/SqlStudio
```

Consulta [Versiones](/es/develop/releases#verificar-una-descarga). Los paquetes de Windows no llevan firma de editor.

### macOS dice que Apple no pudo verificar SQL Studio

SQL Studio para macOS tiene una firma ad hoc, sin firma de Apple Developer ID ni notarización, así que Gatekeeper puede decir que Apple no pudo verificar la aplicación.

1. Comprueba primero el resumen de la imagen de disco. Si la guardaste en Descargas:

   ```sh
   shasum -a 256 ~/Downloads/sql-studio-v*-macos-*.dmg
   ```

   Compáralo con `SHA256SUMS` en la página de la versión.
2. Arrastra **SQL Studio** a **Aplicaciones**, expulsa la imagen de disco e intenta abrir la copia instalada.
3. Después del aviso, ciérralo y ve directamente a **Ajustes del Sistema → Privacidad y seguridad → Seguridad**. Elige **Abrir** (Open) junto a SQL Studio y luego **Abrir igualmente** (Open Anyway). Algunas versiones de macOS muestran **Abrir igualmente** directamente. [Apple documenta esta excepción](https://support.apple.com/guide/mac-help/mh40616/mac) y su margen de alrededor de una hora después de un intento de apertura.

Si el botón no aparece en un Mac gestionado, pregunta a tu administrador si se permiten excepciones. **Detente** si el resumen no coincide, si macOS dice que la aplicación está dañada o que dañará tu equipo. [Apple describe los distintos avisos](https://support.apple.com/en-us/102445).

### ¿Qué descarga de Mac necesito?

Abre **menú Apple → Acerca de este Mac**. Un chip de Apple (M1 o posterior) necesita `macos-arm64.dmg`; un procesador Intel necesita `macos-x64.dmg`. Ambos requieren macOS 14 o posterior.

### En Linux, SQL Studio no arranca por las fuentes

SQL Studio usa `fc-list` de fontconfig para encontrar las fuentes y necesita una fuente monoespaciada de esta lista: Consolas, Menlo, DejaVu Sans Mono, Liberation Mono, Noto Sans Mono o Courier New. Para la interfaz prefiere Segoe UI, Helvetica Neue, Noto Sans, Liberation Sans, Ubuntu, DejaVu Sans o Arial, y si no hay ninguna usa la monoespaciada.

Si no encuentra ninguna, SQL Studio se cierra y, si lo abriste desde una terminal, escribe *Instala una de estas tipografías en el sistema:* con la lista, o *SQL Studio necesita fontconfig (fc-list).* Usa el idioma de tus ajustes guardados, o inglés y español si todavía no cambiaste ningún ajuste.

En Ubuntu 24.04, la distribución para la que se compila la versión de Linux:

```sh
sudo apt install fontconfig fonts-dejavu-core
```

Ejecuta `./sql-studio` desde una sesión de escritorio gráfica.

### ¿Cómo agrego SQL Studio al menú de aplicaciones de Linux?

Deja la carpeta extraída en un lugar permanente y ejecuta dentro de ella los comandos del [README](https://github.com/stescobedo92/SqlStudio#linux-application-menu). Enlazan `sql-studio` en `~/.local/bin` e instalan el archivo `.desktop` y el icono. Si después mueves la carpeta, actualiza el enlace.

## Conexión

### El inicio de sesión falla. ¿Dónde está el error real?

El diálogo de conexión muestra la primera línea del error en rojo. Haz clic en **Detalles** para leer el mensaje completo del controlador, desplázate con las flechas y usa **Copiar error** para copiarlo. Quita la información que te identifique antes de compartirlo.

| El mensaje contiene | Causa probable | Qué hacer |
| --- | --- | --- |
| `Login failed for user` | Usuario o contraseña incorrectos, o la instancia no admite autenticación SQL | Revisa las credenciales. Para iniciar sesión con **SQL Server**, la instancia tiene que admitir autenticación de SQL Server. |
| `Error relacionado con la red o específico de la instancia` (en inglés, `network-related or instance-specific error`) | Nombre de servidor incorrecto, el servidor no es accesible o un firewall lo bloquea | Revisa el nombre, `servidor\instancia` y la ruta de red. Para Azure SQL, tu equipo tiene que poder llegar al punto de conexión SQL. |
| `certificado` o `certificate` | Este equipo no confía en el certificado TLS del servidor | Consulta la siguiente pregunta. |
| Errores de Kerberos o SSPI en Linux o macOS | Fuera de Windows, el inicio de sesión **Windows** necesita la [configuración de Kerberos](https://learn.microsoft.com/en-us/sql/connect/ado-net/sql/authentication-sql-server) y un ticket válido | Obtén un ticket o usa otro método de inicio de sesión. |
| `Cannot open database` | El inicio de sesión no tiene acceso a la base de datos que escribiste | Deja **Base de datos** vacío para usar la predeterminada del inicio de sesión, o pide acceso. |

Con la interfaz en español, los mensajes del cliente de base de datos pueden aparecer en español. Los mensajes que genera el propio SQL Server dependen del idioma del inicio de sesión y suelen aparecer en inglés.

### ¿Qué hace «Confiar en certificado del servidor» y cuándo debo usarlo?

SQL Studio pide conexiones cifradas y valida el certificado del servidor de forma predeterminada. Si el certificado está autofirmado o lo emitió una autoridad en la que este equipo no confía, la conexión falla con un error de certificado. **Confiar en certificado del servidor** se salta esa validación.

Úsalo solo con una instancia de pruebas conocida, como un contenedor local. Para un servidor real, instala un certificado en el que tus equipos confíen y cuyo nombre coincida con el nombre de servidor al que te conectas. Las conexiones de Microsoft Entra ID y Azure SQL siempre validan el certificado: la opción no aparece para ellas.

### No aparece el inicio de sesión de Microsoft Entra

En Windows, SQL Studio usa el Administrador de cuentas web (Web Account Manager), con la ventana de SQL Studio como propietaria del diálogo de inicio de sesión. Si ves **No se encontró la ventana de SQL Studio para el inicio de sesión. Vuelve a intentarlo desde la aplicación.**, asegúrate de que la ventana de SQL Studio esté abierta y vuelve a conectar. En macOS y Linux, sigue las indicaciones del navegador. La conexión espera hasta 120 segundos al inicio de sesión y a la MFA. Los componentes de inicio de sesión de Microsoft pueden conservar su propia sesión, así que quizá no te lo pidan cada vez.

### «Escribe tu contraseña para reconectar. La credencial guardada no está disponible.»

El perfil usa autenticación SQL y SQL Studio no pudo leer su contraseña guardada: se desmarcó **Guardar contraseña**, el almacén de credenciales está bloqueado o el perfil se creó antes de que existieran las contraseñas guardadas. Haz doble clic en el servidor, escribe la contraseña y conéctate una vez con **Guardar contraseña** marcado.

### ¿Por qué no se ejecutó mi primera consulta al conectar?

En un servidor real, la primera pestaña se abre con `SELECT @@SERVERNAME AS ServerName, DB_NAME() AS DatabaseName;` lista para revisar. SQL Studio nunca ejecuta SQL en un servidor hasta que pulsas **F5**, **Ctrl+Enter** o **Ejecutar**. Solo el ejemplo SQLite ejecuta su consulta inicial por su cuenta. Al iniciar, SQL Studio vuelve a abrir en segundo plano las conexiones guardadas, pero nunca repite scripts.

### USE falla en Azure SQL Database

Azure SQL Database [no cambia de base de datos con USE](https://learn.microsoft.com/en-us/sql/t-sql/language-elements/use-transact-sql). Elige **Abrir otra base de datos…** al final de la lista de bases de datos de la barra de herramientas, o abre otra conexión con la base de destino.

### «Desbloquea el almacén de credenciales e intenta eliminar de nuevo.»

Eliminar una conexión también borra su contraseña guardada. Si el almacén de credenciales está bloqueado, SQL Studio conserva el perfil en lugar de dejar una contraseña huérfana. Desbloquea tu llavero o tu keyring y vuelve a eliminarla.

## Ejecutar consultas

### ¿Por qué me preguntó la protección de Producción?

La conexión tiene la etiqueta **Producción** y SQL Studio no pudo demostrar que todas las instrucciones del script solo leen. Pregunta por todo lo que no sea un `SELECT` sin `INTO`, `DECLARE`, una asignación de variable, `PRINT`, `SET STATISTICS`, `SET TRANSACTION ISOLATION LEVEL` y opciones ON/OFF inofensivas. Basta con un solo `EXEC`, `IF`, `BEGIN TRANSACTION` o un error de sintaxis en cualquier parte del script, aunque esté en un lote posterior.

Selecciona solo las instrucciones que quieres y ejecuta la selección, o haz clic en **Ejecutar en Producción** después de revisar el servidor y la base de datos. El tutorial [Trabajar con seguridad en Producción](/es/tutorials/production) recoge las reglas con ejemplos. La protección cuida tu propio trabajo; no es un sistema de permisos.

### ¿Por qué solo veo 1000 filas?

La cuadrícula guarda como máximo 1000 filas por conjunto de resultados, y la barra de estado muestra **(límite)**. Además, un `SELECT * FROM esquema.objeto` aislado se limita a 1001 filas en el servidor mientras **Consulta → Limitar SELECT \* simple** está activado. Agrega o pagina los datos en SQL para ver más. Consulta [Límites](/es/reference/limits).

### Mi consulta se detuvo a los 60 segundos

En SQL Server, cada lote tiene un tiempo de espera de 60 segundos. El ejemplo SQLite no tiene ninguno. Divide el trabajo en lotes más pequeños, agrega los índices adecuados o haz el mantenimiento largo con una herramienta dedicada.

### Una consulta se queda colgada. ¿Cómo la detengo?

Pulsa **Esc** (o el botón de detener) para pedir la cancelación. Si el servidor no responde, pulsa **Esc** otra vez mientras se muestra **Cancelando…**: SQL Studio cierra la sesión y el servidor revierte cualquier transacción abierta. Vuelve a conectar para seguir. Cancelar nunca deshace trabajo que ya se confirmó.

### Los comandos de SQLCMD como :r o :setvar no funcionan

Son comandos de la herramienta `sqlcmd`, no T-SQL, así que SQL Server los rechaza. SQL Studio admite `GO` y `GO n` como separadores de lotes.

### ¿Puedo conectarme a PostgreSQL, MySQL o a mi propio archivo SQLite?

No. SQL Studio se conecta a Microsoft SQL Server y Azure SQL Database. La única base SQLite es el ejemplo integrado en memoria.

## Planes de ejecución

### ¿Por qué no hay plan en el ejemplo SQLite?

Los planes de ejecución salen de `SHOWPLAN_XML` y `STATISTICS XML` de SQL Server. SQLite no tiene ninguno de los dos, así que la pestaña **Plan** de una pestaña del ejemplo dice: **Los planes de ejecución requieren SQL Server. El ejemplo SQLite no tiene SHOWPLAN ni STATISTICS XML, así que SQL Studio no puede mostrar sus planes.** Usa una conexión a SQL Server, por ejemplo [LocalDB](/es/tutorials/localdb).

### «Plan estimado rechazado»

Tu script cambia una opción que controla el modo de plan, como `SET SHOWPLAN_XML OFF` o `SET NOEXEC ON`. Esa instrucción podría desactivar el modo de plan y dejar que se ejecutaran los lotes siguientes, así que SQL Studio rechaza todo el script antes de enviar nada. Quita la instrucción: SQL Studio activa y desactiva `SHOWPLAN_XML` por sí mismo.

### Falla el plan estimado de un script que crea una tabla

En modo de plan no se ejecuta nada, así que una tabla creada antes en el script todavía no existe cuando se compila una instrucción posterior. Crea primero la tabla y luego pide el plan de las instrucciones que la usan.

## Asistente de IA

### El panel me sigue pidiendo iniciar sesión en ChatGPT o Claude

SQL Studio comprueba la sesión del cliente oficial antes de cada envío. El panel te dice qué encontró:

| El panel muestra | Qué hacer |
| --- | --- |
| **Se necesita el cliente oficial** | Instala la [Codex CLI](https://developers.openai.com/codex/cli/) para ChatGPT o [Claude Code](https://code.claude.com/docs/en/setup) para Claude y haz clic en **Revisar**. |
| **Usa tu suscripción** | Haz clic en **Iniciar sesión con ChatGPT** o **Iniciar sesión con Claude Code** y termina en tu navegador. |
| **Continúa en tu navegador** | Termina el inicio de sesión en el navegador y vuelve. |
| **Revisa el cliente oficial** | Ejecuta en una terminal el comando que aparece, `codex login` o `claude auth login --claudeai`, y haz clic en **Revisar**. |

Tu plan tiene que incluir acceso al cliente y al modelo que elijas. SQL Studio nunca cambia por su cuenta a una clave API.

### Un proveedor de API pide que configures una clave

Para **OpenAI · API** y **Claude · API**, escribe una clave en **Ajustes** o define `OPENAI_API_KEY` o `ANTHROPIC_API_KEY` antes de abrir SQL Studio. Las claves escritas en **Ajustes** se quedan en memoria hasta que cierras la aplicación. Si las solicitudes fallan con **Revisa el modelo, la clave y la cuota.**, comprueba que el modelo admita Chat Completions (OpenAI) o la Messages API (Anthropic) y que tu cuenta tenga cuota.

### Ollama no responde

Ollama tiene que escuchar en `127.0.0.1:11434` en este equipo. Instala un modelo, elige **Ollama · local** y escribe el nombre exacto del modelo con **Otro modelo…**, o elige uno predefinido que tengas instalado. En un equipo compartido, inicia primero Ollama con tu propia cuenta: SQL Studio no puede distinguir Ollama de otro programa que escuche en ese puerto.

### ¿El asistente ve mis datos?

No de forma predeterminada. El proveedor recibe tu pregunta, la conversación reciente, el dialecto SQL y lo que adjuntes; las tareas sobre la base de datos también comparten nombres del esquema, el SQL generado, códigos de validación y los nombres de las columnas de los resultados. Los valores de los resultados se quedan en tu equipo salvo que elijas compartir una vista previa limitada. Consulta [Controlar el acceso a tus datos](/es/ai/privacy) y [Ejecutar una tarea del Agente](/es/tutorials/agent-task).

## Git

### SQL Studio pregunta «¿Confiar en este repositorio?»

Los ajustes o hooks del propio repositorio pueden hacer que Git ejecute programas en tu equipo, y no lo creaste en SQL Studio. El diálogo enumera lo que encontró, como un hook o un ajuste `core.hookspath`. SQL Studio también pregunta por los clones parciales y por un `origin` que publica en una carpeta de este equipo. Elige **Confiar** solo con un origen que conozcas; **Cancelar** deja el repositorio intacto. La respuesta dura hasta que cierras la aplicación. Los repositorios que clonas o creas en SQL Studio nunca preguntan. Consulta [Versionar scripts con Git](/es/tutorials/git-scripts).

### Git dice «Install Git and make it available on PATH.»

Este mensaje solo existe en inglés. SQL Studio ejecuta el programa `git`. Instala Git, comprueba que `git --version` funcione en una terminal y vuelve a abrir SQL Studio.

### Push falla sin pedirme la contraseña

SQL Studio ejecuta Git sin terminal, así que Git no puede preguntarte nada ahí. Configura un asistente de credenciales (credential helper) e inicia sesión una vez desde una terminal. Usa URLs `https://` simples, sin usuarios ni tokens: SQL Studio rechaza las URLs con credenciales.

## Ajustes y datos

### ¿Cómo restablezco mis ajustes?

Cierra SQL Studio y borra `settings.json`. En Windows está en `%APPDATA%\stescobedo92\SqlStudio\config`, en macOS en `~/Library/Application Support/com.stescobedo92.SqlStudio` y en Linux en `~/.config/sqlstudio`. El siguiente inicio usa inglés, el tema claro, vistas previas de 100 filas, **Limitar SELECT \* simple** y **Guardar historial de consultas**.

Para restablecer las conexiones, los historiales o todo, sigue [Archivos y almacenamiento](/es/reference/files#restablecer-todo).

### «No se pudieron cargar las conexiones. Revisa connections.json.»

El archivo no es válido: hay un campo desconocido o un valor no permitido. SQL Studio arranca con un espacio de trabajo vacío y no sobrescribe el archivo. Corrige o quita `connections.json` con SQL Studio cerrado. Consulta [Archivos y almacenamiento](/es/reference/files#connections-json).

### Los paneles de historial dicen «Solo en memoria. Reabre para reintentar.»

SQL Studio no pudo llegar al almacén de credenciales o escribir el archivo cifrado. Las entradas nuevas se guardan en memoria hasta que cierras la aplicación. Desbloquea el almacén de credenciales y vuelve a abrir el historial para reintentar antes de salir.

### ¿Puedo usar SQL Studio en español?

Sí. Elige **View → Español** con la interfaz en inglés, o **Ver → English** para volver al inglés. La elección se recuerda. El texto SQL, los resultados y los nombres de los objetos de la base de datos nunca cambian con el idioma.
