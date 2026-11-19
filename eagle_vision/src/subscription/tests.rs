use super::*;

use crate::aspect::metadata::ProjectName;
use crate::aspect::text::Text;
use crate::engine_plugin::{Client, ClientEntity};
use crate::op::test_util::EDITOR;
use crate::schedule::Update;

use eagle_squak::id::{EagleVisionId, LocaleId, SourceId, TextId};
use eagle_squak::protocol::subscription::{AspectData, AspectWithId,};
use eagle_squak::protocol::SubscriptionId;
use eagle_squak::query::SquakQuery;

/// Collects subscription outputs for test assertions.
#[derive(Resource, Default)]
struct TestCollector {
    snapshots: Vec<SnapshotProduced>,
    diffs: Vec<SubscriptionDiffProduced>,
    completions: Vec<SubscriptionRequestCompleted>,
    rejections: Vec<SubscriptionRequestRejected>,
}

/// A plugin that observes subscription events and reads messages,
/// collecting them into TestCollector for test assertions.
struct SubscriptionTestConsumerPlugin;

impl Plugin for SubscriptionTestConsumerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TestCollector>();

        // Observe rejection events.
        app.add_observer(collect_rejection);

        // Read messages after the subscription system runs.
        app.add_systems(
            Update,
            collect_messages.after(crate::schedule::EngineSet::UpdateSubscriptions),
        );
    }
}

fn collect_rejection(
    event: On<SubscriptionRequestRejected>,
    mut collector: ResMut<TestCollector>,
) {
    collector.rejections.push(event.clone());
}

fn collect_messages(
    mut snapshots: MessageReader<SnapshotProduced>,
    mut diffs: MessageReader<SubscriptionDiffProduced>,
    mut completions: MessageReader<SubscriptionRequestCompleted>,
    mut collector: ResMut<TestCollector>,
) {
    collector.snapshots.extend(snapshots.read().cloned());
    collector.diffs.extend(diffs.read().cloned());
    collector.completions.extend(completions.read().cloned());
}

struct SubscriptionTest {
    app: App,
    next_request: u64,
    next_text: u64,
}

impl SubscriptionTest {
    fn new() -> Self {
        let mut app = App::empty();

        app.add_plugins(SubscriptionPlugin);
        app.add_plugins(SubscriptionTestConsumerPlugin);

        // Ensure the custom schedule exists even without EagleVisionEnginePlugin.
        app.init_schedule(Update);

        app.finish();
        app.cleanup();

        Self {
            app,
            next_request: 1,
            next_text: 1,
        }
    }

    fn world(&self) -> &World {
        self.app.world()
    }

    fn world_mut(&mut self) -> &mut World {
        self.app.world_mut()
    }

    fn turn(&mut self) {
        let world = self.app.world_mut();
        world.run_schedule(Update);
        world.flush();
        world.clear_trackers();
    }

    fn view(&mut self, locales: &[LocaleId]) -> ClientEntity {
        let eid = self.world_mut().spawn((
            Client {
                locales: locales.iter().copied().collect(),
                mint_source: None,
                editor: EDITOR,
            },
            Subscriptions::default(),
            SnapshotRequests::default(),
        )).id();

        ClientEntity::new_unchecked(eid)
    }

    fn request(&mut self) -> SubscriptionRequestId {
        let id = SubscriptionRequestId(self.next_request);
        self.next_request += 1;
        id
    }

    fn text_id(&mut self) -> TextId {
        let id = TextId::new(SourceId(0xFFFFFFFF), self.next_text);
        self.next_text += 1;
        id
    }

    fn spawn_project_name(&mut self, locale: LocaleId, value: &str) -> EagleVisionId {
        let id = self.text_id();

        self.world_mut().spawn((
            Aspect::new(id),
            Text::new(locale.as_ref_link(), value),
            ProjectName,
        ));

        id.into()
    }

    fn subscribe(
        &mut self,
        view: ClientEntity,
        sub_id: SubscriptionId,
        query: SquakQuery,
    ) -> SubscriptionRequestId {
        let id = self.request();

        self.world_mut().trigger(Subscribe {
            id,
            view,
            sub_id,
            query,
        });
        self.world_mut().flush();

        id
    }

    fn snapshot(
        &mut self,
        view: ClientEntity,
        query: SquakQuery,
    ) -> SubscriptionRequestId {
        let id = self.request();

        self.world_mut().trigger(Snapshot {
            id,
            view,
            query,
        });
        self.world_mut().flush();

        id
    }

    fn unsubscribe(
        &mut self,
        view: ClientEntity,
        sub_id: SubscriptionId,
    ) -> SubscriptionRequestId {
        let id = self.request();

        self.world_mut().trigger(Unsubscribe {
            id,
            view,
            sub_id,
        });
        self.world_mut().flush();

        id
    }

    fn update_project_name(&mut self, locale: LocaleId, value: &str) {
        let mut q = self.world_mut().query_filtered::<&mut Text, With<ProjectName>>();
        let mut text = q.single_mut(self.world_mut()).unwrap();
        text.upsert_value(locale, value.to_string());
    }

    fn take_collected(&mut self) -> TestCollector {
        std::mem::take(&mut *self.world_mut().resource_mut::<TestCollector>())
    }
}

fn assert_text_item(
    item: &AspectWithId,
    expected_id: EagleVisionId,
    expected_locale: LocaleId,
    expected_value: &str,
) {
    assert_eq!(item.id, expected_id);

    match &item.aspect {
        AspectData::Text(text) => {
            assert_eq!(text.locale, expected_locale);
            assert_eq!(text.value, expected_value);
        },

        _ => assert!(false)
    }
}

#[test]
fn one_shot_snapshot_produces_snapshot_without_subscription() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    let name = t.spawn_project_name(en, "Original");
    let view = t.view(&[en]);

    let req = t.snapshot(view, SquakQuery::ProjectName);
    t.turn();

    let collected = t.take_collected();

    assert_eq!(collected.snapshots.len(), 1);
    assert_eq!(collected.snapshots[0].id, req);
    assert_eq!(collected.snapshots[0].snapshot.sub_id, None);
    assert_eq!(collected.snapshots[0].snapshot.items.len(), 1);
    assert_text_item(&collected.snapshots[0].snapshot.items[0], name, en, "Original");

    assert_eq!(collected.completions.len(), 1);
    assert_eq!(collected.completions[0].request, req);

    assert!(collected.diffs.is_empty());
    assert!(collected.rejections.is_empty());
}

#[test]
fn subscribe_registers_query_and_emits_initial_snapshot() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    let name = t.spawn_project_name(en, "Original");
    let view = t.view(&[en]);
    let sub = SubscriptionId(7);
    t.turn();

    let req = t.subscribe(view, sub, SquakQuery::ProjectName);
    t.turn();

    {
        let subscriptions = t.world().get::<Subscriptions>(view.inner()).unwrap();
        assert!(subscriptions.queries.contains_key(&sub));
    }

    let collected = t.take_collected();

    assert_eq!(collected.snapshots.len(), 1);
    assert_eq!(collected.snapshots[0].id, req);
    assert_eq!(collected.snapshots[0].snapshot.sub_id, Some(sub));
    assert_eq!(collected.snapshots[0].snapshot.items.len(), 1);
    assert_text_item(&collected.snapshots[0].snapshot.items[0], name, en, "Original");

    assert_eq!(collected.completions.len(), 1);
    assert_eq!(collected.completions[0].request, req);

    assert!(collected.diffs.is_empty());
}

#[test]
fn duplicate_subscription_rejects_without_queueing_snapshot() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    t.spawn_project_name(en, "Original");
    let view = t.view(&[en]);
    let sub = SubscriptionId(7);

    // First subscribe succeeds.
    t.subscribe(view, sub, SquakQuery::ProjectName);
    t.turn();
    let _ = t.take_collected(); // Clear first round outputs.

    // Second subscribe with same sub_id rejects.
    let second_req = t.subscribe(view, sub, SquakQuery::ProjectName);
    t.turn();

    let collected = t.take_collected();

    assert_eq!(collected.rejections.len(), 1);
    assert_eq!(collected.rejections[0].request, second_req);
    assert!(matches!(
        collected.rejections[0].reason,
        SubscriptionRejectionReason::DuplicateSubscription(id) if id == sub
    ));

    assert!(collected.snapshots.is_empty());
    assert!(collected.completions.is_empty());
    assert!(collected.diffs.is_empty());
}

#[test]
fn unsubscribe_removes_subscription_and_stops_diffs() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    t.spawn_project_name(en, "Original");
    let view = t.view(&[en]);
    let sub = SubscriptionId(7);

    t.subscribe(view, sub, SquakQuery::ProjectName);
    t.turn();
    let _ = t.take_collected(); // Clear initial snapshot/completion.

    let unsub_req = t.unsubscribe(view, sub);
    t.turn();

    let collected = t.take_collected();

    assert_eq!(collected.completions.len(), 1);
    assert_eq!(collected.completions[0].request, unsub_req);

    {
        let subscriptions = t.world().get::<Subscriptions>(view.inner()).unwrap();
        assert!(!subscriptions.queries.contains_key(&sub));
    }

    // Change project name after unsubscribe.
    t.update_project_name(en, "Renamed");
    t.turn();

    let post_unsub = t.take_collected();
    assert!(post_unsub.diffs.is_empty());
}

#[test]
fn unknown_unsubscribe_rejects() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    let view = t.view(&[en]);
    let sub = SubscriptionId(99);

    let req = t.unsubscribe(view, sub);
    t.turn();

    let collected = t.take_collected();

    assert_eq!(collected.rejections.len(), 1);
    assert_eq!(collected.rejections[0].request, req);
    assert!(matches!(
        collected.rejections[0].reason,
        SubscriptionRejectionReason::UnknownSubscription(id) if id == sub
    ));

    assert!(collected.completions.is_empty());
}

#[test]
fn changed_project_name_produces_diff_without_new_completion() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    let name = t.spawn_project_name(en, "Original");
    let view = t.view(&[en]);
    let sub = SubscriptionId(7);

    let subscribe_req = t.subscribe(view, sub, SquakQuery::ProjectName);
    t.turn();

    let initial = t.take_collected();
    assert_eq!(initial.snapshots.len(), 1);
    assert_eq!(initial.snapshots[0].id, subscribe_req);
    assert_eq!(initial.completions.len(), 1);

    // Change the project name.
    t.update_project_name(en, "Renamed");
    t.turn();

    let diff_collected = t.take_collected();

    assert_eq!(diff_collected.diffs.len(), 1);
    assert_eq!(diff_collected.diffs[0].view.inner(), view.inner());
    assert_eq!(diff_collected.diffs[0].id, sub);
    assert_eq!(diff_collected.diffs[0].diff.modified.len(), 1);
    assert_text_item(&diff_collected.diffs[0].diff.modified[0], name, en, "Renamed");

    // No new completions for async diffs.
    assert!(diff_collected.completions.is_empty());
    assert!(diff_collected.snapshots.is_empty());
}

#[test]
fn same_subscription_id_on_different_views_is_disambiguated_by_view() {
    let source = SourceId(1);
    let en = LocaleId::new(source, 0);
    let es = LocaleId::new(source, 1);

    let mut t = SubscriptionTest::new();

    let name = t.spawn_project_name(en, "English");
    t.update_project_name(es, "Spanish");

    t.turn();

    let view_en = t.view(&[en]);
    let view_es = t.view(&[es]);
    let sub = SubscriptionId(1);

    t.subscribe(view_en, sub, SquakQuery::ProjectName);
    t.subscribe(view_es, sub, SquakQuery::ProjectName);
    t.turn();
    let _ = t.take_collected(); // Clear initial snapshots.

    t.update_project_name(en, "Renamed English");
    t.update_project_name(es, "Renamed Spanish");
    t.turn();

    let collected = t.take_collected();
    assert_eq!(collected.diffs.len(), 2);

    let en_diff = collected.diffs.iter().find(|d| d.view.inner() == view_en.inner()).unwrap();
    let es_diff = collected.diffs.iter().find(|d| d.view.inner() == view_es.inner()).unwrap();

    assert_eq!(en_diff.id, sub);
    assert_eq!(es_diff.id, sub);

    assert_text_item(&en_diff.diff.modified[0], name, en, "Renamed English");
    assert_text_item(&es_diff.diff.modified[0], name, es, "Renamed Spanish");
}

#[test]
fn view_locale_preference_selects_localized_text() {
    let source = SourceId(1);
    let en = LocaleId::new(source, 0);
    let es = LocaleId::new(source, 1);

    let mut t = SubscriptionTest::new();

    let name = t.spawn_project_name(en, "English");
    t.update_project_name(es, "Spanish");

    t.turn();

    let view = t.view(&[es, en]);
    let sub = SubscriptionId(1);

    t.subscribe(view, sub, SquakQuery::ProjectName);
    t.turn();

    let initial = t.take_collected();
    assert_eq!(initial.snapshots.len(), 1);
    assert_text_item(&initial.snapshots[0].snapshot.items[0], name, es, "Spanish");

    t.update_project_name(es, "Español");
    t.turn();

    let diff_collected = t.take_collected();
    assert_eq!(diff_collected.diffs.len(), 1);
    assert_text_item(&diff_collected.diffs[0].diff.modified[0], name, es, "Español");
}

#[test]
fn subscribe_same_turn_as_change_emits_snapshot_but_no_diff() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    let name = t.spawn_project_name(en, "Original");
    let view = t.view(&[en]);
    let sub = SubscriptionId(7);
    t.turn(); // Clear spawn-time change ticks.

    // Change and subscribe before the subscription system runs.
    t.update_project_name(en, "Renamed");
    let req = t.subscribe(view, sub, SquakQuery::ProjectName);
    t.turn();

    let collected = t.take_collected();

    assert_eq!(collected.snapshots.len(), 1);
    assert_eq!(collected.snapshots[0].id, req);
    // The snapshot carries the new value...
    assert_text_item(&collected.snapshots[0].snapshot.items[0], name, en, "Renamed");
    // ...so no diff may accompany it.
    assert!(collected.diffs.is_empty());

    // Next turn, with no further changes, still nothing.
    t.turn();
    assert!(t.take_collected().diffs.is_empty());

    // And diffs resume normally afterward.
    t.update_project_name(en, "Renamed again");
    t.turn();
    let after = t.take_collected();
    assert_eq!(after.diffs.len(), 1);
    assert_text_item(&after.diffs[0].diff.modified[0], name, en, "Renamed again");
}

// These last two tests are related to the project name snapshots directly.

#[test]
fn missing_project_name_snapshot_is_empty() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    let view = t.view(&[en]);

    let req = t.snapshot(view, SquakQuery::ProjectName);
    t.turn();

    let collected = t.take_collected();

    assert_eq!(collected.snapshots.len(), 1);
    assert_eq!(collected.snapshots[0].id, req);
    assert_eq!(collected.snapshots[0].snapshot.sub_id, None);
    assert!(collected.snapshots[0].snapshot.items.is_empty());

    assert_eq!(collected.completions.len(), 1);
    assert_eq!(collected.completions[0].request, req);
}

#[test]
fn unrelated_text_change_does_not_match_project_name_subscription() {
    let en = LocaleId::new(SourceId(1), 0);
    let mut t = SubscriptionTest::new();

    t.spawn_project_name(en, "Original");
    let view = t.view(&[en]);
    let sub = SubscriptionId(1);

    t.subscribe(view, sub, SquakQuery::ProjectName);
    t.turn();
    let _ = t.take_collected();

    // Spawn unrelated text.
    let other = t.text_id();
    t.world_mut().spawn((
        Aspect::new(other),
        Text::new(en.as_ref_link(), "not project name"),
    ));

    t.turn();

    let collected = t.take_collected();
    assert!(collected.diffs.is_empty());
}