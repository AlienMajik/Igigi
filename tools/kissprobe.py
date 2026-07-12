#!/usr/bin/env python3
# Send exactly what RNS RNodeInterface.detect() sends, dump raw replies.
import time, serial
FEND=0xC0
s=serial.Serial(); s.port="/dev/ttyACM0"; s.baudrate=115200; s.timeout=1.0
s.dtr=True; s.rts=True; s.open(); time.sleep(0.3); s.reset_input_buffer()

probes = [
    ("CMD_DETECT      (expect payload 0x46)", bytes([FEND,0x08,0x73,FEND])),
    ("CMD_FW_VERSION  (expect 2 bytes maj,min)", bytes([FEND,0x50,0x00,FEND])),
    ("CMD_PLATFORM    (expect 1 byte, ESP32=0x81)", bytes([FEND,0x48,0x00,FEND])),
    ("CMD_MCU         (expect 1 byte, ESP32=0x81)", bytes([FEND,0x49,0x00,FEND])),
    ("CMD_BOARD 0x47  (expect 1 byte)", bytes([FEND,0x47,0x00,FEND])),
]
for name, pkt in probes:
    s.reset_input_buffer(); s.write(pkt); s.flush(); time.sleep(0.8)
    r = s.read(256)
    print("%-44s -> %s" % (name, r.hex(' ') if r else "(no reply)"))
s.close()
