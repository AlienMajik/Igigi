import sys, time, RNS
r = RNS.Reticulum("./rnsconfig")
time.sleep(18)
print("\n===== INTERFACE STATUS =====")
for i in RNS.Transport.interfaces:
    print("  %s" % i)
    print("    online   : %s" % getattr(i, "online", None))
    print("    detected : %s" % getattr(i, "detected", None))
    print("    fw       : %s.%s" % (getattr(i,"maj_version",None), getattr(i,"min_version",None)))
    print("    platform : %s" % getattr(i, "platform", None))
    print("    hw_errors: %s" % getattr(i, "hw_errors", None))
