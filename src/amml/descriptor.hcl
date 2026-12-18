namespace    = "alaydriem"
name         = "servers"
display_name = "Servers"
version      = "26.70.0"
author       = "Alaydriem"
config_path  = "config.hcl"

section "source" {
  title = "SOURCE"

  field "source.mode" {
    label   = "Server list"
    help    = "Replaces the servers on the Play screen"
    kind    = { enum = { options = [{ value = "list", label = "My servers" }, { value = "url", label = "From a URL" }], style = "segmented" } }
    default = "list"
    apply   = "Live"
  }
  field "source.url" {
    label       = "Server list URL"
    help        = "A server list file: a JSON array of server details"
    kind        = "text"
    format      = "url"
    placeholder = "https://"
    show_when   = { field = "source.mode", equals = "url" }
    default     = ""
    apply       = "Live"
  }
  field "main_menu" {
    label   = "Servers on the start screen"
    help    = "Shows the first three servers in the start screen's Join the action row"
    kind    = "bool"
    default = true
    apply   = "Live"
  }
}

section "servers" {
  title = "MY SERVERS"

  field "servers" {
    label = "MY SERVERS"
    help  = "The first server is the banner. Drag a server to the top to change it."
    kind  = "list"
    add   = "Add server"
    item {
      field "name" {
        kind  = "text"
        label = "Name"
        row   = "address"
      }
      field "host" {
        kind  = "text"
        label = "Address"
        row   = "address"
      }
      field "port" {
        kind    = "int"
        label   = "Port"
        min     = 1
        max     = 65535
        default = 19132
        row     = "address"
      }
      field "motd" {
        kind  = "text"
        label = "Tagline"
        hint  = "Shown under the name. Empty uses the server's own name"
      }
      field "description" {
        kind  = "text"
        label = "Description"
        hint  = "Shown on the banner"
        lines = 3
      }
      field "background" {
        kind  = "image"
        label = "Background"
        hint  = "1920 × 1080"
      }
      field "logo" {
        kind  = "image"
        label = "Logo"
        hint  = "480 × 270 · transparent"
      }
      field "card" {
        kind  = "image"
        label = "Card"
        hint  = "480 × 270"
      }
      field "details" {
        kind   = "text"
        format = "url"
        label  = "Details URL"
        hint   = "A server details JSON file"
      }
    }
    summary {
      title   = "name"
      detail  = "{host}:{port}"
      picture = "card"
    }
    show_when = { field = "source.mode", equals = "list" }
    default   = []
    apply     = "Live"
  }
}
