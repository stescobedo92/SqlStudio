---
title: Configurar el asistente de IA
description: Conecta el chat de IA de SQL Studio a ChatGPT mediante Codex CLI, a Claude mediante Claude Code, a un modelo local de Ollama o a las API de OpenAI y Claude, y elige y cambia de modelo.
---

# Configurar el asistente de IA

SQL Studio tiene un chat de IA en un panel lateral. Puede explicarte SQL, escribir consultas, revisar tu esquema y, cuando autorizas una tarea, ejecutar consultas de solo lectura por ti. Tú eliges quién responde: tu propia suscripción de ChatGPT o Claude a través del cliente oficial del proveedor, un modelo local en Ollama o una API de pago por uso.

Esta página trata de la configuración. Para usar el chat, consulta [Modo Preguntar](/es/ai/ask) y [Tareas del Agente](/es/ai/agent). Para saber qué recibe cada proveedor, consulta [Privacidad](/es/ai/privacy).

**Requisitos previos**

- SQL Studio en marcha. Una conexión a una base de datos es opcional para hacer preguntas y obligatoria para las tareas sobre la base.
- Uno de los proveedores que verás más abajo.

## Abre el chat de IA

Haz clic en **Chat IA** en la barra de herramientas o elige **Ver → Chat de IA**. El panel se abre a la derecha. Arrastra su borde izquierdo para cambiar el ancho y ciérralo con **×**.

Cada pestaña de consulta tiene su propia conversación. Al cambiar de pestaña cambias de conversación, y una tarea de una pestaña nunca responde en otra.

En la parte superior del panel tienes:

| Control | Qué hace |
| --- | --- |
| Menú de proveedor | **ChatGPT**, **Claude**, **Ollama · local**, **OpenAI · API** o **Claude · API**. |
| Menú de modelo | El modelo del siguiente mensaje. Se oculta mientras ChatGPT o Claude no tienen la sesión iniciada. |
| Línea de estado | **Sesión iniciada**, **Modelo local** o **Acceso por API**. ChatGPT y Claude añaden un botón para volver a comprobar la sesión. |
| **Ajustes** | El ID del modelo y, en los proveedores de API, una clave. |
| **Historial**, **+** | Las conversaciones guardadas y un chat nuevo (**Nuevo chat**). Consulta [Privacidad](/es/ai/privacy#the-encrypted-chat-history). |

Debajo del cuadro de mensaje, una línea pequeña indica adónde van las peticiones: **ChatGPT · Codex CLI**, **Claude Code**, **127.0.0.1 · Ollama**, **api.openai.com** o **api.anthropic.com**.

## Elige un proveedor

| Proveedor | Cómo se conecta | Facturación | Necesitas |
| --- | --- | --- | --- |
| **ChatGPT** | El Codex CLI oficial en este equipo, con sesión iniciada en ChatGPT | Tu plan de ChatGPT | Codex CLI |
| **Claude** | El cliente oficial Claude Code en este equipo, con sesión iniciada en tu cuenta de Claude | Tu plan de Claude | Claude Code |
| **Ollama · local** | Un servidor Ollama en `127.0.0.1:11434` | Ninguna | Ollama y un modelo descargado |
| **OpenAI · API** | `https://api.openai.com/v1/chat/completions` | Tu cuenta de la API de OpenAI | Una clave API |
| **Claude · API** | `https://api.anthropic.com/v1/messages` | Tu cuenta de la API de Anthropic | Una clave API |

SQL Studio nunca cambia de proveedor ni de facturación por su cuenta. Si caduca la sesión de una suscripción, te pide que vuelvas a iniciarla. Nunca recurre a una clave API como alternativa.

## ChatGPT mediante Codex CLI

1. Instala [Codex CLI](https://developers.openai.com/codex/cli/).
2. En SQL Studio, elige **ChatGPT** en el menú de proveedor.
3. El panel muestra **Usa tu suscripción**. Haz clic en **Iniciar sesión con ChatGPT**. Mientras Codex CLI abre tu navegador, el panel muestra **Continúa en tu navegador**.
4. Termina el inicio de sesión en el navegador y vuelve. Cuando el panel muestre **Sesión iniciada**, elige un modelo.

También puedes iniciar sesión desde una terminal con `codex login`, eligiendo ChatGPT, y luego pulsar **Revisar** en el panel.

![Inicio de sesión mediante el cliente oficial en el panel del chat de IA](/screenshots/es/ai-sign-in.png)

## Claude mediante Claude Code

1. Instala [Claude Code](https://code.claude.com/docs/en/setup).
2. Elige **Claude** en el menú de proveedor.
3. Haz clic en **Iniciar sesión con Claude Code** y termina en el navegador, o ejecuta `claude auth login --claudeai` en una terminal y luego pulsa **Revisar**.
4. Cuando el panel muestre **Sesión iniciada**, elige un modelo.

### Cómo usa SQL Studio los clientes oficiales

- **El cliente gestiona tu sesión.** SQL Studio nunca lee los archivos de credenciales, los tokens ni los datos de cuenta de los clientes. Antes de cada mensaje le pregunta al cliente por el estado de su sesión.
- **Solo cuentan las sesiones de suscripción.** SQL Studio acepta Codex CLI cuando informa de una sesión de ChatGPT, y Claude Code cuando informa de una sesión con una cuenta de Claude y Anthropic como proveedor. Un cliente con sesión iniciada mediante una clave API, o Claude Code configurado para otro proveedor en la nube, aparece como sin sesión.
- **El cliente se ejecuta con sus herramientas desactivadas.** Para cada mensaje, SQL Studio inicia el cliente en una carpeta temporal nueva, con su shell, sus herramientas de archivos, la búsqueda web, los plugins y los hooks desactivados, y sin tus variables de entorno `OPENAI_*` ni `ANTHROPIC_*`, para que nunca se facture una clave API por accidente. El cliente solo devuelve texto.
- **Límites de tiempo.** Un mensaje puede tardar hasta 3 minutos. El inicio de sesión puede tardar hasta 5 minutos antes de que SQL Studio deje de esperar.

Tu plan debe incluir acceso al cliente y al modelo. Se aplican los límites de uso de tu plan, y cada mensaje, incluidos los pasos de una tarea del agente, puede contar para ellos.

### Estados de la sesión

| El panel muestra | Significado | Qué hacer |
| --- | --- | --- |
| **Usa tu suscripción** | El cliente está instalado pero sin sesión. | **Iniciar sesión con ChatGPT** o **Iniciar sesión con Claude Code**. |
| **Se necesita el cliente oficial** | SQL Studio no encuentra el cliente. | Instálalo y pulsa **Revisar** ("Regresa y pulsa Revisar."). **Guía de instalación** abre la página del proveedor. |
| **Verificando tu sesión…** | SQL Studio está consultando al cliente. | Espera. |
| **Continúa en tu navegador** | Hay un inicio de sesión en curso. | Termínalo en el navegador o pulsa **Cancelar**. |
| **Revisa el cliente oficial** | El cliente devolvió un error. | Ejecuta en una terminal el comando que aparece (`codex login` o `claude auth login --claudeai`). |

El panel también te recuerda que **El cliente oficial gestiona tu sesión.** y que **Se aplican los límites de tu plan.**

SQL Studio busca el cliente en tu `PATH` y en carpetas de instalación habituales como `~/.local/bin` y, en macOS y Linux, `/usr/local/bin` y `/opt/homebrew/bin`.

## Ollama en este equipo {#ollama-on-this-computer}

1. Instala [Ollama](https://ollama.com/) y descarga un modelo, por ejemplo `ollama pull llama3.2`.
2. Comprueba que Ollama escucha en `127.0.0.1:11434`.
3. En SQL Studio, elige **Ollama · local**.
4. Abre **Ajustes** y escribe el nombre de un modelo instalado en **ID del modelo** (la ayuda dice *Usa un modelo instalado en el puerto 11434.*). El valor predeterminado es `llama3.2`.

SQL Studio envía las peticiones de Ollama a `http://127.0.0.1:11434/v1/chat/completions`, sin clave y sin pasar por ningún proxy. Nada sale de tu equipo.

::: danger Equipos compartidos
SQL Studio envía las peticiones de Ollama a cualquier proceso que escuche en el puerto 11434 y no puede distinguir Ollama de otro programa. En un equipo que compartes, inicia Ollama con tu propia cuenta antes de elegirlo. Un proceso distinto en ese puerto recibiría tus preguntas y tu esquema, y sus respuestas dirigirían las lecturas del agente.
:::

## API de OpenAI y API de Claude

Elige **OpenAI · API** o **Claude · API** cuando quieras una facturación de API aparte.

1. Elige el proveedor.
2. Abre **Ajustes**. El diálogo muestra la variable de entorno que puede usar: `OPENAI_API_KEY` o `ANTHROPIC_API_KEY`.
3. Escribe un **ID del modelo**. Los valores predeterminados son `gpt-5-mini` para OpenAI y `claude-sonnet-4-6` para Claude. Elige un modelo compatible con Chat Completions (OpenAI) o con la Messages API (Claude).
4. Escribe una clave en **Clave API (o usa la variable de entorno)**, o déjala vacía y define la variable antes de iniciar SQL Studio.
5. Pulsa **Guardar**.

::: tip Claves de sesión
Una clave escrita en **Ajustes** se conserva en memoria hasta que sales (*La clave se conserva en memoria hasta salir.*). Nunca se guarda en disco. Para no tener que escribirla cada vez, define la variable de entorno antes de abrir SQL Studio.
:::

Las peticiones a OpenAI piden a la API que no las almacene (`store: false`). Cada petición tiene un límite de 2 minutos. Si la API rechaza una petición, el chat muestra el proveedor y el código HTTP con *Revisa el modelo, la clave y la cuota.*, y SQL Studio quita la clave de cualquier texto de error.

## Elige y cambia de modelo

El menú de modelo ofrece modelos predefinidos para cada proveedor y **Otro modelo…**, que abre **Ajustes**:

| Proveedor | Predeterminado |
| --- | --- |
| ChatGPT, Claude | `auto`, que aparece como **Auto · según el plan**: el modelo predeterminado del cliente para tu plan |
| Ollama · local | `llama3.2` |
| OpenAI · API | `gpt-5-mini` |
| Claude · API | `claude-sonnet-4-6` |

Un ID de modelo puede tener hasta 128 caracteres, sin espacios. En ChatGPT y Claude debe empezar por una letra o un dígito y usar solo letras, dígitos, puntos, guiones y guiones bajos. Qué modelos funcionan depende de tu cliente, tu plan o tu cuenta. Para ChatGPT y Claude, la ayuda de **Ajustes** dice *Usa auto para el modelo predeterminado de tu plan.*

- **Cambia de modelo** entre mensajes. El modelo se aplica al siguiente mensaje, y el menú se bloquea mientras hay una petición o una tarea en curso, así que cada tarea conserva su modelo hasta terminar.
- **Cambia de proveedor** en el menú de proveedor. Esto empieza una conversación nueva en la pestaña actual. El mensaje que estabas escribiendo y cualquier plan adjunto se quedan en el cuadro.

## Solución de problemas {#troubleshooting}

| Problema | Qué hacer |
| --- | --- |
| **Se necesita el cliente oficial** después de instalarlo | Reinicia SQL Studio para que vea el nuevo `PATH`, o instala el cliente en una ubicación estándar, y luego pulsa **Revisar**. |
| Tienes la sesión iniciada en la terminal pero no en SQL Studio | Pulsa **Revisar**. Asegúrate de que el cliente tiene la sesión iniciada con ChatGPT o con tu cuenta de Claude, no con una clave API. |
| *Revisa la sesión, el modelo y la cuota en el cliente oficial. No se usó una clave API.* | El cliente falló. Revisa el nombre del modelo y los límites de tu plan en el propio cliente. |
| `HTTP 401` o `HTTP 403` | Normalmente la clave API es incorrecta o no tiene acceso. |
| `HTTP 404` o `HTTP 400` | Normalmente el ID del modelo es incorrecto o no está disponible para tu cuenta. |
| `HTTP 429` | Normalmente has alcanzado un límite de frecuencia o agotado la cuota. |
| *Indica la clave en Ajustes o define …* | No hay clave en **Ajustes** ni variable de entorno. |
| Ollama no responde | Comprueba que Ollama se ejecuta en `127.0.0.1:11434` y que el modelo está instalado. |
| **Escribe un ID de modelo válido.** | Quita los espacios y deja el ID por debajo de 128 caracteres. |

## Siguientes pasos

- Haz preguntas y ejecuta SQL revisado en el [Modo Preguntar](/es/ai/ask).
- Deja que el asistente consulte tu base de datos en las [Tareas del Agente](/es/ai/agent).
- Pregunta por qué falló una ejecución con [Explicar un error](/es/ai/explain-error).
- Reescribe SQL en el editor con [Preguntar a la IA](/es/editor/ask-ai) (**Ctrl+K**), que usa el mismo proveedor y el mismo modelo.
- Lee [Privacidad](/es/ai/privacy) antes de compartir resultados.
