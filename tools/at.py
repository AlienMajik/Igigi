import serial,sys,time
p=sys.argv[1]
s=serial.Serial(); s.port=p; s.baudrate=115200; s.timeout=0.3; s.write_timeout=3; s.dtr=True; s.rts=True; s.open()
time.sleep(0.5); s.reset_input_buffer()
for c in sys.argv[2:]:
    s.write((c+"\r\n").encode()); time.sleep(1.0)
    print(">>",c); print(s.read(8000).decode(errors='replace'))
