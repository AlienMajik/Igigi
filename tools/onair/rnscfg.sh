# Sourced by the runners: mkcfg <dir> <port> writes a Reticulum config with one
# RNodeInterface on a quiet bench channel at low power (boards side by side).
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
    frequency = 914875000
    bandwidth = 125000
    txpower = 2
    spreadingfactor = 8
    codingrate = 5
CFG
}
