---
title: Entornos
description: Etiqueta las conexiones guardadas como Desarrollo, Pruebas o Producción, desde el formulario de conexión o el Explorador de objetos, y descubre dónde aparecen los distintivos de color.
---

# Entornos

Una etiqueta de entorno es un nombre que das a una conexión guardada: **Desarrollo**, **Pruebas** o **Producción**. Pone un distintivo de color allí donde aparece esa conexión, para que siempre sepas qué servidor estás a punto de cambiar. **Producción** añade además una confirmación antes de ejecutar un script que podría escribir. Consulta [La protección de Producción](/es/run/production).

| Etiqueta | Color | Efecto |
| --- | --- | --- |
| **Ninguno** | Sin distintivo | Predeterminado. |
| **Desarrollo** | Verde | Solo distintivos. |
| **Pruebas** | Ámbar | Solo distintivos. |
| **Producción** | Rojo | Distintivos, y SQL Studio pregunta antes de ejecutar un script del que no puede demostrar que solo lee. |

## Etiquetar una conexión al conectar

1. Abre el formulario de conexión con **Conectar**.
2. Rellena el servidor y los datos de inicio de sesión.
3. En la fila **Entorno**, elige **Ninguno**, **Desarrollo**, **Pruebas** o **Producción**.
4. Elige **Conectar**.

La etiqueta se guarda con el perfil cuando la conexión se completa.

::: tip Consejo
La fila **Entorno** está bajo las casillas y solo aparece cuando el formulario tiene sitio. Si no la ves, haz la ventana más alta o etiqueta la conexión después desde el Explorador de objetos.
:::

## Etiquetar o cambiar una conexión guardada

1. En el Explorador de objetos, haz clic derecho en el servidor.
2. Señala **Entorno**.
3. Elige **Ninguno**, **Desarrollo**, **Pruebas** o **Producción**. Una marca indica la etiqueta actual.

![El submenú Entorno de un servidor en el Explorador de objetos, con Ninguno, Desarrollo, Pruebas y Producción](/screenshots/es/environment-menu.png)

El cambio se aplica al momento y se guarda en `connections.json`. **Entorno** aparece al hacer clic derecho en el servidor o en su carpeta **Bases de datos**. No se ofrece sobre una base de datos concreta ni sobre un objeto.

## Dónde aparecen los distintivos

![La barra de estado con un distintivo rojo PRODUCCIÓN antes del texto de estado una línea roja bajo las pestañas y una píldora PRODUCCIÓN en el servidor del Explorador de objetos](/screenshots/es/production-badge.png)

| Lugar | Qué ves |
| --- | --- |
| Barra de estado | Un distintivo con la etiqueta en mayúsculas, como **PRODUCCIÓN**, a la izquierda de la barra de estado de la conexión seleccionada |
| Explorador de objetos | Una pequeña píldora de color con la etiqueta al final de la fila del servidor |
| Pestañas de consulta | Una línea de color bajo cada pestaña de esa conexión |
| Confirmación de Producción | El distintivo junto al servidor y la base de datos que estás a punto de cambiar |

## Qué conexiones se pueden etiquetar

- Cualquier conexión guardada de SQL Server o de Azure SQL.
- El ejemplo local no se puede etiquetar. Nunca se trata como Producción.
- Una etiqueta es solo un nombre. Nunca cambia dónde guarda SQL Studio una contraseña recordada ni cómo se conecta.

En `connections.json`, un perfil etiquetado tiene un campo `environment`, por ejemplo `"environment": "production"`. Los perfiles sin etiqueta se escriben sin ese campo, así que los archivos de versiones anteriores siguen siendo compatibles.

## Buenas prácticas

- Etiqueta como **Producción** todas las conexiones a servidores de producción, incluidas las réplicas de lectura a las que podrías conectarte con un inicio de sesión que puede escribir.
- Usa colores distintos para servidores con nombres parecidos, de modo que un vistazo a la barra de estado baste para distinguirlos.
- Combina la etiqueta con un inicio de sesión que solo tenga los permisos que necesitas. La etiqueta te protege de los errores; los permisos protegen los datos.

::: danger Peligro
Una etiqueta es un recordatorio, no un permiso. Quien pueda iniciar sesión en el servidor con un usuario que puede escribir sigue pudiendo cambiar datos desde otra herramienta. Consulta [La protección de Producción](/es/run/production) para saber exactamente qué comprueba SQL Studio.
:::

## Siguientes pasos

- [La protección de Producción](/es/run/production)
- [Transacciones](/es/run/transactions)
- [Conexiones guardadas](/es/connect/saved-connections)
