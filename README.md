<div align="center">

<img src="./assets/readme.png" alt="Servers" width="256">

# Alaydriem's Servers

[![Release](https://img.shields.io/github/v/release/alaydriem/amml-servers?include_prereleases)](https://github.com/alaydriem/amml-servers/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/alaydriem/amml-servers/build.yml?branch=master&label=build)](https://github.com/alaydriem/amml-servers/actions/workflows/build.yml)
[![License](https://img.shields.io/github/license/alaydriem/amml-servers)](./LICENSE)
[![AMML API 3](https://img.shields.io/badge/AMML_API-3-4A90D9)](https://github.com/alaydriem/amml)

</div>

Customize the Servers tab with your own custom servers and prioritize the content that matters to you.

## Features

- Set your own custom **featured servers**, including regular Nethernet servers
- Use a remote server list, or set your own servers in the mod settings.
- See player count and server taglines from Nethernet settings
- Set custom images and activities

## Installation

Install it with the [AMML launcher](https://github.com/alaydriem/amml/releases/latest). The launcher also installs the AMML loader and Alaydriem's Mod Manager, which this mod needs.

## Configuration

Settings are in the mod manager panel and saved to `mods/amml/@alaydriem/servers/config/config.hcl`.

| Setting | Default | Description |
| --- | --- | --- |
| `source.mode` | `"list"` | `list` (My servers) or `url` (From a URL) |
| `source.url` | `""` | The server list file, for `url` mode |
| `servers[].name` | | Server name |
| `servers[].host`, `servers[].port` | port `19132` | The join address |
| `servers[].motd` | `""` | Tagline under the name; empty uses the server's own name |
| `servers[].description` | `""` | Banner and detail page text |
| `servers[].background`, `logo`, `card` | | Images picked in the panel (1920 × 1080, 480 × 270, 480 × 270) |
| `servers[].details` | `""` | A details file URL for this server |

The first server is the banner. The tab lists at most 16 servers.

## Server details files

Both URL settings take JSON files in one format, **server details format 1**:

| File | Setting | Holds |
| --- | --- | --- |
| Server list file | `source.url` (From a URL) | A JSON **array** of server objects. The array is the whole Servers tab, in its order. |
| Details file | `servers[].details` (My servers) | **One** server object. It fills only the fields you left empty in the panel. |

Any `http://` or `https://` URL that serves the file works, with up to 3 redirects: a GitHub Gist "Raw" link, GitHub Pages or any static web host. Don't use Discord attachment links: they expire.

### Server list file

```json
[
  {
    "format": 1,
    "host": "play.example.net",
    "port": 19132,
    "name": "Example SMP",
    "tagline": "SEASON 3 | SURVIVAL",
    "description": "Longer text for the detail page.",
    "creator": "Example Team",
    "images": {
      "banner": "https://example.net/card/banner.png",
      "background": "https://example.net/card/background.png",
      "logo": "https://example.net/card/logo.png",
      "creator": "https://example.net/card/creator.png",
      "card": "https://example.net/card/card.png"
    },
    "news": { "title": "Season 3 is live", "description": "New map, reset economy." },
    "activities": [
      { "title": "Skyblock", "subtitle": "Start on one island", "description": "Grow your island.", "image": "https://example.net/card/skyblock.png" }
    ]
  },
  { "format": 1, "host": "mini.example.net", "port": 19133, "name": "Example Minigames" }
]
```

### Details file

The same object without an address. A `host` or `port` in a details file is ignored, so a details file can never change where you join.

```json
{
  "format": 1,
  "tagline": "SEASON 3",
  "creator": "Example Team",
  "images": { "banner": "https://example.net/card/banner.png" },
  "news": { "title": "Season 3", "description": "Live now." }
}
```

Anything you typed in the panel (name, tagline, description, background, logo, card) wins over the details file.

### Fields

| Field | Required | Limit | Shown as |
| --- | --- | --- | --- |
| `format` | **yes**, must be `1` | | An object with any other value is skipped |
| `host` | **yes** in a list file | | Join address; ignored in a details file |
| `port` | no, default `19132` | 1–65535 | Join port; ignored in a details file |
| `name` | no | 64 characters | Name on the card, banner and detail page |
| `tagline` | no | 64 characters | Line under the name; the player count follows it |
| `description` | no | 1,000 characters | Banner and detail page text |
| `creator` | no | 64 characters | Creator line on the detail page |
| `images.banner` | no | image | Wide image at the top of the detail page |
| `images.background` | no | image | Banner and detail page background |
| `images.logo` | no | image | Server logo |
| `images.creator` | no | image | Creator logo |
| `images.card` | no | image | Card in the server grid |
| `news` | no | title 64, description 1,000 | One news item (an object, not a list) |
| `activities` | no | 10 items | Activity tiles on the detail page |
| `activities[].title`, `subtitle` | no | 64 characters | Tile title and subtitle |
| `activities[].description` | no | 1,000 characters | Tile text |
| `activities[].image` | no | image | Tile image; none shows a plain tile |

**Images** are full URLs to PNG or JPEG files of at most 10 MB. The mod downloads them itself and the game loads them from the mod, so the game never contacts your host.

### Missing or broken values

- **A missing field** shows what the mod shows today. The name and tagline fall back to the server's own name. A missing banner uses the background, a missing creator image uses the logo, and a missing card uses the background.
- **Text over a limit** is cut, and activities past 10 are dropped.
- **A bad image** (not PNG or JPEG, over 10 MB, unreachable) is left out, or keeps its last downloaded copy. The rest still shows.
- **A bad server object** in a list file is skipped: no `host`, port 0, `format` other than 1, or a field of the wrong type. The other servers still show, and the mod logs one `servers refused` warning with the count.
- **A bad file** keeps the last good copy, and the mod logs one `details not read` warning until the URL works again. That covers a file that isn't JSON, is over 256 KB, or has only skipped servers.
- **Unknown fields** are ignored, so later formats can add fields.
- **Repeated `host:port`:** the first one is kept.

### Updates

The mod fetches each URL when you set it, then every 10 minutes while the game runs. It downloads images again only when the file changed. The last good file and its images are kept in the mod's data folder, so they show right away at the next start.

## License

BSD 3-Clause. Copyright (c) 2026 Charles R. Portwood II. See [LICENSE](./LICENSE).
