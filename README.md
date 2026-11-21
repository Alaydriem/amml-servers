<div align="center">

<img src="./assets/readme.png" alt="__TITLE__" width="256">

# Alaydriem's __TITLE__

[![Release](https://img.shields.io/github/v/release/alaydriem/amml-__MOD__?include_prereleases)](https://github.com/alaydriem/amml-__MOD__/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/alaydriem/amml-__MOD__/build.yml?branch=master&label=build)](https://github.com/alaydriem/amml-__MOD__/actions/workflows/build.yml)
[![License](https://img.shields.io/github/license/alaydriem/amml-__MOD__)](./LICENSE)
[![AMML API 3](https://img.shields.io/badge/AMML_API-3-4A90D9)](https://github.com/alaydriem/amml)

</div>

<!-- init:begin -->
> **This is the AMML mod template.** To start a new mod: click "Use this template" on GitHub, clone the new repo, then run:
>
> ```powershell
> mise trust
> mise run init --name <kebab-name> --title "<Title>" --namespace <amml|alaydriem>
> ```
>
> `--namespace` is required: `amml` for the core mods, `alaydriem` for every other mod. `init` fills in every placeholder, removes this note, and deletes itself.
<!-- init:end -->

TODO: one-line summary of the mod.

## Features

TODO

## Installation

Install it with the [AMML launcher](https://github.com/alaydriem/amml/releases/latest). The launcher also installs the AMML loader and Alaydriem's Mod Manager, which this mod needs.

## Configuration

Settings are in the mod manager panel and saved to `mods/amml/@__NAMESPACE__/__MOD__/config/config.hcl`.

TODO

## Building

Requires Windows x64, [mise](https://mise.jdx.dev), rustup and [cargo-nextest](https://nexte.st). `Cargo.toml` has path dependencies on the AMML checkout (`../amml/sdk/api`) and the mod manager checkout (`../modmanager/crates/amm-client`, `amm-core`), so the three repos sit side by side. They become git dependencies on release tags when the API is released.

```powershell
mise trust
mise run preflight
mise run package
mise run test
```

`mise run package` writes `dist/@__NAMESPACE__/__MOD__/` (`__NAMESPACE_____MOD_SNAKE__.dll` and `amml.hcl`). `mise run install --instance <name>` runs `package`, then copies it into `%LOCALAPPDATA%\amml\instances\<name>\mods\amml\@__NAMESPACE__\__MOD__\`. Close the game first.

`mise run manifest` rewrites the `uses` block of `src/amml/amml.hcl` from `USES` in `src/amml/src/template_mod.rs`; a test fails when the two differ. `mise run compat --exe <exe>` checks the packaged mod in `dist/` against a game build.

## Mod lifecycle

- Listen only in `load` and `enable`. The loader refuses a listen at any other time. `disable` drops the `Listener` values; no listener runs once `disable` starts.
- A read of the game gives `None` and a call gives `Err` when the game cannot serve it (no world, the build lacks the feature). Handle both. Do not branch on the game build.
- The link to the mod manager is `ManagerLink::start_without_frame` (or `ManagerLink::start` with an egui layer) in `enable`. The link connects itself when the manager publishes its tables, and gives `LinkError::NoManager` when every mod has loaded without one. Call it on the game thread. Read the settings with `link.config::<Config>()` after `link.state()` is `Connected`.

Commit `Cargo.lock`. The release workflow updates it and fails if git does not track it.

## License

BSD 3-Clause. Copyright (c) 2026 Charles R. Portwood II. See [LICENSE](./LICENSE).
