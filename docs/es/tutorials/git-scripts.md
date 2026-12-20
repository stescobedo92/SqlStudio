---
title: Versionar scripts con Git
description: Tutorial intermedio. Guarda scripts SQL en un repositorio Git desde SQL Studio. Inicializa o clona un repositorio, guarda una pestaña en él, confirma solo ese archivo, conecta origin, haz push y pull, y responde a la pregunta de confianza de un repositorio que no creaste tú.
---

# Versionar scripts con Git

<Badge type="warning" text="Intermedio" /> · 20 minutos

SQL Studio tiene un pequeño panel de Git pensado para scripts SQL: lista los archivos `.sql` de un repositorio con su estado, confirma el script de la pestaña actual y hace pull y push de la rama actual. El trabajo lo hace el propio Git, con tu identidad y tu asistente de credenciales. En este tutorial creas un repositorio, confirmas un script, conectas un remoto, haces push y pull, y ves por qué SQL Studio pregunta antes de usar un repositorio que preparó otra persona.

| | |
| --- | --- |
| **Necesitas** | [Git](https://git-scm.com/) instalado y en tu `PATH`, con `user.name`, `user.email` y un asistente de credenciales configurados. Para hacer push, un repositorio vacío en un servicio Git al que llegues por HTTPS. |
| **Tendrás** | Un repositorio con un script SQL versionado y una rutina segura para abrir repositorios de otras personas. |
| **Motor** | Cualquier conexión. Git trabaja con archivos, no con la base de datos. |

::: info Qué ejecuta SQL Studio
Cada acción ejecuta el programa `git` en la carpeta del repositorio, con argumentos fijos y sin shell. La autenticación es cosa de Git: SQL Studio nunca pide una contraseña ni pone credenciales en una URL. Las operaciones de Git tienen un tiempo de espera de 180 segundos.
:::

## Paso 1: Abre el panel de Git

Haz clic en **Seleccionar repositorio** en la barra de estado, o elige **Ver → Repositorio Git**. El panel lateral derecho cambia a **Repositorio Git**.

Sin repositorio, el panel ofrece **Abrir repositorio**, **Clonar…** y **Crear repositorio Git…**, con la indicación **Abre una carpeta de confianza con SQL.** Las mismas acciones están en el menú **Git**.

## Paso 2a: Crea un repositorio nuevo

1. Haz clic en **Crear repositorio Git…** (o en **Git → Crear repositorio Git…**).
2. El diálogo dice **Elige una carpeta para iniciar con git init.** Haz clic en **Elegir** y selecciona una carpeta vacía, por ejemplo `sql-scripts` en tus documentos.

**Deberías ver** el nombre de la carpeta en negrita, la rama actual debajo, tres botones, **Confirmar**, **Pull** y **Push**, y **Archivos SQL · 0**. La barra de estado muestra ahora `sql-scripts · <rama>` en lugar de **Seleccionar repositorio**.

![El panel de Git con un repositorio, su rama, los botones Confirmar, Pull y Push y la lista de archivos SQL](/screenshots/es/git-panel.png)

Un repositorio que SQL Studio crea aquí no contiene nada de terceros, así que nunca pregunta si confiar en él.

## Paso 2b: O clona un repositorio existente

1. Haz clic en **Clonar…** (o en **Git → Clonar repositorio…**).
2. Escribe una URL HTTPS como `https://github.com/<owner>/<repository>.git` en **HTTPS URL**. El diálogo **Clonar repositorio** indica: **Elige la carpeta de destino. Git gestiona el acceso.**
3. Haz clic en **Siguiente** y elige la carpeta **padre**. Git clona en una subcarpeta nueva con el nombre del repositorio.

La URL debe empezar por `https://` y no puede contener usuario, contraseña, consulta ni fragmento. La subcarpeta de destino todavía no debe existir. Un repositorio que clonas aquí tampoco necesita la pregunta de confianza.

## Paso 3: Guarda una pestaña en el repositorio

1. Abre una pestaña de consulta nueva y escribe un script que quieras conservar, por ejemplo el informe de [Crear un informe con el ejemplo](/es/tutorials/sample-report):

   ```sql
   SELECT City,
          COUNT(*)             AS Orders,
          ROUND(SUM(Total), 2) AS Revenue
   FROM Sales
   WHERE Status = 'Delivered'
   GROUP BY City
   ORDER BY Revenue DESC, City;
   ```

2. Pulsa **Ctrl+S** (**Archivo → Guardar como…**). Mientras hay un repositorio abierto, el diálogo de guardar empieza en su carpeta. Guarda el archivo como `reports/revenue-by-city.sql` (si quieres, crea la carpeta `reports` desde el diálogo).

**Deberías ver** **Archivo guardado** en la barra de estado, la pestaña renombrada a `revenue-by-city.sql` y el archivo en **Archivos SQL** con el estado `??`: Git todavía no lo sigue. Haz clic en el icono de actualizar de la parte de arriba del panel si la lista no se actualizó.

## Paso 4: Confirma la pestaña

Haz clic en **Confirmar** (**Git → Confirmar script actual…**). El diálogo **Confirmar script actual** muestra la ruta del archivo y pide un **Mensaje**: *Confirma solo el archivo SQL guardado que se indica.*

Escribe `Add revenue by city report` y haz clic en **Confirmar**.

SQL Studio ejecuta `git add -- <archivo>` y después `git commit --only -m <mensaje> -- <archivo>`. Solo se confirma este archivo, aunque otros archivos del repositorio tengan cambios o estén preparados.

**Deberías ver** **Repositorio actualizado** en la parte de abajo del panel y el archivo sin código de estado en la lista. Los archivos con cambios aparecen primero, así que los confirmados bajan.

::: warning Guarda antes de confirmar
**Confirmar** confirma el archivo que hay en el disco. Si la pestaña tiene ediciones sin guardar o nunca se guardó, SQL Studio dice **Primero guarda la pestaña en el repositorio.** y no abre nada. Se rechaza un archivo fuera del repositorio, o uno cuyo nombre no termina en `.sql`.
:::

## Paso 5: Conecta un remoto llamado origin

Si clonaste el repositorio, `origin` ya existe: salta al paso 6.

1. Crea un repositorio vacío en tu servicio Git.
2. Elige **Git → Conectar remoto…**. El diálogo **Conectar remoto** dice: *Agrega origin al repositorio y conserva los remotos existentes.*
3. Pega la URL HTTPS y haz clic en **Conectar**.

SQL Studio ejecuta `git remote add origin <url>`. Se aplican las mismas reglas de URL que al clonar.

## Paso 6: Haz push

Haz clic en **Push**. El diálogo **Hacer push** dice *Publica la rama actual y sus commits en origin.* y nombra el destino como `<rama> → <host>`, sin credenciales. Cuando `origin` publica en más de una URL, las lista todas, empezando por el número, por ejemplo `2 destinos: …`.

Haz clic en **Push**. SQL Studio ejecuta `git push --set-upstream origin HEAD`. Puede que tu asistente de credenciales te pida iniciar sesión.

**Deberías ver** **Repositorio actualizado**. Si Git falla, el panel muestra el mensaje de Git, o `Git push failed. Check credentials, permissions and remote.` (este mensaje aparece en inglés) cuando el mensaje original podría contener una URL o un nombre de cuenta.

::: tip Hace falta un remoto llamado origin
**Push** necesita un remoto llamado `origin`. Sin él, SQL Studio muestra `Add a remote named origin.` (en inglés) en lugar de dejar que Git trate la palabra `origin` como la ruta de una carpeta.
:::

## Paso 7: Haz pull

Cuando otra persona publique cambios, haz clic en **Pull**. El diálogo **Hacer pull (fast-forward)** dice *Actualiza los archivos locales. Vuelve a abrir las pestañas.* y nombra de dónde vienen los commits.

SQL Studio ejecuta `git pull --ff-only`. Si tu rama y la remota divergen, Git se niega y no cambia nada: resuélvelo con tus herramientas de Git habituales.

Las pestañas que ya estaban abiertas conservan el texto que tenían. **Vuelve a abrir los scripts después del pull** para ver la versión nueva: haz clic en el archivo en **Archivos SQL**.

## Paso 8: Abre un repositorio que preparó otra persona

Un repositorio puede decirle a Git que ejecute programas mediante sus propios ajustes y hooks, por ejemplo un hook de pre-commit o un `core.hooksPath`. Abrir una carpeta así con herramientas que llaman a Git puede ejecutar esos programas. SQL Studio revisa antes de que Git use el repositorio.

Pruébalo con un ejemplo inofensivo. En una terminal:

```sh
git init trust-demo
cd trust-demo
git config --local core.hooksPath .githooks
```

Luego haz clic en **Abrir repositorio** en SQL Studio y elige la carpeta `trust-demo`.

**Deberías ver** el diálogo **¿Confiar en este repositorio?**: *Sus ajustes o hooks de Git pueden ejecutar programas aquí.*, seguido de lo que encontró SQL Studio, aquí `core.hookspath`. Las listas largas muestran los primeros hallazgos y un recuento como `+3`.

![El diálogo ¿Confiar en este repositorio? con un ajuste del repositorio que puede ejecutar programas](/screenshots/es/git-trust.png)

| Tu elección | Qué pasa |
| --- | --- |
| **Cancelar** | Git no hace nada con el repositorio. El panel dice **No se tocó el repositorio.** |
| **Confiar** | SQL Studio abre el repositorio y recuerda la respuesta hasta que cierres la aplicación. |

SQL Studio también pregunta cuando el repositorio es un clon parcial y cuando su `origin` publica en una carpeta de este equipo (aparece como `remote origin (local)`), porque hacer push allí ejecutaría los hooks de ese repositorio.

::: danger Confía solo en orígenes que conoces
Elige **Confiar** solo para un repositorio cuyo origen conozcas, como el de tu propio equipo. Mientras lee un repositorio, SQL Studio nunca entra en submódulos, nunca descarga objetos que falten y no inicia el monitor del sistema de archivos. Esas protecciones terminan donde Git ejecuta los programas del propio repositorio, que es justo lo que permite **Confiar**.
:::

Cuando termines, borra la carpeta `trust-demo`.

## El menú Git de un vistazo

| Elemento | Acción |
| --- | --- |
| **Seleccionar repositorio…** | Abre una carpeta que contiene un repositorio |
| **Clonar repositorio…** | Clona una URL HTTPS en una carpeta padre |
| **Crear repositorio Git…** | Ejecuta `git init` en una carpeta |
| **Archivos SQL** | Muestra u oculta el panel de Git |
| **Conectar remoto…** | Agrega `origin` |
| **Actualizar estado** | Vuelve a leer la rama y el estado de los archivos |
| **Confirmar script actual…** | Confirma solo el archivo guardado de la pestaña actual |
| **Pull (fast-forward)…** | `git pull --ff-only` |
| **Push…** | Publica la rama actual en `origin` |
| **Cerrar repositorio** | Cierra el repositorio en SQL Studio. La carpeta no se toca. |

## Errores comunes

Los mensajes de error de Git que muestra el panel aparecen en inglés.

| Síntoma | Causa y solución |
| --- | --- |
| `Install Git and make it available on PATH.` | SQL Studio no pudo iniciar `git`. Instálalo y reinicia SQL Studio. |
| `Use an HTTPS clone URL.` o `Use an HTTPS URL without credentials.` | Se rechazan las URL SSH y las URL con usuario o token. Usa una URL `https://` sin más y deja que tu asistente de credenciales inicie sesión. |
| `Destination already exists.` | La carpeta padre ya tiene una subcarpeta con el nombre del repositorio. Elige otra carpeta padre. |
| Un archivo confirmado sigue mostrando cambios | La pestaña tenía ediciones sin guardar después de confirmar. Vuelve a guardar y confirma. |
| El push no pidió nada y falló | SQL Studio ejecuta Git sin terminal, así que Git no puede pedir ahí un usuario ni una contraseña. Configura un asistente de credenciales, inicia sesión una vez desde una terminal y vuelve a hacer push. |
| La lista de archivos solo muestra archivos `.sql` | Es intencionado. El panel lista los archivos SQL seguidos o no seguidos del repositorio, respetando `.gitignore`. |

## Siguientes pasos

- [Trabajar con Git](/es/git) es la referencia del panel y de las reglas de confianza.
- [Seguridad y privacidad](/es/security) explica qué ejecuta SQL Studio en tu equipo.
