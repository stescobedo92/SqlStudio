---
title: Instalar SQL Studio
description: Descarga, verifica e instala SQL Studio en Windows, macOS y Linux, y después actualízalo o desinstálalo.
---

# Instalar SQL Studio

SQL Studio se distribuye como un ZIP para Windows, una imagen de disco para cada arquitectura de Mac y un tar.gz para Linux. Esta página explica cómo elegir el paquete correcto, comprobar que es el archivo que publicó el proyecto, instalarlo y, más adelante, actualizarlo o eliminarlo.

**Lo que aprenderás**

- Qué paquete y qué entorno de ejecución necesita cada sistema.
- Cómo verificar una descarga con `SHA256SUMS` y con una atestación de procedencia de compilación.
- Cómo instalar, actualizar y desinstalar en cada plataforma.

## Requisitos

| Sistema | Sufijo del paquete | Entorno de ejecución |
| --- | --- | --- |
| Windows x64 | `windows-x64.zip` | [Runtime de .NET 10](https://dotnet.microsoft.com/download/dotnet/10.0) o una versión principal posterior |
| macOS 14 o posterior, Apple silicon | `macos-arm64.dmg` | Incluido en la imagen de disco |
| macOS 14 o posterior, Intel | `macos-x64.dmg` | Incluido en la imagen de disco |
| Linux x64 (compilado para Ubuntu 24.04) | `linux-x64.tar.gz` | Runtime de .NET 10 o posterior, fontconfig y una fuente monoespaciada como DejaVu Sans Mono |

Para ver qué runtimes de .NET tienes en Windows o Linux, ejecuta:

```sh
dotnet --list-runtimes
```

Busca una línea que empiece por `Microsoft.NETCore.App 10.` o por una versión principal mayor.

## Descargar

Abre la [última versión](https://github.com/stescobedo92/SqlStudio/releases/latest) en GitHub. Cada versión trae cuatro paquetes y un archivo de sumas de comprobación. Los nombres siguen este patrón, donde `v0.7.1` es la etiqueta de la versión:

| Archivo | Para |
| --- | --- |
| `sql-studio-v0.7.1-windows-x64.zip` | Windows x64 |
| `sql-studio-v0.7.1-macos-arm64.dmg` | Mac con chip de Apple |
| `sql-studio-v0.7.1-macos-x64.dmg` | Mac con procesador Intel |
| `sql-studio-v0.7.1-linux-x64.tar.gz` | Linux x64 |
| `SHA256SUMS` | Resúmenes SHA-256 de los cuatro paquetes |

::: tip ¿Qué Mac tengo?
Abre **menú Apple → Acerca de este Mac**. Con un chip de Apple (M1, M2 y posteriores) necesitas `macos-arm64.dmg`. Con un procesador Intel necesitas `macos-x64.dmg`.
:::

## Verificar la descarga

La verificación lleva un minuto y confirma que nadie modificó el archivo por el camino.

### Comparar el resumen SHA-256

Descarga `SHA256SUMS` de la misma versión y compara el resumen de tu archivo con la línea que lo nombra.

::: code-group

```powershell [Windows]
Get-FileHash .\sql-studio-v0.7.1-windows-x64.zip -Algorithm SHA256
```

```sh [macOS]
shasum -a 256 ~/Downloads/sql-studio-v*-macos-*.dmg
```

```sh [Linux]
sha256sum --check --ignore-missing SHA256SUMS
```

:::

En Windows y macOS, compara el resumen que aparece con la línea correspondiente de `SHA256SUMS`. En Linux, ejecuta el comando en la carpeta que contiene ambos archivos: muestra `OK` junto a cada paquete que encuentra.

### Comprobar la atestación de procedencia

Las versiones posteriores a v0.6.1 incluyen además una atestación de procedencia de compilación. Demuestra que el flujo de publicación de este repositorio compiló el archivo. Con la [CLI de GitHub](https://cli.github.com/) instalada y con la sesión iniciada, ejecuta:

```sh
gh attestation verify sql-studio-v0.7.1-linux-x64.tar.gz --repo stescobedo92/SqlStudio
```

Cambia el nombre por el del paquete que descargaste. El comando falla si el archivo no lo compiló el flujo de este repositorio. Los paquetes publicados se compilan a partir del código etiquetado, sin caché de compilación, y un aviso de seguridad conocido en una dependencia de Rust detiene la publicación.

::: warning Atención
Detente si un resumen no coincide o si falla la comprobación de la atestación. Vuelve a descargar el paquete desde la página de la versión en lugar de abrirlo.
:::

## Instalar en Windows

1. Instala el [runtime de .NET 10](https://dotnet.microsoft.com/download/dotnet/10.0) si `dotnet --list-runtimes` no lo muestra.
2. Haz clic derecho en el ZIP y elige **Extraer todo**. Extrae el archivo **completo** en una carpeta que vayas a conservar, por ejemplo dentro de tu perfil de usuario.
3. Abre la carpeta extraída `sql-studio-v0.7.1-windows-x64` y ejecuta `sql-studio.exe`.

La carpeta contiene `sql-studio.exe`, la carpeta `driver` y el README con sus imágenes. SQL Studio inicia el controlador con el comando `dotnet`, así que el runtime debe estar en tu `PATH`.

::: warning Conserva la carpeta driver
Mantén siempre la carpeta `driver` junto a `sql-studio.exe`. Si ejecutas el programa desde dentro del ZIP, o copias solo el ejecutable a otra carpeta, la aplicación se queda sin su controlador de base de datos.
:::

El ejecutable de Windows no tiene firma de editor. Windows puede mostrar un aviso antes del primer inicio. Comprueba antes el resumen y continúa solo con un archivo que hayas verificado.

## Instalar en macOS

1. Abre la imagen de disco que descargaste.
2. Arrastra **SQL Studio** a **Aplicaciones**.
3. Expulsa la imagen de disco.
4. Abre **SQL Studio** desde **Aplicaciones**.

Los paquetes para Mac incluyen el controlador de base de datos y .NET, así que no tienes que instalar nada más.

### Primer inicio y Abrir igualmente

SQL Studio usa una firma ad hoc y no tiene firma de Apple Developer ID ni notarización. Gatekeeper puede decir que Apple no pudo verificar la app, aunque el resumen coincida.

Si confías en el origen y el resumen coincide:

1. Intenta abrir la copia instalada en **Aplicaciones**.
2. Cuando aparezca el aviso de verificación, ciérralo.
3. Abre enseguida **Ajustes del Sistema → Privacidad y seguridad** y busca SQL Studio en la sección **Seguridad**. Elige **Abrir** y después **Abrir igualmente**. Algunas versiones de macOS muestran **Abrir igualmente** directamente.

Apple documenta [esta excepción](https://support.apple.com/es-es/guide/mac-help/mh40616/mac) y el margen de aproximadamente una hora tras un intento de apertura durante el que el botón sigue disponible.

::: danger Peligro
Detente si el resumen no coincide, si macOS dice que la app está dañada o que dañará tu ordenador. Apple describe los [distintos avisos y restricciones](https://support.apple.com/es-es/102445). En un Mac gestionado en el que el botón no aparece tras un intento reciente, pregunta a tu administrador si se permiten excepciones.
:::

## Instalar en Linux

La versión de Linux está compilada para Ubuntu 24.04 y necesita una sesión de escritorio gráfica.

1. Instala el runtime de .NET 10 o una versión principal posterior, fontconfig y una fuente monoespaciada como DejaVu Sans Mono. En Ubuntu, los paquetes de fuentes son:

   ```sh
   sudo apt install fontconfig fonts-dejavu-core
   ```

   Sigue las [instrucciones de Microsoft](https://dotnet.microsoft.com/download/dotnet/10.0) para instalar el runtime de .NET en tu distribución.

2. Extrae el archivo completo en una carpeta que vayas a conservar:

   ```sh
   tar -xzf sql-studio-v0.7.1-linux-x64.tar.gz
   cd sql-studio-v0.7.1-linux-x64
   ```

3. Inicia SQL Studio desde un escritorio gráfico:

   ```sh
   ./sql-studio
   ```

Las contraseñas de SQL que pidas recordar se guardan en un proveedor de Secret Service, como GNOME Keyring.

### Añadir SQL Studio al menú de aplicaciones

El archivo incluye una entrada de escritorio y un icono de 512 píxeles. Para que SQL Studio aparezca en el menú de aplicaciones y su icono se asocie a las ventanas de X11 y Wayland, deja la carpeta extraída en una ubicación permanente. Después ejecuta estos comandos desde dentro de ella, con `~/.local/bin` en el `PATH` de tu sesión de escritorio:

```sh
data="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$HOME/.local/bin"
ln -s "$PWD/sql-studio" "$HOME/.local/bin/sql-studio"
install -Dm644 share/applications/*.desktop -t "$data/applications"
install -Dm644 share/icons/hicolor/512x512/apps/*.png -t "$data/icons/hicolor/512x512/apps"
```

| Comando | Qué hace |
| --- | --- |
| `ln -s …` | Crea un enlace `sql-studio` en `~/.local/bin`, que es lo que inicia la entrada de escritorio. |
| `install … applications` | Copia `com.stescobedo92.sqlstudio.desktop` a tu carpeta de aplicaciones. |
| `install … apps` | Copia el icono `com.stescobedo92.sqlstudio.png` a tu tema de iconos. |

Si mueves la carpeta extraída, actualiza el enlace simbólico a su nueva ubicación.

## Primer inicio

En el primer inicio SQL Studio se abre en inglés y con el tema claro. El Explorador de objetos muestra **Local sample (SQLite)**, y su consulta de ventas se ejecuta sola para que veas resultados enseguida. Continúa con [Tu primera consulta](/es/guide/first-query).

Para cambiar a español, abre **View** y elige **Español**. El tema oscuro está en **Ver → Tema oscuro**. Ambas opciones se conservan entre sesiones.

## Actualizar SQL Studio

SQL Studio no busca actualizaciones por su cuenta. Sigue la [página de versiones](https://github.com/stescobedo92/SqlStudio/releases) e instala una versión nueva así:

1. Cierra SQL Studio. Si hay una transacción abierta, te pregunta antes si quieres revertirla.
2. Descarga y [verifica](#verificar-la-descarga) el paquete nuevo.
3. Instálalo:
   - **Windows:** extrae el ZIP nuevo en una carpeta nueva y ejecuta su `sql-studio.exe`. Después borra la carpeta anterior. No copies archivos nuevos encima de una carpeta antigua, para que la carpeta `driver` solo contenga archivos de una versión.
   - **macOS:** arrastra el nuevo **SQL Studio** a **Aplicaciones** y elige reemplazar la copia anterior.
   - **Linux:** extrae el archivo nuevo y apunta el enlace hacia él, desde dentro de la carpeta nueva: `ln -sf "$PWD/sql-studio" "$HOME/.local/bin/sql-studio"`.

Tus ajustes, conexiones guardadas, contraseñas guardadas e historiales viven fuera de la carpeta de la aplicación, así que una actualización los conserva.

## Desinstalar SQL Studio

1. **Opcional:** en SQL Studio, haz clic derecho en cada conexión guardada de SQL Server y elige **Eliminar conexión…**. Así también se borra su contraseña guardada del almacén de credenciales.
2. Cierra SQL Studio.
3. Elimina la aplicación:
   - **Windows:** borra la carpeta extraída.
   - **macOS:** mueve **SQL Studio** de **Aplicaciones** a la Papelera.
   - **Linux:** borra la carpeta extraída, el enlace y los archivos de escritorio:

     ```sh
     data="${XDG_DATA_HOME:-$HOME/.local/share}"
     rm "$HOME/.local/bin/sql-studio"
     rm "$data/applications/com.stescobedo92.sqlstudio.desktop"
     rm "$data/icons/hicolor/512x512/apps/com.stescobedo92.sqlstudio.png"
     ```

4. **Opcional:** borra tus datos. SQL Studio guarda estas carpetas por usuario:

| Sistema | Ajustes (`settings.json`) | Conexiones guardadas (`connections.json`) | Historiales (`query-history-v1.bin`, `chat-history-v1.bin`) |
| --- | --- | --- | --- |
| Windows | `%APPDATA%\stescobedo92\SqlStudio\config` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\config` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` |
| macOS | `~/Library/Application Support/com.stescobedo92.SqlStudio` | la misma carpeta | la misma carpeta |
| Linux | `~/.config/sqlstudio` | `~/.config/sqlstudio` | `~/.local/share/sqlstudio` |

En Linux, `$XDG_CONFIG_HOME` y `$XDG_DATA_HOME` sustituyen a `~/.config` y `~/.local/share` cuando están definidas.

El almacén de credenciales del sistema (Administrador de credenciales de Windows, Llavero de macOS o un proveedor de Secret Service en Linux) guarda entradas con el nombre de servicio `com.stescobedo92.sqlstudio`: las contraseñas de SQL guardadas y las claves `query-history-v1` y `chat-history-v1` que cifran los historiales. Bórralas con el gestor de credenciales de tu sistema si ya no las necesitas.

::: warning Atención
Si borras la clave de un historial, su archivo deja de poder leerse. Borra la clave y su archivo a la vez.
:::

## Solución de problemas

| Mensaje o síntoma | Qué hacer |
| --- | --- |
| **No se pudo iniciar .NET 10 o superior** | Instala el runtime de .NET 10 o posterior y comprueba que `dotnet` se ejecuta desde una terminal. |
| **Falta el controlador en** seguido de una ruta | Extrae el archivo completo y mantén la carpeta `driver` junto al ejecutable. |
| **El controlador terminó. Comprueba la instalación de .NET.** | Repara o reinstala el runtime de .NET y vuelve a iniciar SQL Studio. |
| **Falta el controlador integrado. Vuelve a instalar SQL Studio.** (macOS) | Sustituye la app de **Aplicaciones** por una copia nueva de la imagen de disco. |
| No aparece nada en Linux | Inicia `./sql-studio` desde una terminal dentro de una sesión gráfica, e instala fontconfig y una fuente monoespaciada. |
| macOS no deja abrir la app | Sigue [Primer inicio y Abrir igualmente](#primer-inicio-y-abrir-igualmente). |

## Siguientes pasos

- [Ejecuta tu primera consulta](/es/guide/first-query) en el ejemplo local.
- [Conéctate a SQL Server](/es/connect/).
- Lee el [historial de cambios](/es/changelog) para ver qué añadió cada versión.
