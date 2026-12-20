---
layout: home
title: SQL Studio
titleTemplate: Un cliente SQL de escritorio para SQL Server y Azure SQL

hero:
  name: SQL Studio
  text: Un cliente SQL de escritorio para SQL Server y Azure SQL
  tagline: Explora objetos, edita y ejecuta T-SQL, lee planes de ejecución y pide ayuda a un asistente de IA, en una sola ventana nativa y rápida. Un ejemplo SQLite local te permite probarlo todo sin servidor.
  image:
    src: /sql-studio.png
    alt: Icono de SQL Studio
  actions:
    - theme: brand
      text: Empezar
      link: /es/guide/
    - theme: alt
      text: Descargar
      link: https://github.com/stescobedo92/SqlStudio/releases/latest
    - theme: alt
      text: GitHub
      link: https://github.com/stescobedo92/SqlStudio

features:
  - icon: 🗂️
    title: Explorador, editor y resultados
    details: El explorador de objetos a la izquierda, un editor T-SQL con lotes GO sobre los resultados y, debajo, las pestañas Resultados, JSON, Mensajes y Plan. Conéctate a SQL Server, Azure SQL o al ejemplo SQLite.
    link: /es/guide/interface
    linkText: Recorrer la interfaz
  - icon: ✨
    title: Asistente de IA
    details: Usa Codex CLI, Claude Code, Ollama o las API de OpenAI y Claude. El modo Preguntar te ayuda a escribir SQL y el modo Agente lee tu base de datos después de que apruebes cada tarea.
    link: /es/ai/
    linkText: Configurar el asistente
  - icon: 🛡️
    title: Protección de Producción
    details: Etiqueta una conexión como Desarrollo, Pruebas o Producción. En Producción, todo lo que no sea de solo lectura comprobable espera a Ejecutar en Producción, y una transacción abierta muestra un aviso.
    link: /es/run/production
    linkText: Proteger Producción
  - icon: 🔎
    title: Buscar, reemplazar e ir a
    details: Ctrl+F resalta cada coincidencia con un contador, Ctrl+H reemplaza, Ctrl+G va a una línea y un error de SQL Server ofrece Ir a la línea en Mensajes.
    link: /es/editor/find-replace
    linkText: Buscar en un script
  - icon: 🧹
    title: Formatear SQL
    details: Ctrl+Shift+F ordena la selección o el script completo con el analizador de T-SQL. Los identificadores y literales quedan tal como los escribiste, y un solo Ctrl+Z lo deshace.
    link: /es/editor/formatting
    linkText: Formatear un script
  - icon: 💡
    title: Autocompletado
    details: Tablas, vistas y procedimientos después de FROM, JOIN o EXEC, y las columnas de un alias al escribir un punto. Aceptar una sugerencia nunca ejecuta nada.
    link: /es/editor/autocomplete
    linkText: Completar nombres
  - icon: 📊
    title: Ordenar, filtrar y resumir
    details: Ordena las filas cargadas por cualquier columna, fíltralas mientras escribes y selecciona un rango para ver su recuento, suma, promedio, mínimo y máximo, sin volver a consultar.
    link: /es/run/results
    linkText: Trabajar con resultados
  - icon: 🧭
    title: Planes de ejecución
    details: Consulta planes estimados sin ejecutar nada, incluye planes reales en una ejecución, detecta advertencias como conversiones implícitas y estimaciones erróneas, y explica un plan con el asistente.
    link: /es/performance/plans
    linkText: Leer un plan
  - icon: 🕘
    title: Historial de consultas cifrado
    details: Cada script que ejecutas desde el editor, con su servidor, base de datos, duración y filas, guardado en este equipo y cifrado con una clave del almacén de credenciales del sistema.
    link: /es/run/history
    linkText: Encontrar una consulta anterior
  - icon: 🌿
    title: Panel de Git
    details: Abre, clona o crea un repositorio, abre sus archivos SQL, confirma la pestaña actual, haz pull y push. SQL Studio pregunta antes de que Git ejecute algo que defina un repositorio.
    link: /es/git
    linkText: Versionar tus scripts
---

<div class="home-shot">

![SQL Studio con el explorador de objetos, una consulta de ventas y sus resultados](/screenshots/es/overview.png)

</div>

## Prueba una consulta

Inicia SQL Studio y elige **Nueva consulta** en **Ejemplo local (SQLite)**. Pega esta consulta y pulsa **F5**:

```sql
SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue
FROM Sales
GROUP BY City
ORDER BY Revenue DESC;
```

El ejemplo es una base de datos en memoria con 60 ventas ficticias, así que puedes probar todo lo que no necesita un servidor. [Tu primera consulta](/es/guide/first-query) lo explica paso a paso.

## Siguientes pasos

- **¿Es tu primera vez?** [Instálalo](/es/guide/install) y sigue [Tu primera consulta](/es/guide/first-query) y [La interfaz](/es/guide/interface).
- **Conéctate a tus datos:** [SQL Server](/es/connect/), [Azure SQL y Entra ID](/es/connect/azure), [conexiones guardadas](/es/connect/saved-connections) y [etiquetas de entorno](/es/connect/environments).
- **Escribe y ejecuta SQL:** [el editor](/es/editor/), [ejecutar scripts](/es/run/), [resultados](/es/run/results), [transacciones](/es/run/transactions) y la [protección de Producción](/es/run/production).
- **Explora una base de datos:** [el explorador de objetos](/es/explore/), [generar scripts](/es/explore/scripting) e [informes](/es/explore/reports).
- **Acelera tus consultas:** [planes de ejecución](/es/performance/plans), [estadísticas de E/S y tiempo](/es/performance/statistics) y [explicar con IA](/es/performance/explain).
- **Pide ayuda a la IA:** [configura el asistente](/es/ai/), [Preguntar](/es/ai/ask), [Agente](/es/ai/agent) y [qué recibe el proveedor](/es/ai/privacy).
- **Aprende practicando:** [tutoriales](/es/tutorials/) paso a paso, los [atajos de teclado](/es/reference/shortcuts) y las [preguntas frecuentes](/es/reference/faq).
