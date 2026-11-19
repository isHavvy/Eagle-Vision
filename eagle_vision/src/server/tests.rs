use super::*;

use crate::aspect::metadata::ProjectName;
use crate::aspect::text::Text;
use crate::engine_plugin::View;
use crate::schedule::Update;
use crate::subscription::{SnapshotRequests, SubscriptionPlugin};

use eagle_squak::id::TextId;
use eagle_squak::protocol::subscription::AspectData;
use eagle_squak::protocol::SubscriptionId;
use eagle_squak::query::SquakQuery;

struct ServerTest {
    app: App,
    session_id: SessionId,
    session_eid: Entity,
    next_request: u64,
}

impl ServerTest {
    fn new() -> Self {
        let mut app = App::empty();

        app.init_schedule(Update);
        app.add_plugins((EagleVisionServerPlugin, SubscriptionPlugin));

        // dispatch_requests requires these resources even when only
        // subscription requests are dispatched.
        app.init_resource::<IdEntityMap>();
        app.init_resource::<OpIdGen>();

        app.finish();
        app.cleanup();

        let en = LocaleId::new(SourceId(1), 0);
        let editor = EditorId::new(SourceId(1), 1);

        let world = app.world_mut();

        // The project name the snapshot will carry.
        let text_id = TextId::new(SourceId(0xFFFFFFFF), 1);
        world.spawn((
            text_id.as_untyped(),
            Text::new(en, "5456"),
            ProjectName,
        ));

        // A session shaped like handle_hello's output, minus the handshake.
        let session_id = SessionId(1);
        let session_eid = world.spawn((
            Session { id: session_id, editor, source: None, readonly: true },
            View { locales: [en].into_iter().collect() },
            Outbox::default(),
            Subscriptions::default(),
            SnapshotRequests::default(),
        )).id();

        world.resource_mut::<Sessions>().insert(session_id, session_eid);

        Self { app, session_id, session_eid, next_request: 1 }
    }

    fn request(&mut self, body: ClientRequestBody) -> RequestId {
        let id = RequestId(self.next_request);
        self.next_request += 1;

        self.app.world_mut().write_message(IncomingClientRequest {
            session: self.session_id,
            request: ClientRequest { id, body },
        });

        id
    }

    fn turn(&mut self) {
        let world = self.app.world_mut();
        world.run_schedule(Update);
        world.flush();
        world.clear_trackers();
    }

    fn take_outbox(&mut self) -> Vec<ServerMessage> {
        let mut outbox = self.app.world_mut().get_mut::<Outbox>(self.session_eid).unwrap();
        std::mem::take(&mut outbox.0).into_iter().collect()
    }
}

/// Regression: completion used to be handled by an instantaneous observer that
/// untracked the request during EngineSet::UpdateSubscriptions, before
/// route_subscription_outputs could find the session for the snapshot.
#[test]
fn subscribe_snapshot_is_delivered_before_completion_untracks_request() {
    let mut t = ServerTest::new();
    t.turn(); // Clear spawn-time change ticks.

    let sub = SubscriptionId(1);
    let req = t.request(ClientRequestBody::Subscribe { id: sub, query: SquakQuery::ProjectName });
    t.turn();

    let outbox = t.take_outbox();
    assert_eq!(outbox.len(), 2, "expected Snapshot + CommandComplete, got {outbox:?}");

    match &outbox[0] {
        ServerMessage::Snapshot { id, snapshot } => {
            assert_eq!(*id, req);
            assert_eq!(snapshot.sub_id, Some(sub));
            assert_eq!(snapshot.items.len(), 1);

            match &snapshot.items[0].aspect {
                AspectData::Text(text) => assert_eq!(text.value, "5456"),
                other => panic!("expected Text aspect, got {other:?}"),
            }
        },
        other => panic!("expected Snapshot first, got {other:?}"),
    }

    assert!(matches!(&outbox[1], ServerMessage::CommandComplete { id } if *id == req));

    // The request is untracked only after delivery.
    assert!(t.app.world().resource::<RequestTracker>().0.is_empty());
}

/// One-shot snapshots go through the same track → produce → route → complete
/// path, so they get the same regression coverage.
#[test]
fn one_shot_snapshot_is_delivered_then_completed() {
    let mut t = ServerTest::new();
    t.turn();

    let req = t.request(ClientRequestBody::Snapshot { query: SquakQuery::ProjectName });
    t.turn();

    let outbox = t.take_outbox();
    assert_eq!(outbox.len(), 2, "expected Snapshot + CommandComplete, got {outbox:?}");

    assert!(matches!(&outbox[0], ServerMessage::Snapshot { id, snapshot }
        if *id == req && snapshot.sub_id.is_none()));
    assert!(matches!(&outbox[1], ServerMessage::CommandComplete { id } if *id == req));

    assert!(t.app.world().resource::<RequestTracker>().0.is_empty());
}

/// Unsubscribe produces no snapshot; its completion message alone must still
/// untrack and answer the request.
#[test]
fn unsubscribe_completes_without_snapshot() {
    let mut t = ServerTest::new();
    t.turn();

    let sub = SubscriptionId(1);
    t.request(ClientRequestBody::Subscribe { id: sub, query: SquakQuery::ProjectName });
    t.turn();
    let _ = t.take_outbox();

    let unsub_req = t.request(ClientRequestBody::Unsubscribe { id: sub });
    t.turn();

    let outbox = t.take_outbox();
    assert_eq!(outbox.len(), 1, "expected only CommandComplete, got {outbox:?}");
    assert!(matches!(&outbox[0], ServerMessage::CommandComplete { id } if *id == unsub_req));

    assert!(t.app.world().resource::<RequestTracker>().0.is_empty());
}