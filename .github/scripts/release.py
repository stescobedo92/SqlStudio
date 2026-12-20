"""Validate the Cargo version and assemble native archives on their target hosts."""

import errno
import json
import os
import platform
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile
from pathlib import Path

APP_ID = "com.stescobedo92.sqlstudio"
ICON = Path("assets/app/sql-studio.png")


def version():
    # Let Cargo parse SemVer, including identifiers in pre-release versions.
    manifest = subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"]
    )
    package = json.loads(manifest)["packages"][0]
    value = package["version"]
    tag = "v" + value
    if os.environ.get("GITHUB_REF_TYPE") == "tag" and os.environ["GITHUB_REF_NAME"] != tag:
        raise SystemExit(f"Expected the Git tag {tag} for this Cargo.toml")
    return value


def copy_docs(destination):
    for path in [
        "README.md", ICON, ICON.with_suffix(".svg"), "docs/studio.png", "docs/dark.png", "docs/json.png", "docs/assistant.png",
        "docs/sign-in.png", "docs/history.png",
        "docs/WarpUI-LICENSE-MIT.txt", "assets/icons/LICENSE",
    ]:
        (destination / path).parent.mkdir(exist_ok=True, parents=True)
        shutil.copy2(path, destination / path)


def check_client(binary, env=None):
    subprocess.run([binary.resolve(), "--check-package"], check=True, env=env, timeout=60)
    print("Verified packaged authentication providers and SQLite sample query")


def build_mac_app(root, binary, arch, value):
    app = root / "image/SQL Studio.app"
    contents = app / "Contents"
    resources = contents / "Resources"
    resources.mkdir(parents=True)
    copy_docs(resources / "Documentation")
    (contents / "MacOS").mkdir()
    shutil.copy2(binary, contents / "MacOS" / binary.name)
    version_number = value.split("-")[0].split("+")[0]
    info = {
        "CFBundleName": "SQL Studio",
        "CFBundleExecutable": binary.name,
        "CFBundleIdentifier": APP_ID,
        "CFBundleIconFile": "sql-studio.icns",
        "CFBundleVersion": version_number,
        "CFBundleShortVersionString": version_number,
        "CFBundlePackageType": "APPL",
        "LSMinimumSystemVersion": os.environ["MACOSX_DEPLOYMENT_TARGET"],
        "NSHighResolutionCapable": True,
    }
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    shutil.copy2(ICON.with_suffix(".icns"), resources / info["CFBundleIconFile"])

    driver = resources / "driver"
    subprocess.run([
        "dotnet", "publish", "driver/SqlBridge.csproj", "-c", "Release", "-r", f"osx-{arch}",
        "--self-contained", "true", "-p:RestoreLockedMode=true", "-p:DebugType=None",
        "--nologo", "-o", driver.resolve(),
    ], check=True)
    config = json.loads((driver / "SqlBridge.runtimeconfig.json").read_bytes())
    frameworks = config["runtimeOptions"].get("includedFrameworks", [])
    if not any(f["name"] == "Microsoft.NETCore.App" for f in frameworks):
        raise SystemExit("The macOS driver must include its own .NET runtime")

    # Preserve valid library signatures. Only the .NET host needs the JIT entitlement.
    for native in [*driver.glob("*.dylib"), *driver.glob("createdump")]:
        if subprocess.run(["codesign", "--verify", native], stderr=subprocess.DEVNULL).returncode:
            subprocess.run(["codesign", "--force", "--sign", "-", native], check=True)
    entitlements = root / "driver-entitlements.plist"
    entitlements.write_bytes(plistlib.dumps({"com.apple.security.cs.allow-jit": True}))
    subprocess.run([
        "codesign", "--force", "--sign", "-", "--identifier", f"{APP_ID}.SqlBridge",
        "--entitlements", entitlements, driver / "SqlBridge",
    ], check=True)
    subprocess.run(["codesign", "--force", "--sign", "-", app], check=True)
    return app


def detach_dmg(mount):
    # The read-only volume can stay busy briefly after ditto finishes.
    # Never force an eject or hide a persistent detach failure.
    for delay in (0, 1, 2, 4, 8):
        if delay:
            time.sleep(delay)
        result = subprocess.run(["hdiutil", "detach", mount])
        if result.returncode != errno.EBUSY:
            break
    result.check_returncode()


def resource_busy(returncode, output):
    """Whether a failed hdiutil create only found a resource busy, so a retry may pass.

    >>> resource_busy(1, "hdiutil: create failed - Resource busy\\n")
    True
    >>> resource_busy(1, "hdiutil: create failed - No space left on device\\n")
    False
    >>> resource_busy(0, "Resource busy")
    False
    """
    return returncode != 0 and "Resource busy" in output


def create_dmg(source, archive):
    # A runner once failed with "hdiutil: create failed - Resource busy", and the
    # same step passed when re-run. Retry only that failure; -ov lets a retry
    # overwrite a partial image.
    command = [
        "hdiutil", "create", "-ov", "-volname", "SQL Studio", "-fs", "HFS+",
        "-srcfolder", source, "-format", "UDZO", archive,
    ]
    for delay in (0, 1, 2, 4, 8):
        if delay:
            print(f"hdiutil create found a resource busy. Retrying in {delay} s.", flush=True)
            time.sleep(delay)
        result = subprocess.run(
            command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace"
        )
        print(result.stdout, end="", flush=True)
        if not resource_busy(result.returncode, result.stdout):
            break
    result.check_returncode()


def macos_dmg(root, binary, arch, value, archive):
    app = build_mac_app(root, binary, arch, value)
    source = app.parent
    (source / "Applications").symlink_to("/Applications", target_is_directory=True)
    create_dmg(source, archive)
    subprocess.run(["hdiutil", "verify", archive], check=True)

    # Reproduce dragging the app to a separate folder and ejecting the disk.
    mount = root / "mounted"
    mount.mkdir()
    installed = root / "Test Applications" / app.name
    installed.parent.mkdir()
    subprocess.run([
        "hdiutil", "attach", "-readonly", "-nobrowse", "-mountpoint", mount, archive,
    ], check=True)
    try:
        if (mount / "Applications").readlink() != Path("/Applications"):
            raise SystemExit("The disk image is missing the Applications shortcut")
        subprocess.run(["ditto", mount / app.name, installed], check=True)
    finally:
        detach_dmg(mount)

    subprocess.run(["codesign", "--verify", "--deep", "--strict", installed], check=True)
    helper = installed / "Contents/Resources/driver/SqlBridge"
    subprocess.run(["codesign", "--verify", "--strict", helper], check=True)
    # Finder does not inherit a developer shell or the runner's dotnet installation.
    env = {k: v for k, v in os.environ.items() if not k.startswith("DOTNET_")}
    env["PATH"] = "/usr/bin:/bin:/usr/sbin:/sbin"
    check_client(installed / "Contents/MacOS" / binary.name, env)


def package_archive(stage, base, dist, system, executable):
    name = stage.name
    copy_docs(stage)
    shutil.copy2(base / executable, stage / executable)
    shutil.copytree(
        base / "driver", stage / "driver", ignore=shutil.ignore_patterns("*.pdb", ".inputs")
    )
    check_client(stage / executable)
    if system == "linux":
        desktop = stage / "share/applications" / f"{APP_ID}.desktop"
        icon = stage / "share/icons/hicolor/512x512/apps" / f"{APP_ID}.png"
        desktop.parent.mkdir(parents=True)
        icon.parent.mkdir(parents=True)
        shutil.copy2(Path("assets/linux") / desktop.name, desktop)
        shutil.copy2(ICON, icon)
        subprocess.run(["desktop-file-validate", desktop], check=True)
        archive = dist / f"{name}.tar.gz"
        with tarfile.open(archive, "w:gz") as output:
            output.add(stage, arcname=name)
        with tarfile.open(archive) as check:
            if not check.getmember(f"{name}/{executable}").mode & 0o111:
                raise SystemExit("Missing executable bit")
    else:
        archive = dist / f"{name}.zip"
        shutil.make_archive(str(dist / name), "zip", stage.parent, name)
        with zipfile.ZipFile(archive) as check:
            if check.testzip() or f"{name}/{executable}" not in check.namelist():
                raise SystemExit("Invalid ZIP archive")
    return archive


def package(target, value):
    system = {"Windows": "windows", "Darwin": "macos", "Linux": "linux"}[platform.system()]
    arch = {"amd64": "x64", "x86_64": "x64", "aarch64": "arm64", "arm64": "arm64"}[
        platform.machine().lower()
    ]
    if target != f"{system}-{arch}":
        raise SystemExit(f"Runner architecture does not match {target}")

    output = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
    base = output / "release"
    dist = output / "dist"
    dist.mkdir(exist_ok=True)
    name = f"sql-studio-v{value}-{target}"
    with tempfile.TemporaryDirectory() as temp:
        if system == "macos":
            archive = dist / f"{name}.dmg"
            macos_dmg(Path(temp), base / "sql-studio", arch, value, archive)
        else:
            executable = "sql-studio.exe" if system == "windows" else "sql-studio"
            archive = package_archive(Path(temp) / name, base, dist, system, executable)
    print(f"Verified {archive}")
    if "GITHUB_OUTPUT" in os.environ:
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as outputs:
            print(f"archive={archive.as_posix()}", file=outputs)


if __name__ == "__main__":
    value = version()
    if sys.argv[1:] == ["version"]:
        print(f"v{value}")
        if "GITHUB_OUTPUT" in os.environ:
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
                print(f"tag=v{value}", file=output)
    elif len(sys.argv) == 3 and sys.argv[1] == "package":
        package(sys.argv[2], value)
    else:
        raise SystemExit("Expected 'version' or 'package <platform>-<arch>'")
