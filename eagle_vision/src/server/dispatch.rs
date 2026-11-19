use crate::op::{ClientMessage, ClientOp};
use crate::{bevy::prelude::*};
use crate::engine_plugin::{ClientEntity, MayWrite, PreferredLocale, WhoEdits};
use crate::subscription::{SubscriptionRequestIdGen};
use super::*;

impl<'w, 's> Commands<'w, 's> {
    fn emit_client_op<M: ClientMessage>(
        &mut self,
        message: M,
        client: Entity, // The Entity is both a Session and a Client.
        req_id: RequestId
    ) {
        self
        .spawn(SessionRequest { session: client, req_id })
        .observe(super::on_op_completed)
        .observe(super::on_op_rejected)
        .trigger(|op| ClientOp { op, client, message, });
    }

    fn emit_unimplemented_op(
        &mut self,
        session: Entity,
        req_id: RequestId,
    ) {
        self
        .spawn(SessionRequest { session, req_id })
        .observe(super::on_op_rejected)
        .trigger(|op| crate::op::UnimplementedOp { op });
    }
}

pub(super) fn dispatch_requests (
    mut commands: Commands,
    mut inbox: MessageReader<IncomingClientRequest>,
    sessions: Res<Sessions>,
    mut sub_req_id_gen: ResMut<SubscriptionRequestIdGen>,
    mut tracker: ResMut<RequestTracker>,
) {
    for IncomingClientRequest { session: sess_id, request: ClientRequest { id: req_id, body }} in inbox.read().cloned() {
        let session_eid = sessions[sess_id];
        let client = session_eid;

        // #[TODO(Havvy)]: Make anything needing a sub_req_id an entity event. The Entity *is* the SubReq ID.
        let sub_req_id = sub_req_id_gen.next();

        match body {
            // #[Section(Begin)] Query Requests
            // #[Safety(ViewEntity::new_unchecked)]: The session entities are always initialized with View components.

            ClientRequestBody::Snapshot { query } => {
                tracker.track_sub_req(sub_req_id, sess_id, req_id);

                commands.trigger(crate::subscription::Snapshot {
                    id: sub_req_id,
                    view: ClientEntity::new_unchecked(session_eid),
                    query,
                });
            },

            ClientRequestBody::Subscribe { id, query } => {
                tracker.track_sub_req(sub_req_id, sess_id, req_id);

                commands.trigger(crate::subscription::Subscribe {
                    id: sub_req_id,
                    view: ClientEntity::new_unchecked(session_eid),
                    sub_id: id,
                    query,
                });
            },

            ClientRequestBody::Unsubscribe { id } => {
                tracker.track_sub_req(sub_req_id, sess_id, req_id);

                commands.trigger(crate::subscription::Unsubscribe {
                    id: sub_req_id,
                    view: ClientEntity::new_unchecked(session_eid),
                    sub_id: id,
                });
            },
            // #[Section(End)]: Query Requests

            // #[Section(Begin)]: Op requests
            ClientRequestBody::SetProjectName { locale: _locale, name } => {
                commands.emit_client_op(op::set_project_name::SetProjectNameMessage {
                    name,
                    editor: WhoEdits,
                    preferred_locale: PreferredLocale,
                    may_write: MayWrite,
                }, client, req_id);
            },

            ClientRequestBody::CreateAttributeDefinition { id } => {
                commands.emit_client_op(op::create_attr_defn::CreateAttributeDefinitionMessage {
                    id,
                    editor: WhoEdits,
                    may_write: MayWrite,
                }, client, req_id);
            },

            ClientRequestBody::CreateComment { id: comment, body, on } => {
                commands.emit_client_op(op::create_comment::CreateCommentMessage {
                    comment, body, on,
                    editor: WhoEdits,
                    may_write: MayWrite,
                }, client, req_id);
            },

            ClientRequestBody::CreateAttribute { id, on, definition } => {
                commands.emit_client_op(op::apply_attr::CreateAttributeMessage {
                    id, definition, on,
                    editor: WhoEdits,
                    may_write: MayWrite,
                }, client, req_id);
            },

            ClientRequestBody::CreateText { id, text, locale } => {
                if locale.is_some() {
                    commands.emit_unimplemented_op(client, req_id);
                } else {
                    commands.emit_client_op(op::create_text::CreateTextMessage {
                        id, text,
                        may_write: MayWrite,
                        locale: PreferredLocale,
                        editor: WhoEdits,
                    }, client, req_id);
                }
            },

            // #[Section(End)]: Op requests

            _ => {
                commands.emit_unimplemented_op(client, req_id);
            }
        }
    }
}