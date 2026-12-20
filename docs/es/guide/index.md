---
title: Introducción
description: Qué es SQL Studio, para quién es, qué puede hacer y cómo está construido.
---

# Introducción

SQL Studio es un editor de consultas de escritorio para **Microsoft SQL Server** y **Azure SQL Database**. Explora los objetos de la base de datos a la izquierda, escribe un script encima de los resultados y cambia entre la cuadrícula, el JSON, los mensajes del servidor y los planes de ejecución sin salir de la pestaña de consulta. Funciona en Windows, macOS y Linux, e incluye un ejemplo local con SQLite para que lo pruebes sin servidor.

![SQL Studio con el Explorador de objetos a la izquierda, una consulta de ventas en el editor y su cuadrícula de resultados debajo](/screenshots/es/overview.png)

Esta guía empieza por la instalación y tu primera consulta, y sigue con las conexiones, el editor, la ejecución de scripts y la lectura de resultados. Las secciones posteriores tratan el Explorador de objetos, los planes de ejecución, el asistente de IA y Git.

## Para quién es

- **Desarrolladores** que escriben T-SQL a diario y quieren un editor nativo con lotes, buscar y reemplazar, autocompletado y formateador.
- **Administradores de bases de datos e ingenieros de soporte** que revisan datos en servidores reales, a veces en Producción, y quieren una protección antes de que un script escriba y un aviso visible cuando una transacción queda abierta.
- **Analistas y estudiantes** que quieren explorar datos, ordenar y filtrar lo que devolvió una consulta y copiarlo a una hoja de cálculo. El ejemplo integrado no necesita servidor.

## Bases de datos compatibles

| Destino | Cómo se conecta SQL Studio | Sintaxis que escribes |
| --- | --- | --- |
| SQL Server | Autenticación de Windows, autenticación de SQL Server o Microsoft Entra ID | T-SQL |
| Azure SQL Database | Inicio de sesión interactivo de Microsoft Entra sobre TCP cifrado | T-SQL |
| Ejemplo local | Una base SQLite en memoria con 60 ventas ficticias | SQLite |

El ejemplo se vuelve a crear cada vez que se abre su sesión, así que puedes cambiar lo que quieras. Al cerrar la sesión se descartan los cambios.

## Recorrido por las funciones

| Área | Qué puedes hacer | Más información |
| --- | --- | --- |
| Conexiones | Inicia sesión con Windows, SQL Server, Microsoft Entra ID o Azure SQL. Los perfiles se guardan y se reconectan al iniciar. Etiqueta una conexión como Desarrollo, Pruebas o Producción. | [Conectar](/es/connect/) |
| Editor | Resaltado de sintaxis, lotes `GO` y `GO n`, buscar y reemplazar, ir a una línea, nombres sugeridos mientras escribes y Formatear SQL. | [Editor](/es/editor/) |
| Ejecución | Ejecuta la selección o el script completo, ve las primeras filas mientras llega el resto, cancela con **Esc** y lee los mensajes del servidor. | [Ejecutar y resultados](/es/run/) |
| Resultados | Ordena, filtra y resume las filas cargadas, y después cópialas, expórtalas a CSV o míralas como JSON. | [Trabajar con resultados](/es/run/results) |
| Seguridad | Un distintivo para las transacciones abiertas, una confirmación antes de ejecutar en Producción un script que podría escribir y un historial local de consultas cifrado. | [Transacciones](/es/run/transactions), [Producción](/es/run/production) |
| Explorador de objetos | Previsualiza tablas y vistas, revisa columnas y claves, genera scripts y abre informes de solo lectura. | [Explorar](/es/explore/) |
| Rendimiento | Planes de ejecución estimados y reales, estadísticas de E/S y tiempo, y una explicación del plan a cargo del asistente. | [Planes de ejecución](/es/performance/plans) |
| Asistente de IA | Haz preguntas sobre tu esquema o deja que el agente ejecute consultas de solo lectura que tú apruebas, con tu propia cuenta de ChatGPT o Claude, un modelo local de Ollama o una clave de API. | [Asistente de IA](/es/ai/) |
| Git | Abre un repositorio, recorre sus archivos SQL, confirma el script actual, haz pull y push. | [Git](/es/git) |

::: info Versiones
Esta guía describe SQL Studio v0.7.0. Buscar y reemplazar, Formatear SQL, el autocompletado, las etiquetas de entorno y la protección de Producción, el seguimiento de transacciones abiertas, ordenar y filtrar resultados, el historial de consultas y los planes de ejecución llegaron con v0.7.0, así que descarga esa versión o una posterior para seguirla. Consulta el [historial de cambios](/es/changelog) para ver qué incluye cada versión.
:::

## Cómo está construido SQL Studio

SQL Studio tiene dos partes. La ventana es una aplicación nativa en Rust dibujada con WarpUI. El trabajo con la base de datos ocurre en un proceso .NET 10 aparte, el controlador, que usa Microsoft SqlClient para SQL Server y Microsoft.Data.Sqlite para el ejemplo.

```text
┌────────────────────── Ventana de SQL Studio (Rust · WarpUI) ──────────────────────┐
│ Menús · Explorador de objetos · pestañas · editor · resultados · barra de estado  │
└────────┬─────────────────────────┬─────────────────────────┬──────────────────────┘
         │  JSON por tuberías privadas, un proceso de controlador por sesión         │
┌────────▼─────────┐     ┌─────────▼────────┐      ┌─────────▼──────────┐
│ Controlador      │     │ Controlador      │      │ Analizador SQL     │
│ (.NET 10)        │     │ (.NET 10)        │      │ (.NET) ScriptDom   │
│ SqlClient →      │     │ Microsoft.Data.  │      │ Comprobación de    │
│ SQL Server o     │     │ Sqlite → ejemplo │      │ Producción ·       │
│ Azure SQL        │     │ en memoria       │      │ Formatear SQL      │
└──────────────────┘     └──────────────────┘      └────────────────────┘
```

- Cada conexión usa su propio proceso de controlador, así que una consulta lenta en un servidor nunca bloquea otro servidor.
- La ventana y el controlador se comunican por tuberías privadas, sin puertos de red. Las contraseñas de SQL viajan por esa misma tubería y nunca aparecen en una línea de comandos.
- Un proceso analizador aparte, sin conexión a ninguna base de datos, lee T-SQL para la [comprobación de Producción](/es/run/production) y para [Formatear SQL](/es/editor/formatting). Analiza los scripts y nunca los ejecuta.
- Los ajustes, las conexiones guardadas y los historiales cifrados se quedan en tu perfil de usuario. Las contraseñas y las claves de cifrado viven en el almacén de credenciales del sistema operativo. Consulta [Archivos y almacenamiento](/es/reference/files).

Para ver con más detalle cómo se organiza el código, lee [Arquitectura](/es/develop/architecture).

## Siguientes pasos

- [Instala SQL Studio](/es/guide/install) en Windows, macOS o Linux.
- [Ejecuta tu primera consulta](/es/guide/first-query) en el ejemplo local.
- [Recorre la interfaz](/es/guide/interface) para saber dónde está cada cosa.
