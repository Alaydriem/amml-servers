use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use amm_client::link::{LinkState, ManagerLink};
use amm_core::structs::event::ModEvent;
use amml_api::amml_abi::{
    ClientTick, InjectedInputReleased, InputLeaseLost, InputLeaseResumed, InputLeaseSuspended, ModsLoaded,
    ProviderGone, ProviderReady, ScreenshotTaken, ScreenshotWritten,
};
use amml_api::{AmmlMod, ApiError, Area, Ctx, DisableCtx, HookOrder, Listener, Uses};

use crate::{ServersConfig, ServersRuntime};

// What the enabled mod owns. `disable` takes it, which drops the listeners and closes the link.
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

struct Running {
    // Dropped first, so no listener runs while the link closes
    _tick: Listener,
    _link: Arc<Mutex<ManagerLink>>,
    runtime: Arc<Mutex<ServersRuntime>>,
}

/// The mod entry. The placeholders `NAMESPACE` and `NAME` are filled in by `mise run init`.
pub struct ServersMod;

impl ServersMod {
    /// The descriptor the mod gives the manager.
    pub const DESCRIPTOR: &'static str = include_str!("../descriptor.hcl");

    // Runs on every `ClientTick`, on the game thread: logs the first one, reads the link's events (the link keeps
    // a bounded number of unread events, so a mod reads them every tick), and reads the settings once the link is
    // connected and again after the person changed them in the panel. While the manager has the mod switched off,
    // the source stays withdrawn and settings are not applied. While it is on, details that arrived are taken in.
    fn tick(
        ctx: &Ctx,
        first: &AtomicBool,
        link: &Mutex<ManagerLink>,
        runtime: &Mutex<ServersRuntime>,
        pending: &mut bool,
        off: &mut bool,
    ) {
        let log = ctx.log();
        if !first.swap(true, Ordering::Relaxed) {
            log.info("first tick", &[]);
        }
        let mut link = link.lock().unwrap_or_else(PoisonError::into_inner);
        for event in link.events() {
            match event {
                ModEvent::SettingsChanged { .. } => *pending = true,
                ModEvent::Disabled => {
                    *off = true;
                    runtime.lock().unwrap_or_else(PoisonError::into_inner).withdraw(ctx);
                    log.info("switched off", &[]);
                }
                ModEvent::Enabled => {
                    *off = false;
                    *pending = true;
                    log.info("switched on", &[]);
                }
                _ => {}
            }
        }
        if !*off {
            runtime.lock().unwrap_or_else(PoisonError::into_inner).refresh(ctx);
        }
        if *off || !*pending || link.state() != LinkState::Connected {
            return;
        }
        match link.config::<ServersConfig>() {
            Ok(config) => {
                *pending = false;
                runtime.lock().unwrap_or_else(PoisonError::into_inner).apply(ctx, &config);
            }
            Err(error) => {
                *pending = false;
                log.warn("config not read", &[("error", &error.to_string())]);
            }
        }
    }
}

impl AmmlMod for ServersMod {
    const NAMESPACE: &'static str = "alaydriem";
    const NAME: &'static str = "servers";
    const USES: Uses = amml_api::amml_uses! {
        feature "core" {
            required ClientTick;
            required ProviderReady;
            required ProviderGone;
            required area Area::INPUT_LEASE;
            required area Area::NETWORK_SERVER_LIST;
            // The link listens to these when the loader serves them
            optional ModsLoaded;
            optional InputLeaseSuspended;
            optional InputLeaseResumed;
            optional InputLeaseLost;
            optional InjectedInputReleased;
            optional ScreenshotTaken;
            optional ScreenshotWritten;
        }
    };

    fn enable(ctx: &Ctx) -> Result<(), ApiError> {
        let config_dir = ctx.dirs().config_dir();
        let cache = match ctx.dirs().data_dir() {
            Some(data) => data.join("details"),
            None => config_dir.clone().unwrap_or_default().join("details-cache"),
        };
        let mut runtime = ServersRuntime::new(config_dir.clone().unwrap_or_default().join("images"), cache);
        // The source is set before the link starts, so the first Servers tab fetch already reaches the listener
        match ServersConfig::read(config_dir.as_deref()) {
            Ok(config) => runtime.apply(ctx, &config),
            Err(error) => {
                ctx.log().warn("config file not read", &[("error", &error.to_string())]);
                runtime.apply(ctx, &ServersConfig::default());
            }
        }
        let runtime = Arc::new(Mutex::new(runtime));
        let link = ManagerLink::start_without_frame(ctx, Self::DESCRIPTOR).map_err(|error| {
            ctx.log().error("manager link failed", &[("error", &error.to_string())]);
            ApiError::Refused
        })?;
        let link = Arc::new(Mutex::new(link));
        let first = AtomicBool::new(false);
        // The first read after the link connects
        let mut pending = true;
        let mut off = false;
        let ticking = Arc::clone(&link);
        let applying = Arc::clone(&runtime);
        let ctx_copy = *ctx;
        let tick = ctx.events().listen::<ClientTick>(HookOrder::NORMAL, move |_, _| {
            Self::tick(&ctx_copy, &first, &ticking, &applying, &mut pending, &mut off);
        })?;
        *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) = Some(Running { _tick: tick, _link: link, runtime });
        Ok(())
    }

    fn disable(ctx: &Ctx, _how: &DisableCtx) {
        let running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(running) = &running {
            running.runtime.lock().unwrap_or_else(PoisonError::into_inner).withdraw(ctx);
        }
        drop(running);
    }
}
