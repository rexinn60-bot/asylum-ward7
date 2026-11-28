#!/usr/bin/env python3
"""Turn a thumbv4t-none-eabi ELF into a runnable .gba ROM:
flatten to 0x08000000 and fix up the cartridge header."""
import struct
import sys
import os

BASE = 0x08000000


def elf_to_bin(path):
    with open(path, 'rb') as f:
        data = f.read()
    assert data[:4] == b'\x7fELF', 'not an ELF'
    # ELF32, little endian
    e_phoff = struct.unpack_from('<I', data, 0x1C)[0]
    e_phentsize = struct.unpack_from('<H', data, 0x2A)[0]
    e_phnum = struct.unpack_from('<H', data, 0x2C)[0]
    size = 0
    segs = []
    for i in range(e_phnum):
        off = e_phoff + i * e_phentsize
        p_type, p_offset, p_vaddr, p_paddr, p_filesz, p_memsz = struct.unpack_from('<IIIIII', data, off)
        if p_type != 1:  # PT_LOAD
            continue
        if p_filesz == 0:
            continue
        if p_paddr < BASE:
            raise SystemExit('segment outside ROM')
        segs.append((p_paddr - BASE, data[p_offset:p_offset + p_filesz]))
        size = max(size, p_paddr - BASE + p_filesz)
    rom = bytearray(size)
    for off, blob in segs:
        rom[off:off + len(blob)] = blob
    return rom


def fix_header(rom):
    # title / game code / maker / fixed value
    rom[0xA0:0xA0 + 12] = b'ASYLUM7' + b'\x00' * 5
    rom[0xAC:0xB2] = b'ASYL01'
    rom[0xB2] = 0x96
    rom[0xB3] = 0x00
    rom[0xB4] = 0x00
    rom[0xB5:0xBC] = b'\x00' * 7
    rom[0xBC] = 0x00  # version
    # complement check
    chk = 0
    for i in range(0xA0, 0xBD):
        chk -= rom[i]
    rom[0xBD] = (chk - 0x19) & 0xFF
    # header checksum
    chk = 0
    for i in range(0xA0, 0xBD):
        chk += rom[i]
    chk += 0x19
    rom[0xBE] = chk & 0xFF
    rom[0xBF] = (chk >> 8) & 0xFF
    return rom


def main():
    src = sys.argv[1]
    dst = sys.argv[2]
    rom = elf_to_bin(src)
    rom = fix_header(rom)
    # round up to a power of two (at least 256K), pad with zeros
    target = 1 << 18
    while target < len(rom):
        target <<= 1
    rom += b'\x00' * (target - len(rom))
    with open(dst, 'wb') as f:
        f.write(rom)
    print(f'{dst}: {len(rom)} bytes ({len(rom)//1024} KB)')
    # summary
    print(f'  entry branch : {rom[0:4].hex()}')
    print(f'  logo ok      : {rom[4:4+156] == bytes.fromhex("24ffae51699aa2213d84820a84e409ad11248b98c0817f21a352be199309ce2010 464a4af82731ec58c7e83382e3cebf85f4df94ce4b09c194568ac01372a7fc9f844d73a3ca9a615897a327fc039876231dc7610304ae56bf38840040a70efdff52fe036f9530f197fbc08560d68025a963be03014e38e2f9a234ffbb3e0344780090cb88113a9465c07c6387f03cafd625e48b380aac7221d4f807".replace(" ", ""))}')
    print(f'  title        : {rom[0xA0:0xA0+12].decode("ascii", "replace")}')
    print(f'  complement   : {rom[0xBD]:02x}  header sum: {rom[0xBE]:02x}{rom[0xBF]:02x}')


if __name__ == '__main__':
    main()
