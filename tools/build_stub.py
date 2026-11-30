import os
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
HOOK = os.path.join(HERE, "..", "crates", "hook", "src")
CLANG = os.environ.get("MANGROVE_CLANG", "clang")


def assemble(source, obj):
    r = subprocess.run([CLANG, "--target=x86_64-pc-windows-msvc", "-c", source, "-o", obj], capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stderr)
    o = open(obj, "rb").read()
    size, ptr = struct.unpack_from("<II", o, 0x14 + 0x10)
    symtab, nsyms = struct.unpack_from("<II", o, 8)
    tramp = None
    i = 0
    while i < nsyms:
        e = o[symtab + i * 18:symtab + i * 18 + 18]
        if e[:8].rstrip(bytes(1)) == b"tramp":
            tramp = struct.unpack_from("<I", e, 8)[0]
        i += 1 + e[17]
    return o[ptr:ptr + size], tramp


def main():
    obj = os.path.join(os.environ.get("TEMP", HERE), "mangrove_hook_stub.obj")
    text, tramp = assemble(os.path.join(HOOK, "hook_stub.s"), obj)
    target = os.path.join(HOOK, "hook_stub.bin")
    old = open(target, "rb").read() if os.path.exists(target) else b""
    if "--check" in sys.argv:
        print("same" if old == text else "DIFFERENT", f"{len(text)} bytes, tramp {tramp:#x}")
        sys.exit(0 if old == text else 1)
    open(target, "wb").write(text)
    print(f"hook_stub.bin {len(text)} bytes, TRAMP = {tramp:#x}")


main()
