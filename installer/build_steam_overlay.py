"""Build the offline Windows preview MSI from a built plugin, helper and pinned runtime."""
import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile
import uuid
import xml.etree.ElementTree as ET
from zipfile import ZIP_DEFLATED, ZipFile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
DIGEST = "a2198ae0b63efd47ffd01010a01e2c75b93cfd525c208848238db914172b21d2"
FILES = {
    "wsock32.dll": "STEAMROOT",
    "millennium/bin/millennium.luavm64.exe": "RuntimeBin",
    "millennium/bin/millennium.crashhandler64.exe": "RuntimeBin",
    "millennium/lib/millennium.hhx64.dll": "RuntimeLib",
    "millennium/lib/millennium.dll": "RuntimeLib",
}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--runtime-license", type=Path, default=ROOT / "installer/Millennium-LICENSE.md")
    for name in ("wix", "runtime", "helper", "plugin"):
        p.add_argument("--" + name, required=True, type=Path)
    args = p.parse_args()
    if hashlib.sha256(args.runtime.read_bytes()).hexdigest() != DIGEST:
        p.error("Expected the official Millennium v3.7.0-beta.2 Windows x86_64 ZIP")
    out = ROOT / "dist"
    out.mkdir(exist_ok=True)
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    base = f"RemotePlayForever-for-Steam-{version}-preview-x64"
    installer = out / (base + ".msi")
    manual = out / (base + "-manual.zip")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        fragment = ET.Element("Wix", xmlns="http://schemas.microsoft.com/wix/2006/wi")
        group = ET.SubElement(ET.SubElement(fragment, "Fragment"), "ComponentGroup", Id="BundledMillennium")
        with ZipFile(args.runtime) as archive:
            if set(n for n in archive.namelist() if not n.endswith("/")) != FILES.keys():
                p.error("Unexpected runtime payload")
            for i, (name, directory) in enumerate(FILES.items()):
                path = work / Path(name).name
                path.write_bytes(archive.read(name))
                component = ET.SubElement(group, "Component", Id=f"Runtime{i}", Directory=directory,
                    Guid=str(uuid.uuid5(uuid.NAMESPACE_URL, "com.remoteplayforever/steam/" + name)),
                    Permanent="yes", NeverOverwrite="yes")
                ET.SubElement(component, "Condition").text = "NOT BOOTSTRAP AND NOT MILLENNIUMCORE"
                ET.SubElement(component, "File", Id=f"RuntimeFile{i}", Source=str(path), KeyPath="yes")
        runtime_source = work / "runtime.wxs"
        ET.ElementTree(fragment).write(runtime_source, encoding="utf-8", xml_declaration=True)
        notes = work / "notes.rtf"
        notes.write_text(r"{\rtf1\ansi RemotePlayForever for Steam - development preview\par "
                         r"Close Steam before setup. Setup installs the RPF plugin and helper and includes "
                         r"Millennium v3.7.0-beta.2 for a fresh installation. Existing Millennium is reused. "
                         r"Restart Steam and enable RemotePlayForever in Millennium. This development plugin "
                         r"requires a client that accepts development packages. License notices accompany the helper.}")
        defines = dict(Version=version, Helper=args.helper.resolve(), Plugin=args.plugin.resolve(),
                       RpfLicense=ROOT / "LICENSE", RuntimeLicense=args.runtime_license.resolve(), SetupNotes=notes)
        for src in (ROOT / "installer/steam-overlay.wxs", runtime_source):
            subprocess.run([args.wix.resolve() / "candle.exe", "-nologo", "-arch", "x64",
                            *(f"-d{k}={v}" for k, v in defines.items()), "-out",
                            work / (src.stem + ".wixobj"), src], check=True)
        subprocess.run([args.wix.resolve() / "light.exe", "-nologo", "-ext", "WixUIExtension",
                        "-out", installer,
                        "-pdbout", work / "setup.wixpdb", *work.glob("*.wixobj")], check=True)
    with ZipFile(manual, "w", ZIP_DEFLATED) as archive:
        archive.write(args.plugin, "com.remoteplayforever.overlay.star")
        archive.write(args.helper, "remoteplayforever.exe")
        archive.write(ROOT / "LICENSE", "LICENSE")
        archive.write(ROOT / "installer/manual-install.txt", "INSTALL.txt")
    with (out / "SHA256SUMS.txt").open("w", encoding="ascii", newline="\n") as sums:
        for path in (installer, manual):
            sums.write(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}\n")


if __name__ == "__main__":
    main()
