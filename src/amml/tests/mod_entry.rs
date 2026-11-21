use __NAMESPACE_____MOD_SNAKE__::TemplateMod;
use amm_client::link::LinkUses;
use amm_client::test_support::FakeTable;
use amm_core::structs::event::ModEvent;
use amml_api::amml_abi::{ClientTick, ProviderGone, ProviderReady};
use amml_api::testing::FakeGame;
use amml_api::{AmmlMod, Area};

const MANIFEST: &str = include_str!("../amml.hcl");

fn tick(fake: &FakeGame) {
    fake.raise_with_client(&mut ClientTick { header: FakeGame::header::<ClientTick>() });
}

#[test]
fn enable_listens_and_logs_the_first_tick() {
    let fake = FakeGame::new();
    fake.offer::<ClientTick>();
    fake.offer::<ProviderReady>();
    fake.offer::<ProviderGone>();
    fake.offer_area(Area::INPUT_LEASE);
    fake.load::<TemplateMod>().unwrap();
    fake.enable::<TemplateMod>().unwrap();
    fake.open_gate();

    tick(&fake);
    tick(&fake);

    assert_eq!(fake.logs(), ["info first tick"]);
}

#[test]
fn link_uses_are_complete() {
    assert_eq!(LinkUses::check(&TemplateMod::USES), Ok(()));
}

#[test]
fn the_manifest_uses_block_is_the_uses_of_the_mod() {
    let manifest = MANIFEST.replace("\r\n", "\n");

    assert_eq!(manifest.matches(&TemplateMod::USES.to_hcl()).count(), 1);
    assert_eq!(TemplateMod::USES.write_into(&manifest), manifest);
}

#[test]
fn the_manifest_writer_keeps_a_crlf_manifest_and_adds_no_second_block() {
    let crlf = MANIFEST.replace("\r\n", "\n").replace('\n', "\r\n");

    let once = TemplateMod::USES.write_into(&crlf);
    let twice = TemplateMod::USES.write_into(&once);

    assert_eq!(once, crlf);
    assert_eq!(twice, crlf);
    assert_eq!(twice.matches("\nuses {\r\n").count(), 1);
}

#[test]
fn the_settings_are_read_again_after_the_panel_changed_them() {
    let fake = FakeTable::game();
    fake.offer::<ClientTick>();
    FakeTable::provide(&fake.ctx()).unwrap();
    fake.load::<TemplateMod>().unwrap();
    fake.enable::<TemplateMod>().unwrap();
    fake.open_gate();
    let reads = || FakeTable::calls().iter().filter(|call| **call == "config_document").count();

    tick(&fake);
    tick(&fake);
    let first = reads();
    FakeTable::push_event(ModEvent::SettingsChanged { paths: 1 });
    tick(&fake);
    tick(&fake);

    assert_eq!((first, reads()), (1, 2));
    fake.disable::<TemplateMod>();
}
