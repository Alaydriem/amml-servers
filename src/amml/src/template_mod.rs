use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use amm_client::link::{LinkState, ManagerLink};
use amm_core::structs::event::ModEvent;
use amml_api::amml_abi::{
    ClientTick, InjectedInputReleased, InputLeaseLost, InputLeaseResumed, InputLeaseSuspended, ModsLoaded,
    ProviderGone, ProviderReady, ScreenshotTaken, ScreenshotWritten,
};
use amml_api::{AmmlMod, ApiError, Area, Ctx, DisableCtx, HookOrder, Listener, Logger, Uses};

use crate::TemplateConfig;

// What the enabled mod owns. `disable` takes it, which drops the listeners and closes the link.
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

struct Running {
    // Dropped first, so no listener runs while the link closes
    _tick: Listener,
    _link: Arc<Mutex<ManagerLink>>,
}

/// The mod entry. The placeholders `NAMESPACE` and `NAME` are filled in by `mise run init`.
pub struct TemplateMod;

impl TemplateMod {
    /// The descriptor the mod gives the manager.
    pub const DESCRIPTOR: &'static str = include_str!("../descriptor.hcl");

    // Runs on every `ClientTick`, on the game thread: logs the first one, reads the link's events (the link keeps
    // a bounded number of unread events, so a mod reads them every tick), and reads the settings once the link is
    // connected and again after the person changed them in the panel.
    fn tick(log: Logger, first: &AtomicBool, link: &Mutex<ManagerLink>, config: &mut Option<TemplateConfig>) {
        if !first.swap(true, Ordering::Relaxed) {
            log.info("first tick", &[]);
        }
        let mut link = link.lock().unwrap_or_else(PoisonError::into_inner);
        for event in link.events() {
            if let ModEvent::SettingsChanged { .. } = event {
                *config = None;
            }
        }
        if config.is_some() || link.state() != LinkState::Connected {
            return;
        }
        match link.config::<TemplateConfig>() {
            Ok(read) => *config = Some(read),
            Err(error) => log.warn("config not read", &[("error", &error.to_string())]),
        }
    }
}

impl AmmlMod for TemplateMod {
    const NAMESPACE: &'static str = "__NAMESPACE__";
    const NAME: &'static str = "__MOD__";
    const USES: Uses = amml_api::amml_uses! {
        feature "core" {
            required ClientTick;
            required ProviderReady;
            required ProviderGone;
            required area Area::INPUT_LEASE;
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
        let link = ManagerLink::start_without_frame(ctx, Self::DESCRIPTOR).map_err(|error| {
            ctx.log().error("manager link failed", &[("error", &error.to_string())]);
            ApiError::Refused
        })?;
        let link = Arc::new(Mutex::new(link));
        let log = ctx.log();
        let first = AtomicBool::new(false);
        let mut config = None;
        let ticking = Arc::clone(&link);
        let tick = ctx.events().listen::<ClientTick>(HookOrder::NORMAL, move |_, _| {
            Self::tick(log, &first, &ticking, &mut config);
        })?;
        *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) = Some(Running { _tick: tick, _link: link });
        Ok(())
    }

    fn disable(_ctx: &Ctx, _how: &DisableCtx) {
        let running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner).take();
        drop(running);
    }
}
