# The steps of servers's in-game run, for amml's runner (docs/ingame.md in amml). The logs are `loader`, `modmanager`
# and `servers`. The run seeds three server records and waits for the source. While the mod holds catalog items the
# discovery blob call stays on Microsoft and the items are merged into its answer.
# The ServerTab call happens only when the Servers tab opens, so it is checked by hand.
# On a build whose data resolves EntryFlow.evaluateOreUIEntryFlow the start screen is Ore UI: the run waits for its
# MainMenu call and screenshots the "Join the action" row. A posted click does not reach the Ore UI tiles, so opening a
# tile's detail page is checked by hand.

ingame_setup() {
  local config
  config="$(mod_dir @alaydriem/servers)/config"
  mkdir -p "$config"
  cat > "$config/config.hcl" << 'HCL'
source = { mode = "list", url = "" }
banner = 1
main_menu = true
servers = [
  { name = "AMML Test One", host = "nethernet.playhive.com", port = 19132, motd = "servers mod test one", description = "In-game run, first server", background = "", logo = "", card = "" },
  { name = "AMML Test Two", host = "play.galaxite.net", port = 19132, motd = "servers mod test two", description = "In-game run, second server", background = "", logo = "", card = "" },
  { name = "AMML Test Three", host = "play.inpvp.net", port = 19132, motd = "servers mod test three", description = "In-game run, third server", background = "", logo = "", card = "" },
]
HCL
}

ingame_play() {
  wait_line servers "first tick" 180 || true
  wait_line servers "source set" 120 || true
  wait_line loader "servers tab call redirected" 120 || true
  entry_resolved EntryFlow.evaluateOreUIEntryFlow || return 0
  wait_line loader 'servers tab call redirected.*layout/MainMenu' 120 || return 0
  wait_line loader 'route taken .*"/main-menu"' 60 || return 0
  sleep 3
  shot main-menu
}

ingame_check() {
  check servers "first tick" "first tick"
  check servers "source set" "source set"
  check loader 'area adapter.*network\.server_list' "area network.server_list offered"
  check loader 'servers catalog items added' "catalog items merged into the discovery answer"
  if entry_resolved EntryFlow.evaluateOreUIEntryFlow; then
    check loader 'entry flow hooks installed' "entry flow hooks installed"
    check loader 'entry flow forced' "entry flow forced"
    check loader 'servers main menu .*"routed":true' "main menu routing on"
    check loader 'servers tab call redirected.*layout/MainMenu' "MainMenu call redirected"
  else
    check loader 'entry flow hooks not installed' "entry flow hooks not installed on this build"
  fi
  return 0
}
