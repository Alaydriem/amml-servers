namespace    = "alaydriem"
name         = "servers"
entry        = "alaydriem_servers.dll"
api_version  = 3

uses {
  feature "core" {
    event "client.tick" {
      version  = 1
      required = true
    }
    event "registry.provider_ready" {
      version  = 1
      required = true
    }
    event "registry.provider_gone" {
      version  = 1
      required = true
    }
    area "input.lease" {
      version  = 1
      required = true
    }
    area "network.server_list" {
      version  = 1
      required = true
    }
    event "mods.loaded" {
      version  = 1
      required = false
    }
    event "input.lease_suspended" {
      version  = 1
      required = false
    }
    event "input.lease_resumed" {
      version  = 1
      required = false
    }
    event "input.lease_lost" {
      version  = 1
      required = false
    }
    event "input.injected_released" {
      version  = 2
      required = false
    }
    event "overlay.screenshot_taken" {
      version  = 1
      required = false
    }
    event "overlay.screenshot_written" {
      version  = 1
      required = false
    }
  }
}

listing {
  title       = "Servers"
  summary     = "Put your own servers on the Servers tab, with their own images, taglines and activities."
  description = <<-EOT
    Customize the Servers tab with your own featured servers. Add them in the mod settings or load them from a
    server list URL, with custom images, taglines, news and activities, and the live player count.
  EOT
  authors     = ["Charles R. Portwood II"]
  license     = "BSD-3-Clause"
  source      = "https://github.com/alaydriem/amml-servers"
  homepage    = "https://github.com/alaydriem/amml-servers#readme"
  tags        = ["servers", "multiplayer", "client", "ui"]
  icon        = "icon.png"
}
