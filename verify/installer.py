"""Build an isolated copy and test installation without touching the real Start menu."""
from pathlib import Path
import ctypes
from ctypes import wintypes
import os
import re
import shutil
import subprocess
import tempfile
import time
import tomllib
import uuid
import winreg
import zipfile

root = Path(__file__).resolve().parents[1]
compiler = shutil.which("makensis.exe") or Path(os.environ["ProgramFiles(x86)"])/"NSIS/makensis.exe"
with (root/"rune/Cargo.toml").open("rb") as manifest:
    version = tomllib.load(manifest)["package"]["version"]
pe_version = re.fullmatch(r"([0-9]+\.[0-9]+\.[0-9]+)(?:[-+].+)?", version)[1] + ".0"
kernel = ctypes.WinDLL("kernel32", use_last_error=True)
kernel.CreateFileW.argtypes = [
    wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
    wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE,
]
kernel.CreateFileW.restype = wintypes.HANDLE
kernel.CloseHandle.argtypes = [wintypes.HANDLE]
key = uuid.uuid4().hex
reg = "Software\\OpenIslandTests\\"+key
with tempfile.TemporaryDirectory(prefix="OpenIsland setup ") as tmp:
    base = Path(tmp)
    payload = root/".release/rune-win-x64"
    portable = root/"site/downloads/OpenIsland-win-x64.zip"
    if portable.is_file():
        payload = base/"payload"
        with zipfile.ZipFile(portable) as archive:
            archive.extractall(payload)
    subprocess.run([compiler, "/V2", f"/DVERSION={version}", f"/DPE_VERSION={pe_version}",
                    f"/DPAYLOAD={payload}", "/DTESTROOT="+tmp, "/DTESTID="+key,
                    root/"installer/setup.nsi"], check=True)
    exe = base/"OpenIsland-Test.exe"
    folder = base/"Programs/OpenIsland"
    link = base/"Desktop/OpenIsland.lnk"
    start = base/"Start Menu/OpenIsland.lnk"
    app = folder/"OpenIsland.exe"
    remove = folder/"Uninstall.exe"
    def install(desktop=None):
        args = [exe, "/S"]
        if desktop is not None:
            args.append(f"/DESKTOP={int(desktop)}")
        result = subprocess.run(args, timeout=30)
        return result.returncode
    assert install(False) == 0
    assert not link.exists()
    assert install(True) == 0
    assert app.read_bytes() == (payload/"OpenIsland.exe").read_bytes()
    assert link.is_file() and start.is_file() and remove.is_file()
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, reg) as entry:
        assert winreg.QueryValueEx(entry, "InstallLocation")[0] == str(folder)
        assert winreg.QueryValueEx(entry, "DisplayVersion")[0] == version
    extra = folder/"user-file.txt"
    extra.write_text("keep")
    for executable in (app, folder/"oi.exe"):
        handle = kernel.CreateFileW(str(executable), 0x80000000, 1, None, 3, 0, None)
        if handle == ctypes.c_void_p(-1).value:
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            assert install(False) == 2
            engine = base / "RemoveEngine.exe"
            engine.write_bytes(remove.read_bytes())
            # NSIS expects the last _?= argument without quotes, even with spaces.
            result = subprocess.run(f'"{engine}" /S _?={folder}', timeout=20)
            assert result.returncode == 2
            assert app.exists() and remove.exists() and start.exists() and link.exists()
        finally:
            kernel.CloseHandle(handle)
    for shortcut in (link, start):
        with shortcut.open("ab") as file:
            file.write(b"Test customization")
    shortcuts = {shortcut: shortcut.read_bytes() for shortcut in (link, start)}
    assert install() == 0
    assert install(True) == 0
    assert all(shortcut.read_bytes() == content for shortcut, content in shortcuts.items())
    start.unlink()
    assert install() == 0
    assert not start.exists()
    assert install(False) == 0
    assert not link.exists() and extra.read_text()=="keep"
    subprocess.run([remove, "/S"], check=True, timeout=20)
    # NSIS relaunches its uninstaller from a temporary directory.
    deadline = time.monotonic() + 15
    while remove.exists() and time.monotonic() < deadline:
        time.sleep(.1)
    assert not app.exists() and not start.exists() and extra.read_text()=="keep"
    try:
        winreg.OpenKey(winreg.HKEY_CURRENT_USER, reg)
    except FileNotFoundError:
        pass
    else:
        raise AssertionError("Uninstall registration remains")
    print("PASS: install, links, locks on both executables, shortcut preservation, uninstall, preserved user file")
