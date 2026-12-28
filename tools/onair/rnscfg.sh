# Sourced by the runners: mkcfg <dir> <port> writes a Reticulum config with one
# RNodeInterface on a quiet bench channel at low power (boards side by side).
# FREQ, BW, SF, CR and TXP override it. Test SF11 at 125 kHz as well as SF8:
# the low-data-rate rule differs there (see STATUS.md v1.5.2).
mkcfg() {
    mkdir -p "$1"
    cat > "$1/config" <<CFG
[reticulum]
  enable_transport = False
  share_instance = No
  panic_on_interface_error = No
[logging]
  loglevel = 3
[interfaces]
  [[Bench RNode]]
    type = RNodeInterface
    interface_enabled = True
    port = $2
    frequency = ${FREQ:-914875000}
    bandwidth = ${BW:-125000}
    txpower = ${TXP:-2}
    spreadingfactor = ${SF:-8}
    codingrate = ${CR:-5}
CFG
}
