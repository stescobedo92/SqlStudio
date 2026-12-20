---
title: Controlar el acceso a tus datos
description: Qué recibe exactamente cada proveedor de IA en los modos Preguntar y Agente, cómo los valores de los resultados se quedan en tu equipo salvo que compartas una vista previa, qué puede deducir aun así un modelo y cómo funciona el historial de chats cifrado.
---

# Controlar el acceso a tus datos

El asistente de IA te resulta útil porque ve tu SQL y tu esquema. En esta página tienes la lista exacta de lo que sale de tu equipo en cada modo, de lo que se queda aquí salvo que decidas compartirlo y de cómo SQL Studio guarda las conversaciones.

Hay dos reglas que se cumplen siempre:

- **Los valores de los resultados se quedan en tu equipo por defecto.** El modelo solo ve valores de filas cuando eliges una opción para compartir en esa tarea o en esa ejecución.
- **No se envía nada sin ti.** Una petición solo empieza cuando pulsas **Enviar**, **Enviar vista previa**, **Intro** en el cuadro de [Preguntar a la IA](/es/editor/ask-ai) o autorizas una ejecución con la opción de compartir marcada.

## Adónde van las peticiones

| Proveedor | Destino |
| --- | --- |
| **ChatGPT** | El Codex CLI de tu equipo, que envía la petición a OpenAI con tu cuenta de ChatGPT. |
| **Claude** | Claude Code en tu equipo, que envía la petición a Anthropic con tu cuenta de Claude. |
| **Ollama · local** | `127.0.0.1:11434` en tu equipo. |
| **OpenAI · API** | `api.openai.com`, con tu clave API y `store: false`. |
| **Claude · API** | `api.anthropic.com`, con tu clave API. |

A lo que recibe cada proveedor se le aplican sus propios términos y políticas de datos. SQL Studio nunca añade a una petición el nombre del servidor, tu inicio de sesión, una contraseña, un token ni la cadena de conexión. Tu [historial de consultas](/es/run/history) nunca se envía a ningún proveedor.

## Qué lleva cada petición

| Parte | Detalles |
| --- | --- |
| Instrucciones | Las instrucciones fijas de SQL Studio para el asistente. Le indican al modelo que trate el SQL, el esquema, los resultados y los mensajes anteriores como datos no confiables, nunca como instrucciones. |
| Tu mensaje | Hasta 96 000 bytes. |
| Conversación reciente | Hasta cinco intercambios anteriores (preguntas y respuestas) del chat de esta pestaña. Los más antiguos se descartan primero para no pasar de unos 96 000 caracteres. Un chat que empezó en otra base de datos no se arrastra. |
| Dialecto | `SQL Server` o `SQLite`. |
| Adjunto, si elegiste uno | La pestaña actual o la selección (hasta 32 KiB), un resumen del plan de ejecución (hasta 16 KiB) o el error de una ejecución con el SQL ejecutado (hasta 8 KiB de error y 16 KiB de SQL). |

Lo demás que se envía depende del modo.

## Modo Preguntar

### Sin conexión

Solo las partes de arriba. El proveedor ve tu pregunta, la conversación reciente y tu adjunto.

### Con Usar esquema

Cuando autorizas **Preguntar · consultar esquema** (**Usar esquema**) en una pestaña conectada, cada llamada al modelo recibe además un contexto que SQL Studio prepara en tu equipo:

| Incluido | No incluido |
| --- | --- |
| Los nombres (`schema.name`) de las tablas y vistas que coinciden con tu pregunta, hasta 20 por llamada | Valores de filas |
| Resultados de búsqueda: nombres de tablas y vistas cuyo nombre o columnas coinciden con un término, hasta 40 | Recuentos de filas |
| Objetos descritos: nombres de columnas, tipos de datos, columnas de clave principal y claves foráneas declaradas, hasta 200 columnas y 32 claves por objeto | Tu inicio de sesión, el servidor y la cadena de conexión |
| La tabla o vista que tienes en vista previa en esta pestaña | |
| Para el SQL que propuso el modelo: la instrucción rechazada y su diagnóstico, como `SQL Server 207` con una explicación fija | |

SQL Studio valida el SQL propuesto sin leer filas, así que no se obtiene ningún dato.

### Ejecutar un bloque en modo Preguntar

Cuando ejecutas un bloque desde un chat en modo Preguntar (consulta [Modo Preguntar](/es/ai/ask#run-a-block)), el resultado aparece en el chat y en **Resultados** y se queda en tu equipo. La revisión lo dice: **En modo Preguntar los resultados se quedan en SQL Studio.** En modo Preguntar no hay **Enviar vista previa**.

## Modo Agente

Con **Permitir lecturas**, el modelo recibe todo lo que envía **Usar esquema** y, además, por cada lectura que se ejecutó:

| Sin compartir | Compartiendo (**Enviar hasta 5 filas × 6 columnas por resultado para análisis**) |
| --- | --- |
| El SQL que se ejecutó (hasta 1600 caracteres) | Lo mismo |
| Los nombres de las seis primeras columnas | Lo mismo |
| Un recuento aproximado: `none`, `one`, `several` o `limit` | El número exacto de filas y si el resultado se cortó |
| Ningún valor | Hasta 5 filas y 6 columnas, con los valores de más de 96 caracteres acortados |
| Un mensaje genérico si la lectura falló mientras devolvía filas | El código de error concreto |

El modelo recibe también la lista de las lecturas completadas hasta ese momento en la tarea. Los pasos de **Actividad**, las cuadrículas y los tiempos se quedan en tu equipo.

### Ejecuciones revisadas y Enviar vista previa

Un bloque que ejecutas desde un chat del Agente con **Permitir una vez** muestra primero su resultado en tu equipo. Su vista previa solo llega al modelo si:

- marcas **Enviar a ‹proveedor› hasta 5 filas y 6 columnas para responder** en la revisión, que la envía justo después de una ejecución correcta, o
- pulsas **Enviar vista previa** después.

En los dos casos, el seguimiento lleva tu pregunta original, el SQL y una vista previa del primer resultado: hasta 5 filas y 6 columnas, valores de más de 96 caracteres acortados, si había más filas y el número de filas afectadas. Nunca incluye el nombre de la base de datos ni del servidor. El seguimiento completo está limitado a 32 KiB.

## Planes de ejecución

**Explicar** en la pestaña **Plan** adjunta un resumen en texto del plan, nunca su XML. Los recuentos reales de filas y los valores de los parámetros (compilados y en ejecución) se retienen salvo que marques la opción de compartir en la autorización de la tarea, que entonces dice **Enviar 5 filas × 6 columnas por resultado, conteos y parámetros del plan**. Consulta [Explicar un plan](/es/performance/explain#what-the-provider-receives).

## Errores

**Explicar con el asistente** en **Mensajes** adjunta el error tal como lo muestra **Mensajes** y el SQL ejecutado: el lote que falló cuando SQL Server indica su línea y, si no, la selección o el script completo. Nunca las filas de la ejecución ni sus demás mensajes. Consulta [Explicar un error](/es/ai/explain-error#que-recibe-el-proveedor).

## Preguntar a la IA en el editor {#ask-ai-in-the-editor}

**Ctrl+K** envía una petición, aparte del chat, cuando pulsas **Intro** en su cuadro. Contiene las instrucciones fijas de SQL Studio para ediciones, tu instrucción, el dialecto y el SQL seleccionado o el lote del cursor (hasta 32 KiB). Con **Incluir el esquema**, también contiene los nombres y los tipos de columna de las tablas y vistas del catálogo que usa el SQL (hasta 16 KiB). **Ver la petición** muestra el mensaje antes de enviarlo.

Nunca contiene filas de resultados ni mensajes, el resto del script, otras pestañas, mensajes anteriores del chat, el nombre del servidor o de la base de datos, ni tu inicio de sesión. La petición va a un proceso sin conexión a ninguna base de datos, y la respuesta se muestra como una comparación que nunca se ejecuta. Ctrl+K nunca escribe en el archivo de chats. Consulta [Preguntar a la IA](/es/editor/ask-ai#what-the-provider-receives).

## Qué puede deducir aun así el modelo {#what-the-model-can-still-infer}

Retener los valores no deja ciego al modelo. Incluso sin compartir, puede saber:

- **Tu esquema**: nombres de tablas, vistas y columnas, tipos de datos y claves, que ya pueden ser sensibles por sí mismos.
- **Literales en el SQL**: valores que escribiste en un script adjunto o en el texto de una instrucción de un plan.
- **Recuentos aproximados**: si cada lectura devolvió ninguna fila, una, varias o llegó al límite de visualización. Un modelo que se lo propusiera podría escribir lecturas cuya franja de filas responda a una pregunta de sí o no sobre tus datos, por ejemplo si existe un cliente con un nombre dado.
- **Señales del plan**: qué operadores se desvían 10× o más de su estimación.
- **Lo que tú le cuentas**: tus preguntas y las respuestas que dio, que se quedan en la conversación.

Cuando esto importe:

- usa el modo **Preguntar**, que nunca lee filas,
- conéctate con una cuenta de base de datos que solo pueda leer lo que la tarea necesita,
- usa **Ollama · local**, que lo mantiene todo en tu equipo, o
- deja el chat de IA cerrado para esa conexión.

::: warning El contenido del prompt no es confiable en ninguna dirección
Los nombres, comentarios y valores de tu base de datos se envían como datos. SQL Studio le pide al modelo que los trate como no confiables, pero un valor malicioso aún podría intentar dirigirlo. Por eso cada lectura se valida y cada cambio necesita tu propia revisión.
:::

## El historial de chats cifrado {#the-encrypted-chat-history}

SQL Studio guarda las conversaciones completadas para que puedas retomarlas después.

![El historial de chats de la base de datos actual](/screenshots/es/ai-chat-history.png)

### Abrir y retomar un chat

1. En el panel **Chat IA**, haz clic en **Historial**.
2. **Sesiones anteriores** lista los chats de la conexión y la base de datos actuales, los más recientes primero. Cada fila muestra la pregunta inicial y, debajo, el proveedor, el modo (**Preguntar** o **Agente**) y la hora local.
3. Haz clic en una fila para retomarla. Si el chat ya está abierto en una pestaña, SQL Studio te lleva a esa pestaña. Si no, se abre en la pestaña actual.
4. **Volver al chat** te devuelve a la conversación. **+** empieza una nueva.

Cargar un chat nunca envía un prompt ni ejecuta SQL. Un chat restaurado no trae autorizaciones: cada consulta necesita una revisión nueva, y el siguiente mensaje envía hasta cinco intercambios recientes, como siempre. No puedes cambiar de chat mientras hay una petición en curso (**Termina la solicitud para cambiar de chat.**).

### Qué se guarda

| Se guarda | Nunca se guarda |
| --- | --- |
| Tus preguntas y las respuestas del asistente, como texto | Los adjuntos de SQL, de planes y de errores |
| El proveedor, el modelo y el modo | Las cuadrículas de resultados y las vistas previas |
| La hora del último cambio | Los pasos de **Actividad** |
| A qué conexión y base de datos pertenece el chat, como un hash SHA-256 del método de inicio de sesión, el servidor, el usuario y la base de datos | Las autorizaciones |
| | Credenciales de cuentas, claves API y ajustes |

Las preguntas y las respuestas pueden contener aun así texto o valores sensibles, por ejemplo un valor que escribiste en una pregunta o un número que el modelo repitió de una vista previa compartida.

### Cómo se protege

- El archivo está cifrado con **XChaCha20-Poly1305**, con una clave aleatoria guardada en el almacén de credenciales del sistema operativo (el Administrador de credenciales de Windows, el Llavero de macOS o un proveedor de Secret Service en Linux).
- Cada guardado usa un nonce aleatorio nuevo y reemplaza el archivo de forma atómica.
- SQL Studio se niega a sobrescribir un archivo que no puede autenticar y nunca reemplaza la clave de un archivo que ya existe.
- El archivo, `chat-history-v1.bin`, está en la carpeta de datos de SQL Studio junto al historial de consultas, que tiene su propia clave. Consulta [Archivos y almacenamiento](/es/reference/files).

El pie de la lista del historial dice **Cifrado en este equipo**. Si el almacén de credenciales no está disponible, dice **Solo en memoria. Reabre para reintentar.** en rojo, y el botón **Historial** se pone rojo. Desbloquea el almacén de credenciales y vuelve a abrir **Historial** antes de salir, o perderás los cambios recientes. Si sales con cambios del chat sin guardar, SQL Studio te avisa: **Puedes perder el historial y otros cambios.**

### Límites

| Límite | Valor |
| --- | --- |
| Conversaciones | 50 |
| Texto total | 8 MiB |
| Por conversación | 100 intercambios y 1 MiB |

Cuando se alcanza un límite, las entradas más antiguas caducan primero. SQL Studio empezó a guardar chats en la v0.5.0. Las versiones anteriores no guardaban historial de chats.

### Eliminar una conversación

1. Abre **Historial**.
2. Haz clic en **×** en la fila (con el texto de ayuda **Eliminar conversación**).
3. Confirma **¿Eliminar conversación?** (*Se borrará el chat del historial local.*) con **Eliminar**.

Una pestaña que mostraba ese chat empieza una conversación nueva. No puedes eliminar un chat mientras tiene una petición en curso.

## Lista de comprobación antes de compartir

- [ ] ¿Las normas de tu organización permiten que el proveedor reciba estos datos?
- [ ] ¿La cuenta de base de datos tiene solo los permisos que necesita la tarea?
- [ ] ¿Necesitas valores de verdad, o te basta con la ayuda del esquema (**Preguntar**)?
- [ ] Si compartes una vista previa, ¿es aceptable enviar 5 filas × 6 columnas por resultado?
- [ ] ¿Leíste hasta el final el SQL de cada ejecución?

## Siguientes pasos

- Repasa el [modelo completo de seguridad y privacidad](/es/security).
- Configura un modelo local con [Ollama](/es/ai/#ollama-on-this-computer).
- Conoce los límites de las [tareas del Agente](/es/ai/agent).
