use std::{
    env, fs,
    hash::{DefaultHasher, Hasher},
    path::PathBuf,
    process::Command,
};

fn main() {
    if env::var_os("CARGO_CFG_WINDOWS").is_some() {
        const ICON: &str = "assets/app/sql-studio.ico";
        println!("cargo:rerun-if-changed={ICON}");
        // WarpUI loads IDI_ICON (0x101) for both the window and the taskbar.
        winresource::WindowsResource::new()
            .set_icon_with_id(ICON, "257")
            .set("ProductName", "SQL Studio")
            .set("FileDescription", "SQL Studio")
            .compile_for("sql-studio")
            .expect("embed the Windows application icon");
    }

    let mut inputs = DefaultHasher::new();
    for file in [
        "Program.cs",
        "Scripting.cs",
        "Assistant.cs",
        "ChatStream.cs",
        "AgentQuery.cs",
        "AgentSchema.cs",
        "DatabaseTask.cs",
        "TaskQuery.cs",
        "TaskProtocol.cs",
        "TaskChecks.cs",
        "Subscriptions.cs",
        "Sample.cs",
        "Guard.cs",
        "Format.cs",
        "Plans.cs",
        "SqlBridge.csproj",
        "packages.lock.json",
    ] {
        println!("cargo:rerun-if-changed=driver/{file}");
        inputs.write(&fs::read(format!("driver/{file}")).expect("archivo del controlador"));
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR de Cargo"));
    let target = out
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
        .and_then(std::path::Path::parent)
        .expect("directorio de perfil de Cargo");
    // Cargo y Clippy pueden usar distintos OUT_DIR para el mismo perfil.
    // En Windows la DLL está bloqueada mientras el cliente tiene sesiones abiertas.
    let destination = target.join("driver");
    println!(
        "cargo:rustc-env=SQL_STUDIO_TEST_DRIVER={}",
        destination.display()
    );
    let stamp = destination.join(".inputs");
    let version = inputs.finish().to_string();
    if fs::read_to_string(&stamp).is_ok_and(|v| v == version)
        && destination.join("SqlBridge.dll").is_file()
        && destination.join("SqlBridge.runtimeconfig.json").is_file()
    {
        return;
    }
    let status = Command::new("dotnet")
        .args([
            "publish",
            "driver/SqlBridge.csproj",
            "-c",
            "Release",
            "-p:RestoreLockedMode=true",
            "--nologo",
            "-o",
        ])
        .arg(&destination)
        .status()
        .expect("Instala el SDK de .NET 10 o superior para compilar el controlador SQL");
    assert!(status.success(), "Falló la publicación del controlador SQL");
    fs::write(stamp, version).expect("guardar versión del controlador");
}
