//! A Loki made up, to try the reading of a store of logs without having one. It holds lines
//! in memory, answers the part of Loki's API that diorama uses, and goes on printing: plain
//! lines for every pod it is told of, and for a few of them faults, in bursts.
//!
//! It is told of pods by their keys, one on a line, on its standard input, as
//! `diorama --plain --dump 1` prints them among other things:
//!
//!     diorama --plain --dump 1 | cargo run -p diorama-lake --example made-up-loki -- 3100
//!     diorama --plain --loki http://127.0.0.1:3100

#[path = "../tests/common/mod.rs"]
mod common;

use common::loki::FakeLoki;
use common::served::serve_on;
use common::{Dice, GO, JAVA, NODE, OTHER, PYTHON, RAISED};
use diorama_lake::{Answer, Call, Wire};
use std::io::BufRead;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SECOND: i64 = 1_000_000_000;

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos() as i64)
}

/// What a pod prints at a moment: a plain line, or, for a pod that is in trouble during one
/// of its bad stretches, a fault.
fn printed(dice: &mut Dice, pod: usize, at: i64) -> Vec<String> {
    let traces = [JAVA, OTHER, PYTHON, RAISED, GO, NODE];
    // One pod in seven is in trouble, for two minutes of every nine.
    let troubled = pod % 7 == 3 && (at / SECOND / 60 + pod as i64) % 9 < 2;
    match troubled && dice.roll(4) == 0 {
        true => traces[(pod / 7 + dice.roll(2)) % traces.len()]
            .lines()
            .chain(["INFO carried on"])
            .map(String::from)
            .collect(),
        false => vec![format!("INFO handled request path=/v1/items status=200 took={}ms", 3 + dice.roll(40))],
    }
}

fn main() {
    let port: u16 = std::env::args().nth(1).and_then(|port| port.parse().ok()).unwrap_or(3100);
    // The pods: every key that names one, as k8s/CLUSTER/pod/NAMESPACE/NAME, wherever it
    // stands in a line.
    let mut pods: Vec<(String, String)> = Vec::new();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        for word in line.split(['"', ' ', '\t']) {
            let parts: Vec<&str> = word.split('/').collect();
            if let ["k8s", _, "pod", namespace, name] = parts.as_slice() {
                let pod = (namespace.to_string(), name.to_string());
                if !pods.contains(&pod) {
                    pods.push(pod);
                }
            }
        }
    }
    let mut dice = Dice(7);
    let mut loki = FakeLoki::default();
    // The last twenty minutes, a line every few seconds from each pod.
    let began = now() - 20 * 60 * SECOND;
    let print = |loki: &mut FakeLoki, dice: &mut Dice, pod: usize, at: i64| {
        let (namespace, name) = &pods[pod];
        for (line, text) in printed(dice, pod, at).iter().enumerate() {
            loki.print(
                &[("namespace", namespace), ("pod", name), ("container", "app")],
                &[],
                at + line as i64 * 1000,
                text,
            );
        }
    };
    for pod in 0..pods.len() {
        let mut at = began + dice.roll(3000) as i64 * 1_000_000;
        while at < now() {
            print(&mut loki, &mut dice, pod, at);
            at += (2 + dice.roll(4)) as i64 * SECOND;
        }
    }
    eprintln!("a made-up loki of {} pods and {} lines, on http://127.0.0.1:{port}", pods.len(), loki.held());
    let loki = Arc::new(Mutex::new(loki));
    let asked = loki.clone();
    serve_on(
        port,
        Arc::new(move |call: &Call| {
            let answered = asked.lock().ok().and_then(|mut loki| loki.send(vec![call.clone()]).pop());
            answered.and_then(Result::ok).unwrap_or(Answer { status: 500, body: "the made-up loki broke".into() })
        }),
    );
    // And it goes on printing, as a cluster does.
    loop {
        std::thread::sleep(Duration::from_secs(3));
        if let Ok(mut loki) = loki.lock() {
            for pod in 0..pods.len() {
                let at = now() - dice.roll(2000) as i64 * 1_000_000;
                print(&mut loki, &mut dice, pod, at);
            }
        }
    }
}
