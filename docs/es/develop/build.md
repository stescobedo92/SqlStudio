---
title: Compilar desde el código
description: Compila SQL Studio desde el código en Windows, macOS y Linux. Requisitos por plataforma, el compilador fijado en rust-toolchain.toml, los comandos de cargo, cómo build.rs publica el controlador de .NET y cómo armar un paquete igual que el flujo de publicación.
---

# Compilar desde el código

SQL Studio se compila con Cargo. Un script de compilación publica el controlador de .NET junto al binario de Rust, así que un solo `cargo build` te deja una app completa y lista para ejecutar.

## Requisitos

### En todas las plataformas

| Herramienta | Para qué |
| --- | --- |
| [rustup](https://rustup.rs/) | Instala exactamente el compilador de Rust que fija `rust-toolchain.toml`, con `rustfmt` y `clippy`. |
| [Git](https://git-scm.com/) | Clona el repositorio y la revisión fijada de WarpUI. |
| Una cadena de herramientas nativa de C/C++ | Compila dependencias nativas de WarpUI. |
| [SDK de .NET 10](https://dotnet.microsoft.com/download/dotnet/10.0) o posterior | `build.rs` ejecuta `dotnet publish` para el controlador. El SDK incluye el runtime que la app necesita para arrancar el controlador. |

El archivo de toolchain fija un único compilador para las compilaciones locales, la CI y los paquetes publicados:

```toml
[toolchain]
channel = "1.99.1"
profile = "minimal"
components = ["rustfmt", "clippy"]
```

Ejecuta `rustup toolchain install` en la carpeta del repositorio para instalar esa versión, igual que hace el flujo de publicación. Dependabot propone cada versión nueva como un cambio que se revisa.

### Windows

- Visual Studio C++ Build Tools, con el Windows SDK.
- libclang.

El flujo de publicación compila en runners `windows-2025`.

### macOS

- Xcode con las herramientas de Metal. Si `xcrun -sdk macosx metal --version` falla, descarga la cadena de herramientas de Metal con `xcodebuild -downloadComponent MetalToolchain`, como hace el flujo.
- Fija el destino de despliegue en macOS 14:

  ```sh
  export MACOSX_DEPLOYMENT_TARGET=14.0
  ```

El flujo compila en runners `macos-15` (Apple silicon) y `macos-15-intel`.

### Linux

El flujo de publicación apunta a Ubuntu 24.04 e instala estos paquetes:

```sh
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  clang libclang-dev pkgconf libfontconfig-dev libfreetype-dev \
  libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libwayland-dev libxkbcommon-dev libssl-dev libdbus-1-dev \
  fonts-dejavu-core desktop-file-utils
```

`fonts-dejavu-core` le da a la app una fuente monoespaciada en tiempo de ejecución, y `desktop-file-utils` solo hace falta para validar el archivo `.desktop` cuando armas un paquete.

## Clonar y compilar

```sh
git clone https://github.com/stescobedo92/SqlStudio.git
cd SqlStudio
cargo run --locked
```

`cargo run` compila un binario de depuración y lo arranca. Estos son los comandos que usa el proyecto:

| Comando | Propósito |
| --- | --- |
| `cargo run --locked` | Compilar y arrancar una versión de depuración |
| `cargo build --release --locked` | Compilar un binario optimizado en `target/release` |
| `cargo fmt --check` | Comprobar el formato, como hace la CI |
| `cargo clippy --locked --all-targets -- -D warnings` | Analizar el código tratando las advertencias como errores |
| `cargo test --locked --all-targets` | Pruebas unitarias y comprobaciones del controlador. Consulta [Pruebas](/es/develop/testing). |

`--locked` hace que Cargo use exactamente las versiones de `Cargo.lock` y falle en lugar de actualizarlo.

Después de `cargo build --release --locked`, la app queda así:

```text
target/release/
├── sql-studio            (sql-studio.exe en Windows)
└── driver/
    ├── SqlBridge.dll
    ├── SqlBridge.runtimeconfig.json
    └── … las dependencias del controlador
```

Deja `driver` junto al ejecutable cuando copies la compilación a otro sitio.

## Cómo publica build.rs el controlador

[`build.rs`](https://github.com/stescobedo92/SqlStudio/blob/master/build.rs) se ejecuta antes de compilar el código de Rust:

1. **En Windows**, incrusta `assets/app/sql-studio.ico` como recurso 257, el icono que WarpUI carga para la ventana y la barra de tareas, con el nombre de producto **SQL Studio**.
2. Calcula un hash de las entradas del controlador: cada archivo `.cs` del controlador, `SqlBridge.csproj` y `packages.lock.json`. Cargo vuelve a ejecutar el script cuando cambia cualquiera de ellos.
3. Busca la carpeta del perfil, como `target/debug` o `target/release`, y compara el hash con `driver/.inputs` dentro de ella. Si el hash coincide y existen `SqlBridge.dll` y `SqlBridge.runtimeconfig.json`, se detiene: el controlador está al día.
4. Si no, ejecuta:

   ```sh
   dotnet publish driver/SqlBridge.csproj -c Release -p:RestoreLockedMode=true --nologo -o target/<profile>/driver
   ```

   y escribe el hash nuevo en `driver/.inputs`.
5. Exporta la carpeta del controlador a las pruebas como `SQL_STUDIO_TEST_DRIVER`, para que `cargo test` use el controlador que acaba de publicar.

El controlador apunta a `net10.0` con `RollForward` en `Major`, así que un runtime de .NET de una versión mayor más nueva también lo ejecuta. `RestoreLockedMode=true` hace que la restauración falle en lugar de desviarse de [`driver/packages.lock.json`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/packages.lock.json), y [`driver/nuget.config`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/nuget.config) restaura solo desde nuget.org.

::: warning Windows bloquea el controlador mientras se ejecuta
Mientras SQL Studio tiene sesiones abiertas, Windows mantiene bloqueado `SqlBridge.dll` y `dotnet publish` no puede reemplazarlo. Cierra las ventanas de SQL Studio en ejecución antes de recompilar tras cambiar archivos del controlador.
:::

::: info Si falta dotnet
El script de compilación se detiene con un mensaje que te pide instalar el SDK de .NET 10 o posterior para compilar el controlador SQL. Instálalo y vuelve a compilar.
:::

## Comprobar una compilación sin pantalla

El cliente tiene una autocomprobación de empaquetado que no necesita ventana, credenciales ni servidor:

```sh
target/release/sql-studio --check-package
```

Ejecuta las comprobaciones sin conexión del controlador (`--check-auth`), abre el ejemplo SQLite por la ruta real del cliente al controlador y comprueba que `SELECT COUNT(*) FROM main.Sales;` devuelve `60`. El flujo de publicación la ejecuta en cada paquete.

## Armar un paquete igual que el flujo de publicación

[`.github/scripts/release.py`](https://github.com/stescobedo92/SqlStudio/blob/master/.github/scripts/release.py) genera los mismos archivos que la CI, solo en el sistema que corresponde:

```sh
cargo build --release --locked
python .github/scripts/release.py package windows-x64   # o linux-x64, macos-arm64, macos-x64
```

| Destino | Qué hace el script | Resultado en `target/dist` |
| --- | --- | --- |
| `windows-x64` | Copia el ejecutable, la carpeta `driver` sin archivos `.pdb`, el README, las capturas y las licencias; ejecuta `--check-package`; comprime la carpeta en ZIP y comprueba el archivo | `sql-studio-v<version>-windows-x64.zip` |
| `linux-x64` | Lo mismo, más `share/applications/com.stescobedo92.sqlstudio.desktop` y un icono de 512 px, validados con `desktop-file-validate`; comprueba el bit de ejecución | `sql-studio-v<version>-linux-x64.tar.gz` |
| `macos-arm64`, `macos-x64` | Arma `SQL Studio.app` con un controlador autocontenido para la arquitectura, lo firma ad hoc (el host del controlador con el entitlement de JIT), crea un DMG, lo monta, copia la app fuera, verifica las firmas y ejecuta `--check-package` con un entorno limpio | `sql-studio-v<version>-macos-<arch>.dmg` |

El script lee la versión de `Cargo.toml` con `cargo metadata`. Respeta `CARGO_TARGET_DIR`.

## Actualizar el icono de la aplicación

El original es [`assets/app/sql-studio.svg`](https://github.com/stescobedo92/SqlStudio/blob/master/assets/app/sql-studio.svg). Después de cambiarlo:

```sh
npx --package=@tauri-apps/cli@2.13.1 tauri icon assets/app/sql-studio.svg --output target/sql-studio-icons
```

Copia `icon.png`, `icon.ico` e `icon.icns` a `assets/app/` con el nombre base `sql-studio`. Las compilaciones normales usan esos archivos directamente.

## Problemas habituales

| Síntoma | Solución |
| --- | --- |
| La compilación falla en una dependencia nativa en Windows | Instala las C++ Build Tools, el Windows SDK y libclang, y compila desde una consola de desarrollador. |
| Falla la compilación de shaders de Metal en macOS | Instala Xcode con las herramientas de Metal o ejecuta `xcodebuild -downloadComponent MetalToolchain`. |
| `dotnet publish` falla por un archivo bloqueado en Windows | Cierra SQL Studio y vuelve a compilar. |
| Errores de `RestoreLockedMode` | Un paquete NuGet cambió sin su archivo de bloqueo. Restaura con el archivo de bloqueo del repositorio o actualiza ambos a la vez. |
| La app arranca pero no puede abrir una conexión | Falta la carpeta `driver` junto al ejecutable o el runtime de .NET no puede arrancar. Ejecuta `--check-package` para ver el error. |
