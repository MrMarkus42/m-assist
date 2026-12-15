#!/usr/bin/env python3
"""M-Assist: turn the stock-built Linux package into the m-assist package.

The program calls itself "M-Assist" (service "m-assist", processes
"m-assist --server", config ~/.config/m-assist, URL scheme m-assist://).
The stock build packages it as "rustdesk". This script renames the package,
the program, the service, the desktop entries and the icons so they match,
and so M-Assist can be installed next to a stock RustDesk.

Usage: rebrand-deb.py <input.deb> <output.deb>
Every step checks what it expects and stops with an error if upstream
changed the layout; nothing is skipped silently.
"""
import hashlib
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

OLD, NEW = "rustdesk", "m-assist"
OLD_TITLE, NEW_TITLE = "RustDesk", "M-Assist"


def fail(msg):
    sys.exit(f"rebrand-deb: {msg}")


def move(root, old, new):
    src, dst = root / old, root / new
    if not src.exists():
        fail(f"missing {old}")
    if dst.exists():
        fail(f"already exists: {new}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    src.rename(dst)


def rewrite_text(path):
    s = path.read_text()
    # librustdesk.so keeps its name: the program loads it by that name.
    s = s.replace("lib" + OLD, "\0LIB\0")
    s = s.replace(OLD, NEW).replace(OLD_TITLE, NEW_TITLE)
    s = s.replace("\0LIB\0", "lib" + OLD)
    path.write_text(s)


def main():
    if len(sys.argv) != 3:
        fail("usage: rebrand-deb.py <input.deb> <output.deb>")
    src_deb, dst_deb = map(pathlib.Path, sys.argv[1:])
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp) / "pkg"
        subprocess.run(["dpkg-deb", "-R", str(src_deb), str(root)], check=True)
        if (root / "usr/lib" / OLD).exists():
            fail("usr/lib/rustdesk (drm variant) is not supported")

        share = f"usr/share/{NEW}"
        move(root, f"usr/share/{OLD}", share)
        move(root, f"{share}/{OLD}", f"{share}/{NEW}")
        move(root, f"{share}/files/systemd/{OLD}.service", f"{share}/files/systemd/{NEW}.service")
        move(root, f"usr/share/applications/{OLD}.desktop", f"usr/share/applications/{NEW}.desktop")
        move(root, f"usr/share/applications/{OLD}-link.desktop", f"usr/share/applications/{NEW}-link.desktop")
        for icon in ("256x256/apps/rustdesk.png", "scalable/apps/rustdesk.svg"):
            move(root, f"usr/share/icons/hicolor/{icon}",
                 f"usr/share/icons/hicolor/{icon.replace(OLD, NEW)}")

        for rel in [f"{share}/files/systemd/{NEW}.service",
                    f"usr/share/applications/{NEW}.desktop",
                    f"usr/share/applications/{NEW}-link.desktop",
                    "DEBIAN/preinst", "DEBIAN/postinst", "DEBIAN/prerm", "DEBIAN/postrm"]:
            rewrite_text(root / rel)

        control = root / "DEBIAN/control"
        c = control.read_text()
        replacements = [
            (r"(?m)^Package: rustdesk$", "Package: m-assist"),
            (r"(?m)^Maintainer: .*$", "Maintainer: Mr. M <mr.m@users.noreply.github.com>"),
            (r"(?m)^Homepage: .*$", "Homepage: https://github.com/MrMarkus42/m-assist"),
            (r"(?m)^Description: .*$", "Description: M-Assist remote support client."),
            # Only meant for the stock package: an old RustDesk variant it replaces, and
            # libraries for the DRM capture backend, which M-Assist does not contain.
            (r"(?m)^Conflicts: rustdesk-unattended-wayland\n", ""),
            (r"(?m)^Replaces: rustdesk-unattended-wayland\n", ""),
            (r"(?m)^(Recommends: libayatana-appindicator3-1), libdrm2 .*$", r"\1"),
        ]
        for pattern, repl in replacements:
            c, n = re.subn(pattern, repl, c)
            if n != 1:
                fail(f"control: expected one match for {pattern}, got {n}")
        control.write_text(c)

        # Nothing named rustdesk may be left, except the library file name.
        left = [str(p.relative_to(root)) for p in root.rglob("*")
                if OLD in p.name and p.name != f"lib{OLD}.so"]
        if left:
            fail(f"names still contain rustdesk: {left[:10]}")
        for rel in ["DEBIAN/control", "DEBIAN/preinst", "DEBIAN/postinst", "DEBIAN/prerm",
                    "DEBIAN/postrm", f"{share}/files/systemd/{NEW}.service",
                    f"usr/share/applications/{NEW}.desktop", f"usr/share/applications/{NEW}-link.desktop"]:
            if re.search(r"(?<!lib)rustdesk", (root / rel).read_text(), re.I):
                fail(f"{rel} still mentions rustdesk")

        # Fresh md5sums for the renamed files.
        lines = []
        for p in sorted(root.rglob("*")):
            rel = p.relative_to(root)
            if rel.parts[0] == "DEBIAN" or not p.is_file() or p.is_symlink():
                continue
            lines.append(f"{hashlib.md5(p.read_bytes()).hexdigest()}  {rel}\n")
        (root / "DEBIAN/md5sums").write_text("".join(lines))

        # xz: the AppImage recipe unpacks data.tar.xz.
        subprocess.run(["dpkg-deb", "--root-owner-group", "-Zxz", "-b", str(root), str(dst_deb)], check=True)
    print(f"rebrand-deb: wrote {dst_deb}")


if __name__ == "__main__":
    main()
