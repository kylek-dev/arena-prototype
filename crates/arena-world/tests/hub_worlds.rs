//! The front door places players in hub worlds on the world server (ADR
//! 0057 slice 4): `world_join` over the queue socket answers a `world`
//! ticket once the directory exchange after the placement has answered;
//! the page joins the world with it; players who leave the world are taken
//! out of the door's placement.

use std::net::SocketAddr;
use std::time::Duration;

use arena_protocol::{ClientMessage, PROTOCOL_VERSION, ServerMessage};
use arena_world::door::{self, DoorConfig, QueueMessage};
use arena_world::ticket::{TicketKey, from_hex};
use arena_world::{Config, Running, start};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const WAIT: Duration = Duration::from_secs(8);
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn world_server(key: TicketKey) -> Running {
    start(world_config(key)).await.unwrap()
}

fn world_config(key: TicketKey) -> Config {
    let mut config = Config::new(key);
    config.bind = SocketAddr::from(([127, 0, 0, 1], 0));
    config.tick = Duration::from_millis(5);
    config.connections_per_address = 0;
    config.world_limits.grace = 4;
    config
}

async fn door_for(server: Option<&Running>, key: TicketKey) -> door::DoorRunning {
    let play = server.map_or("ws://127.0.0.1:1/play".into(), |server| {
        format!("ws://{}/play", server.addr)
    });
    let mut config = DoorConfig::new(key, play, "http://localhost:8000/".into());
    config.bind = SocketAddr::from(([127, 0, 0, 1], 0));
    config.world_status = server.map(|server| format!("http://{}", server.addr));
    door::start(config).await.unwrap()
}

async fn connect(door: SocketAddr, guest: u128) -> Socket {
    let (mut socket, _) = connect_async(format!("ws://{door}/api/queue"))
        .await
        .unwrap();
    say(
        &mut socket,
        format!(r#"{{"type":"hello","guest":"{guest:032x}"}}"#),
    )
    .await;
    until(&mut socket, |m| {
        matches!(m, QueueMessage::Party { .. }).then_some(())
    })
    .await;
    socket
}

async fn say(socket: &mut Socket, json: String) {
    socket.send(Message::text(json)).await.unwrap();
}

async fn until<T>(socket: &mut Socket, wanted: impl Fn(QueueMessage) -> Option<T>) -> T {
    until_within(WAIT, socket, wanted).await
}

async fn until_within<T>(
    wait: Duration,
    socket: &mut Socket,
    wanted: impl Fn(QueueMessage) -> Option<T>,
) -> T {
    loop {
        let frame = tokio::time::timeout(wait, socket.next())
            .await
            .expect("an answer in time")
            .expect("still open")
            .unwrap();
        let Message::Text(text) = frame else { continue };
        if let Some(found) = wanted(serde_json::from_str(&text).unwrap()) {
            return found;
        }
    }
}

/// Asks for a world; returns (instance, server, ticket).
async fn world_ticket(socket: &mut Socket) -> (String, String, String) {
    say(socket, r#"{"type":"world_join"}"#.into()).await;
    until(socket, |m| match m {
        QueueMessage::World {
            instance,
            server,
            ticket,
            ..
        } => Some((instance, server, ticket)),
        QueueMessage::Refused { code } => panic!("refused: {code}"),
        _ => None,
    })
    .await
}

type WorldSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn enter(server: &str, ticket: &str) -> WorldSocket {
    let (mut socket, _) = connect_async(server).await.unwrap();
    let hello = ClientMessage::Hello {
        protocol: PROTOCOL_VERSION,
        ticket: from_hex(ticket).unwrap(),
        appearance: None,
        class: None,
        stats: None,
    };
    socket.send(Message::binary(hello.encode())).await.unwrap();
    socket
}

async fn next_world(socket: &mut WorldSocket) -> ServerMessage {
    loop {
        let frame = tokio::time::timeout(WAIT, socket.next())
            .await
            .expect("an answer in time")
            .expect("still open")
            .unwrap();
        if let Message::Binary(frame) = frame {
            return ServerMessage::decode(&frame).unwrap();
        }
    }
}

#[tokio::test]
async fn the_door_places_players_together_and_they_meet_in_the_world() {
    let key = TicketKey::random();
    let server = world_server(key.clone()).await;
    let door = door_for(Some(&server), key).await;
    let mut ann = connect(door.addr, 1).await;
    let mut bo = connect(door.addr, 2).await;

    let (instance, play, ticket) = world_ticket(&mut ann).await;
    assert_eq!(play, format!("ws://{}/play", server.addr));
    let mut ann_world = enter(&play, &ticket).await;
    let first = next_world(&mut ann_world).await;
    let ServerMessage::Welcome(welcome) = first else {
        panic!("welcome first, got {first:?}");
    };
    assert!(welcome.hub);

    // Asking twice while placed is refused.
    say(&mut ann, r#"{"type":"world_join"}"#.into()).await;
    let code = until(&mut ann, |m| match m {
        QueueMessage::Refused { code } => Some(code),
        _ => None,
    })
    .await;
    assert_eq!(code, "in_hub");

    // The second player goes to the same (fullest) world.
    let (second, play, ticket) = world_ticket(&mut bo).await;
    assert_eq!(second, instance);
    let mut bo_world = enter(&play, &ticket).await;
    loop {
        if let ServerMessage::Snapshot(snapshot) = next_world(&mut bo_world).await {
            assert_eq!(snapshot.hub_arena().unwrap().players(), 2);
            break;
        }
    }

    // Leaving: the door says so.
    say(&mut bo, r#"{"type":"world_leave"}"#.into()).await;
    let reason = until(&mut bo, |m| match m {
        QueueMessage::HubLeft { reason } => Some(reason),
        _ => None,
    })
    .await;
    assert_eq!(reason, "left");
    drop(bo_world);
    drop(ann_world);
}

#[tokio::test]
async fn players_whose_world_connection_ends_are_taken_out_of_the_hub() {
    let key = TicketKey::random();
    let server = world_server(key.clone()).await;
    let door = door_for(Some(&server), key).await;
    let mut ann = connect(door.addr, 3).await;
    let (_, play, ticket) = world_ticket(&mut ann).await;
    let mut world = enter(&play, &ticket).await;
    // Seen in the world (the next directory exchange confirms it), then
    // gone. Should the exchange miss them, the placement still ends when
    // its confirmation window does: wait past it.
    let _ = next_world(&mut world).await;
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let _ = world.close(None).await;
    let reason = until_within(Duration::from_secs(30), &mut ann, |m| match m {
        QueueMessage::HubLeft { reason } => Some(reason),
        _ => None,
    })
    .await;
    assert_eq!(reason, "left");
    // And may come back.
    let (_, _, again) = world_ticket(&mut ann).await;
    assert!(!again.is_empty());
}

#[tokio::test]
async fn without_a_world_server_status_the_ticket_comes_at_once() {
    let door = door_for(None, TicketKey::random()).await;
    let mut ann = connect(door.addr, 4).await;
    let (instance, play, ticket) = world_ticket(&mut ann).await;
    assert_eq!(instance.len(), 16);
    assert_eq!(play, "ws://127.0.0.1:1/play");
    assert!(!ticket.is_empty());
}

#[tokio::test]
async fn leaving_the_hub_takes_the_player_out_of_the_world_too() {
    let key = TicketKey::random();
    let server = world_server(key.clone()).await;
    let door = door_for(Some(&server), key).await;
    let mut ann = connect(door.addr, 5).await;
    let (_, play, ticket) = world_ticket(&mut ann).await;
    let mut world = enter(&play, &ticket).await;
    let _ = next_world(&mut world).await;
    say(&mut ann, r#"{"type":"world_leave"}"#.into()).await;
    until(&mut ann, |m| {
        matches!(m, QueueMessage::HubLeft { .. }).then_some(())
    })
    .await;
    // The next directory exchange no longer lists them: the world closes
    // their connection, and the old ticket lets nobody back in.
    let code = loop {
        if let ServerMessage::Error(code) = next_world(&mut world).await {
            break code;
        }
    };
    assert_eq!(code, arena_protocol::ErrorCode::MatchOver);
    let mut again = enter(&play, &ticket).await;
    let code = loop {
        if let ServerMessage::Error(code) = next_world(&mut again).await {
            break code;
        }
    };
    assert_eq!(code, arena_protocol::ErrorCode::BadTicket);
}

#[tokio::test]
async fn following_a_stranger_is_refused() {
    let key = TicketKey::random();
    let server = world_server(key.clone()).await;
    let door = door_for(Some(&server), key).await;
    let mut ann = connect(door.addr, 6).await;
    say(
        &mut ann,
        r#"{"type":"world_join","friend":"Nobody#0001"}"#.into(),
    )
    .await;
    let code = until(&mut ann, |m| match m {
        QueueMessage::Refused { code } => Some(code),
        _ => None,
    })
    .await;
    assert_eq!(code, "not_friends");
}

/// Places `socket`'s player in a world and enters it.
async fn in_world(socket: &mut Socket) -> WorldSocket {
    let (_, play, ticket) = world_ticket(socket).await;
    let mut world = enter(&play, &ticket).await;
    let _ = next_world(&mut world).await;
    world
}

async fn refusal(socket: &mut Socket) -> String {
    until(socket, |m| match m {
        QueueMessage::Refused { code } => Some(code),
        _ => None,
    })
    .await
}

#[tokio::test]
async fn an_accepted_challenge_takes_both_players_into_a_1v1() {
    let key = TicketKey::random();
    let server = world_server(key.clone()).await;
    let door = door_for(Some(&server), key).await;
    // Guests 21 and 22 are Guest#0022 and Guest#0023.
    let mut ann = connect(door.addr, 21).await;
    let mut bo = connect(door.addr, 22).await;
    let mut cy = connect(door.addr, 23).await;
    let _ann_world = in_world(&mut ann).await;
    let _bo_world = in_world(&mut bo).await;
    // The next directory exchange confirms both placements.
    tokio::time::sleep(Duration::from_millis(1_500)).await;

    // Only from the hub, and only someone in one's world.
    say(
        &mut cy,
        r#"{"type":"challenge","handle":"Guest#0022"}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut cy).await, "not_in_hub");
    say(
        &mut bo,
        r#"{"type":"challenge","handle":"Guest#0024"}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut bo).await, "no_such_player");

    // Declined: the challenger is told.
    say(
        &mut ann,
        r#"{"type":"challenge","handle":"Guest#0023"}"#.into(),
    )
    .await;
    until(&mut bo, |m| {
        matches!(m, QueueMessage::Challenged { .. }).then_some(())
    })
    .await;
    say(
        &mut bo,
        r#"{"type":"answer_challenge","from":"Guest#0022","accept":false}"#.into(),
    )
    .await;
    let (with, reason) = until(&mut ann, |m| match m {
        QueueMessage::ChallengeEnded { with, reason } => Some((with, reason)),
        _ => None,
    })
    .await;
    assert_eq!((with.as_str(), reason.as_str()), ("Guest#0023", "declined"));
    // One attempt per 2 s (the door's loop clock may read up to a 250 ms
    // tick early).
    tokio::time::sleep(Duration::from_millis(2_500)).await;

    // Named in any case.
    say(
        &mut ann,
        r#"{"type":"challenge","handle":"guest#0023"}"#.into(),
    )
    .await;
    let to = until(&mut ann, |m| match m {
        QueueMessage::ChallengeSent { to } => Some(to),
        QueueMessage::Refused { code } => panic!("refused: {code}"),
        _ => None,
    })
    .await;
    assert_eq!(to, "Guest#0023");
    let (from, remaining) = until(&mut bo, |m| match m {
        QueueMessage::Challenged { from, remaining_ms } => Some((from, remaining_ms)),
        _ => None,
    })
    .await;
    assert_eq!(from, "Guest#0022");
    assert!((1..=30_000).contains(&remaining));

    say(
        &mut bo,
        r#"{"type":"answer_challenge","from":"Guest#0022","accept":true}"#.into(),
    )
    .await;
    let mut seats = Vec::new();
    for socket in [&mut ann, &mut bo] {
        let (mode, seat, match_id) = until(socket, |m| match m {
            QueueMessage::Match {
                mode,
                seat,
                spectator: false,
                match_id,
                ..
            } => Some((mode, seat, match_id)),
            _ => None,
        })
        .await;
        assert_eq!(mode, "1v1");
        seats.push((seat, match_id));
        let reason = until(socket, |m| match m {
            QueueMessage::HubLeft { reason } => Some(reason),
            _ => None,
        })
        .await;
        assert_eq!(reason, "match");
    }
    assert_eq!(seats[0].0, 0, "the challenger takes seat 0");
    assert_eq!(seats[1].0, 1);
    assert_eq!(seats[0].1, seats[1].1, "one match");

    // Answered once only.
    say(
        &mut bo,
        r#"{"type":"answer_challenge","from":"Guest#0022","accept":true}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut bo).await, "challenge_gone");
}

/// The class each seat of `ticket`'s match plays, checked with `key`.
fn seat_classes(key: &TicketKey, ticket: &str) -> Vec<arena_sim::classes::Class> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    key.verify(&from_hex(ticket).unwrap(), now)
        .unwrap()
        .seat_classes()
        .unwrap()
}

/// Challenges take the class choice (ADR 0097) with `challenge` and
/// `answer_challenge`: a class nobody may play refuses the request, which
/// then changes nothing; the accepted 1v1 signs each player's choice.
#[tokio::test]
async fn a_challenge_seats_each_player_in_the_class_they_chose() {
    use arena_sim::classes::Class;
    let key = TicketKey::random();
    let server = world_server(key.clone()).await;
    let door = door_for(Some(&server), key.clone()).await;
    // Guests 31 and 32 are Guest#0032 and Guest#0033.
    let mut ann = connect(door.addr, 31).await;
    let mut bo = connect(door.addr, 32).await;
    let _ann_world = in_world(&mut ann).await;
    let _bo_world = in_world(&mut bo).await;
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let unbuilt = Class::ALL
        .into_iter()
        .find(|&class| !arena_world::ticket::is_seatable(class));

    say(
        &mut ann,
        r#"{"type":"challenge","handle":"Guest#0033","class":"nope"}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut ann).await, "unknown_class");
    if let Some(unbuilt) = unbuilt {
        say(
            &mut ann,
            format!(
                r#"{{"type":"challenge","handle":"Guest#0033","class":"{}"}}"#,
                unbuilt.id()
            ),
        )
        .await;
        assert_eq!(refusal(&mut ann).await, "class_unavailable");
    }
    // A test fixture is never offered at the door (ADR 0099).
    say(
        &mut ann,
        r#"{"type":"challenge","handle":"Guest#0033","class":"test_melee"}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut ann).await, "class_unavailable");
    // Nor is the test class, kept for custom matches (slice 4.1).
    say(
        &mut ann,
        r#"{"type":"challenge","handle":"Guest#0033","class":"test"}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut ann).await, "class_custom_only");
    // The refused requests challenged nobody: the next one is the first.
    say(
        &mut ann,
        r#"{"type":"challenge","handle":"Guest#0033","class":"plaguedoctor"}"#.into(),
    )
    .await;
    until(&mut bo, |m| {
        matches!(m, QueueMessage::Challenged { .. }).then_some(())
    })
    .await;
    // The challenger changes class while the challenge waits: the newer
    // choice is the one the match plays. A refused `set_class` after it
    // proves the door has taken it (one connection's requests keep order).
    say(
        &mut ann,
        r#"{"type":"set_class","class":"nightblade"}"#.into(),
    )
    .await;
    say(&mut ann, r#"{"type":"set_class","class":"nope"}"#.into()).await;
    assert_eq!(refusal(&mut ann).await, "unknown_class");
    say(
        &mut bo,
        r#"{"type":"answer_challenge","from":"Guest#0032","accept":true,"class":"nope"}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut bo).await, "unknown_class");
    // Nor may an accepter holding the test class (slice 4.1), with the
    // answer naming it or not.
    say(
        &mut bo,
        r#"{"type":"answer_challenge","from":"Guest#0032","accept":true,"class":"test"}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut bo).await, "class_custom_only");
    say(&mut bo, r#"{"type":"set_class","class":"test"}"#.into()).await;
    say(
        &mut bo,
        r#"{"type":"answer_challenge","from":"Guest#0032","accept":true}"#.into(),
    )
    .await;
    assert_eq!(refusal(&mut bo).await, "class_custom_only");
    // Still open: a refused answer did not answer it.
    say(
        &mut bo,
        r#"{"type":"answer_challenge","from":"Guest#0032","accept":true,"class":"plaguedoctor","stats":{"cast_speed":4,"crit":5,"defense":6,"ruin":7}}"#
            .into(),
    )
    .await;
    let mut tickets = Vec::new();
    for socket in [&mut ann, &mut bo] {
        tickets.push(
            until(socket, |m| match m {
                QueueMessage::Match { seat, ticket, .. } => Some((seat, ticket)),
                QueueMessage::Refused { code } => panic!("refused: {code}"),
                _ => None,
            })
            .await,
        );
    }
    let classes = seat_classes(&key, &tickets[0].1);
    assert_eq!(
        classes[tickets[0].0],
        Class::Nightblade,
        "the challenger's latest choice, made after challenging"
    );
    assert_eq!(
        classes[tickets[1].0],
        Class::PlagueDoctor,
        "the accepter's choice"
    );
    let claims = key.verify(&from_hex(&tickets[0].1).unwrap(), 0).unwrap();
    let builds = claims.seat_stats().unwrap();
    assert_eq!(
        builds[tickets[1].0],
        arena_sim::stats::StatPoints {
            cast_speed: 4,
            crit: 5,
            defense: 6,
            ruin: 7
        },
        "the accepter's build"
    );
    assert_eq!(
        builds[tickets[0].0],
        arena_sim::stats::StatPoints::default_build()
    );
}

/// The class this player chooses applies in the hub at once (ADR 0128):
/// the world swaps their fighter on `SetClass`, one the door would offer;
/// a class it does not offer (the test class, kept for custom matches;
/// slice 4.1) is refused with `ClassNotOffered`, in the `Hello` or later.
#[tokio::test]
async fn a_class_choice_in_the_hub_swaps_the_fighter_at_once() {
    use arena_protocol::WireClass;
    use arena_sim::classes::Class;
    let key = TicketKey::random();
    let mut config = world_config(key.clone());
    // Every snapshot in full, so each one tells the class.
    config.world_limits.keyframe_every = 1;
    let server = start(config).await.unwrap();
    let door = door_for(Some(&server), key).await;
    let mut ann = connect(door.addr, 1).await;
    let (_, play, ticket) = world_ticket(&mut ann).await;
    // The Hello names the class to join as.
    let (mut world, _) = connect_async(play.as_str()).await.unwrap();
    let hello = ClientMessage::Hello {
        protocol: PROTOCOL_VERSION,
        ticket: from_hex(&ticket).unwrap(),
        appearance: None,
        class: Some(WireClass(Class::Nightblade)),
        stats: None,
    };
    world.send(Message::binary(hello.encode())).await.unwrap();
    let ServerMessage::Welcome(welcome) = next_world(&mut world).await else {
        panic!("welcome first");
    };
    let actor = usize::from(welcome.actor);
    loop {
        if let ServerMessage::Snapshot(first) = next_world(&mut world).await {
            assert_eq!(first.fighters[actor].class.0, Class::Nightblade);
            break;
        }
    }
    let choose = |class| {
        Message::binary(
            ClientMessage::SetClass {
                class: WireClass(class),
            }
            .encode(),
        )
    };
    world.send(choose(Class::Gladiator)).await.unwrap();
    loop {
        let ServerMessage::Snapshot(snapshot) = next_world(&mut world).await else {
            continue;
        };
        let fighter = &snapshot.fighters[actor];
        if fighter.class.0 == Class::Gladiator {
            assert_eq!(
                fighter.health,
                arena_sim::arena::max_health(Class::Gladiator)
            );
            break;
        }
    }
    // The test class is refused, and the connection closed (slice 4.1).
    world.send(choose(Class::Test)).await.unwrap();
    loop {
        match next_world(&mut world).await {
            ServerMessage::Error(code) => {
                assert_eq!(code, arena_protocol::ErrorCode::ClassNotOffered);
                break;
            }
            ServerMessage::Snapshot(snapshot) => {
                assert_eq!(snapshot.fighters[actor].class.0, Class::Gladiator);
            }
            _ => {}
        }
    }
    drop(world);
    // So is a `Hello` naming it, or a fixture (the same hub ticket).
    for refused in [Class::Test, Class::TestMelee] {
        let (mut world, _) = connect_async(play.as_str()).await.unwrap();
        let hello = ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            ticket: from_hex(&ticket).unwrap(),
            appearance: None,
            class: Some(WireClass(refused)),
            stats: None,
        };
        world.send(Message::binary(hello.encode())).await.unwrap();
        assert_eq!(
            next_world(&mut world).await,
            ServerMessage::Error(arena_protocol::ErrorCode::ClassNotOffered),
            "{refused:?}"
        );
    }
}

/// The build this player chooses (ADR 0164) goes with their `Hello` into the
/// hub, changes at once on `SetStats` and stays through a class change.
#[tokio::test]
async fn a_build_in_the_hub_joins_changes_and_outlives_a_class_change() {
    use arena_protocol::{WireClass, WireStats};
    use arena_sim::classes::Class;
    use arena_sim::stats::StatPoints;
    let build = |cast_speed, crit, defense| {
        WireStats(StatPoints {
            cast_speed,
            crit,
            defense,
            ruin: 0,
        })
    };
    let key = TicketKey::random();
    let mut config = world_config(key.clone());
    // Every snapshot in full, so each one tells the build.
    config.world_limits.keyframe_every = 1;
    let server = start(config).await.unwrap();
    let door = door_for(Some(&server), key).await;
    let mut ann = connect(door.addr, 1).await;
    let (_, play, ticket) = world_ticket(&mut ann).await;
    let (mut world, _) = connect_async(play.as_str()).await.unwrap();
    let hello = ClientMessage::Hello {
        protocol: PROTOCOL_VERSION,
        ticket: from_hex(&ticket).unwrap(),
        appearance: None,
        class: Some(WireClass(Class::Nightblade)),
        stats: Some(build(5, 6, 7)),
    };
    world.send(Message::binary(hello.encode())).await.unwrap();
    let ServerMessage::Welcome(welcome) = next_world(&mut world).await else {
        panic!("welcome first");
    };
    let actor = usize::from(welcome.actor);
    let mut fighter = async |class: Class, stats: WireStats, say: Option<ClientMessage>| {
        if let Some(message) = say {
            world.send(Message::binary(message.encode())).await.unwrap();
        }
        // Whatever is still on its way, then exactly this.
        for _ in 0..200 {
            if let ServerMessage::Snapshot(snapshot) = next_world(&mut world).await {
                let fighter = &snapshot.fighters[actor];
                if fighter.class.0 == class {
                    if fighter.stats == stats {
                        return;
                    }
                    // A new class never shows without its player's build.
                    assert_ne!(fighter.stats.0, StatPoints::NONE);
                }
            }
        }
        panic!("never {class:?} with {stats:?}");
    };
    fighter(Class::Nightblade, build(5, 6, 7), None).await;
    let set = |stats| Some(ClientMessage::SetStats { stats });
    fighter(Class::Nightblade, build(0, 0, 9), set(build(0, 0, 9))).await;
    let class = Some(ClientMessage::SetClass {
        class: WireClass(Class::Gladiator),
    });
    fighter(Class::Gladiator, build(0, 0, 9), class).await;
}
