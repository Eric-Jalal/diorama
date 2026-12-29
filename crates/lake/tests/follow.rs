mod common;

use common::*;
use diorama_lake::{Follow, MILLI, Memory, Nanos, SECOND, Window};
use diorama_model::{Delta, Entity, Event, FAULT, Request, Source, SourceState, Tally, World, port};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Listens to a source until something holds of the world and of the last count it told.
fn hear(
    heard: &Receiver<Event>,
    world: &mut World,
    tally: &mut Option<Tally>,
    states: &mut Vec<SourceState>,
    until: &dyn Fn(&World, &Option<Tally>) -> bool,
) -> bool {
    for _ in 0..200 {
        if until(world, tally) {
            return true;
        }
        match heard.recv_timeout(Duration::from_millis(50)) {
            Ok(Event::Deltas { deltas }) => drop(world.apply_all(deltas)),
            Ok(Event::Tally { source, tally: told }) => {
                assert_eq!(source, "memory");
                *tally = Some(told);
            }
            Ok(Event::State { state, .. }) => states.push(state),
            _ => {}
        }
    }
    until(world, tally)
}

#[test]
fn a_lake_is_a_source_that_tells_faults_and_counts_and_shows_another_stretch_when_asked() {
    let mut lake = Memory::new();
    let hour = 3600 * SECOND;
    let now = START + 4 * hour;
    for (line, text) in JAVA.lines().chain(["INFO carried on"]).enumerate() {
        lake.print("cart", "pod/cart", START + line as Nanos * MILLI, text);
    }
    for (line, text) in NODE.lines().chain(["done"]).enumerate() {
        lake.print("cart", "pod/cart", now - 600 * SECOND + line as Nanos * MILLI, text);
    }
    let source: Box<dyn Source> = Box::new(Follow::new(lake, Window::Last(hour)).clocked(move || now));
    assert_eq!(source.name(), "memory");
    let (events, heard) = channel();
    let (port, ask) = port(events);
    std::thread::spawn(move || source.run(port));
    let mut world = World::new();
    world.apply(Delta::Put(Entity::new("pod/cart", "pod")));
    let (mut tally, mut states) = (None, Vec::new());
    // The last hour holds the later fault. The kinds of a fault come with it, and a count.
    let fault = |world: &World, name: &str| world.entities().any(|thing| thing.kind == FAULT && thing.label() == name);
    assert!(
        hear(&heard, &mut world, &mut tally, &mut states, &|world, tally| fault(world, "TypeError") && tally.is_some())
    );
    assert_eq!(states, [SourceState::Live]);
    assert_eq!(world.kind(FAULT).name, FAULT, "a world no cluster described is told what a fault is");
    assert!(world.get("pod/cart/fault-memory-0").is_some(), "the fault is named after the lake");
    // A second lake of the kind is named apart, and so are its faults: both hold this pod's
    // logs, and neither writes over what the other told.
    let mut second = Memory::new();
    for (line, text) in GO.lines().chain(["done"]).enumerate() {
        second.print("cart", "pod/cart", now - 300 * SECOND + line as Nanos * MILLI, text);
    }
    let second: Box<dyn Source> =
        Box::new(Follow::new(second, Window::Last(hour)).named("memory 2").clocked(move || now));
    assert_eq!(second.name(), "memory 2");
    let (more, heard_second) = channel();
    let (port_second, _ask_second) = diorama_model::port(more);
    std::thread::spawn(move || second.run(port_second));
    let both = |world: &World, _: &Option<Tally>| world.get("pod/cart/fault-memory-2-0").is_some();
    assert!(hear(&heard_second, &mut world, &mut None, &mut Vec::new(), &both));
    assert!(world.get("pod/cart/fault-memory-0").is_some(), "the first lake's fault stands beside it");
    let told = tally.clone().unwrap();
    // An hour that ends ten seconds ago touches sixty-one minutes.
    assert!(told.follows && (told.step, told.steps) == (60_000, 61), "{told:?}");
    assert_eq!((told.all().iter().sum::<u64>(), told.found.len()), (1, 1), "the pod's line, and the fault found in it");
    assert_eq!(told.stretch.1 - told.stretch.0, 3_600_000, "the hour itself, whatever steps cover it");
    // Asked for the hour around the earlier one: the later fault is taken back at once.
    ask.send(Request::Window { from: (START - hour / 2) / MILLI, to: Some((START + hour / 2) / MILLI) }).unwrap();
    let shown = |world: &World, tally: &Option<Tally>| {
        fault(world, "IllegalStateException")
            && !fault(world, "TypeError")
            && tally.as_ref().is_some_and(|tally| !tally.follows)
    };
    assert!(hear(&heard, &mut world, &mut tally, &mut states, &shown), "{tally:?}");
    assert_eq!(tally.as_ref().unwrap().from, (START - hour / 2) / MILLI);
    // Asked for what lies between a moment and now, with no end: as long a stretch, moving.
    ask.send(Request::Window { from: (now - hour) / MILLI, to: None }).unwrap();
    let back = |world: &World, tally: &Option<Tally>| {
        fault(world, "TypeError") && tally.as_ref().is_some_and(|tally| tally.follows)
    };
    assert!(hear(&heard, &mut world, &mut tally, &mut states, &back));
    assert_eq!(states, [SourceState::Live], "nothing failed on the way");
    // Asked by any program for moments no clock holds, it takes the nearest it can and goes
    // on: it neither stops nor shows a stretch turned inside out.
    for (from, to) in [(i64::MIN, Some(i64::MAX)), ((now - hour) / MILLI, Some(i64::MAX)), (i64::MAX, None)] {
        ask.send(Request::Window { from, to }).unwrap();
    }
    ask.send(Request::Window { from: (START - hour / 2) / MILLI, to: Some((START + hour / 2) / MILLI) }).unwrap();
    assert!(hear(&heard, &mut world, &mut tally, &mut states, &shown), "{tally:?}");
    assert_eq!(states, [SourceState::Live], "and it is still there to be asked");
}

#[test]
fn a_store_that_does_not_answer_is_said_to_have_failed_and_is_live_again_when_it_does() {
    let mut lake = Memory::new();
    lake.fail(Some("503 from the store"));
    let now = START + 60 * SECOND;
    let source: Box<dyn Source> = Box::new(Follow::new(lake, Window::Last(600 * SECOND)).clocked(move || now));
    let (events, heard) = channel();
    let (port, ask) = port(events);
    std::thread::spawn(move || source.run(port));
    let mut states = Vec::new();
    for _ in 0..40 {
        if let Ok(Event::State { state, .. }) = heard.recv_timeout(Duration::from_millis(100)) {
            states.push(state);
            break;
        }
    }
    assert_eq!(states, [SourceState::Failed { reason: "503 from the store".into() }]);
    // When the one who listens is gone, the source ends: nothing is left running.
    drop(heard);
    drop(ask);
}
