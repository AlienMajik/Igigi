import asyncio, sys, time
from meshcore import MeshCore
async def main():
    mc = None
    for i in range(6):
        mc = await MeshCore.create_serial(sys.argv[1], 115200)
        if mc: break
        await asyncio.sleep(3)
    if mc is None: print("no connection"); return
    c = mc.commands
    print((await c.set_radio(910.525, 62.5, 7, 5)).type)
    print((await c.set_name("StockMC")).type)
    print((await c.set_time(int(time.time()))).type)
    await c.send_appstart()
    si = mc.self_info
    print({k: si.get(k) for k in ("name","public_key","radio_freq","radio_bw","radio_sf","radio_cr","tx_power","max_tx_power")})
    print((await c.send_device_query()).payload)
    await mc.disconnect()
asyncio.run(main())
