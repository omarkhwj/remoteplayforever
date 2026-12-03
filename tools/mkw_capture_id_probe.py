"""Probe this Steam build's two capture filters for the live MKW shortcut test."""
import argparse
import ctypes as c
from ctypes import wintypes as w
import hashlib
from pathlib import Path
import struct
import time


class MemoryRegion(c.Structure):
    _fields_ = [('base', c.c_void_p), ('allocation_base', c.c_void_p),
                ('allocation_protect', w.DWORD), ('partition', w.WORD),
                ('size', c.c_size_t), ('state', w.DWORD),
                ('protect', w.DWORD), ('kind', w.DWORD)]


api = c.WinDLL('kernel32', use_last_error=True)
api.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]
api.OpenProcess.restype = w.HANDLE
api.CloseHandle.argtypes = [w.HANDLE]
api.VirtualQueryEx.argtypes = [w.HANDLE, c.c_void_p, c.POINTER(MemoryRegion), c.c_size_t]
api.VirtualQueryEx.restype = c.c_size_t
for name in ('ReadProcessMemory', 'WriteProcessMemory'):
    fn = getattr(api, name)
    fn.argtypes = [w.HANDLE, c.c_void_p, c.c_void_p, c.c_size_t, c.POINTER(c.c_size_t)]
    fn.restype = w.BOOL


STEAM_UI = Path(r'C:\Program Files (x86)\Steam\SteamUI.dll')
MKW_GAME_ID = 11084762261124808704
# Both offsets verified from the capture-only setter in this exact SteamUI build.
FIELD_DISTANCE = 0x858 - 0x30
PROBE_LOG = Path(__file__).with_name('mkw-capture-id-probe.log')
STOP = Path(__file__).with_name('mkw-capture-id-stop.txt')


def log(message):
    with PROBE_LOG.open('a', encoding='utf-8') as f:
        print(message, file=f)


def find_pair(handle, expected):
    region = MemoryRegion()
    cursor = 0
    found = []
    while api.VirtualQueryEx(handle, cursor, c.byref(region), c.sizeof(region)):
        base = region.base or 0
        cursor = base + region.size
        if region.state != 0x1000 or region.kind != 0x20000 or region.protect != 0x04:
            continue  # Only committed private read/write data, never executable regions.
        length = 1024 * 1024
        for off in range(0, region.size, length):
            n = min(length + FIELD_DISTANCE + 8, region.size - off)
            buf = c.create_string_buffer(n)
            done = c.c_size_t()
            if not api.ReadProcessMemory(handle, base + off, buf, n, c.byref(done)):
                continue
            data = buf.raw[:done.value]
            idx = data.find(expected)
            while 0 <= idx < length:
                if idx % 8 == 0 and data[idx+FIELD_DISTANCE:idx+FIELD_DISTANCE+8] == expected:
                    found.append(base + off + idx)
                idx = data.find(expected, idx + 1)
    if len(found) != 1:
        raise RuntimeError(f'Expected exactly one capture object, found {len(found)}')
    return found[0], found[0] + FIELD_DISTANCE


def read_value(handle, address):
    value = c.c_uint64()
    done = c.c_size_t()
    if not api.ReadProcessMemory(handle, address, c.byref(value), 8, c.byref(done)) or done.value != 8:
        raise c.WinError(c.get_last_error())
    return value.value


def write_value(handle, address, value):
    value = c.c_uint64(value)
    done = c.c_size_t()
    if not api.WriteProcessMemory(handle, address, c.byref(value), 8, c.byref(done)) or done.value != 8:
        raise c.WinError(c.get_last_error())


def main():
    p = argparse.ArgumentParser()
    p.add_argument('pid', type=int)
    p.add_argument('old_id', type=int)
    p.add_argument('steamui_sha256')
    p.add_argument('--apply', action='store_true')
    p.add_argument('--seconds', type=int, default=180, choices=range(1, 601), metavar='SECONDS')
    args = p.parse_args()
    if hashlib.sha256(STEAM_UI.read_bytes()).hexdigest() != args.steamui_sha256.lower():
        raise RuntimeError('SteamUI build changed')
    handle = api.OpenProcess(0x0410 | (0x0028 if args.apply else 0), False, args.pid)
    if not handle:
        raise c.WinError(c.get_last_error())
    updated = []
    try:
        fields = find_pair(handle, struct.pack('<Q', args.old_id))
        log('Matched both capture fields in exactly one Steam object')
        if not args.apply:
            return
        STOP.unlink(missing_ok=True)
        for field in fields:
            if read_value(handle, field) != args.old_id:
                raise RuntimeError('Capture filter changed during probe')
            write_value(handle, field, MKW_GAME_ID)
            updated.append(field)
        log(f'Both capture fields now target MKW GameID {MKW_GAME_ID}')
        deadline = time.monotonic() + args.seconds
        while time.monotonic() < deadline and not STOP.exists():
            if any(read_value(handle, field) != MKW_GAME_ID for field in fields):
                log('Steam changed the capture filter; ending probe')
                break
            time.sleep(0.25)
    finally:
        for field in reversed(updated):
            if read_value(handle, field) == MKW_GAME_ID:
                write_value(handle, field, args.old_id)
        if updated:
            log('Restored any capture fields still owned by the probe')
        api.CloseHandle(handle)


if __name__ == '__main__':
    try:
        main()
    except Exception as e:
        log(f'Probe stopped: {e}')
        raise
