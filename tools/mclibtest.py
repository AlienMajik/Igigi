"""Drive the board with the official MeshCore Python library over USB."""
import asyncio, time
from meshcore import MeshCore, EventType
async def main():
    mc = await MeshCore.create_serial(__import__("sys").argv[1] if len(__import__("sys").argv) > 1 else "/dev/ttyACM0", 115200)
    print("self_info:", {k: mc.self_info.get(k) for k in ("name","public_key","radio_freq","radio_bw","radio_sf","radio_cr","tx_power","max_tx_power")})
    r = await mc.commands.send_device_query(); print("device:", r.type, r.payload)
    r = await mc.commands.set_time(int(time.time())); print("set_time:", r.type)
    r = await mc.commands.get_contacts(); print("contacts:", r.type, len(r.payload) if hasattr(r.payload,'__len__') else r.payload)
    r = await mc.commands.get_channel(0); print("channel0:", r.type, r.payload)
    r = await mc.commands.get_bat(); print("battery:", r.type, r.payload)
    r = await mc.commands.send_advert(flood=True); print("advert:", r.type)
    r = await mc.commands.send_chan_msg(0, "hello via meshcore_py"); print("chan msg:", r.type)
    r = await mc.commands.get_msg(); print("get_msg:", r.type)
    await asyncio.sleep(2)
    await mc.disconnect()
asyncio.run(main())
