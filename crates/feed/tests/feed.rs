use diorama_feed::{Line, Lines, Pipe, read};
use diorama_model::{Delta, Event, Request, Section, Source, SourceState, World, port};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);

fn start(source: impl Source) -> (Receiver<Event>, Sender<Request>, std::thread::JoinHandle<()>) {
    let (events, inbox) = channel();
    let (port, ask) = port(events);
    (inbox, ask, std::thread::spawn(move || Box::new(source).run(port)))
}

fn until(inbox: &Receiver<Event>, world: &mut World, done: impl Fn(&World, &Event) -> bool) -> Event {
    loop {
        let event = inbox.recv_timeout(WAIT).expect("the source keeps talking");
        if let Event::Deltas { deltas } = &event {
            world.apply_all(deltas.clone());
        }
        if done(world, &event) {
            return event;
        }
    }
}

fn names(world: &World) -> Vec<&str> {
    world.entities().map(|entity| entity.key.as_str()).collect()
}

#[test]
fn a_line_is_a_change_an_event_a_comment_or_not_understood() {
    assert!(
        matches!(read(r#"{"op":"put","key":"a","kind":"host"}"#), Line::Delta(Delta::Put(entity)) if entity.key == "a")
    );
    assert!(matches!(read(r#"  {"op":"clear","prefix":"a/"}  "#), Line::Delta(Delta::Clear { .. })));
    assert!(matches!(
        read(r#"{"event":"detail","key":"a","detail":{"sections":[]}}"#),
        Line::Event(Event::Detail { .. })
    ));
    assert!(matches!(
        read(r#"{"event":"state","source":"x","state":{"state":"live"}}"#),
        Line::Event(Event::State { .. })
    ));
    assert_eq!(read(""), Line::Nothing);
    assert_eq!(read("# a bastion in front of the cluster"), Line::Nothing);
    assert!(matches!(read(r#"{"op":"explode"}"#), Line::Unread(_)));
    assert!(matches!(read("not json"), Line::Unread(_)));
}

#[test]
fn a_file_is_the_whole_truth_and_is_read_again_when_it_changes() {
    let path = std::env::temp_dir().join(format!("diorama-lines-{}.jsonl", std::process::id()));
    let write = |text: &str| {
        std::fs::write(&path, text).unwrap();
        let later = std::time::SystemTime::now() + Duration::from_secs(text.len() as u64);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(later).unwrap();
    };
    write(concat!(
        "# the way in\n",
        r#"{"op":"kind","name":"bastion","shape":"hexagon"}"#,
        "\n\n",
        r#"{"op":"put","key":"edge/bastion","kind":"bastion"}"#,
        "\n",
        r#"{"op":"put","key":"edge/laptop","kind":"laptop"}"#,
        "\n",
        r#"{"op":"link","from":"edge/laptop","to":"edge/bastion","kind":"tunnels"}"#,
        "\n",
    ));
    let source = Lines::new(&path).every(Duration::from_millis(15));
    assert_eq!(source.name(), path.file_name().unwrap().to_str().unwrap());
    let (inbox, ask, thread) = start(source);
    let mut world = World::new();
    until(&inbox, &mut world, |_, event| matches!(event, Event::State { state: SourceState::Live, .. }));
    assert_eq!(names(&world), ["edge/bastion", "edge/laptop"]);
    assert_eq!(world.relations().count(), 1);

    write(concat!(
        r#"{"op":"put","key":"edge/bastion","kind":"bastion","status":"warn"}"#,
        "\n",
        r#"{"op":"put","key":"edge/vpn","kind":"bastion"}"#,
        "\n"
    ));
    until(&inbox, &mut world, |world, _| world.get("edge/vpn").is_some());
    assert_eq!(names(&world), ["edge/bastion", "edge/vpn"]);
    assert_eq!(world.get("edge/bastion").unwrap().status.word(), "warn");
    assert_eq!(world.relations().count(), 0);

    write("{\"op\":\"put\",\"key\":\"edge/bastion\",\"kind\":\"bastion\"}\nthis is not a change\n");
    let failed =
        until(&inbox, &mut world, |_, event| matches!(event, Event::State { state: SourceState::Failed { .. }, .. }));
    assert!(
        matches!(failed, Event::State { state: SourceState::Failed { reason }, .. } if reason.starts_with("line 2:"))
    );
    assert_eq!(names(&world), ["edge/bastion", "edge/vpn"], "a file that cannot be read leaves the world as it was");

    std::fs::remove_file(&path).unwrap();
    until(&inbox, &mut world, |_, event| matches!(event, Event::State { state: SourceState::Failed { .. }, .. }));
    drop(ask);
    thread.join().unwrap();
}

#[test]
fn a_program_describes_a_world_and_its_end_is_told() {
    let script = r#"echo '{"op":"put","key":"dc/rack","kind":"rack"}'; echo 'gibberish'; echo '{"op":"put","key":"dc/host","kind":"host","parent":"dc/rack"}'; exit 3"#;
    let (inbox, _ask, thread) = start(Pipe::new(script));
    let mut world = World::new();
    let end =
        until(&inbox, &mut world, |_, event| matches!(event, Event::State { state: SourceState::Failed { .. }, .. }));
    assert_eq!(names(&world), ["dc/host", "dc/rack"]);
    assert!(
        matches!(end, Event::State { state: SourceState::Failed { reason }, .. } if reason == "the program ended with 3, 1 lines not understood")
    );
    thread.join().unwrap();
}

#[test]
fn a_program_is_asked_and_answers() {
    let heard = std::env::temp_dir().join(format!("diorama-asked-{}.txt", std::process::id()));
    let answer =
        r#"{"event":"detail","key":"a","detail":{"sections":[{"section":"text","title":"Log","body":"ready"}]}}"#;
    let script = format!(
        r#"echo '{{"op":"put","key":"a","kind":"host"}}'; while read asked; do echo "$asked" >> '{}'; echo '{answer}'; done"#,
        heard.display()
    );
    let (inbox, ask, thread) = start(Pipe::new(script));
    let mut world = World::new();
    until(&inbox, &mut world, |world, _| world.get("a").is_some());
    ask.send(Request::Detail { key: "a".into() }).unwrap();
    let answer = until(&inbox, &mut world, |_, event| matches!(event, Event::Detail { .. }));
    let Event::Detail { key, detail } = answer else { unreachable!() };
    assert_eq!(key, "a");
    assert!(matches!(&detail.sections[0], Section::Text { title, body } if title == "Log" && body == "ready"));
    assert_eq!(std::fs::read_to_string(&heard).unwrap().trim(), r#"{"ask":"detail","key":"a"}"#);
    std::fs::remove_file(&heard).unwrap();
    drop(ask);
    thread.join().unwrap();
}

#[test]
fn a_program_that_cannot_start_or_names_itself_oddly_is_handled() {
    assert_eq!(Pipe::new("python3 examples/docker/feed.py").name(), "feed.py");
    assert_eq!(Pipe::new("/usr/local/bin/nomad-feed --region eu").name(), "nomad-feed");
    assert_eq!(Pipe::new("REGION=eu ./feed").name(), "feed");
    let (inbox, _ask, thread) = start(Pipe::new("exit 0"));
    let end = until(&inbox, &mut World::new(), |_, event| {
        matches!(event, Event::State { state: SourceState::Failed { .. }, .. })
    });
    assert!(
        matches!(end, Event::State { state: SourceState::Failed { reason }, .. } if reason == "the program ended with 0")
    );
    thread.join().unwrap();
}

#[test]
fn the_lines_the_documents_show_are_lines_the_engine_reads() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let guide = std::fs::read_to_string(root.join("docs/architecture.md")).unwrap();
    let changes: Vec<&str> = guide.lines().filter(|line| line.starts_with(r#"{"op":"#)).collect();
    assert_eq!(changes.len(), 8, "one example for each kind of change");
    let mut world = World::new();
    for line in changes {
        let Line::Delta(delta) = read(line) else { panic!("the guide shows a line that is not a change: {line}") };
        world.apply(delta);
    }
    let asks: Vec<&str> = guide.lines().filter_map(|line| line.strip_prefix("in   ")).collect();
    assert_eq!(asks.len(), 3, "a detail, an opening, and another stretch of time");
    for ask in asks {
        serde_json::from_str::<Request>(ask).unwrap_or_else(|error| panic!("{ask}: {error}"));
    }
    // An event that is shown on one line is one the engine reads: the count through time is.
    let told: Vec<&str> =
        guide.lines().filter_map(|line| line.strip_prefix("out  ")).filter(|line| line.ends_with("}}")).collect();
    assert_eq!(told.len(), 1);
    assert!(matches!(read(told[0]), Line::Event(diorama_model::Event::Tally { .. })), "not a tally: {}", told[0]);

    let traffic = std::fs::read_to_string(root.join("docs/graphics/traffic.md")).unwrap();
    let flows: Vec<&str> = traffic.lines().filter(|line| line.starts_with(r#"{"op":"#)).collect();
    assert_eq!(flows.len(), 3, "what passes is shown on three links");
    for line in flows {
        assert!(matches!(read(line), Line::Delta(diorama_model::Delta::Flow(_))), "not a flow: {line}");
    }

    let single = std::fs::read_to_string(root.join("docs/graphics/single-points.md")).unwrap();
    let said: Vec<&str> = single.lines().filter(|line| line.starts_with(r#"{"op":"#)).collect();
    assert_eq!(said.len(), 3, "how many there are is shown on two kinds and one thing");
    let mut counted = World::new();
    for line in said {
        let Line::Delta(delta) = read(line) else { panic!("the guide shows a line that is not a change: {line}") };
        counted.apply(delta);
    }
    assert_eq!(counted.kind("deployment").copies, diorama_model::Copies::Members);
    assert_eq!(counted.kind("object store").copies, diorama_model::Copies::Many);
    assert_eq!(counted.get("db").and_then(|db| db.attrs.get("copies")).map(String::as_str), Some("2"));

    let shapes = std::fs::read_to_string(root.join("docs/graphics/shapes.md")).unwrap();
    let kinds: Vec<&str> = shapes.lines().filter(|line| line.starts_with(r#"{"op":"#)).collect();
    assert_eq!(kinds.len(), 3, "the shapes are shown on three kinds");
    for line in kinds {
        let Line::Delta(delta) = read(line) else { panic!("the guide shows a line that is not a change: {line}") };
        world.apply(delta);
    }
    assert_eq!(world.kind("node").shape, diorama_model::Shape::Rack);
    assert_eq!(world.kind("node").arrange, diorama_model::Arrange::Stack);
    assert_eq!(world.kind("pod").arrange, diorama_model::Arrange::Row);

    let islands = std::fs::read_to_string(root.join("docs/graphics/islands.md")).unwrap();
    let kinds: Vec<&str> = islands.lines().filter(|line| line.starts_with(r#"{"op":"#)).collect();
    assert_eq!(kinds.len(), 2, "round ground is shown on two kinds");
    for line in kinds {
        let Line::Delta(delta) = read(line) else { panic!("the guide shows a line that is not a change: {line}") };
        world.apply(delta);
    }
    assert_eq!(world.kind("namespace").shape, diorama_model::Shape::Isle);
    assert_eq!(world.kind("namespace").arrange, diorama_model::Arrange::Pack);
    assert!(world.kind("vpc").shape.ground() && world.kind("vpc").shape.bounds());

    let domes = std::fs::read_to_string(root.join("docs/graphics/domes.md")).unwrap();
    let kinds: Vec<&str> = domes.lines().filter(|line| line.starts_with(r#"{"op":"#)).collect();
    assert_eq!(kinds.len(), 1, "a dome is shown on one kind");
    let Line::Delta(delta) = read(kinds[0]) else { panic!("the guide shows a line that is not a change") };
    world.apply(delta);
    assert_eq!(world.kind("vpc").shape, diorama_model::Shape::Dome);

    let bastion = std::fs::read_to_string(root.join("examples/bastion/access.jsonl")).unwrap();
    let mut world = World::new();
    for line in bastion.lines() {
        match read(line) {
            Line::Delta(delta) => drop(world.apply(delta)),
            Line::Nothing => {}
            other => panic!("the example has a line that is not a change: {other:?}"),
        }
    }
    assert_eq!(names(&world), ["access/bastion", "access/laptop"]);
    assert_eq!((world.kinds().count(), world.relations().count()), (3, 2));
    assert_eq!(world.kind("bastion").shape, diorama_model::Shape::Tower);
    assert_eq!(world.kind("tunnels").line, diorama_model::Line::Tunnel);
}

#[test]
fn a_fixed_world_is_said_once_and_the_estate_is_such_a_world() {
    use diorama_feed::Fixed;
    use diorama_model::{Source, port};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let estate = std::fs::read_to_string(root.join("examples/estate/estate.jsonl")).unwrap();
    let (events, heard) = std::sync::mpsc::channel();
    let (port, requests) = port(events);
    let source = Box::new(Fixed::new("estate", estate));
    assert_eq!(source.name(), "estate");
    let running = std::thread::spawn(move || source.run(port));
    let mut world = World::new();
    let mut live = false;
    while !live {
        match heard.recv_timeout(std::time::Duration::from_secs(5)).unwrap() {
            Event::Deltas { deltas } => drop(world.apply_all(deltas)),
            Event::State { state, .. } => live = state == SourceState::Live,
            Event::Detail { .. } | Event::Tally { .. } => {}
        }
    }
    assert_eq!(world.kind("vpc").shape, diorama_model::Shape::Dome, "a network is ground under a shell");
    assert_eq!(world.kind("subnet").shape, diorama_model::Shape::Plot, "and a subnet walled ground inside it");
    assert_eq!(world.kind("internet").shape, diorama_model::Shape::Plaza);
    assert_eq!(world.kind("interconnect").line, diorama_model::Line::Pipe);
    assert_eq!(world.get("net/prod/private").unwrap().parent.as_deref(), Some("net/prod"));
    assert!(world.relations().any(|relation| relation.kind == "reaches"), "with the link that should not be there");
    assert!(world.len() > 20);
    drop(requests);
    running.join().unwrap();

    let (events, heard) = std::sync::mpsc::channel();
    let (port, requests) = diorama_model::port(events);
    drop(requests);
    Box::new(Fixed::new("broken", "{\"op\":\"put\"}")).run(port);
    let said = heard.try_recv().unwrap();
    assert!(
        matches!(said, Event::State { state: SourceState::Failed { ref reason }, .. } if reason.starts_with("line 1"))
    );
}
