---
title: Historial de consultas
description: Busca, reabre, copia y elimina los scripts que ejecutaste desde el editor. Descubre qué se registra, cómo se cifra y se limita el historial, y cómo dejar de registrar.
---

# Historial de consultas

SQL Studio guarda un historial cifrado de los scripts que ejecutas desde el editor. Úsalo para encontrar la consulta que ejecutaste ayer, reabrirla en una pestaña nueva o copiarla, sin ejecutar nunca nada por accidente.

**Lo que aprenderás**

- Qué registra el historial y qué deja fuera.
- Cómo buscar, abrir, copiar, eliminar y borrar entradas.
- Cómo se guardan, se cifran y se limitan las entradas.
- Cómo dejar de registrar.

## Abrir el historial

Elige **Consulta → Historial…** o pulsa **Ctrl+Shift+H**. Pulsa otra vez **Ctrl+Shift+H**, **Esc** o **×** para cerrarlo.

![El diálogo Historial de consultas con un cuadro de búsqueda, una lista de entradas con su hora, servidor, base de datos, duración y resultado, y los botones Borrar todo, Eliminar, Copiar SQL y Abrir en pestaña nueva](/screenshots/es/query-history.png)

Las entradas aparecen de la más reciente a la más antigua. Cada una muestra:

- Una marca de verificación si la ejecución fue correcta o una **×** roja si falló.
- La primera línea del script que tiene texto.
- Una línea de detalles con la hora local de inicio, el servidor, la base de datos, la duración y el resultado. Por ejemplo: `18/12, 14:05:12  ·  sqlhost  ·  Sales  ·  38 ms  ·  3 resultados · 1012 filas`.

| Resultado | Se muestra como |
| --- | --- |
| Un conjunto de resultados | `60 filas` |
| Varios conjuntos de resultados | `3 resultados · 1012 filas` |
| Filas modificadas | `15 filas afectadas` |
| Ni filas ni cambios | `Completada` |
| Un error | `Error:` y la primera línea del error |
| Un script demasiado largo para guardarlo entero | `truncada, solo copiar` |

El ejemplo local aparece como **Ejemplo local** en lugar de un nombre de servidor.

## Qué se registra

SQL Studio registra un script cuando lo ejecutas desde el editor con **F5**, **Ctrl+Enter**, **Ejecutar** o **Consulta → Ejecutar**, y **Consulta → Guardar historial de consultas** está activado. Eso incluye:

- Las ejecuciones de una selección. La entrada contiene el texto seleccionado, exactamente como se ejecutó.
- Las ejecuciones en Producción que confirmaste con **Ejecutar en Producción**.
- Las ejecuciones con **Incluir plan real** o **Estadísticas de E/S y tiempo** activados.

Esto no se registra:

| No se registra | Por qué |
| --- | --- |
| Vistas previas, informes y **Propiedades** del Explorador de objetos | Los generó SQL Studio. |
| Las consultas de columnas del autocompletado y otras consultas de metadatos | No son tus scripts. |
| Las consultas que ejecutan el chat de IA o el agente | El chat tiene su propio historial. |
| **Mostrar plan estimado** (Ctrl+L) | No se ejecuta nada. |
| **Confirmar transacción** y **Revertir transacción** desde el distintivo de transacción | Son instrucciones fijas, no scripts. |
| Una ejecución en Producción que cancelaste | Nunca se ejecutó. |
| La consulta de ventas automática del ejemplo al iniciar | No la ejecutaste tú. |

Una entrada contiene el SQL exactamente como se ejecutó, lo que puede incluir valores que escribiste. Nunca contiene una contraseña, un token ni una cadena de conexión más allá de lo que tenga el propio texto SQL. Guarda los nombres del servidor y de la base de datos, nunca el inicio de sesión.

Una ejecución con [parámetros](/es/run/parameters) se registra con sus `@nombres`, tal como la escribiste. Los valores que diste en el diálogo de parámetros nunca se registran.

## Buscar una entrada

Escribe en el cuadro de búsqueda. La lista conserva las entradas cuyo SQL, servidor, base de datos o error contiene el texto, sin distinguir mayúsculas. Por ejemplo, `orders` encuentra todos los scripts que mencionan la tabla `Orders`, y `208` encuentra las ejecuciones que fallaron con el error 208 de SQL Server.

| Teclas | Acción |
| --- | --- |
| Escribir | Edita la búsqueda |
| **Arriba** / **Abajo** | Seleccionan la entrada anterior o la siguiente |
| **Re Pág** / **Av Pág** | Avanzan una página |
| **Intro** o doble clic | **Abrir en pestaña nueva** |
| **Ctrl+C** | **Copiar SQL**, cuando no hay texto de búsqueda seleccionado |
| **Esc** | Cierra el historial |

## Abrir, copiar y eliminar

| Botón | Qué hace |
| --- | --- |
| **Abrir en pestaña nueva** | Inserta el SQL en una pestaña nueva de la conexión seleccionada. Nunca lo ejecuta. |
| **Copiar SQL** | Copia el SQL al portapapeles. |
| **Eliminar** | Quita la entrada seleccionada. |
| **Borrar todo…** | Pregunta **¿Borrar el historial de consultas?** · **Se borrarán todas las entradas de este equipo.** y quita todas las entradas cuando eliges **Borrar todo**. |

::: warning Revisa la conexión
**Abrir en pestaña nueva** abre el script en la conexión seleccionada en ese momento, que puede no ser la conexión en la que se ejecutó. Revisa el servidor, la base de datos y el distintivo de entorno antes de pulsar **F5**.
:::

## Límites

| Límite | Valor |
| --- | --- |
| Entradas | 500 |
| Texto total | 4 MiB |
| Un script | 256 KiB |

Cuando se alcanza cualquiera de los totales, caducan primero las entradas más antiguas. Un script de más de 256 KiB conserva su principio y termina con la marca `-- [SQL Studio history: script truncated]`. Esa entrada muestra **truncada, solo copiar**: puedes copiarla, pero **Abrir en pestaña nueva** está desactivado, para que un script incompleto nunca se confunda con el real.

## Almacenamiento y cifrado

El historial se queda en este equipo y nunca se envía a un proveedor de IA. Se guarda como `query-history-v1.bin`, junto al archivo de chats:

| Sistema | Carpeta |
| --- | --- |
| Windows | `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` |
| macOS | `~/Library/Application Support/com.stescobedo92.SqlStudio` |
| Linux | `~/.local/share/sqlstudio` |

El archivo se cifra con XChaCha20-Poly1305. Su clave aleatoria vive en el almacén de credenciales del sistema operativo con el servicio `com.stescobedo92.sqlstudio`, como `query-history-v1`, aparte de la clave del archivo de chats. Cada escritura usa un nonce nuevo y sustituye el archivo de una sola vez. Un archivo que no supera la autenticación, por ejemplo porque se editó, se rechaza y nunca se sobrescribe.

Si el almacén de credenciales o el archivo no están disponibles, el diálogo indica en rojo **Solo en memoria. Reabre para reintentar.** Las entradas nuevas se mantienen en memoria y se guardan cuando un intento posterior funciona. SQL Studio pregunta antes de salir mientras haya cambios solo en memoria.

## Dejar de registrar

Desactiva **Consulta → Guardar historial de consultas**. Desaparece la marca y las nuevas ejecuciones dejan de registrarse. El diálogo indica entonces **No se registra. Activa Consulta → Guardar historial de consultas.**

El ajuste se conserva entre sesiones. Las entradas guardadas se mantienen hasta que las elimines; usa **Borrar todo…** para quitarlas.

## Siguientes pasos

- [Ejecutar consultas](/es/run/)
- [La protección de Producción](/es/run/production)
- [Archivos y almacenamiento](/es/reference/files)
