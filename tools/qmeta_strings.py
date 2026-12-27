#!/usr/bin/env python3
"""Decode Qt5 QMetaObject string data straight from a Mach-O binary.

Qt 5 layout:
  QMetaObject { superdata*, stringdata*, data(u32*), static_metacall, relatedMetaObjects**, extradata* }
  stringdata[] = QArrayData { ref(i32), size(i32), alloc:31|reserved:1(u32), offset:qptrdiff(i64) }
  string        = (char*)entry + offset

Usage: qmeta_strings.py <macho> <vaddr-hex-of-staticMetaObject> [max_strings]
"""
import struct
import sys


class MachO:
    def __init__(self, path):
        self.data = open(path, "rb").read()
        self.segments = []  # (name, vmaddr, fileoff, filesize)
        magic = struct.unpack_from("<I", self.data, 0)[0]
        if magic != 0xFEEDFACF:
            raise SystemExit("not a 64-bit little-endian Mach-O")
        ncmds = struct.unpack_from("<I", self.data, 16)[0]
        off = 32
        for _ in range(ncmds):
            cmd, cmdsize = struct.unpack_from("<II", self.data, off)
            if cmd == 0x19:  # LC_SEGMENT_64
                name = self.data[off + 8:off + 24].rstrip(b"\x00").decode()
                vmaddr, vmsize, fileoff, filesize = struct.unpack_from("<QQQQ", self.data, off + 24)
                self.segments.append((name, vmaddr, fileoff, filesize))
            off += cmdsize

    def fileoff(self, vaddr):
        for _name, vm, fo, fs in self.segments:
            if vm <= vaddr < vm + max(fs, 1):
                return fo + (vaddr - vm)
        return None

    def u32(self, vaddr):
        off = self.fileoff(vaddr)
        return struct.unpack_from("<I", self.data, off)[0] if off is not None else 0

    def i32(self, vaddr):
        off = self.fileoff(vaddr)
        return struct.unpack_from("<i", self.data, off)[0] if off is not None else 0

    def u64(self, vaddr):
        off = self.fileoff(vaddr)
        return struct.unpack_from("<Q", self.data, off)[0] if off is not None else 0

    def i64(self, vaddr):
        off = self.fileoff(vaddr)
        return struct.unpack_from("<q", self.data, off)[0] if off is not None else 0

    def cstr(self, vaddr, limit=512):
        off = self.fileoff(vaddr)
        if off is None:
            return ""
        end = self.data.find(b"\x00", off, off + limit)
        if end < 0:
            end = off + limit
        return self.data[off:end].decode("utf-8", "replace")


def qstring(b, header_vaddr):
    size = b.i32(header_vaddr + 4)
    offset = b.i64(header_vaddr + 16)
    if size <= 0 or size > 8192 or offset == 0:
        return None
    return b.cstr(header_vaddr + offset, size + 1)


def dump(b, mo_vaddr, limit=400):
    stringdata = b.u64(mo_vaddr + 8)
    data_ptr = b.u64(mo_vaddr + 16)
    print(f"metaobject @ {mo_vaddr:#x}  stringdata={stringdata:#x}  data={data_ptr:#x}")
    done = 0
    for i in range(limit):
        s = qstring(b, stringdata + i * 24)
        if s is None:
            if i > 2:
                break
            continue
        print(f"  [{i:3d}] {s}")
        done += 1
    print(f"total {done} strings")


if __name__ == "__main__":
    mo = MachO(sys.argv[1])
    addr = int(sys.argv[2], 16)
    lim = int(sys.argv[3]) if len(sys.argv) > 3 else 400
    dump(mo, addr, lim)
