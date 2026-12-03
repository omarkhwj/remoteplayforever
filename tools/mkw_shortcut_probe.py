"""Launch MKW via Steam and try a session keyed only by its own shortcut ID."""
import argparse
import os
import pathlib
import queue
import re
import subprocess
import threading
import time

AUDIT = pathlib.Path(__file__).resolve().parent
WORKSPACE = AUDIT.parent.parent
STEAM = pathlib.Path(r'C:\Program Files (x86)\Steam')
APP_ID = 0x99D4FC8C
GAME_ID = (APP_ID << 32) | 0x02000000
GAME_LOG = STEAM / 'logs/gameprocess_log.txt'
OUTPUT = AUDIT / 'mkw-shortcut-probe.log'
INVITE = AUDIT / 'mkw-shortcut-invite.txt'
STOP = AUDIT / 'mkw-shortcut-stop.txt'


def log(message):
    with OUTPUT.open('a', encoding='utf-8') as output:
        output.write(f'{time.strftime("%H:%M:%S")} {message}\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--existing-pid', type=int, help='Reuse the Steam-tracked MKW process')
    parser.add_argument('--desktop-stream', action='store_true',
                        help='Allow the guest to see the host desktop for comparison')
    args = parser.parse_args()
    OUTPUT.write_text('', encoding='utf-8')
    INVITE.unlink(missing_ok=True)
    STOP.unlink(missing_ok=True)
    with GAME_LOG.open('rb') as game_log:
        game_log.seek(0, os.SEEK_END)
        if args.existing_pid is None:
            log(f'Launching Steam shortcut {GAME_ID}; session AppID={APP_ID} (0x{APP_ID:x})')
            subprocess.Popen([str(STEAM / 'steam.exe'), f'steam://rungameid/{GAME_ID}'])
        else:
            log(f'Reusing Steam shortcut {GAME_ID}, PID {args.existing_pid}; session AppID={APP_ID}')
        deadline = time.monotonic() + 45
        pid = args.existing_pid
        while pid is None and time.monotonic() < deadline and not STOP.exists():
            for line in game_log.readlines():
                match = re.search(rb'AppID ' + str(GAME_ID).encode() + rb' adding PID (\d+).*mkw\.exe', line)
                if match:
                    pid = int(match[1])
                    break
            if pid is not None:
                break
            time.sleep(0.25)
        if pid is None:
            log('Steam did not report launching the MKW shortcut')
            return
        log(f'Steam tracked MKW PID {pid} under the shortcut GameID')
        time.sleep(4)
        helper = WORKSPACE / 'RemotePlayForever/Motion/SessionFix/remoteplayforever.exe'
        command = [str(helper), '--host-session', str(APP_ID)]
        if args.desktop_stream:
            command += ['--desktop-stream', '--no-keyboard', '--no-mouse']
        log(f'Desktop sharing: {args.desktop_stream}')
        with subprocess.Popen(command,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, text=True, encoding='utf-8',
                              errors='replace', creationflags=subprocess.CREATE_NO_WINDOW) as host:
            events = queue.Queue()

            def read_events():
                for line in host.stdout:
                    events.put(line.rstrip())
                events.put(None)

            threading.Thread(target=read_events, daemon=True).start()
            deadline = time.monotonic() + 900
            while time.monotonic() < deadline and not STOP.exists():
                if any(f'no longer tracking PID {pid},'.encode() in line for line in game_log.readlines()):
                    log('MKW exited')
                    break
                try:
                    event = events.get(timeout=0.5)
                except queue.Empty:
                    continue
                if event is None:
                    break
                if event.startswith('@RPT LINK '):
                    INVITE.write_text(event.removeprefix('@RPT LINK ') + '\n', encoding='utf-8')
                    log('Invite link written to the separate invite file')
                elif event.startswith('@RPT PLAYER '):
                    log('Guest player event received')
                else:
                    log(event)
                if event.startswith('@RPT ERROR ') and not INVITE.exists():
                    break
            try:
                host.stdin.write('STOP\n')
                host.stdin.flush()
            except OSError:
                pass
            host.stdin.close()
            log(f'Host exited with code {host.wait(timeout=15)}')


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        log(f'Probe failed: {error}')
        raise
