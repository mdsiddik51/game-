use std::time::Duration;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use crate::{
    auth::verify_jwt,
    errors::AppError,
    game_engine::RoomActorCommand,
    models::{
        ClientCommand, ClientCommandEnvelope, ServerEvent, ServerEventEnvelope, PROTOCOL_VERSION,
    },
    state::AppState,
    utils::normalize_room_code,
};

#[derive(Debug, Deserialize)]
pub struct WsConnectQuery {
    pub token: String,
    pub room_code: String,
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsConnectQuery>,
    State(state): State<AppState>,
) -> Result<Response, AppError> {
    let claims = verify_jwt(&query.token, &state.config.jwt_secret)?;
    let room_code = normalize_room_code(&query.room_code)
        .ok_or_else(|| AppError::BadRequest("Invalid 6-character room code".to_string()))?;

    let handle = state
        .rooms
        .get_handle(&room_code)
        .await
        .ok_or_else(|| AppError::NotFound("Room not found or expired".to_string()))?;

    Ok(ws.on_upgrade(move |socket| handle_socket(socket, handle.sender, claims.sub, room_code)))
}

async fn handle_socket(
    socket: WebSocket,
    room_tx: mpsc::Sender<RoomActorCommand>,
    user_id: Uuid,
    room_code: String,
) {
    let conn_id = Uuid::new_v4();
    let (sink_tx, mut sink_rx) = mpsc::channel::<ServerEventEnvelope>(128);

    let (reply_tx, reply_rx) = oneshot::channel();
    if room_tx
        .send(RoomActorCommand::ConnectSocket {
            user_id,
            conn_id,
            sink: sink_tx,
            reply: reply_tx,
        })
        .await
        .is_err()
    {
        return;
    }

    let Ok(connect_res) = reply_rx.await else {
        return;
    };

    let (mut ws_sender, mut ws_receiver) = socket.split();

    if let Err(err) = connect_res {
        let err_env = ServerEventEnvelope::new(ServerEvent::ConnectionError {
            code: err.code().to_string(),
            message: err.to_string(),
            command_id: None,
        });
        if let Ok(json) = serde_json::to_string(&err_env) {
            let _ = ws_sender.send(Message::Text(json.into())).await;
        }
        let _ = ws_sender.close().await;
        return;
    }

    let send_task = tokio::spawn(async move {
        let mut heartbeat = tokio::time::interval(Duration::from_secs(25));
        loop {
            tokio::select! {
                _ = heartbeat.tick() => {
                    if ws_sender.send(Message::Ping(Vec::new().into())).await.is_err() {
                        break;
                    }
                }
                maybe_env = sink_rx.recv() => {
                    match maybe_env {
                        Some(env) => {
                            if let Ok(json) = serde_json::to_string(&env) {
                                if ws_sender.send(Message::Text(json.into())).await.is_err() {
                                    break;
                                }
                            }
                        }
                        None => break,
                    }
                }
            }
        }
    });

    while let Some(Ok(msg)) = ws_receiver.next().await {
        match msg {
            Message::Text(text) => {
                if text.len() > 16_384 {
                    continue;
                }
                match serde_json::from_str::<ClientCommandEnvelope>(&text) {
                    Ok(env) => {
                        if env.version != PROTOCOL_VERSION {
                            tracing::warn!(
                                version = env.version,
                                "Unsupported WS protocol version"
                            );
                            continue;
                        }
                        // Ensure commands targeting a room match the authenticated room socket
                        let matches_room = match &env.command {
                            ClientCommand::RoomJoin { room_code: rc }
                            | ClientCommand::RoomLeave { room_code: rc }
                            | ClientCommand::PlayerReady { room_code: rc, .. }
                            | ClientCommand::MissionStart { room_code: rc, .. }
                            | ClientCommand::PlayerMove { room_code: rc, .. }
                            | ClientCommand::PuzzleInteract { room_code: rc, .. }
                            | ClientCommand::PuzzleSubmit { room_code: rc, .. }
                            | ClientCommand::ChatSend { room_code: rc, .. }
                            | ClientCommand::GameRequestHint { room_code: rc, .. } => {
                                rc.trim().eq_ignore_ascii_case(&room_code)
                            }
                            ClientCommand::SystemPing { .. } => true,
                        };
                        if !matches_room {
                            continue;
                        }
                        if room_tx
                            .send(RoomActorCommand::ClientWsCommand {
                                user_id,
                                command_id: env.command_id,
                                command: env.command,
                            })
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    Err(e) => {
                        tracing::debug!(error = %e, "Malformed WS command payload");
                    }
                }
            }
            Message::Close(_) => break,
            Message::Pong(_) | Message::Ping(_) | Message::Binary(_) => {}
        }
    }

    send_task.abort();
    let _ = room_tx
        .send(RoomActorCommand::DisconnectSocket { user_id, conn_id })
        .await;
}
