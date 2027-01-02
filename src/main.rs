#![forbid(unsafe_code)]

//! SigmaOS-tools-gliff — remote session lifecycle CLI.
//!
//! Commands:
//!   session <host> <port> [--events SPEC] [--disconnect]
//!        runs connect -> optional input events -> disconnect,
//!        printing state transitions and events_processed.
//!        SPEC: semicolon-separated `motion:x,y;button:n,state;key:code,pressed`
//!   state <host> <port>    report initial state (no connect)

use sigmaos_tools_gliff::{GliffSession, InputEvent};
use std::process::ExitCode;

fn parse_events(spec: &str) -> Result<Vec<InputEvent>, String> {
    spec.split(';')
        .map(|e| {
            let mut p = e.split(':');
            match (p.next(), p.next()) {
                (Some("motion"), Some(xy)) => {
                    let (x, y) = xy.split_once(',').ok_or("motion needs x,y")?;
                    Ok(InputEvent::PointerMotion {
                        x: x.parse().map_err(|_| "bad x")?,
                        y: y.parse().map_err(|_| "bad y")?,
                    })
                }
                (Some("button"), Some(bs)) => {
                    let (b, s) = bs.split_once(',').ok_or("button needs n,state")?;
                    Ok(InputEvent::PointerButton {
                        button: b.parse().map_err(|_| "bad button")?,
                        state: s == "down" || s == "1" || s == "true",
                    })
                }
                (Some("key"), Some(kp)) => {
                    let (k, p) = kp.split_once(',').ok_or("key needs code,pressed")?;
                    Ok(InputEvent::Key {
                        keycode: k.parse().map_err(|_| "bad keycode")?,
                        pressed: p == "down" || p == "1" || p == "true",
                    })
                }
                _ => Err(format!("bad event: {e}")),
            }
        })
        .collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 || args[0] != "session" {
        eprintln!("usage: gliff session <host> <port> [--events SPEC] [--disconnect]");
        return ExitCode::from(2);
    }
    let port: u16 = match args[2].parse() {
        Ok(p) => p,
        Err(_) => {
            eprintln!("bad port: {}", args[2]);
            return ExitCode::from(2);
        }
    };
    let mut session = GliffSession::new(&args[1], port);
    println!("initial state: {:?}", session.state());
    match session.connect() {
        Ok(()) => println!(
            "connected: {}:{} state={:?}",
            session.host(),
            session.port(),
            session.state()
        ),
        Err(e) => {
            eprintln!("connect failed: {e}");
            return ExitCode::FAILURE;
        }
    }
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--events" => {
                let Some(spec) = args.get(i + 1) else {
                    eprintln!("--events needs a spec");
                    return ExitCode::from(2);
                };
                match parse_events(spec) {
                    Ok(events) => {
                        let mut sent = 0;
                        for ev in events {
                            if session.send_input(ev.clone()) {
                                sent += 1;
                            } else {
                                eprintln!("event rejected (not streaming): {ev:?}");
                            }
                        }
                        println!("sent={sent} queued={}", session.events_processed());
                    }
                    Err(e) => {
                        eprintln!("bad events: {e}");
                        return ExitCode::FAILURE;
                    }
                }
                i += 1;
            }
            "--disconnect" => {}
            other => {
                eprintln!("unexpected arg: {other}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    if args.iter().any(|a| a == "--disconnect") {
        session.disconnect();
        println!(
            "disconnected: state={:?} queued={}",
            session.state(),
            session.events_processed()
        );
    } else {
        println!(
            "final state: {:?} events={}",
            session.state(),
            session.events_processed()
        );
    }
    ExitCode::SUCCESS
}
