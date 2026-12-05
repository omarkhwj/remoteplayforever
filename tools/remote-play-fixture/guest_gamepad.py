"""Present a Linux gamepad to Steam Link. Each stdin line sends A, B, A, X."""

import fcntl
import os
import struct
import sys
import time

# linux/uinput.h and linux/input-event-codes.h
UI_SET_EVBIT = 0x40045564
UI_SET_KEYBIT = 0x40045565
UI_SET_ABSBIT = 0x40045567
UI_DEV_CREATE = 0x5501
UI_DEV_DESTROY = 0x5502
EV_SYN, EV_KEY, EV_ABS = 0, 1, 3
BTN_A, BTN_B, BTN_X = 304, 305, 307


def configure(fd):
    for event_type in (EV_KEY, EV_ABS):
        fcntl.ioctl(fd, UI_SET_EVBIT, event_type)
    for button in (BTN_A, BTN_B, BTN_X, 308, 310, 311, 314, 315, 316, 317, 318):
        fcntl.ioctl(fd, UI_SET_KEYBIT, button)
    maxima = [0] * 64
    minima = [0] * 64
    for axis in (0, 1, 2, 3, 4, 5, 16, 17):
        fcntl.ioctl(fd, UI_SET_ABSBIT, axis)
        maxima[axis] = 1 if axis >= 16 else 32767
        minima[axis] = -1 if axis >= 16 else (0 if axis in (2, 5) else -32768)
    # uinput_user_dev, a USB Xbox 360 layout with sticks, triggers and D-pad.
    os.write(fd, struct.pack("80sHHHHI256i", b"RPF Fixture Xbox Gamepad", 3,
                             0x045E, 0x028E, 0x0110, 0, *(maxima + minima + [0] * 128)))
    fcntl.ioctl(fd, UI_DEV_CREATE)


def send_sequence(fd):
    for button in (BTN_A, BTN_B, BTN_A, BTN_X):
        for state, delay in ((1, 0.25), (0, 0.35)):
            for event in ((EV_KEY, button, state), (EV_SYN, 0, 0)):
                os.write(fd, struct.pack("llHHi", 0, 0, *event))
            time.sleep(delay)


if __name__ == "__main__":
    with open("/dev/uinput", "wb", buffering=0) as device:
        fd = device.fileno()
        configure(fd)
        try:
            print("Gamepad ready. Join with Steam Link, then press Enter to send A B A X.", flush=True)
            for _ in sys.stdin:
                send_sequence(fd)
                print("Sent A B A X", flush=True)
        finally:
            fcntl.ioctl(fd, UI_DEV_DESTROY)
