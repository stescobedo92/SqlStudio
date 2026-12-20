---
title: Modelo de seguridad y privacidad
description: Una referencia de lo que SQL Studio guarda y dónde, cómo protege las conexiones y las credenciales, qué llega a los proveedores de IA, las confirmaciones antes de ejecutar SQL, la confianza en Git, la neutralización al exportar y cómo se compilan y verifican las versiones.
---

# Modelo de seguridad y privacidad

Esta página describe las protecciones que implementa SQL Studio, tal como las hace el código. Cada sección explica el mecanismo y sus límites. Algunas protecciones cuidan tu propio trabajo frente a errores y no son barreras de seguridad; la página lo indica donde corresponde.

::: tip El control más importante es tuyo
SQL Studio ejecuta el SQL con tu cuenta de base de datos. Los permisos de SQL Server deciden qué puede leer y cambiar esa cuenta, haga lo que haga SQL Studio. Usa una cuenta con los permisos mínimos para tu trabajo, sobre todo para las tareas de IA y para Producción.
:::

## De un vistazo

| Área | Protección |
| --- | --- |
| Conexiones guardadas | Perfiles sin secretos; contraseñas de SQL en el almacén de credenciales del sistema operativo, ligadas a su destino |
| Historiales | Historiales de chats y de consultas cifrados con XChaCha20-Poly1305, con las claves en el almacén de credenciales |
| Conexiones | Cifrado obligatorio; certificados validados salvo que confíes en uno para un inicio de sesión de SQL o de Windows; secretos enviados por una tubería privada y eliminados de los errores |
| IA | Resultados en tu equipo por defecto; cada ejecución revisada; lecturas del Agente validadas; límites por tarea |
| Ejecutar SQL | Protección de Producción, una pregunta antes de `UPDATE` o `DELETE` sin `WHERE`, seguimiento de transacciones abiertas, planes estimados que nunca ejecutan nada, comparación de planes que nunca ejecuta nada |
| Edición en la cuadrícula | Instrucciones parametrizadas, una sola transacción, exactamente una fila por instrucción, comprobaciones optimistas, confirmación en Producción |
| Comparación de esquemas | Consultas fijas al catálogo con los nombres como parámetros; el script de sincronización solo se abre en una pestaña y nunca se ejecuta; eliminaciones y pérdida de datos comentadas hasta que las incluyas |
| Terminar sesiones | Dos confirmaciones en Producción; nunca la propia sesión de SQL Studio ni una sesión del sistema; `KILL` construido solo a partir de un número entero comprobado |
| Git | Pregunta de confianza antes de los programas definidos por el repositorio; sin submódulos; sin descargas mientras solo se mira |
| Exportaciones | Celdas con aspecto de fórmula neutralizadas en **Copiar**, **CSV**, **Copiar datos del gráfico** y **Exportar todas las filas**; el texto de Excel nunca es una fórmula; archivos escritos en un archivo temporal oculto y movidos a su lugar solo si todo sale bien |
| Versiones | Sumas SHA-256, atestaciones de procedencia de compilación, toolchain fijado, sin cachés de compilación para las etiquetas, control de avisos de seguridad |

## Almacenamiento local

### Perfiles de conexión

SQL Studio recuerda cada conexión correcta en un archivo local `connections.json`. Contiene el servidor, la base de datos, el nombre de la cuenta, el método de inicio de sesión, la etiqueta de entorno y las opciones de conexión. Nunca contiene una contraseña ni un token de Microsoft Entra. Consulta [Archivos y almacenamiento](/es/reference/files) para ver dónde está.

### Contraseñas de SQL

Con **Guardar contraseña** (marcada por defecto para la autenticación de SQL Server), la contraseña va al almacén de credenciales del sistema operativo: el Administrador de credenciales de Windows, el Llavero de macOS o un proveedor de Secret Service en Linux. El nombre de la entrada es un hash SHA-256 del servidor, la base de datos, el nombre de usuario y el ajuste **Confiar en certificado del servidor**. Por eso, editar `connections.json` no puede redirigir una contraseña guardada a otro servidor, ni al mismo servidor con la validación del certificado desactivada.

Si desmarcas **Guardar contraseña**, o el almacén de credenciales no está disponible, SQL Studio te pide la contraseña al reconectar. **Eliminar conexión…** borra la contraseña guardada junto con el perfil. Los servicios de inicio de sesión de Microsoft pueden mantener su propio estado de sesión para Entra ID, fuera de SQL Studio.

### Ajustes

`settings.json` solo guarda preferencias de la interfaz: idioma, tema, filas de la vista previa, **Limitar SELECT \* simple**, **Guardar historial de consultas** y las reglas del análisis que desactivaste.

### Historiales cifrados

| | Historial de chats | Historial de consultas |
| --- | --- | --- |
| Archivo | `chat-history-v1.bin` | `query-history-v1.bin` |
| Contenido | Preguntas y respuestas completadas | Scripts que ejecutaste desde el editor, con hora, servidor, base de datos, duración y resultado |
| Nunca se guarda | Adjuntos de SQL y de planes, cuadrículas, **Actividad**, autorizaciones, credenciales, ajustes de API | Contraseñas, tokens, cadenas de conexión, valores de parámetros |
| Límites | 50 chats, 8 MiB | 500 entradas, 4 MiB |
| Detalles | [Privacidad](/es/ai/privacy#the-encrypted-chat-history) | [Historial de consultas](/es/run/history) |

Los dos usan el mismo esquema con claves distintas:

- **XChaCha20-Poly1305**, un cifrado autenticado, con una clave aleatoria que se genera la primera vez y se guarda en el almacén de credenciales del sistema operativo.
- Un nonce aleatorio nuevo en cada escritura, un archivo temporal y un reemplazo atómico, bajo un bloqueo que comparten todas las ventanas de SQL Studio.
- SQL Studio se niega a sobrescribir un archivo que no puede autenticar y nunca reemplaza la clave de un archivo que ya existe. Si falta la clave o el almacén está bloqueado, el historial funciona en memoria y lo indica en rojo hasta que el almacenamiento vuelve a estar disponible.

El historial de consultas nunca se envía a un proveedor de IA. Lo desactivas con **Consulta → Guardar historial de consultas**.

### Claves API

Una clave que escribes en el diálogo **Ajustes** del chat de IA se queda en memoria hasta que sales. Nunca se escribe en disco. La alternativa es la variable de entorno `OPENAI_API_KEY` o `ANTHROPIC_API_KEY`.

## Conexiones

### Cifrado y certificados

Toda conexión a SQL Server y Azure SQL exige cifrado (`Encrypt=Mandatory`), y el certificado de SQL Server se valida por defecto. **Confiar en certificado del servidor** omite la validación, y solo se respeta en los inicios de sesión de Windows y de SQL Server, para una instancia de pruebas conocida. Las conexiones con Microsoft Entra ID y a Azure SQL validan siempre el certificado, diga lo que diga la casilla. El agrupamiento de conexiones está desactivado y el controlador no conserva la contraseña en las propiedades de la conexión (`Persist Security Info=False`).

### Cómo viajan los secretos

La interfaz habla con un proceso controlador de .NET aparte, uno por sesión, mediante tuberías privadas: ningún puerto de red ni ningún argumento de línea de comandos lleva secretos. SQL Studio pasa la contraseña de SQL por esa tubería y vacía el campo de la contraseña al enviar el formulario.

### Errores

Los mensajes de error muestran el código y el mensaje del proveedor, sin traza de pila ni cadena de conexión. Si un error contiene por casualidad la contraseña o la clave API de la petición, SQL Studio la sustituye por `••••`. Los mensajes de los clientes de suscripción de IA nunca se muestran, porque podrían contener datos de la cuenta. Los errores de Git que contienen una URL o una `@` se sustituyen por un mensaje genérico.

### Inicio de sesión de Microsoft en Windows

El inicio de sesión interactivo de Entra en Windows usa el Administrador de cuentas web (Web Account Manager) con la ventana de SQL Studio como ventana principal, así que el aviso pertenece a la aplicación que estás usando.

## Proveedores de IA

Lo que recibe cada proveedor está descrito línea a línea en [Privacidad](/es/ai/privacy). En resumen:

- **Los resultados se quedan en tu equipo por defecto.** Sin una opción de compartir, el modelo ve el esquema, el SQL, los nombres de columnas, los diagnósticos y un recuento aproximado de filas (ninguna, una, varias o el límite), nunca valores de filas ni recuentos exactos.
- **Compartir es explícito y limitado**: hasta 5 filas × 6 columnas por resultado, con los valores acortados a 96 caracteres, y lo eliges por tarea o por ejecución.
- **Los planes** se envían como un resumen en texto de hasta 16 KiB, nunca como XML, con los recuentos reales de filas y los valores de los parámetros retenidos salvo que compartas.
- **Los clientes de suscripción se ejecutan con sus herramientas desactivadas**: en una carpeta temporal, sin herramientas de shell, archivos, web, plugins ni hooks, y sin las variables `OPENAI_*` o `ANTHROPIC_*`, para que no se facture ninguna clave API por accidente. SQL Studio nunca lee las credenciales de los clientes y nunca recurre a una clave API.
- Las peticiones a **Ollama** van a `127.0.0.1:11434`, al proceso que esté escuchando ahí. En un equipo compartido, inicia antes Ollama con tu propia cuenta.
- **Preguntar a la IA en el editor** (**Ctrl+K**) solo envía cuando pulsas **Intro** en su cuadro, que antes muestra la petición exacta: tu instrucción, el dialecto, el SQL seleccionado o el lote del cursor (hasta 32 KiB) y, solo si lo incluyes, los nombres y los tipos de columna de las tablas del catálogo que usa el SQL (hasta 16 KiB). Va por el proveedor de la pestaña, con la misma comprobación de sesión, a un proceso sin conexión a ninguna base de datos. La respuesta es texto no fiable: SQL Studio lee el primer bloque `sql` delimitado, hasta 128 000 caracteres de respuesta y 64 KiB de SQL, y lo muestra como una comparación. **Aceptar** solo reemplaza texto del editor, en un solo paso de deshacer, y solo cuando cada carácter se ve como se ejecutaría; si no, la propuesta solo se puede copiar. No se ejecuta nada y no se escribe nada en el archivo de chats. Consulta [Preguntar a la IA](/es/editor/ask-ai).

### Autorizaciones

| Autorización | Qué permite | Salvaguardas |
| --- | --- | --- |
| **¿Autorizar esta tarea?** → **Usar esquema** | Consultas del esquema y validación del SQL propuesto. | No se lee ninguna fila. |
| **¿Autorizar esta tarea?** → **Permitir lecturas** | Hasta 8 intentos de lectura verificados y 12 llamadas al modelo en 10 minutos, solo para esta tarea. | Nunca escribe. El modelo puede pedir pasos, pero no autorizarlos. |
| **¿Autorizar esta consulta?** → **Permitir una vez** | Una ejecución de un bloque SQL, en esta sesión y esta base de datos. | Desactivado hasta que el final del SQL haya estado en pantalla (**Desplázate hasta el final.**). **Intro** nunca lo elige. |
| **Permitir cambios solo en este bloque** | Ese bloque puede cambiar datos, una vez. | Solo en modo Agente, solo en la revisión del bloque, nunca desde la autorización de una tarea. |

La revisión muestra el SQL exactamente como lo leerá SQL Server: el texto de derecha a izquierda se mantiene en su orden lógico y cada línea se ajusta según su ancho en pantalla. Un bloque con caracteres invisibles o ambiguos (caracteres de ancho cero, cambios de dirección, un retorno de carro suelto, espacios poco habituales, marcas apiladas y similares) pierde **Ejecutar** y el botón para insertar (**Insertar SQL en el editor**). Consulta [Caracteres que impiden ejecutar](/es/ai/ask#characters-that-block-running).

### El validador de lecturas del Agente

Antes de que una lectura del Agente llegue al servidor, SQL Studio la analiza con el analizador de T-SQL y solo acepta un único `SELECT` sin `INTO` sobre tablas y vistas inspeccionadas, con su esquema, de la base de datos actual, con expresiones de tabla comunes de solo lectura, combinaciones simples y tablas derivadas, sin sugerencias (hints), sin variables, sin orígenes externos ni de otras bases de datos, y con funciones de una lista permitida de funciones de agregado, de ventana, de texto, de fecha, matemáticas, de conversión, lógicas y JSON. Las funciones de metadatos, de seguridad y de sesión, y las llamadas a modelos o servicios externos, se rechazan por su nombre. Después, SQL Server enlaza la instrucción con `sp_describe_first_result_set` sin ejecutarla. En el ejemplo SQLite, el autorizador de SQLite solo permite lecturas de tablas de `main` y rechaza las funciones de archivos y de extensiones. Consulta [Tareas del Agente](/es/ai/agent#what-an-agent-read-may-reference-or-call).

Un fallo mientras se devuelven filas llega al modelo como un mensaje genérico salvo que compartas los resultados, porque ese error puede depender de un valor.

### Respuestas renderizadas

El chat muestra texto Markdown, bloques de código y tablas. Nunca carga imágenes, nunca abre enlaces y nunca renderiza HTML.

## Ejecutar SQL

### Protección de Producción

En una conexión etiquetada como **Producción**, SQL Studio analiza el script con el analizador de T-SQL antes de que **F5**, **Ctrl+Intro** o **Ejecutar** lo ejecuten, sin enviarlo al servidor. Un script se ejecuta directamente solo cuando se puede demostrar que cada instrucción es de solo lectura: un `SELECT` sin `INTO`, `OPENROWSET`, `OPENQUERY`, `OPENDATASOURCE`, `NEXT VALUE FOR` ni servidor vinculado, un `DECLARE`, un `PRINT`, una asignación de variable, `SET STATISTICS`, `SET TRANSACTION ISOLATION LEVEL` o una opción ON/OFF distinta de `IMPLICIT_TRANSACTIONS`, `ANSI_DEFAULTS`, `REMOTE_PROC_TRANSACTIONS` y `DISABLE_DEF_CNST_CHK`. Cualquier otra cosa, incluido un error de sintaxis, abre **¿Ejecutar en Producción?** con el servidor y la base de datos. Solo **Ejecutar en Producción** lo ejecuta; **Esc** e **Intro** nunca lo hacen. La ejecución confirmada ejecuta exactamente los lotes comprobados, no lo que haya en el editor en ese momento.

::: warning No es una barrera de permisos
La protección cuida tu propio trabajo frente a errores. No es una barrera de seguridad: eso lo son los permisos de SQL Server. El chat de IA tiene su propia revisión, y **Nueva base de datos** tiene su propio diálogo.
:::

Consulta [Protección de Producción](/es/run/production).

### UPDATE o DELETE sin WHERE

En toda conexión de SQL Server y Azure SQL, tenga la etiqueta que tenga, una ejecución del editor pasa primero por un proceso de análisis: un proceso controlador aparte que analiza con el analizador de T-SQL y no tiene conexión a ninguna base de datos. Si los lotes exactos que se van a ejecutar contienen un `UPDATE` o un `DELETE` sin `WHERE`, o si el proceso no puede leerlos, SQL Studio pregunta **¿Ejecutar sin WHERE?** o **¿Ejecutar sin comprobar?** antes de ejecutar nada. Solo **Ejecutar de todos modos** continúa, y la ejecución pasa entonces sin cambios a la protección de Producción, así que una ejecución en Producción con una instrucción así hace las dos preguntas y ejecuta exactamente los lotes que vieron las dos. Desactivar la regla en el panel **Problemas** nunca desactiva esta pregunta. Consulta [la comprobación de WHERE](/es/run/production#update-or-delete-without-where).

El mismo proceso analiza el texto del editor mientras escribes. Solo analiza: nada de lo que lee llega al servidor. Consulta [Análisis de T-SQL](/es/editor/analysis).

### Editar filas en la cuadrícula

Las ediciones de la cuadrícula se quedan en SQL Studio hasta que eliges **Aplicar**. Entonces:

- SQL Studio envía los cambios como valores, nunca como SQL. El controlador vuelve a leer las columnas y la clave de la tabla con SQL de metadatos fijo y parámetros, rechaza cualquier cambio que no coincida con ellos y construye cada instrucción él mismo.
- Cada valor es un parámetro con tipo. Los nombres van entre corchetes con `]` duplicado. Cada `UPDATE` y cada `DELETE` encuentran su fila por la clave y por los valores que tenía al cargarse, con un tratamiento seguro de `NULL`.
- Todos los cambios se ejecutan en una sola transacción. Una instrucción que no afecta exactamente a una fila, un error o **Esc** lo revierten todo.
- En una conexión de **Producción**, **Aplicar** siempre pregunta **¿Aplicar cambios en Producción?**. Con una transacción abierta en la sesión, **Aplicar** se rechaza: los cambios de la cuadrícula nunca se unen a tu transacción.
- Cada vez que aplicas, se registra en el historial de consultas cifrado como un script legible, con los valores de sus parámetros.

Qué resultados se pueden editar, y por qué, se explica en [Editar datos en la cuadrícula](/es/run/edit-data#which-results-you-can-edit).

### Parámetros de consulta {#query-parameters}

Cuando un script usa `@variables` que nunca declara, SQL Studio pide sus tipos y valores antes de ejecutar nada. En SQL Server, el worker de análisis las enumera sin conexión a ninguna base de datos. **Ejecutar** comprueba cada valor con su tipo y el controlador los vuelve a comprobar antes del primer lote, así que un valor que no encaja detiene toda la ejecución antes de que se ejecute nada.

Los valores viajan al controlador junto al SQL, nunca dentro de él. El controlador añade cada uno como parámetro con tipo al comando de cada lote que lo usa: un `SqlParameter`, que SqlClient envía mediante `sp_executesql`, o un `SqliteParameter` en el ejemplo. Un valor como `'; DROP TABLE x; --` es un dato, nunca SQL. Solo la ejecución que confirmó el diálogo recibe los valores: exactamente los mismos lotes en la misma pestaña, que la protección de Producción entrega sin cambios. Cualquier otra consulta los descarta.

La barrera de ejecución y la protección de Producción leen solo el texto SQL, así que los parámetros nunca cambian lo que pregunta antes ni lo que cuenta como solo lectura. Solo la ejecución que pasa las dos recibe los valores: la misma pestaña y los mismos lotes, byte a byte. Si cancelas cualquiera de las dos preguntas, se descartan los valores de esa ejecución. **Actualizar** en la cuadrícula los vuelve a pedir. Los valores se quedan en memoria en la pestaña hasta que cierras SQL Studio. Nunca se escriben en disco, nunca se guardan en el historial de consultas y nunca se envían a un proveedor de IA. Consulta [Parámetros de consulta](/es/run/parameters).

### Transacciones

Después de cada ejecución en SQL Server, SQL Studio lee `@@TRANCOUNT` en la misma sesión. Mientras hay una transacción abierta, la barra de estado muestra **Transacción abierta**, y **Confirmar transacción** y **Revertir transacción** ejecutan instrucciones fijas (`WHILE @@TRANCOUNT > 0 COMMIT;` e `IF @@TRANCOUNT > 0 ROLLBACK;`). **Desconectar** y **Eliminar conexión…** preguntan antes, y al salir se ofrece **Revertir y salir**. Consulta [Transacciones](/es/run/transactions).

### Planes y estadísticas

- Un **plan estimado** (**Ctrl+L**) nunca ejecuta tu SQL. SQL Studio analiza antes cada lote y rechaza un script que cambie `SHOWPLAN_ALL`, `SHOWPLAN_TEXT`, `SHOWPLAN_XML`, `STATISTICS XML`, `STATISTICS PROFILE`, `NOEXEC`, `PARSEONLY` o `FMTONLY`, esté donde esté. Activa y desactiva `SHOWPLAN_XML` con sus propios comandos, también después de un error o de **Esc**, y cierra la sesión si no puede desactivarlo. Consulta [Planes de ejecución](/es/performance/plans#why-an-estimated-plan-runs-nothing).
- Los **planes reales** y las **Estadísticas de E/S y tiempo** envuelven una ejecución normal en instrucciones `SET` fijas y cierran la sesión si no se pueden desactivar.
- El XML de los planes se lee con un analizador que rechaza las DTD y las entidades externas, dentro de unos límites de tamaño (8 MiB por plan, 32 MiB por ejecución).
- **Comparar con la referencia** trabaja con planes que ya están en memoria y no envía nada. La referencia se conserva solo en memoria, sin su XML, y nunca se guarda. Consulta [Comparar planes](/es/performance/compare-plans).

### Terminar sesiones {#ending-sessions}

El [monitor de actividad en vivo](/es/explore/activity-monitor) lee las sesiones con consultas fijas de DMV, de solo lectura y con parámetros, nunca mantiene una transacción y nunca muestra la propia sesión de SQL Studio. Sus actualizaciones solo se ejecutan mientras su pestaña está en pantalla y ceden el paso a tus propias consultas. **Terminar sesión…** es la única acción que cambia algo:

- Pregunta antes, con el identificador de la sesión, el inicio de sesión, el equipo, el programa, la base de datos, el estado y las transacciones abiertas. En una conexión de **Producción** vuelve a preguntar, con el distintivo de Producción, el servidor y la base de datos.
- Rechaza la propia sesión de SQL Studio y las sesiones del sistema (identificador 50 o menor, o que no son un proceso de usuario), en la aplicación y otra vez en el controlador.
- `KILL` no admite parámetros, así que es la única instrucción que SQL Studio construye a partir de un valor. El controlador la construye solo a partir de un número JSON que contenga un entero de 51 a 32 767, y rechaza textos, fracciones y exponentes. Antes de `KILL`, comprueba con parámetros que la sesión siga siendo una sesión de usuario con el inicio de sesión y la hora de inicio de sesión que confirmaste, para no terminar nunca un identificador de sesión que reutilizó una conexión nueva.

### Lo que nunca se ejecuta solo

- Una vista previa de tabla solo ejecuta el `SELECT` que generó SQL Studio, nunca tu selección.
- Hacer clic en un procedimiento almacenado abre una línea `EXEC` para que la revises.
- **Generar script de tabla** y **Generar script de vista** producen texto, con `WHERE 1 = 0` en las plantillas `UPDATE` y `DELETE` generadas.
- Un índice faltante sugerido se abre como texto en una pestaña nueva.
- Aceptar una sugerencia del autocompletado solo inserta texto.
- Abrir una entrada del historial de consultas o un chat del historial de chats nunca lo ejecuta.
- Escribir en la cuadrícula nunca escribe en el servidor: los cambios de la cuadrícula solo se ejecutan cuando eliges **Aplicar**, y **Actualizar** solo vuelve a ejecutar la consulta de la cuadrícula cuando haces clic en ese botón.
- Un gráfico solo lee las filas que la cuadrícula ya cargó y nunca consulta el servidor.
- **Comparar esquemas** lee los dos lados con consultas `SELECT` fijas sobre las vistas de catálogo. Los nombres de la base de datos y del esquema viajan como parámetros, nunca como texto SQL, y no se lee una conexión ocupada o con una transacción abierta.
- El **script de sincronización** de esquemas se abre como texto en una pestaña nueva de la conexión de destino y nunca se ejecuta solo. `DROP TABLE`, `DROP COLUMN`, los cambios que reducen un tipo y cualquier otra eliminación quedan comentados, con una advertencia en cada cambio que puede perder datos, salvo que marques **Incluir eliminaciones y cambios con pérdida de datos**. Cuando ejecutas el script, pasa por el análisis de T-SQL y la protección de Producción como cualquier otro script. Consulta [Comparar esquemas](/es/explore/schema-compare).
- **Abrir SQL en pestaña nueva** en el monitor de actividad en vivo inserta el SQL de una sesión como texto.

## Confianza en Git {#git-trust}

Un repositorio puede hacer que Git ejecute programas mediante sus propios ajustes y hooks. Antes de que Git use un repositorio que SQL Studio no creó, SQL Studio lee sus ajustes locales y lista su carpeta de hooks, lo que no ejecuta nada, y pregunta **¿Confiar en este repositorio?** cuando encuentra:

- un ajuste local fuera de una lista de ajustes descriptivos (como `core.hooksPath`, `core.fsmonitor`, `filter.*`, `alias.*` o `include.path`),
- un hook que no es un archivo `.sample`,
- un clon parcial, cuyos objetos faltantes Git descargaría de un servidor que eligió el repositorio, o
- un `origin` que publica en una carpeta de este equipo, cuyos hooks se ejecutarían al hacer push.

La confianza dura hasta que sales. Los repositorios clonados o creados en SQL Studio no necesitan la pregunta. Con independencia de la confianza:

- Git nunca entra en submódulos para SQL Studio.
- Leer un repositorio nunca descarga objetos faltantes ni inicia programas de supervisión de archivos.
- Clonar y **Conectar remoto** solo aceptan URL HTTPS sin credenciales. Git gestiona la autenticación con tu asistente de credenciales, y los avisos en terminal están desactivados.
- Pull solo hace avance rápido (fast-forward), y **Push** nombra cada destino por su host, sin credenciales.

Consulta [Trabajar con Git](/es/git).

## Exportaciones

**Copiar** (separado por tabulaciones) y **CSV** neutralizan el texto con aspecto de fórmula. Cuando una celda, ignorando los espacios y las comillas iniciales, empieza por `=`, `+`, `-` o `@` y no es un número, SQL Studio le antepone un apóstrofo, de modo que la hoja de cálculo muestra el texto y nunca lo evalúa. Los nombres de las columnas reciben el mismo tratamiento. El escritor de CSV pone comillas en cada campo y duplica las comillas internas, y **Copiar** sustituye por espacios las tabulaciones y los saltos de línea dentro de un valor. Los dos escriben los nulos como `NULL`. Copiar una sola celda conserva su valor exacto. **Copiar datos del gráfico** escribe los puntos del gráfico con el mismo generador de tablas y la misma protección.

| Valor de la celda | **Copiar** | Campo de **CSV** |
| --- | --- | --- |
| `=HYPERLINK("http://example.com")` | `'=HYPERLINK("http://example.com")` | `"'=HYPERLINK(""http://example.com"")"` |
| `"=1+1"` | `'"=1+1"` | `"'""=1+1"""` |
| `@SUM(A1:A2)` | `'@SUM(A1:A2)` | `"'@SUM(A1:A2)"` |
| `-42` | `-42` (un número, sin cambios) | `"-42"` |

### Exportar todas las filas {#export-all-rows}

**Consulta → Exportar todas las filas…** es una ejecución normal: pasa por la comprobación previa y la protección de Producción, se registra en el historial de consultas y después lee `@@TRANCOUNT`, y los cambios de la cuadrícula sin enviar la rechazan. La exportación está ligada exactamente a los lotes para los que la elegiste, que son los que dejan pasar ambas comprobaciones, y cancelar cualquiera de las dos preguntas la descarta, así que ninguna otra ejecución escribe en su archivo. El archivo solo contiene las columnas que devuelve la consulta, nunca las columnas de clave ocultas que se leen para editar la cuadrícula.

- **CSV** sigue las reglas de **Copiar** y **CSV** de arriba. Un vector de prueba compartido comprueba que el escritor del controlador y el de la aplicación producen exactamente los mismos bytes para las mismas celdas.
- Los **libros de Excel** guardan cada valor de texto como una cadena en línea y no contienen fórmulas, así que nada de una celda se evalúa nunca. Los números que Excel no puede conservar exactos quedan como texto.
- **JSON** escapa todas las cadenas.
- El archivo se escribe en un archivo temporal oculto en la carpeta que elegiste y se mueve a su lugar solo cuando toda la ejecución termina bien. El diálogo de guardar pregunta antes de reemplazar un archivo existente. Los archivos adicionales, como `Pedidos-2.csv`, nunca reemplazan uno. Un error o una cancelación borra los archivos temporales.

Consulta [Resultados, JSON y mensajes](/es/run/results) y [Exportar todas las filas](/es/run/export).

## Procedencia de las versiones {#release-provenance}

Los paquetes los compila y publica el flujo de trabajo de GitHub Actions del repositorio.

| Medida | Qué te aporta |
| --- | --- |
| `SHA256SUMS` en cada versión | Comprobar que tu descarga coincide con el archivo publicado. |
| Atestación de procedencia de la compilación (versiones posteriores a la v0.6.1) | Comprobar que el flujo de trabajo de este repositorio compiló el archivo, y desde qué commit. |
| Toolchain fijado | Las compilaciones locales, la CI y las versiones usan la versión de Rust fijada en `rust-toolchain.toml`. Dependabot propone las actualizaciones como cambios revisados. |
| Sin cachés de compilación para las etiquetas | Una versión etiquetada se compila solo a partir de su código fuente. Las compilaciones anteriores nunca aportan sus objetos, crates ni paquetes NuGet. |
| Control de avisos de seguridad | Publicar exige que `cargo deny check advisories` pase: una vulnerabilidad conocida en una dependencia de Rust bloquea la versión. |
| Dependencias fijadas | `Cargo.lock` y `packages.lock.json` fijan las dependencias, y el controlador solo restaura paquetes NuGet desde nuget.org. Las acciones del flujo de trabajo están fijadas a hashes de commit. |

Verifica una descarga:

```sh
# Linux: comprueba cada archivo que descargaste con SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS

# macOS
shasum -a 256 sql-studio-v0.7.1-macos-arm64.dmg

# Cualquier plataforma con GitHub CLI
gh attestation verify sql-studio-v0.7.1-windows-x64.zip --repo stescobedo92/SqlStudio
```

```powershell
# Windows PowerShell
Get-FileHash .\sql-studio-v0.7.1-windows-x64.zip -Algorithm SHA256
```

Compara el resumen con la línea correspondiente de `SHA256SUMS`.

::: info Firmas
Los paquetes de Windows no llevan firma de editor. Los paquetes de macOS tienen una firma ad hoc sin Apple Developer ID ni notarización, así que Gatekeeper puede avisarte en el primer inicio. Consulta [Instalación](/es/guide/install).
:::

## Límites de estas protecciones

- La protección de Producción y las revisiones de IA protegen frente a errores, no frente a alguien que tenga tu cuenta de base de datos.
- Un modelo puede deducir algo a partir de los recuentos aproximados de filas y de tu esquema, incluso sin valores compartidos. Consulta [Privacidad](/es/ai/privacy#what-the-model-can-still-infer).
- Las preguntas y respuestas del historial de chats, y el SQL del historial de consultas, pueden contener valores sensibles, aunque los dos archivos estén cifrados.
- Cualquiera que pueda usar tu cuenta del sistema operativo desbloqueada suele poder usar también su almacén de credenciales.
- SQL Studio no puede distinguir Ollama de otro programa en el puerto 11434.

## Notificar un problema

Notifica los problemas en [github.com/stescobedo92/SqlStudio/issues](https://github.com/stescobedo92/SqlStudio/issues). Quita las contraseñas, los nombres de servidores y cualquier otro dato identificativo de los registros y las capturas de pantalla antes de compartirlos.

## Siguientes pasos

- [Privacidad](/es/ai/privacy): qué recibe cada proveedor de IA.
- [Protección de Producción](/es/run/production) y [Transacciones](/es/run/transactions).
- [Archivos y almacenamiento](/es/reference/files): dónde está cada archivo.
