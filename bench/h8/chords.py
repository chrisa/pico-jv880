#!/usr/bin/env python3
"""Run the normal H8 image, then exercise six seven-note MIDI chords."""
import argparse
import signal
import subprocess
import time
from pathlib import Path

import serial

parser = argparse.ArgumentParser()
parser.add_argument("elf", type=Path)
parser.add_argument("log", type=Path)
parser.add_argument("--uart", default="/dev/serial/by-id/usb-FTDI_FT232R_USB_UART_A50285BI-if00-port0")
args = parser.parse_args()
notes = [48, 52, 55, 59, 62, 65, 69]
with serial.Serial(args.uart, 31250, exclusive=True) as uart, args.log.open("wb") as log:
    process = subprocess.Popen(
        ["probe-rs", "run", "--chip", "RP235x", "--speed", "4000", str(args.elf)],
        stdout=log, stderr=subprocess.STDOUT,
    )

    def check():
        text = args.log.read_text(errors="replace")
        if process.poll() is not None or "PANIC" in text:
            raise RuntimeError(text[-1500:])
        return text

    def send(status, velocity):
        uart.write(bytes(byte for note in notes for byte in (status, note, velocity)))

    try:
        started = time.monotonic()
        while "H8 booted, MIDI ready=true traps=0" not in check():
            if time.monotonic() - started > 65:
                raise TimeoutError(check()[-1500:])
            time.sleep(0.2)
        for repeat in range(6):
            check()
            send(0x90, 40)
            try:
                time.sleep(1.5)
            finally:
                send(0x80, 0)
            time.sleep(1.5)
            audio = [line for line in check().splitlines() if "I2S backlogged" in line]
            print(repeat + 1, audio[-1:] or ["No audio report yet"], flush=True)
        time.sleep(1)
        text = check()
        assert "active slots=28" in text, "No 28-tone report"
        print("Completed. Inspect the final counters and H8 profile in", args.log)
    finally:
        if process.poll() is None:
            process.send_signal(signal.SIGINT)
            process.wait(timeout=10)
