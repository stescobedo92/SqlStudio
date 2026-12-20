---
title: Paleta de comandos
description: Busca todos los comandos de los menús, tus pestañas, los fragmentos, el historial de consultas y los objetos de la base activa desde un solo cuadro con Ctrl+Shift+P, y conoce qué hace cada tipo de elemento al elegirlo.
---

# Paleta de comandos

La paleta de comandos es un único cuadro de búsqueda para todo lo que puedes hacer desde los menús, además de tus pestañas, tus fragmentos, tus consultas recientes y los objetos de la base de datos actual. Pulsa **Ctrl+Shift+P**, escribe unas letras y pulsa **Intro**.

**Lo que aprenderás**

- Cómo abrir la paleta y qué muestra.
- Cómo ordena las coincidencias.
- Qué hace elegir un comando, una pestaña, un fragmento, una entrada del historial o un objeto.

## Abrir la paleta

Pulsa **Ctrl+Shift+P** o elige **Ver → Paleta de comandos…**. Pulsa otra vez **Ctrl+Shift+P**, pulsa **Esc** o haz clic fuera para cerrarla.

![La paleta de comandos abierta sobre el editor, con los comandos de los menús, su menú y su atajo](/screenshots/es/palette.png)

Cada fila muestra a la izquierda el tipo de elemento, después su nombre y a la derecha su menú o base de datos y su atajo. Una marca de verificación sustituye al atajo en una opción activa, como el tema actual.

## Qué muestra

| Tipo | Lo que ves | Cuándo |
| --- | --- | --- |
| **comando** | Todos los elementos de los menús **Archivo**, **Editar**, **Ver**, **Consulta**, **Git**, **Conexión** y **Ayuda**, en el idioma actual de la interfaz, con su menú y su atajo | Siempre. Se omite un elemento que ahora está gris en su menú, como **Actualizar catálogo** sin conexión, y también los submenús. |
| **pestaña** | Las demás pestañas de la conexión actual | Siempre |
| **fragmento**, **mi fragmento** | Los [fragmentos](/es/editor/snippets) integrados para la conexión y los tuyos, con su prefijo a la derecha. Un prefijo encuentra su fragmento igual que el título. | Siempre |
| **historial** | La primera línea de las 50 entradas más recientes del [historial de consultas](/es/run/history) | Cuando has ejecutado consultas desde el editor. Se omite una entrada de más de 256 KiB, porque solo se puede copiar. |
| **tabla**, **vista**, **procedimiento**, **función**, **sinónimo**, **secuencia**, **desencadenador** | Los objetos de la base activa, como `esquema.nombre`, con el nombre de la base | En cuanto escribes algo |

Con la búsqueda vacía, primero aparecen los elementos que elegiste hace poco, después los comandos en el orden de los menús, las pestañas, los fragmentos y el historial.

## Cómo se ordenan las coincidencias

SQL Studio no distingue mayúsculas y compara lo que escribes con cada nombre en tres pasos. Un paso mejor siempre va primero:

1. **El nombre empieza por el texto.** `copiar` encuentra **Copiar** antes que **Copiar resultados**; primero el más corto.
2. **El texto se forma con comienzos de palabras, en orden.** `mos plan` y `mpe` encuentran **Mostrar plan estimado**, y `ordd` encuentra `dbo.OrderDetails`.
3. **Sus letras aparecen en el nombre, en orden.** `mst` encuentra **Mostrar plan estimado**. Primero las coincidencias más compactas.

Los elementos que elegiste hace poco suben dentro de su paso, así que el comando que más usas suele quedar primero tras un par de letras. SQL Studio recuerda las ocho últimas elecciones hasta que sales y nunca las guarda.

![La paleta tras escribir sal: el comando Salir, la vista Sales, la pestaña Sales.sql y otros comandos y pestañas](/screenshots/es/palette-objects.png)

## Teclas

| Teclas | Acción |
| --- | --- |
| Escribir | Busca. Del texto pegado se conserva la primera línea. |
| **Arriba** / **Abajo** | Recorren la lista. Al llegar a un extremo vuelven al otro. |
| **Re Pág** / **Av Pág** | Una página de filas |
| **Intro** o un clic | Elige el elemento |
| **Esc**, **Ctrl+Shift+P** o un clic fuera | Cierra la paleta sin hacer nada |
| **Ctrl+C** / **Ctrl+X** / **Ctrl+V** | Copiar, cortar y pegar en el cuadro de búsqueda |

## Qué hace elegir un elemento

La paleta se cierra y SQL Studio hace exactamente lo mismo que el mismo clic en otro lugar. Nada se salta una comprobación.

| Elemento | Igual que | Por tanto |
| --- | --- | --- |
| Un comando | Hacer clic en él en su menú | Todas las confirmaciones siguen apareciendo. **Cerrar pestaña** en una pestaña con cambios sin guardar pregunta antes **Cerrar consulta**, y **Ejecutar** en una conexión etiquetada como **Producción** sigue preguntando antes de un script que puede cambiar datos. Consulta [La protección de Producción](/es/run/production). |
| Una pestaña | Hacer clic en la pestaña | La pestaña pasa a ser la actual. |
| Un fragmento | **Intro** en **Editar → Insertar fragmento…** | Su texto se inserta en el cursor y se selecciona su primer marcador. No se ejecuta nada. |
| Una entrada del historial | **Abrir en pestaña nueva** en **Consulta → Historial…** | Su SQL se abre en una pestaña nueva. Nunca se ejecuta: pulsa **F5** cuando estés listo. |
| Una tabla o una vista | Hacer clic en ella en el Explorador de objetos | Una pestaña de vista previa ejecuta `SELECT TOP (n) *` (`LIMIT n` en el ejemplo), como un clic en el árbol. |
| Un procedimiento | Hacer clic en él en el Explorador de objetos | Una pestaña nueva contiene `EXEC` y un recordatorio para revisar los parámetros. No se ejecuta nada. |
| Otro objeto | Hacer clic en él en el Explorador de objetos | Se abre **Propiedades**. |

El pie lo resume: **Intro elige · Esc cierra · Los comandos actúan como en su menú · El historial se abre sin ejecutarse**.

::: tip La paleta no añade ejecuciones
La paleta no añade ninguna forma de ejecutar SQL. Los únicos comandos que ejecutan algo son los que ya lo hacen desde sus menús, como **Ejecutar**, y conservan todas las comprobaciones de esos menús.
:::

## Límites

| Qué | Límite |
| --- | --- |
| Filas de la lista | Las 200 mejores coincidencias. Se ven diez a la vez en una ventana alta. |
| Texto de búsqueda | Una línea, 256 bytes |
| Entradas del historial | Las 50 más recientes que se pueden abrir |
| Elementos elegidos hace poco | 8, solo durante esta sesión |

**Ctrl+J** abre la misma lista solo con fragmentos. Consulta [Fragmentos](/es/editor/snippets).

## Siguientes pasos

- [Fragmentos](/es/editor/snippets)
- [Atajos de teclado](/es/reference/shortcuts)
- [Menús](/es/reference/menus)
- [Historial de consultas](/es/run/history)
