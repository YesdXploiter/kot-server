"""Assembles client.s into client.txt, which the patcher puts into the game's library. Needed only after changing client.s.

    python patcher/fixes/assemble.py

It uses the assembler inside rustc and needs nothing else.
"""
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
WRAPPER = """#![feature(no_core, lang_items, rustc_attrs)]
#![allow(internal_features)]
#![no_core]
#![crate_type = "lib"]
#[lang = "pointee_sized"] trait PointeeSized {}
#[lang = "meta_sized"] trait MetaSized: PointeeSized {}
#[lang = "sized"] trait Sized: MetaSized {}
#[rustc_builtin_macro] macro_rules! global_asm { () => {} }
global_asm!(r##"%s"##, options(raw));
"""


def assemble(source):
    """Ready pieces of code: [(address, bytes)]."""
    with tempfile.TemporaryDirectory() as work:
        Path(work, "client.rs").write_text(WRAPPER % source, encoding="utf-8")
        command = ["rustc", "--target", "aarch64-linux-android", "--emit", "obj", "--out-dir", work, os.path.join(work, "client.rs")]
        done = subprocess.run(command, capture_output=True, text=True, errors="replace", env={**os.environ, "RUSTC_BOOTSTRAP": "1"})
        if done.returncode:
            sys.exit(done.stderr)
        elf = Path(work, "client.o").read_bytes()
    table, = struct.unpack_from("<Q", elf, 0x28)
    count, names = struct.unpack_from("<HH", elf, 0x3C)
    sections = [struct.unpack_from("<IIQQQQIIQQ", elf, table + 64 * n) for n in range(count)]
    text = lambda section, at: elf[section[4] + at:elf.index(b"\0", section[4] + at)].decode()
    label = [text(sections[names], section[0]) for section in sections]
    address = {n: int(name.split(".")[2], 16) for n, name in enumerate(label) if name.startswith(".at.")}
    code = {n: bytearray(elf[sections[n][4]:sections[n][4] + sections[n][5]]) for n in address}
    for section in sections:
        if section[1] != 4 or section[7] not in address:  # only links (RELA) from our pieces
            continue
        for at in range(section[4], section[4] + section[5], 24):
            offset, info, addend = struct.unpack_from("<QQq", elf, at)
            _, _, _, home, value, _ = struct.unpack_from("<IBBHQQ", elf, sections[section[6]][4] + 24 * (info >> 32))
            assert home == 0xFFF1 or home in address, "client.s has an unknown name"
            link(code[section[7]], offset, info & 0xFFFFFFFF, address[section[7]] + offset, address.get(home, 0) + value + addend)
    return sorted((address[n], bytes(code[n])) for n in address if code[n])


def link(code, offset, kind, here, there):
    """Writes into an instruction where it points."""
    if kind in (282, 283):  # b, bl
        field = (there - here >> 2) & 0x3FFFFFF
    elif kind == 280:  # b.condition
        field = (there - here >> 2 & 0x7FFFF) << 5
    elif kind == 275:  # adrp
        pages = (there >> 12) - (here >> 12)
        field = (pages & 3) << 29 | (pages >> 2 & 0x7FFFF) << 5
    else:
        sys.exit(f"client.s: a link of kind {kind} at {here:#x}")
    struct.pack_into("<I", code, offset, struct.unpack_from("<I", code, offset)[0] | field)


if __name__ == "__main__":
    pieces = assemble((HERE / "client.s").read_text(encoding="utf-8"))
    (HERE / "client.txt").write_text("".join(f"{at:x} {code.hex()}\n" for at, code in pieces), encoding="ascii", newline="\n")
    print("pieces", len(pieces), "bytes", sum(len(code) for _, code in pieces))
