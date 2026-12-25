import serial, sys, time
s = serial.Serial(sys.argv[1], 115200, timeout=0.05); time.sleep(2)
def w(c, d): s.write(bytes([0xC0, c]) + bytes(d) + bytes([0xC0])); time.sleep(0.2)
w(0x08, [0x73]); w(0x01, (914875000).to_bytes(4, 'big')); w(0x02, (125000).to_bytes(4, 'big')); w(0x03, [2]); w(0x04, [8]); w(0x05, [5]); w(0x06, [1])
time.sleep(1); s.read(8192); s.close()   # host vanishes with the radio left on
