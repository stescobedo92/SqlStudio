---
title: Ejecutar una tarea del Agente
description: Tutorial avanzado. Configura un proveedor de IA, haz una pregunta sobre el esquema que no consulta resultados, ejecuta una tarea del Agente que combina dos tablas por su clave foránea real, sigue su Actividad, ejecuta y corrige SQL desde el chat y decide qué datos puede ver el proveedor.
---

# Ejecutar una tarea del Agente

<Badge type="danger" text="Avanzado" /> · 30 minutos

El chat de IA de SQL Studio funciona en dos modos. **Preguntar** te ayuda a escribir SQL: el asistente puede consultar el esquema y validar consultas, pero nunca trae sus resultados. **Agente** además puede ejecutar consultas de solo lectura, después de que autorices la tarea. En este tutorial configuras un proveedor, usas los dos modos con el ejemplo SQLite y aprendes exactamente qué sale de tu equipo.

| | |
| --- | --- |
| **Necesitas** | SQL Studio y un proveedor de IA: una cuenta de ChatGPT o Claude con su cliente oficial instalado, un Ollama local, o una clave de API de OpenAI o Anthropic. |
| **Tendrás** | Una respuesta construida con consultas reales sobre el ejemplo, el SQL que la produjo y una regla clara para decidir cuándo compartir valores de resultados. |
| **Motor** | El **Ejemplo local (SQLite)**. Todo funciona igual en SQL Server. |

::: warning Cada llamada puede contar en tu plan
Una tarea del Agente puede hacer hasta 12 llamadas al modelo. Cada llamada, incluidos los reintentos, puede contar en tu suscripción o en tu cuota de la API. Se aplican los límites del proveedor y cualquier ajuste de uso adicional.
:::

## Paso 1: Elige y configura un proveedor

Haz clic en **Chat IA** en la barra de herramientas (o en **Ver → Chat de IA**). El panel se abre a la derecha. Abre el selector de proveedor en la parte de arriba del panel.

| Proveedor | Cómo se conecta | Configuración |
| --- | --- | --- |
| **ChatGPT** | Tu propia cuenta de ChatGPT, mediante el [Codex CLI](https://developers.openai.com/codex/cli/) oficial | Instala el Codex CLI. Haz clic en **Iniciar sesión con ChatGPT**, o ejecuta `codex login` en una terminal y elige ChatGPT. |
| **Claude** | Tu propia cuenta de Claude, mediante [Claude Code](https://code.claude.com/docs/en/setup) oficial | Instala Claude Code. Haz clic en **Iniciar sesión con Claude Code**, o inicia sesión desde una terminal con `claude auth login --claudeai`. |
| **Ollama · local** | Un modelo que se ejecuta en este equipo | Ejecuta Ollama en `127.0.0.1:11434` e indica el nombre de un modelo instalado. |
| **OpenAI · API** | La API Chat Completions de OpenAI | En **Ajustes**, escribe una clave de API, o define `OPENAI_API_KEY` antes de abrir SQL Studio. |
| **Claude · API** | La API Messages de Anthropic | En **Ajustes**, escribe una clave de API, o define `ANTHROPIC_API_KEY` antes de abrir SQL Studio. |

![El panel del chat de IA pidiendo iniciar sesión con el cliente oficial](/screenshots/es/ai-sign-in.png)

Con **ChatGPT** y **Claude**, termina el inicio de sesión en tu navegador. Si iniciaste sesión desde una terminal, haz clic en **Revisar** en el panel. **Deberías ver** **Sesión iniciada** debajo del proveedor, un selector de modelo a su lado y un botón **Ajustes**.

Elige un modelo: **Auto · según el plan** deja que el cliente elija su modelo predeterminado, el menú ofrece modelos predefinidos y **Otro modelo…** abre **Ajustes**, donde puedes escribir cualquier ID en **ID del modelo**. Para los proveedores por API, **Ajustes** también tiene **Clave API (o usa la variable de entorno)**. **La clave se conserva en memoria hasta salir.**: SQL Studio nunca la escribe en el disco.

::: danger Ollama en un equipo compartido
SQL Studio envía las peticiones de Ollama a cualquier proceso que escuche en `127.0.0.1:11434` y no puede distinguir Ollama de otro programa. En un equipo que compartes, inicia Ollama con tu propia cuenta antes de elegirlo. Otro proceso en ese puerto recibiría tus preguntas y tu esquema, y sus respuestas dirigirían las lecturas del agente.
:::

## Paso 2: Abre una pestaña del ejemplo

Cada pestaña de consulta tiene su propia conversación. Haz clic en la pestaña **Sales.sql** del **Ejemplo local (SQLite)**, o abre la vista previa de la tabla `main.Orders` para tener una pestaña ligada a ella. Junto a **Preguntar** y **Agente**, el panel muestra la base de datos activa, `main`.

## Paso 3: Pregunta usando el esquema

1. Selecciona **Preguntar**.
2. Escribe: `¿Qué columnas relacionan Orders con Customers y Products? Escribe una consulta que liste cada pedido con el nombre del cliente y el producto.`
3. Haz clic en **Enviar**.

Como la pestaña está conectada, SQL Studio pregunta primero: **¿Autorizar esta tarea?** Nombra la base de datos y el servidor (`main · SQLite`), el proveedor, el modelo y la pestaña.

4. Selecciona **Preguntar · consultar esquema** (*Busca tablas y claves. Valida SQL sin consultar filas.*) y haz clic en **Usar esquema**.

**Deberías ver** cómo el asistente busca en el catálogo, consulta las columnas y las claves foráneas de las tablas que necesita, y responde con una explicación y un bloque de código SQL. Si validó su consulta, comprobó el SQL contra la base de datos **sin traer ni una sola fila**.

![Una respuesta en modo Preguntar en el chat de IA con un bloque de código SQL](/screenshots/es/ai-ask.png)

Cada bloque de código tiene controles para copiarlo, insertarlo en el editor en la posición del cursor o ejecutarlo con **Ejecutar**. Insertar solo añade texto. No se ejecuta nada hasta que pulses **F5** o autorices un **Ejecutar**.

::: tip Comparte el texto del editor a propósito
Marca **Adjuntar pestaña** debajo del cuadro de mensaje para enviar una vez el texto del editor con tu próximo mensaje. Si antes seleccionas algo de SQL, la opción pasa a ser **Adjuntar selección** y solo envía eso. Sin ella, el asistente ve el dialecto SQL y lo que descubre con las herramientas de esquema.
:::

## Paso 4: Inicia una tarea del Agente

1. Selecciona **Agente**.
2. Escribe: `Muestra los cinco primeros pedidos y clientes en cuadrículas separadas y luego combínalos usando la clave foránea real.`
3. Haz clic en **Enviar**.

Vuelve a abrirse la autorización. Esta vez:

4. Selecciona **Agente · permitir consultas de solo lectura** (*Consulta el esquema y ejecuta hasta ocho SELECT verificados.*).
5. Deja sin marcar **Enviar hasta 5 filas × 6 columnas por resultado para análisis**.
6. Lee las dos notas: **Sin compartir, el modelo ve esquema, diagnósticos y conteos aproximados.** y **Hasta 12 llamadas en 10 min. Los cambios requieren otro permiso.**
7. Haz clic en **Permitir lecturas**.

![El diálogo ¿Autorizar esta tarea? con la base de datos de destino, las opciones Preguntar y Agente y la opción de compartir](/screenshots/es/ai-approval.png)

**Permitir lecturas** es un permiso solo para esta tarea. El siguiente mensaje vuelve a preguntar.

## Paso 5: Sigue la Actividad

Mientras la tarea se ejecuta, el pie del panel muestra su estado en vivo, como **Pensando** o **Ejecutar SQL**, y el tiempo transcurrido. **Detener** cancela la petición en curso. Despliega **Actividad** en la respuesta para ver cada paso:

| Paso de la Actividad | Significado |
| --- | --- |
| **Consultar catálogo** / **Buscar tablas y columnas** / **Coincidencias** | El asistente buscó nombres en la base de datos conectada y encontró candidatos. |
| **Consultar columnas** / **Columnas** / **Claves foráneas** | Leyó las columnas y las claves foráneas declaradas de una tabla o vista. |
| **Llamada al modelo** | Una llamada al proveedor, numerada frente al límite de 12, con el nombre del modelo. |
| **Preparando respuesta** | La llamada final, que redacta la respuesta y no puede iniciar otra acción. |
| **Validar SQL** | La base de datos revisó una consulta propuesta antes de ejecutarla. |
| **Ejecutar SQL** / **Filas devueltas** | Se ejecutó una lectura autorizada, y cuántas filas devolvió. |
| **Corregir consulta** | Una consulta se rechazó o falló, y el asistente recibió un diagnóstico para corregirla. |
| **Acción bloqueada** | Una petición quedó fuera de lo que permite la tarea, como una escritura o el límite. |
| **Reintentando respuesta** | El proveedor cortó una respuesta; SQL Studio descartó el paso incompleto y volvió a pedirlo. |
| **Tarea incompleta** | La tarea terminó antes de una respuesta final, por ejemplo al llegar al límite. |

![Una tarea del Agente en el chat de IA, con su Actividad y las vistas previas de resultados](/screenshots/es/ai-agent-task.png)

**Deberías ver** tres lecturas: los cinco primeros pedidos, los cinco primeros clientes y una combinación de `Orders` y `Customers` por `Orders.CustomerId = Customers.Id`, la clave foránea declarada en el ejemplo. Cada lectura muestra una pequeña vista previa en el chat y se convierte en un conjunto de resultados en el panel **Resultados**: cambia entre ellos con las flechas. El editor conserva tu script original.

::: info Qué puede hacer una lectura del agente
Una lectura del agente es una sola consulta de solo lectura por paso. Solo puede nombrar tablas y vistas que el asistente consultó, además de expresiones de tabla comunes declaradas antes en la misma consulta (`WITH … SELECT`). Puede llamar a funciones de agregado, de cadena, de fecha, matemáticas, de conversión y de JSON. Se rechazan las funciones que devuelven metadatos, detalles de seguridad o de sesión, o que llaman a modelos y servicios externos. Una consulta rechazada devuelve un diagnóstico para que el asistente pueda ajustar su SQL.
:::

## Paso 6: Entiende los límites y los reintentos

| Límite | Valor |
| --- | --- |
| Llamadas al modelo por tarea | 12, con una reservada para la respuesta final cuando la tarea llega a su límite |
| Intentos de lectura por tarea | 8 |
| Tiempo por tarea | 10 minutos |
| Reintentos de una respuesta que el proveedor cortó | Hasta 2 |

Si el proveedor corta una respuesta, SQL Studio descarta la instrucción incompleta y puede pedir un paso más corto y completo. Las lecturas terminadas y sus cuadrículas siguen disponibles, y **Actividad** identifica el paso interrumpido. Cuando una tarea se detiene antes de tiempo, su respuesta indica cuántas lecturas se completaron y te pide revisar **Actividad** antes de continuar.

## Paso 7: Ejecuta tú mismo una consulta sugerida

Haz una pregunta de seguimiento en modo **Preguntar**, por ejemplo `Escribe una consulta con la cantidad total por producto.`, autorízala con **Usar esquema** y haz clic en **Ejecutar** en el bloque SQL de la respuesta.

Se abre una revisión aparte: **¿Autorizar esta consulta?**

![La revisión ¿Autorizar esta consulta? de un bloque SQL del chat, con Descartar y Permitir una vez](/screenshots/es/ai-run-block.png)

- Nombra la base de datos y el servidor, muestra el SQL y el modo: **Solo lectura**.
- El texto de derecha a izquierda aparece en el orden en que lo lee SQL Server, así que nada puede esconderse detrás de caracteres invertidos.
- **Permitir una vez** solo se habilita cuando el final del SQL ha estado en pantalla. Desplázate hacia abajo si ves **Desplázate hasta el final.**
- En modo **Preguntar**, la revisión dice **En modo Preguntar los resultados se quedan en SQL Studio.**
- En modo **Agente**, ofrece **Permitir cambios solo en este bloque**, necesario para cualquier instrucción fuera del subconjunto de solo lectura admitido, y **Enviar a *proveedor* hasta 5 filas y 6 columnas para responder**.

Haz clic en **Permitir una vez**. El resultado aparece en la vista previa del chat y en **Resultados**.

::: warning Las autorizaciones nunca permiten escrituras
La autorización de una tarea nunca permite escrituras. Un bloque que cambia datos solo se ejecuta mediante esta revisión por bloque, con **Permitir cambios solo en este bloque** marcado, y solo en modo Agente. Un bloque que contiene caracteres invisibles o ambiguos se puede insertar en el editor, pero no se puede ejecutar desde el chat.
:::

## Paso 8: Corrige una consulta fallida con el Agente

Cuando falla un bloque `SELECT` o `WITH` que ejecutaste con **Ejecutar**, por ejemplo porque el modelo adivinó el nombre de una columna, la respuesta muestra un botón **Corregir con agente**.

Al pulsarlo, el cuadro de mensaje se llena con una instrucción para consultar las columnas y relaciones reales, corregir la consulta fallida y ejecutar el `SELECT` corregido, seguida del SQL fallido, y se abre la autorización de la tarea con **Agente · permitir consultas de solo lectura** ya seleccionado. Revísala y haz clic en **Permitir lecturas**. **Deberías ver** cómo **Actividad** consulta las columnas y luego una consulta corregida que se ejecuta.

## Paso 9: Comparte una vista previa de resultados a propósito

De forma predeterminada, los **valores** de los resultados nunca salen de SQL Studio. El modelo solo sabe si cada resultado está vacío, tiene una fila, tiene varias o llegó al límite de visualización. Una consulta que falla mientras lee filas informa de un error genérico.

Cuando quieras que el modelo analice valores, compártelos de forma explícita, de una de estas tres maneras:

| Dónde | Opción | Qué se envía |
| --- | --- | --- |
| Autorización de la tarea, modo Agente | **Enviar hasta 5 filas × 6 columnas por resultado para análisis** | Para cada lectura: el recuento exacto de filas y hasta 5 filas y 6 columnas, con los valores largos acortados |
| **¿Autorizar esta consulta?**, modo Agente | **Enviar a *proveedor* hasta 5 filas y 6 columnas para responder** | La misma vista previa para ese bloque |
| Después de un **Ejecutar** manual correcto en modo Agente | **Enviar vista previa** | El SQL y su vista previa limitada, como pregunta de seguimiento |

**Enviar vista previa** aparece debajo de la respuesta en modo **Agente** cuando un bloque que ejecutaste con **Ejecutar** terminó bien sin compartir. Haz clic y el asistente responde la pregunta original usando el resultado autorizado.

::: tip Las señales existen aunque no compartas
Incluso sin compartir, un modelo que se lo propusiera podría deducir un poco sobre tus datos según si los resultados están vacíos, tienen una fila o varias. Cuando eso importe, usa el modo **Preguntar** o una cuenta de base de datos con permisos restringidos.
:::

## Paso 10: Conoce qué recibe el proveedor

| Siempre se envía | Se envía en las tareas de base de datos | Nunca se envía |
| --- | --- | --- |
| Tu pregunta y hasta cinco intercambios recientes de la conversación, dentro del límite de tamaño del mensaje | Información relevante del esquema: nombres de las tablas, vistas, columnas y claves foráneas que consultó el asistente | Los valores de los resultados, salvo que compartas una vista previa |
| El dialecto SQL (`SQLite` o `SQL Server`) | El SQL generado y los códigos de validación | Contraseñas de bases de datos, tokens de inicio de sesión y cadenas de conexión |
| Cualquier adjunto que elegiste: la pestaña, una selección o el resumen de un plan de ejecución | Los nombres de las columnas de los resultados | Tu historial de consultas |
| | El objeto activo de la vista previa de una tabla, aunque el adjunto de SQL esté desactivado | |

Cambiar de proveedor inicia una conversación nueva en la pestaña. Consulta [Controlar el acceso a tus datos](/es/ai/privacy) para ver la lista completa.

## Paso 11: Retoma una conversación más tarde

Haz clic en **Historial** en el panel del chat de IA. **Sesiones anteriores** lista las conversaciones guardadas de la conexión y la base de datos actuales, de la más reciente a la más antigua, cada una con su pregunta inicial, el proveedor, el modo y la hora local. Haz clic en una para retomarla; cargar un chat nunca envía una pregunta ni ejecuta SQL. **+** inicia un chat nuevo y **×** elimina una conversación después de confirmarlo.

![El historial de chats de la base de datos actual](/screenshots/es/ai-chat-history.png)

SQL Studio conserva hasta 50 conversaciones y 8 MiB de texto, con hasta 100 intercambios y 1 MiB por conversación, cifrados en este equipo. El archivo deja fuera los adjuntos de SQL, los adjuntos de planes, las cuadrículas de resultados, las autorizaciones, las credenciales y los ajustes de la API.

## Errores comunes

| Síntoma | Causa y solución |
| --- | --- |
| El panel sigue pidiendo iniciar sesión | La sesión del cliente oficial caducó o no existe. Vuelve a iniciar sesión con el cliente y haz clic en **Revisar**. SQL Studio nunca cambia a una clave de API por su cuenta. |
| **Espera a que termine la consulta.** | La conexión está ejecutando algo. Cada conexión ejecuta una operación a la vez. |
| **La base cambió. Pregunta de nuevo en esta base.** | Cambiaste de base de datos después de la respuesta. Un bloque solo se ejecuta en la base para la que se escribió. |
| Un bloque de código no tiene **Ejecutar** | El bloque no es SQL, o el asistente todavía está respondiendo. |
| **Permitir una vez** sigue deshabilitado | Desplaza la revisión hasta el final del SQL. |
| El agente no vio tus ediciones | El texto del editor solo se envía con **Adjuntar pestaña** o **Adjuntar selección**. |

## Siguientes pasos

- [Modo Preguntar](/es/ai/ask) y [Modo Agente](/es/ai/agent) describen cada modo en detalle.
- [Optimizar una consulta lenta](/es/tutorials/tune-query) termina con **Explicar**, que adjunta un plan de ejecución al chat.
- [Seguridad y privacidad](/es/security) resume qué guarda y qué envía SQL Studio.
