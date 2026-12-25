"""Wide, non-destructive MeshCore companion pass: every setting changed is put back."""
import asyncio, sys, time
from meshcore import MeshCore, EventType
def short(p):
    s = repr(p)
    return s if len(s) < 150 else s[:150] + "..."
async def main():
    mc = await MeshCore.create_serial(sys.argv[1], 115200)
    c = mc.commands
    si = dict(mc.self_info)
    print("self:", {k: si.get(k) for k in ("name","radio_freq","radio_bw","radio_sf","radio_cr","tx_power","max_tx_power","adv_loc_policy","multi_acks","manual_add_contacts")})
    async def t(label, coro, hide=False):
        try:
            r = await asyncio.wait_for(coro, 12)
            ok = r.type != EventType.ERROR
            print(("ok   " if ok else "ERR  ") + label + ": " + str(r.type).split(".")[-1] + ("" if hide else " " + short(r.payload)))
            return r
        except Exception as e:
            print("EXC  " + label + ": " + repr(e)[:120]); return None
    await t("device_query", c.send_device_query())
    await t("get_time", c.get_time())
    await t("get_bat", c.get_bat())
    await t("stats_core", c.get_stats_core())
    await t("stats_radio", c.get_stats_radio())
    await t("stats_packets", c.get_stats_packets())
    await t("custom_vars", c.get_custom_vars())
    await t("self_telemetry", c.get_self_telemetry())
    await t("allowed_repeat_freq", c.get_allowed_repeat_freq())
    await t("default_flood_scope", c.get_default_flood_scope())
    r = await t("get_tuning", c.get_tuning())
    if r and r.type != EventType.ERROR:
        p = r.payload
        await t("set_tuning(same)", c.set_tuning(p.get("rx_delay", 0), p.get("airtime_factor", 0)))
    r = await t("get_path_hash_mode", c.get_path_hash_mode())
    r = await t("get_autoadd", c.get_autoadd_config())
    txp = si.get("tx_power")
    await t("set_tx_power(5)", c.set_tx_power(5))
    await c.send_appstart(); print("     tx_power now", mc.self_info.get("tx_power"))
    await t("set_tx_power(23) must fail", c.set_tx_power(23))
    await t("set_tx_power(restore %s)" % txp, c.set_tx_power(txp))
    await c.send_appstart(); print("     tx_power now", mc.self_info.get("tx_power"))
    ma = si.get("multi_acks", 0)
    await t("set_multi_acks", c.set_multi_acks(1)); await t("restore multi_acks", c.set_multi_acks(ma))
    await t("set_radio(same)", c.set_radio(si["radio_freq"], si["radio_bw"], si["radio_sf"], si["radio_cr"]))
    await t("set_name(same)", c.set_name(si["name"]))
    await t("set_coords(same)", c.set_coords(si.get("adv_lat", 0), si.get("adv_lon", 0)))
    await t("channel 0", c.get_channel(0)); await t("channel 1", c.get_channel(1))
    r = await t("contacts", c.get_contacts(), hide=True)
    n = len(r.payload) if r and hasattr(r.payload, "__len__") else 0
    print("     contacts:", n)
    if n:
        key = next(iter(r.payload))
        await t("export_contact", c.export_contact(bytes.fromhex(key)), hide=True)
        await t("get_advert_path", c.get_advert_path(bytes.fromhex(key)), hide=True)
    await t("export own card", c.export_contact(), hide=True)
    await t("export_private_key", c.export_private_key(), hide=True)
    await t("sign", c.sign(b"lunarcore signing check"), hide=True)
    await t("cli ver", c.run_cli_command("ver")) if hasattr(c, "run_cli_command") else None
    await t("get_msg", c.get_msg())
    await mc.disconnect()
asyncio.run(main())
