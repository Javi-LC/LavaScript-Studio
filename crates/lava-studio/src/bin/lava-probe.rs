//! Real WebSocket integration probe. Reads the token from a local config file, never argv/logs.
use lava_core::Project;
use lava_protocol::{ClientMessage, Envelope, Patch, ServerMessage, TransportAction};
use std::{path::Path, time::Duration};
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};
type Socket = WebSocket<MaybeTlsStream<std::net::TcpStream>>;

fn receive(socket: &mut Socket, id: u64) -> Envelope<ServerMessage> {
    loop {
        if let Message::Text(text) = socket.read().expect("server response") {
            let e: Envelope<ServerMessage> =
                serde_json::from_str(&text).expect("typed server message");
            assert_eq!(e.version, 1);
            if e.request_id == id {
                return e;
            }
        }
    }
}
fn send(socket: &mut Socket, id: u64, msg: ClientMessage) {
    socket
        .send(Message::Text(
            serde_json::to_string(&Envelope::new(id, msg))
                .unwrap()
                .into(),
        ))
        .unwrap();
}
fn connect(url: &str) -> Socket {
    let (mut socket, _) = tungstenite::connect(url).expect("real Fabric listener");
    if let MaybeTlsStream::Plain(tcp) = socket.get_mut() {
        tcp.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
    }
    socket
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let config = args
        .get(1)
        .expect("usage: lava-probe <server/config/lavascript.json>");
    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(config).expect("server config")).unwrap();
    let token = config["token"].as_str().unwrap();
    let url = format!("ws://127.0.0.1:{}", config["port"].as_u64().unwrap());
    let mut denied = connect(&url);
    send(
        &mut denied,
        1,
        ClientMessage::Hello {
            token: "incorrect-token".into(),
        },
    );
    assert!(matches!(
        receive(&mut denied, 1).message,
        ServerMessage::Error { .. }
    ));
    drop(denied);
    let mut socket = connect(&url);
    send(
        &mut socket,
        1,
        ClientMessage::Hello {
            token: token.into(),
        },
    );
    assert!(matches!(
        receive(&mut socket, 1).message,
        ServerMessage::Welcome { .. }
    ));
    let project = Project::load(Path::new("examples/anillo.lava")).unwrap();
    send(
        &mut socket,
        2,
        ClientMessage::Load {
            project: project.clone(),
        },
    );
    let revision = match receive(&mut socket, 2).message {
        ServerMessage::Ack { revision } => revision,
        other => panic!("unexpected {other:?}"),
    };
    let mut modified = project.clone();
    modified.objects[0].transform.position.x = 2.0;
    let patch = Patch::between(&project, &modified).unwrap();
    send(
        &mut socket,
        3,
        ClientMessage::Patch {
            base_revision: revision + 99,
            patch: patch.clone(),
        },
    );
    assert!(matches!(
        receive(&mut socket, 3).message,
        ServerMessage::Error { .. }
    ));
    send(
        &mut socket,
        4,
        ClientMessage::Patch {
            base_revision: revision,
            patch,
        },
    );
    assert!(
        matches!(receive(&mut socket,4).message,ServerMessage::Ack {revision:r} if r==revision+1)
    );
    send(
        &mut socket,
        5,
        ClientMessage::Transport {
            action: TransportAction::Play,
            time: 1.0,
            origin: [0.0, 80.0, 0.0],
            dimension: "minecraft:overworld".into(),
        },
    );
    assert!(matches!(
        receive(&mut socket, 5).message,
        ServerMessage::TransportState { playing: true, .. }
    ));
    let state = receive(&mut socket, 0);
    assert!(
        matches!(state.message,ServerMessage::TransportState {playing:true,time,sampled_particles,..} if time>1.0 && sampled_particles>0)
    );
    send(
        &mut socket,
        6,
        ClientMessage::Transport {
            action: TransportAction::Stop,
            time: 0.0,
            origin: [0.0, 80.0, 0.0],
            dimension: "minecraft:overworld".into(),
        },
    );
    assert!(matches!(
        receive(&mut socket, 6).message,
        ServerMessage::TransportState {
            playing: false,
            time: 0.0,
            ..
        }
    ));
    socket.close(None).unwrap();
    println!(
        "FABRIC_E2E_OK authentication, load, stale-revision rejection, incremental patch, real server playback, stop"
    );
}
