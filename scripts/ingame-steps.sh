# The steps of servers's in-game run, for amml's runner (docs/ingame.md in amml). The logs are `loader`, `modmanager`
# and `servers`. The run seeds one server record, waits for the source and for the redirect of the startup blob call.
# The ServerTab call happens only when the Servers tab opens, so it is checked by hand.

ingame_setup() {
  local config
  config="$(mod_dir @alaydriem/servers)/config"
  mkdir -p "$config"
  cat > "$config/config.hcl" << 'HCL'
source = { mode = "list", url = "" }
banner = 1
servers = [{ name = "AMML Test", host = "nethernet.playhive.com", port = 19132, motd = "servers mod test", description = "In-game run", background = "", logo = "", card = "" }]
HCL
}

ingame_play() {
  wait_line servers "first tick" 180 || true
  wait_line servers "source set" 120 || true
  wait_line loader "servers tab call redirected" 120 || true
}

ingame_check() {
  check servers "first tick" "first tick"
  check servers "source set" "source set"
  check loader 'area adapter.*network\.server_list' "area network.server_list offered"
  check loader 'servers tab call redirected.*discovery/blob/client' "blob call redirected"
  return 0
}
