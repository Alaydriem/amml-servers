namespace    = "__NAMESPACE__"
name         = "__MOD__"
entry        = "__NAMESPACE_____MOD_SNAKE__.dll"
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
  title       = "__TITLE__"
  summary     = "TODO"
  description = <<-EOT
    TODO
  EOT
  authors     = ["Charles R. Portwood II"]
  license     = "BSD-3-Clause"
  source      = "https://github.com/alaydriem/amml-__MOD__"
  homepage    = "https://github.com/alaydriem/amml-__MOD__#readme"
  tags        = ["TODO"]
  icon        = "icon.png"
}
