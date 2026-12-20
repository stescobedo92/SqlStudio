---
title: Historial de cambios
description: Todas las versiones de SQL Studio, de la más reciente a la más antigua, con un resumen de sus cambios y un enlace a su versión en GitHub.
---

# Historial de cambios

Aquí tienes todas las versiones de SQL Studio, de la más reciente a la más antigua. Cada entrada resume las notas de la versión (publicadas en inglés) y enlaza a la versión en GitHub, donde puedes descargar los paquetes y `SHA256SUMS`. Antes de instalar, consulta [Instalación](/es/guide/install) y [cómo verificar tu descarga](/es/security#release-provenance).

::: info Versiones sin publicación propia
v0.4.0 y v0.6.1 nunca se publicaron por separado. Sus cambios llegaron con v0.5.0 y v0.6.2.
:::

## v1.0.0

*Publicada el 20 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v1.0.0)

**Doce funciones para el trabajo diario.** Todas respetan las reglas de seguridad existentes: las ejecuciones siguen pasando por las comprobaciones habituales y por la protección de Producción, y nada llega a un proveedor de IA hasta que lo envías.

- **Ctrl+Shift+P** abre la paleta de comandos: comandos de menú, pestañas, fragmentos, consultas recientes y objetos de la base de datos en un solo cuadro. Consulta [Paleta de comandos](/es/editor/palette).
- **Ctrl+J** inserta un fragmento con marcadores, y **Editar → Guardar selección como fragmento…** guarda los tuyos. Consulta [Fragmentos](/es/editor/snippets).
- Un script con `@variables` sin declarar pide sus valores y los envía como parámetros con tipo, nunca como texto SQL. Consulta [Parámetros de consulta](/es/run/parameters).
- El análisis de T-SQL subraya los problemas mientras escribes, con las reglas SQL001 a SQL008 y un panel **Problemas** (**Ctrl+Shift+M**). Un `UPDATE` o `DELETE` sin `WHERE` pregunta antes de ejecutarse. Consulta [Análisis de T-SQL](/es/editor/analysis).
- Edita, añade y elimina filas de un resultado de una sola tabla con clave en la cuadrícula, y aplícalas en una transacción con **Ctrl+Shift+Enter**. Consulta [Editar datos en la cuadrícula](/es/run/edit-data).
- **Ctrl+Shift+E** exporta todas las filas a CSV, Excel o JSON pasando por las comprobaciones habituales. Consulta [Exportar todas las filas](/es/run/export).
- La pestaña **Gráfico** dibuja gráficos de barras, líneas, áreas, sectores y dispersión que siguen el orden y el filtro de la cuadrícula. Consulta [Graficar resultados](/es/run/charts).
- Fija un plan como referencia y compara con él un plan posterior, operador por operador. Consulta [Comparar planes](/es/performance/compare-plans).
- **Ctrl+Shift+A** abre el Monitor de actividad en vivo con sesiones, cadenas de bloqueo y consultas principales. Consulta [Monitor de actividad en vivo](/es/explore/activity-monitor).
- **Conexión → Comparar esquemas…** compara dos bases de datos o esquemas y abre un script de sincronización que nunca se ejecuta solo. Consulta [Comparar esquemas](/es/explore/schema-compare).
- **Ctrl+K** pide a la IA que reescriba la selección y muestra la propuesta como un diff. Aceptarla nunca la ejecuta. Consulta [Preguntar a la IA](/es/editor/ask-ai).
- **Explicar con el asistente**, en **Mensajes**, adjunta al chat de IA el error y el SQL de una ejecución fallida, con los valores de tus datos ocultos salvo que compartas los resultados. Consulta [Explicar un error con el asistente](/es/ai/explain-error).

## v0.7.1

*Publicada el 20 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.7.1)

**Documentación y componentes actualizados.**

- Este sitio de documentación, en inglés y en español.
- SqlClient 8.0 con MSAL 4.92 para el inicio de sesión de Microsoft. Las conexiones TCP prueban en paralelo todas las direcciones de un nombre de servidor, y la espera de una conexión del grupo cuenta para el tiempo de conexión.
- Microsoft.Bcl.Cryptography 10.0.16, fijada por CVE-2026-128145, que SqlClient 8.0 traería de otro modo.
- Versiones actuales de RustCrypto para el cifrado de los historiales de chat y de consultas. Los datos guardados y las contraseñas recordadas siguen funcionando.
- SMO 181.48 y Rust 1.100.1. Una compilación de versión se detiene ante una vulnerabilidad conocida alta o crítica en un paquete .NET.

## v0.7.0

*Publicada el 20 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.7.0)

**Mira cómo ejecuta SQL Server una consulta.**

- **Ctrl+L** muestra el plan estimado de la selección o de todo el script. No se ejecuta nada: SQL Studio analiza primero cada lote y rechaza un script que desactivaría el modo de plan. Consulta [Planes de ejecución](/es/performance/plans).
- **Consulta → Incluir plan real** (**Ctrl+M**) captura los planes de las ejecuciones de una pestaña. Son ejecuciones normales, con la confirmación de Producción y el historial de consultas.
- La pestaña **Plan** muestra los operadores con las filas estimadas y reales, su parte del costo y el costo del subárbol, y marca conversiones implícitas, índices faltantes, volcados a tempdb, combinaciones sin predicado y estimaciones erróneas de 10× o más.
- **Explicar** abre el chat de IA con el plan adjunto. No se envía nada hasta que pulsas **Enviar**. Consulta [Explicar un plan](/es/performance/explain).

**Protege las conexiones de Producción.**

- Etiqueta una conexión como **Desarrollo**, **Pruebas** o **Producción**, con una insignia de color. Consulta [Etiquetas de entorno](/es/connect/environments).
- En Producción, un script se ejecuta de inmediato solo cuando el analizador de T-SQL demuestra que cada instrucción solo lee. Todo lo demás te pide primero **Ejecutar en Producción**. Consulta [Protección de Producción](/es/run/production).
- **Transacción abierta** en la barra de estado ofrece **Confirmar** o **Revertir**, y SQL Studio te pregunta antes de que una desconexión o la salida terminen una transacción. Consulta [Transacciones](/es/run/transactions).

**Escribe y recorre tus scripts más rápido.**

- **Ctrl+Espacio** sugiere tablas, vistas, procedimientos y columnas. Consulta [Autocompletado](/es/editor/autocomplete).
- **Ctrl+F** y **Ctrl+H** buscan y reemplazan, **Ctrl+G** va a una línea y un error de SQL Server ofrece **Ir a la línea**. Consulta [Buscar, reemplazar e ir a la línea](/es/editor/find-replace).
- **Ctrl+Mayús+F** formatea el SQL con el analizador de T-SQL sin ejecutarlo. Consulta [Formatear SQL](/es/editor/formatting).
- **Ctrl+/** comenta líneas, **Tab** y **Mayús+Tab** cambian la sangría, **Intro** conserva la sangría y **Ctrl+←/→** se mueven por palabras.

**Trabaja con resultados y consultas anteriores.**

- Ordena, filtra y resume las filas cargadas sin volver a consultar. Consulta [Resultados](/es/run/results).
- **Consulta → Historial…** (**Ctrl+Mayús+H**) lista los scripts que ejecutaste, cifrados en este equipo. Consulta [Historial de consultas](/es/run/history).

## v0.6.2 {#v0-6-2}

*Publicada el 20 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.6.2)

**Pregunta antes de que Git ejecute código del repositorio.** SQL Studio te pregunta antes de que Git use un repositorio cuyos ajustes o hooks podrían ejecutar programas, un clon parcial o un `origin` que hace push a una carpeta de este equipo. Nunca entra en submódulos ni descarga objetos que falten mientras lee un repositorio. **Pull** y **Push** nombran el remoto sin credenciales, y **Push** lista cada destino. Consulta [Trabajar con Git](/es/git#the-trust-prompt).

**Revisa exactamente lo que se ejecuta.** La revisión de SQL conserva el texto de derecha a izquierda en el orden en que lo lee SQL Server, y **Permitir una vez** solo se activa después de que el final del SQL haya estado en pantalla. Un bloque con caracteres invisibles o ambiguos no se puede ejecutar desde el chat. Las lecturas del agente solo pueden nombrar objetos consultados y CTE declaradas antes, y las funciones de metadatos, seguridad, sesión y servicios externos se rechazan por su nombre. Sin compartir una vista previa, el modelo ya no recibe conteos exactos de filas ni códigos de error de ejecución. **Copiar** y **CSV** neutralizan el texto que parece una fórmula, también cuando va entre comillas.

**Verifica una descarga.** Cada paquete lleva una atestación de procedencia de compilación que puedes comprobar con `gh attestation verify`. Los paquetes se compilan con una cadena de herramientas de Rust fijada y sin cachés de compilación, y un aviso de seguridad conocido en una dependencia de Rust detiene la publicación. Consulta [Seguridad](/es/security#release-provenance).

**Incluye v0.6.1.** El agente reconoce solicitudes completas de herramientas que llegan con texto introductorio, maneja varias lecturas independientes, CTE de solo lectura y lotes de instrucciones `SELECT` admitidas, descarta las respuestas que el proveedor corta y reintenta hasta dos veces el paso interrumpido. Cada tarea permite hasta ocho intentos de lectura y doce llamadas al modelo en diez minutos.

## v0.6.1

*No se publicó por separado. Sus cambios forman parte de [v0.6.2](#v0-6-2).*

**Consultas de IA más fiables.** Se reconocen las solicitudes completas de herramientas que traen texto introductorio. El agente puede hacer varias lecturas independientes, expresiones de tabla comunes de solo lectura y lotes de SQL Server formados solo por instrucciones `SELECT` admitidas. Una respuesta cortada se descarta antes de ejecutar nada, el paso interrumpido del modelo se puede reintentar hasta dos veces sin perder las cuadrículas completadas, y **Actividad** muestra los reintentos y cualquier tarea sin terminar. Cada tarea autorizada permite hasta ocho intentos de lectura y doce llamadas al modelo en diez minutos, con una llamada reservada para la respuesta final. **Preguntar** sigue consultando el esquema sin ejecutar consultas de resultados.

## v0.6.0

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.6.0)

**Trabaja con varias tablas en una sola tarea.** Elige un modelo junto al proveedor, selecciona **Agente** y pide abrir dos tablas y combinarlas. Después de **Permitir lecturas**, el agente busca tablas y vistas, busca por columna, consulta las claves declaradas y valida el SQL contra la base de datos. Un nombre de columna que no pasa la validación se puede corregir y reintentar. **Actividad** muestra los pasos reales, el SQL ejecutado y las filas devueltas, y cada lectura correcta tiene su propia cuadrícula.

**Elige el nivel de acceso.** **Preguntar** puede usar los metadatos del esquema para validar SQL sin traer resultados. En esta versión, **Agente** podía hacer hasta cuatro intentos de lectura verificados y ocho llamadas al modelo por tarea. **Corregir con agente** abre una nueva autorización para una lectura fallida. Compartir una vista previa de hasta cinco filas y seis columnas por resultado es opcional y está desactivado por defecto. Consulta [Tareas del agente](/es/ai/agent).

## v0.5.0 {#v0-5-0}

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.5.0)

**Retoma un chat.** **Chat IA → Historial** lista las conversaciones de la conexión y la base de datos actuales, con la pregunta, el proveedor, el modo y la hora. Las conversaciones completadas se cifran en tu equipo con una clave del almacén de credenciales del sistema operativo, hasta 50 chats dentro de 8 MiB. Los adjuntos, las cuadrículas y las autorizaciones quedan fuera del archivo. Las versiones anteriores no guardaban chats. Consulta [Privacidad](/es/ai/privacy#the-encrypted-chat-history).

**Sigue el progreso en tiempo real.** **Actividad** muestra las etapas de una solicitud, el tiempo transcurrido y el texto público de la respuesta a medida que llega. **Pensando** nombra una etapa que informa el cliente, mientras el razonamiento interno sigue siendo privado. **Detener** cancela una solicitud.

**Incluye v0.4.0.** Los modos **Preguntar** y **Agente**, Markdown renderizado, SQL resaltado y comprobaciones de sesión para Claude Code. Cada consulta necesita su propio **Permitir una vez**, también las de un chat restaurado. **Enviar vista previa** comparte hasta cinco filas y seis columnas para una pregunta de seguimiento.

## v0.4.0

*No se publicó por separado. Sus cambios forman parte de [v0.5.0](#v0-5-0).*

**Ejecuta SQL desde el chat de IA.** El modo **Agente** puede abrir una revisión de consulta, o puedes usar **Ejecutar** en un bloque SQL. Revisa el servidor, la base de datos y el SQL completo, y elige **Permitir una vez** o **Descartar**. Los resultados aparecen en el chat y en **Resultados**, y se quedan en tu equipo salvo que elijas la opción de compartir o **Enviar vista previa** (hasta cinco filas y seis columnas del primer conjunto de resultados). **Preguntar** admite explicaciones y consultas de solo lectura. Los cambios requieren un permiso explícito para un único bloque revisado.

**Respuestas renderizadas e inicio de sesión.** El chat muestra títulos, listas, énfasis y código resaltado, con botones para copiar bloques e insertar SQL en el editor. La opción de suscripción de Claude requiere una sesión activa de Claude Code, que se comprueba antes de enviar y otra vez antes de ejecutar SQL autorizado.

## v0.3.1

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.3.1)

**Inicia sesión en el chat de IA con tu propia cuenta.** Selecciona **ChatGPT** o **Claude** para usar las sesiones que ya tengas en los clientes oficiales Codex CLI y Claude Code, que gestionan el inicio de sesión en tu navegador. Deja el modelo en `auto` para usar el predeterminado del cliente. SQL Studio comprueba la sesión antes de cada mensaje y nunca cambia por su cuenta a la facturación por API. **Ollama · local**, **OpenAI · API** y **Claude · API** siguen disponibles. **Adjuntar pestaña** comparte el SQL seleccionado o la pestaña actual en una sola solicitud. Consulta [Configurar el asistente](/es/ai/).

## v0.3.0

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.3.0)

**Resultados más rápidos y más control sobre las vistas previas.** La cuadrícula muestra las primeras filas antes de que termine el lote. Elige 20, 100 o 1000 filas de vista previa en **Consulta**. Un `SELECT * FROM tabla` simple en SQL Server pide por defecto solo el límite de filas visible más una, y cambiar de objeto cancela una vista previa automática que ya no hace falta. En macOS, el título y los menús dejan espacio a los controles de la ventana.

**Explorador de objetos.** Expande tablas y vistas para ver sus columnas, filtra nombres de objetos, explora la programación y la seguridad, y abre instantáneas de solo lectura de Query Store, la actividad y los eventos extendidos. Los informes de diagramas muestran los diagramas guardados y las claves externas. Haz clic derecho en tablas y vistas para generar scripts que revisar. **Nueva base de datos** y **Nueva base de datos Azure** crean bases de datos. Consulta [Explorador de objetos](/es/explore/) e [Informes del explorador](/es/explore/reports).

**Git y chat de IA.** Elige, clona o inicializa un repositorio Git, recorre los archivos SQL y confirma el script guardado actual, con confirmaciones para pull y push. Elige OpenAI, Claude u Ollama local en el panel derecho, revisa el mensaje y, si quieres, adjunta la selección SQL o la pestaña. Las respuestas nunca se ejecutan solas.

## v0.2.0

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.2.0)

**Conexiones guardadas.** SQL Studio restaura los perfiles guardados y vuelve a conectar al iniciarse. Haz doble clic en un servidor desconectado para reconectar. La autenticación de SQL puede usar el almacén de credenciales del sistema. **Nueva consulta**, **Desconectar** y **Eliminar conexión** están disponibles en el Explorador de objetos. Conéctate una vez después de actualizar para guardar los perfiles de versiones anteriores. Consulta [Conexiones guardadas](/es/connect/saved-connections).

**Resultados en JSON.** **JSON**, junto a **Resultados**, muestra las filas cargadas como un arreglo con formato, y **Copiar JSON** las copia con los números, booleanos y nulos con su tipo.

## v0.1.3

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.1.3)

SQL Studio se distribuye como imagen de disco para macOS 14 o posterior, para Apple silicon e Intel, con el controlador de base de datos y .NET incluidos. La compilación usa una firma ad hoc sin Developer ID ni notarización, así que el primer inicio puede necesitar el botón de macOS para abrirla de todos modos (**Open Anyway** en inglés). Los archivos de Windows y Linux mantienen la carpeta `driver` junto al ejecutable y necesitan el runtime de .NET 10 o una versión principal posterior.

## v0.1.2

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.1.2)

Haz clic en una tabla o vista del **Explorador de objetos** para cargar hasta 100 filas sin pulsar **F5**. El editor muestra el `SELECT` generado y se abre el panel de resultados. Si vuelves a hacer clic en el mismo objeto, se actualiza su vista previa; si hay una consulta en curso, se espera y se carga la vista previa del último objeto elegido; y los procedimientos almacenados se abren para revisarlos. Las vistas previas funcionan en SQL Server, Azure SQL y el ejemplo SQLite.

## v0.1.1

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.1.1)

El mismo icono azul de base de datos aparece en los cuatro paquetes, la barra de título, el diálogo de conexión y **Ayuda → Acerca de SQL Studio**: seis tamaños de icono en Windows, un icono de alta resolución en macOS y una entrada de escritorio con un icono de 512 píxeles en Linux.

## v0.1.0

*Publicada el 18 de diciembre de 2026* · [Versión](https://github.com/stescobedo92/SqlStudio/releases/tag/v0.1.0)

La primera versión pública: un editor de consultas nativo de escritorio para Windows, Linux y macOS. Conéctate a SQL Server con autenticación de Windows, inicios de sesión de SQL o Microsoft Entra ID, y a Azure SQL con el nombre del servidor lógico y la base de datos. Explora objetos, edita varios scripts y ejecuta una selección con **F5**, con lotes `GO` y `GO n`. Revisa varios conjuntos de resultados, lee los mensajes del servidor y exporta a CSV las filas cargadas. Elige inglés o español y un tema claro u oscuro en **Ver**, y prueba el ejemplo SQLite en memoria sin servidor.
