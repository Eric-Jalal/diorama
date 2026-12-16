use diorama_kube::{CONTAINER, INGRESS, INIT, Keys, NODE, PENDING, POD, SERVICE, SIDECAR, Sim, kinds};
use diorama_model::{Delta, Event, Request, Section, Source, SourceState, Status, World, port};
use std::sync::mpsc::channel;
use std::time::Duration;

fn count(world: &World, kind: &str) -> usize {
    world.entities().filter(|entity| entity.kind == kind).count()
}

fn sound(world: &World, keys: &Keys) {
    for entity in world.entities() {
        if let Some(parent) = &entity.parent {
            assert!(world.get(parent).is_some(), "{} has no {parent}", entity.key);
        }
        match entity.kind.as_str() {
            POD => {
                let home = world.parent(&entity.key).unwrap();
                assert!(home.kind == NODE || home.kind == PENDING, "{} lives in a {}", entity.key, home.kind);
                assert!(world.children(&entity.key).any(|part| part.kind == CONTAINER), "{} is empty", entity.key);
                assert!(entity.attrs.contains_key("namespace") && entity.load.is_some());
            }
            CONTAINER | SIDECAR | INIT => assert_eq!(world.parent(&entity.key).unwrap().kind, POD),
            _ => assert_eq!(entity.parent.as_deref().unwrap_or(&entity.key), keys.cluster()),
        }
    }
    for relation in world.relations() {
        assert!(world.get(&relation.from).is_some(), "a route from nothing: {}", relation.from);
        assert!(world.get(&relation.to).is_some(), "a route to nothing: {}", relation.to);
    }
    let waiting = world.entities().any(|entity| entity.kind == POD && entity.attrs["phase"] == "Pending");
    assert_eq!(world.get(&keys.pending()).is_some(), waiting, "the pool is there exactly while a pod waits");
}

#[test]
fn the_vocabulary_names_every_kind_once() {
    let mut world = World::new();
    world.apply_all(kinds());
    assert_eq!(world.kinds().count(), 9);
    assert_eq!(world.kind(SERVICE).plane, 1);
    assert_eq!(world.kind(INGRESS).plane, 2);
    assert!(world.kind(SIDECAR).size[0] < world.kind(CONTAINER).size[0]);
    assert_eq!(world.kind(POD).group_by.as_deref(), Some("namespace"));
}

#[test]
fn keys_know_their_own_cluster() {
    let keys = Keys::new("prod");
    assert_eq!(keys.pod("shop", "web-1"), "k8s/prod/pod/shop/web-1");
    assert_eq!(keys.container("shop", "web-1", "nginx"), "k8s/prod/pod/shop/web-1/nginx");
    assert!(keys.owns(&keys.cluster()) && keys.owns(&keys.node("n1")) && keys.owns(&keys.service("a", "b")));
    assert!(!keys.owns("k8s/production/node/n1") && !keys.owns("edge/bastion"));
    assert!(keys.ingress("shop", "www").starts_with(&keys.cluster()));
}

#[test]
fn a_simulated_cluster_starts_whole() {
    let mut sim = Sim::new("demo", 12, 7);
    let mut world = World::new();
    world.apply_all(sim.start());
    sound(&world, &Keys::new("demo"));
    assert_eq!(count(&world, NODE), 12);
    assert_eq!(count(&world, SERVICE), 13);
    assert_eq!(count(&world, INGRESS), 3);
    let pods = count(&world, POD);
    assert!((90..130).contains(&pods), "{pods} pods");
    assert!(count(&world, SIDECAR) > 20 && count(&world, INIT) > 20);
    assert!(world.relations().count() > pods / 2);
    assert_eq!(world.roots().count(), 1);
    assert!(world.entities().filter(|entity| entity.kind == POD).all(|pod| pod.status == Status::Ok));
}

#[test]
fn it_stays_whole_through_a_long_run_of_trouble() {
    let mut sim = Sim::new("demo", 9, 3);
    let keys = Keys::new("demo");
    let mut world = World::new();
    world.apply_all(sim.start());
    let (mut failed, mut waited, mut warned, mut least, mut most) = (0, 0, 0, usize::MAX, 0);
    for _ in 0..600 {
        world.apply_all(sim.step());
        sound(&world, &keys);
        failed += world.entities().any(|entity| entity.kind == POD && entity.status == Status::Error) as usize;
        waited += world.get(&keys.pending()).is_some() as usize;
        warned += world.entities().any(|entity| entity.kind == NODE && entity.status == Status::Warn) as usize;
        least = least.min(count(&world, POD));
        most = most.max(count(&world, POD));
    }
    assert!(failed > 50 && failed < 600, "pods failed in {failed} of 600 steps");
    assert!(waited > 20 && waited < 600, "pods waited in {waited} of 600 steps");
    assert!(warned > 20 && warned < 600, "a node was unwell in {warned} of 600 steps");
    assert!(least > 40 && most < 160, "between {least} and {most} pods");
    assert_eq!(count(&world, NODE), 9);
}

#[test]
fn the_same_seed_tells_the_same_story() {
    let story = |seed| {
        let mut sim = Sim::new("demo", 6, seed);
        let mut deltas = sim.start();
        (0..40).for_each(|_| deltas.extend(sim.step()));
        deltas
    };
    assert_eq!(story(11), story(11));
    assert_ne!(story(11), story(12));
    assert!(story(11).iter().any(|delta| matches!(delta, Delta::Remove { .. })));
}

#[test]
fn details_come_for_pods_and_containers() {
    let mut sim = Sim::new("demo", 4, 5);
    let mut world = World::new();
    world.apply_all(sim.start());
    let pod = world.entities().find(|entity| entity.kind == POD).unwrap();
    let detail = sim.detail(&pod.key).unwrap();
    assert!(matches!(&detail.sections[0], Section::Fields { title, rows } if title == "Spec" && rows.len() == 3));
    assert!(
        matches!(&detail.sections[1], Section::Text { title, body } if title == "Events" && body.contains("Scheduled"))
    );
    let container = world.children(&pod.key).next().unwrap();
    let log = sim.detail(&container.key).unwrap();
    assert!(matches!(&log.sections[0], Section::Text { title, body } if title == "Log" && body.lines().count() == 14));
    assert!(sim.detail("k8s/demo/pod/none/none").is_none());
    assert!(sim.detail("nothing").is_none());
}

#[test]
fn it_runs_as_a_source_and_stops_when_nobody_listens() {
    let (events, inbox) = channel();
    let (port, ask) = port(events);
    let sim = Box::new(Sim::new("demo", 4, 5).every(Duration::from_millis(5)));
    assert_eq!(sim.name(), "demo (simulated)");
    let thread = std::thread::spawn(move || sim.run(port));
    let wait = Duration::from_secs(5);
    assert!(matches!(inbox.recv_timeout(wait).unwrap(), Event::State { state: SourceState::Live, .. }));
    let mut world = World::new();
    let Event::Deltas { deltas } = inbox.recv_timeout(wait).unwrap() else { panic!("the world comes first") };
    world.apply_all(deltas);
    let Event::Deltas { deltas } = inbox.recv_timeout(wait).unwrap() else { panic!("then it moves") };
    assert!(world.apply_all(deltas));
    let pod = world.entities().find(|entity| entity.kind == POD).unwrap().key.clone();
    ask.send(Request::Detail { key: pod.clone() }).unwrap();
    let answer = std::iter::repeat_with(|| inbox.recv_timeout(wait).unwrap())
        .find(|event| matches!(event, Event::Detail { .. }));
    assert!(matches!(answer, Some(Event::Detail { key, .. }) if key == pod));
    drop(inbox);
    thread.join().unwrap();
}

#[test]
fn a_cluster_can_stand_inside_a_thing_of_another_source() {
    let mut world = World::new();
    world.apply_all(Sim::new("dev", 2, 3).inside("net/dev/apps").start());
    assert_eq!(world.get("k8s/dev").unwrap().parent.as_deref(), Some("net/dev/apps"));
    assert_eq!(world.roots().count(), 1, "until the subnet is described, the cluster stands on the ground");
    let mut alone = World::new();
    alone.apply_all(Sim::new("dev", 2, 3).start());
    assert_eq!(alone.get("k8s/dev").unwrap().parent, None);
}
