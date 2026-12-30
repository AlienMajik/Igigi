# NimBLE handles one pairing at a time unless told otherwise, and there is no
# menuconfig entry for it. With one, a stranger who starts pairing and stops
# keeps every paired phone from reconnecting for 30 seconds. One per
# connection (CONFIG_BT_NIMBLE_MAX_CONNECTIONS).
idf_build_set_property(COMPILE_DEFINITIONS "MYNEWT_VAL_BLE_SM_MAX_PROCS=3" APPEND)
