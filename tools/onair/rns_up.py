import sys, time, RNS
t=time.time(); r = RNS.Reticulum(sys.argv[1]); 
i = RNS.Transport.interfaces[0] if RNS.Transport.interfaces else None
while time.time()-t < 25 and not (i and i.online):
    time.sleep(0.2); i = RNS.Transport.interfaces[0] if RNS.Transport.interfaces else None
print("ONLINE %s after %.1f s" % (bool(i and i.online), time.time()-t))
