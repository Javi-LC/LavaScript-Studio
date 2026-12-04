use lava_protocol::{ClientMessage, Envelope, MAX_MESSAGE_BYTES, PROTOCOL_VERSION, ServerMessage};
use std::{
    net::{TcpStream, ToSocketAddrs},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::Duration,
};
use tungstenite::{Message, client::IntoClientRequest, stream::MaybeTlsStream};

pub struct Connection {
    pub outgoing: SyncSender<Envelope<ClientMessage>>,
    pub incoming: Receiver<Result<Envelope<ServerMessage>, String>>,
}

impl Connection {
    pub fn start(endpoint: String, token: String, ctx: eframe::egui::Context) -> Self {
        let (tx, commands) = mpsc::sync_channel::<Envelope<ClientMessage>>(32);
        let (events, rx) = mpsc::sync_channel(64);
        thread::spawn(move || {
            let result = run(endpoint, token, commands, &events, &ctx);
            if let Err(error) = result {
                let _ = events.try_send(Err(error));
                ctx.request_repaint();
            }
        });
        Self {
            outgoing: tx,
            incoming: rx,
        }
    }
}

fn run(
    endpoint: String,
    token: String,
    commands: Receiver<Envelope<ClientMessage>>,
    events: &SyncSender<Result<Envelope<ServerMessage>, String>>,
    ctx: &eframe::egui::Context,
) -> Result<(), String> {
    let url = url::Url::parse(&endpoint).map_err(|_| "Dirección WebSocket inválida")?;
    let host = url.host_str().ok_or("Falta el host")?;
    if !matches!(url.scheme(), "ws" | "wss")
        || url.password().is_some()
        || !url.username().is_empty()
    {
        return Err("Usa ws:// o wss:// sin credenciales en la URL".into());
    }
    if url.scheme() == "ws" && !matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "::1") {
        return Err("Las conexiones remotas requieren wss:// (túnel TLS)".into());
    }
    let port = url
        .port_or_known_default()
        .unwrap_or(if url.scheme() == "wss" { 443 } else { 80 });
    let address = (host.trim_matches(['[', ']']), port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("Host sin dirección")?;
    let tcp =
        TcpStream::connect_timeout(&address, Duration::from_secs(5)).map_err(|e| e.to_string())?;
    tcp.set_nodelay(true).map_err(|e| e.to_string())?;
    tcp.set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    tcp.set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    let request = endpoint.into_client_request().map_err(|e| e.to_string())?;
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES));
    let (mut socket, _) = tungstenite::client_tls_with_config(request, tcp, Some(config), None)
        .map_err(|e| e.to_string())?;
    socket
        .send(Message::Text(
            serde_json::to_string(&Envelope::new(0, ClientMessage::Hello { token }))
                .unwrap()
                .into(),
        ))
        .map_err(|e| e.to_string())?;
    match socket.get_mut() {
        MaybeTlsStream::Plain(tcp) => {
            tcp.set_read_timeout(Some(Duration::from_millis(20)))
                .map_err(|e| e.to_string())?;
        }
        MaybeTlsStream::Rustls(tls) => {
            tls.sock
                .set_read_timeout(Some(Duration::from_millis(20)))
                .map_err(|e| e.to_string())?;
        }
        _ => return Err("Transporte TLS no compatible".into()),
    }
    let mut last_received = std::time::Instant::now();
    loop {
        match commands.try_recv() {
            Ok(command) => {
                socket
                    .send(Message::Text(
                        serde_json::to_string(&command)
                            .map_err(|e| e.to_string())?
                            .into(),
                    ))
                    .map_err(|e| e.to_string())?;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                let _ = socket.close(None);
                return Ok(());
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
        match socket.read() {
            Ok(Message::Text(raw)) => {
                let envelope: Envelope<ServerMessage> =
                    serde_json::from_str(&raw).map_err(|e| format!("Respuesta inválida: {e}"))?;
                if envelope.version != PROTOCOL_VERSION {
                    return Err("Versión del protocolo no compatible".into());
                }
                last_received = std::time::Instant::now();
                events
                    .try_send(Ok(envelope))
                    .map_err(|_| "Cola de respuestas llena o desconectada")?;
                ctx.request_repaint();
            }
            Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => {
                last_received = std::time::Instant::now();
                let _ = socket.flush();
            }
            Ok(Message::Close(_)) => return Err("El servidor cerró la conexión".into()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.to_string()),
        }
        if last_received.elapsed() > Duration::from_secs(15) {
            return Err("Tiempo de espera del servidor agotado".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lava_core::Project;
    use lava_protocol::{Patch, ServerMessage};
    use std::net::TcpListener;
    fn receive(socket: &mut tungstenite::WebSocket<TcpStream>) -> Envelope<ClientMessage> {
        loop {
            if let Message::Text(raw) = socket.read().unwrap() {
                return serde_json::from_str(&raw).unwrap();
            }
        }
    }
    fn reply(socket: &mut tungstenite::WebSocket<TcpStream>, id: u64, message: ServerMessage) {
        socket
            .send(Message::Text(
                serde_json::to_string(&Envelope::new(id, message))
                    .unwrap()
                    .into(),
            ))
            .unwrap();
    }
    #[test]
    fn real_worker_authenticates_and_transfers_load_and_delta_to_a_fixture_peer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("ws://{}", listener.local_addr().unwrap());
        let peer = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            assert!(
                matches!(receive(&mut socket).message,ClientMessage::Hello{token} if token=="fixture-only")
            );
            reply(
                &mut socket,
                0,
                ServerMessage::Welcome {
                    revision: 10,
                    minecraft: "fixture, no Minecraft".into(),
                    capabilities: vec!["scene.format.v2".into()],
                },
            );
            let load = receive(&mut socket);
            let ClientMessage::Load { project } = load.message else {
                panic!("load expected")
            };
            project.validate().unwrap();
            reply(
                &mut socket,
                load.request_id,
                ServerMessage::Ack { revision: 11 },
            );
            let update = receive(&mut socket);
            let ClientMessage::Patch {
                base_revision,
                patch,
            } = update.message
            else {
                panic!("patch expected")
            };
            assert_eq!(base_revision, 11);
            let next = patch.apply(&project).unwrap();
            assert_eq!(next.objects[0].effect.radius, 4.0);
            reply(
                &mut socket,
                update.request_id,
                ServerMessage::Ack { revision: 12 },
            );
        });
        let connection = Connection::start(
            endpoint,
            "fixture-only".into(),
            eframe::egui::Context::default(),
        );
        assert!(matches!(
            connection
                .incoming
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .unwrap()
                .message,
            ServerMessage::Welcome { revision: 10, .. }
        ));
        let project = Project::default();
        connection
            .outgoing
            .send(Envelope::new(
                1,
                ClientMessage::Load {
                    project: project.clone(),
                },
            ))
            .unwrap();
        assert!(matches!(
            connection
                .incoming
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .unwrap()
                .message,
            ServerMessage::Ack { revision: 11 }
        ));
        let mut next = project.clone();
        next.objects[0].effect.radius = 4.0;
        let patch = Patch::between(&project, &next).unwrap();
        connection
            .outgoing
            .send(Envelope::new(
                2,
                ClientMessage::Patch {
                    base_revision: 11,
                    patch,
                },
            ))
            .unwrap();
        assert!(matches!(
            connection
                .incoming
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .unwrap()
                .message,
            ServerMessage::Ack { revision: 12 }
        ));
        peer.join().unwrap();
    }
    #[test]
    fn worker_rejects_incompatible_wire_version() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("ws://{}", listener.local_addr().unwrap());
        let peer = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            receive(&mut socket);
            socket
                .send(Message::Text(
                    r#"{"version":99,"request_id":0,"type":"ack","revision":0}"#.into(),
                ))
                .unwrap();
        });
        let connection = Connection::start(
            endpoint,
            "fixture-only".into(),
            eframe::egui::Context::default(),
        );
        let error = connection
            .incoming
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .unwrap_err();
        assert!(error.contains("Versión"));
        peer.join().unwrap();
    }
}
