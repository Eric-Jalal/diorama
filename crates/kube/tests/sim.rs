use diorama_kube::{
    By, CONTAINER, DAEMONSET, DEPLOYMENT, INGRESS, INIT, Keys, MACHINES, NAMESPACE, NODE, PENDING, POD, RUNS, SERVICE,
    SIDECAR, STATEFULSET, Sim, WORKLOADS, kinds,
};
use diorama_model::{Delta, Event, FAULT, FRAME, Request, Section, Source, SourceState, Status, World, port};
use std::sync::mpsc::channel;
use std::time::Duration;

fn count(world: &World, kind: &str) -> usize {
    world.entities().filter(|entity| entity.kind == kind).count()
}

fn sound(world: &World, keys: &Keys, by: By) {
    let home = |entity: &diorama_model::Entity| world.parent(&entity.key).map(|parent| parent.kind.clone());
    for entity in world.entities() {
        if let Some(parent) = &entity.parent {
            assert!(world.get(parent).is_some(), "{} has no {parent}", entity.key);
        }
        let stands = home(entity).unwrap_or_default();
        match (entity.kind.as_str(), by) {
            (POD, _) => {
                match by {
                    By::Node => assert!(stands == NODE || stands == PENDING, "{} lives in a {stands}", entity.key),
                    By::Workload => assert!(WORKLOADS.contains(&stands.as_str()), "{} lives in a {stands}", entity.key),
                }
                assert!(world.children(&entity.key).any(|part| part.kind == CONTAINER), "{} is empty", entity.key);
                let broke = world.children(&entity.key).any(|part| part.kind == FAULT);
                assert_eq!(
                    broke,
                    entity.status == Status::Error,
                    "{} shows a fault exactly while it crashes",
                    entity.key
                );
                assert!(entity.attrs.contains_key("namespace") && entity.load.is_some());
            }
            (CONTAINER | SIDECAR | INIT, _) => assert_eq!(stands, POD),
            // What a container printed when it broke stands in its pod, as a stack of its calls.
            (FAULT, _) => {
                assert_eq!(stands, POD);
                let calls: Vec<_> = world.children(&entity.key).collect();
                assert!(
                    calls.len() >= 2 && calls.iter().all(|call| call.kind == FRAME),
                    "{} has its calls",
                    entity.key
                );
                let threw = calls.iter().max_by(|one, other| one.key.cmp(&other.key)).unwrap();
                assert_eq!(threw.status, Status::Error, "the last call of {} is the one that threw", entity.key);
                assert!(entity.attrs.contains_key("at") && entity.attrs.contains_key("message"));
            }
            (FRAME, _) => assert_eq!(stands, FAULT),
            (NODE, By::Workload) => assert_eq!(stands, MACHINES, "the nodes stand on an island of their own"),
            (SERVICE, By::Workload) => {
                assert!(WORKLOADS.contains(&stands.as_str()), "{} hovers over a {stands}", entity.key)
            }
            (INGRESS, By::Workload) => assert_eq!(stands, NAMESPACE),
            (kind, By::Workload) if WORKLOADS.contains(&kind) => {
                assert_eq!(stands, NAMESPACE);
                let pods: Vec<_> = world.children(&entity.key).filter(|pod| pod.kind == POD).collect();
                let ready = pods.iter().filter(|pod| pod.status == Status::Ok).count();
                assert_eq!(entity.attrs["ready"], format!("{ready} of {}", pods.len()), "{}", entity.key);
                assert_eq!(entity.status == Status::Ok, ready == pods.len() && !pods.is_empty(), "{}", entity.key);
            }
            _ => assert_eq!(entity.parent.as_deref().unwrap_or(&entity.key), keys.cluster()),
        }
    }
    for relation in world.relations() {
        assert!(world.get(&relation.from).is_some(), "a route from nothing: {}", relation.from);
        assert!(world.get(&relation.to).is_some(), "a route to nothing: {}", relation.to);
    }
    let waiting = world.entities().any(|entity| entity.kind == POD && entity.attrs["phase"] == "Pending");
    match by {
        By::Node => {
            assert_eq!(world.get(&keys.pending()).is_some(), waiting, "the pool is there exactly while a pod waits")
        }
        By::Workload => {
            assert!(world.get(&keys.pending()).is_none(), "a pod that waits stays in its rack");
            for pod in world.entities().filter(|entity| entity.kind == POD) {
                let runs: Vec<_> = world.relations_of(&pod.key).filter(|tie| tie.kind == RUNS).collect();
                let placed = pod.attrs["phase"] != "Pending";
                assert_eq!(runs.len(), placed as usize, "{} is tied to the node it runs on, if it runs", pod.key);
                assert!(runs.iter().all(|tie| world.get(&tie.to).is_some_and(|node| node.kind == NODE)));
            }
        }
    }
}

#[test]
fn the_vocabulary_names_every_kind_once() {
    let mut world = World::new();
    world.apply_all(kinds(By::Node));
    assert_eq!(world.kinds().count(), 12);
    assert_eq!(
        world.kind(diorama_kube::CALLS).line,
        diorama_model::Line::Cable,
        "one service calling another is a cable"
    );
    assert_eq!(world.kind(SERVICE).plane, 1);
    assert_eq!(world.kind(INGRESS).plane, 2);
    assert!(world.kind(SIDECAR).size[0] < world.kind(CONTAINER).size[0]);
    assert_eq!(world.kind(POD).group_by.as_deref(), Some("namespace"));
    assert_eq!(world.kind(NODE).arrange, diorama_model::Arrange::Stack, "by node, a node is a rack of pods");

    let mut world = World::new();
    world.apply_all(kinds(By::Workload));
    assert_eq!(world.kinds().count(), 7 + 5 + 5 + 2, "and a fault and a call in it");
    for rack in WORKLOADS {
        let kind = world.kind(rack);
        assert_eq!(
            (kind.shape, kind.arrange),
            (diorama_model::Shape::Station, diorama_model::Arrange::Stack),
            "{rack}"
        );
    }
    assert_eq!(world.kind(NAMESPACE).shape, diorama_model::Shape::Isle);
    assert_eq!(world.kind(NAMESPACE).group_by.as_deref(), Some("namespace"), "an island has its namespace's colour");
    assert_eq!(world.kind(RUNS).line, diorama_model::Line::Tie);
    assert!(world.kind(MACHINES).order > world.kind(NAMESPACE).order, "the nodes' island is set down last");
    assert_eq!(diorama_kube::workload("statefulset"), STATEFULSET);
    assert_eq!(diorama_kube::workload("rollout"), diorama_kube::WORKLOAD, "an owner nobody knows is a workload");
}

#[test]
fn keys_know_their_own_cluster() {
    let keys = Keys::new("prod");
    assert_eq!(keys.pod("shop", "web-1"), "k8s/prod/pod/shop/web-1");
    assert_eq!(keys.container("shop", "web-1", "nginx"), "k8s/prod/pod/shop/web-1/nginx");
    assert!(keys.owns(&keys.cluster()) && keys.owns(&keys.node("n1")) && keys.owns(&keys.service("a", "b")));
    assert!(!keys.owns("k8s/production/node/n1") && !keys.owns("edge/bastion"));
    assert!(keys.ingress("shop", "www").starts_with(&keys.cluster()));
    assert_eq!(keys.space("shop"), "k8s/prod/ns/shop");
    assert_eq!(keys.workload("shop", "deployment", "web"), "k8s/prod/set/shop/deployment/web");
    assert!(keys.owns(&keys.machines()) && keys.owns(&keys.workload("a", "job", "b")));
}

#[test]
fn a_simulated_cluster_starts_whole() {
    for by in [By::Workload, By::Node] {
        let mut sim = Sim::new("demo", 12, 7).by(by);
        let mut world = World::new();
        world.apply_all(sim.start());
        sound(&world, &Keys::new("demo"), by);
        assert_eq!(count(&world, NODE), 12);
        assert_eq!(count(&world, SERVICE), 13);
        assert_eq!(count(&world, INGRESS), 3);
        let pods = count(&world, POD);
        assert!((90..130).contains(&pods), "{pods} pods");
        assert!(count(&world, SIDECAR) > 20 && count(&world, INIT) > 20);
        assert!(world.relations().count() > pods / 2);
        assert_eq!(world.roots().count(), 1);
        assert!(world.entities().filter(|entity| entity.kind == POD).all(|pod| pod.status == Status::Ok));
        let (islands, racks) =
            (count(&world, NAMESPACE), WORKLOADS.map(|kind| count(&world, kind)).iter().sum::<usize>());
        assert_eq!((islands, racks), if by == By::Workload { (6, 15) } else { (0, 0) });
    }
    let mut world = World::new();
    world.apply_all(Sim::new("demo", 12, 7).start());
    assert_eq!(count(&world, NAMESPACE), 6, "a cluster is set out by workload unless it is asked otherwise");
    assert_eq!((count(&world, DEPLOYMENT), count(&world, STATEFULSET), count(&world, DAEMONSET)), (9, 4, 2));
    let api = world.get("k8s/demo/set/shop/deployment/api").unwrap();
    assert_eq!((api.name.as_str(), api.attrs["ready"].as_str()), ("api", "18 of 18"));
    assert_eq!(world.get("k8s/demo/svc/shop/api").unwrap().parent.as_deref(), Some(api.key.as_str()));
    assert_eq!(world.children(&api.key).filter(|pod| pod.kind == POD).count(), 18, "one rack holds every replica");
}

#[test]
fn it_stays_whole_through_a_long_run_of_trouble() {
    for by in [By::Workload, By::Node] {
        let mut sim = Sim::new("demo", 9, 3).by(by);
        let keys = Keys::new("demo");
        let mut world = World::new();
        world.apply_all(sim.start());
        let (mut failed, mut waited, mut warned, mut least, mut most) = (0, 0, 0, usize::MAX, 0);
        let mut degraded = 0;
        for _ in 0..600 {
            world.apply_all(sim.step());
            sound(&world, &keys, by);
            let pods = || world.entities().filter(|entity| entity.kind == POD);
            failed += pods().any(|pod| pod.status == Status::Error) as usize;
            waited += pods().any(|pod| pod.attrs["phase"] == "Pending") as usize;
            warned += world.entities().any(|entity| entity.kind == NODE && entity.status == Status::Warn) as usize;
            degraded +=
                world.entities().any(|rack| WORKLOADS.contains(&rack.kind.as_str()) && rack.status != Status::Ok)
                    as usize;
            least = least.min(count(&world, POD));
            most = most.max(count(&world, POD));
        }
        assert!(failed > 50 && failed < 600, "pods failed in {failed} of 600 steps");
        assert!(waited > 20 && waited < 600, "pods waited in {waited} of 600 steps");
        assert!(warned > 20 && warned < 600, "a node was unwell in {warned} of 600 steps");
        assert!(least > 40 && most < 160, "between {least} and {most} pods");
        assert_eq!(count(&world, NODE), 9);
        assert_eq!(degraded > failed / 2, by == By::Workload, "a rack says when its pods are not all ready");
    }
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
    // What stands in a pod and is no container of it has no log: a fault, its own or one
    // that another source read out of a store.
    assert!(sim.detail(&format!("{}/fault", pod.key)).is_none());
    assert!(sim.detail(&format!("{}/fault-loki-0", pod.key)).is_none());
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

#[test]
fn the_simulated_cluster_says_what_stands_in_for_what() {
    use diorama_model::{Copies, single_points};
    let mut world = World::new();
    world.apply_all(Sim::new("demo", 6, 7).start());
    assert_eq!(world.kind(DEPLOYMENT).copies, Copies::Members, "a rack is as many as its pods");
    assert_eq!(
        (world.kind(SERVICE).copies, world.kind(POD).copies, world.kind(NODE).copies),
        (Copies::Many, Copies::One, Copies::One)
    );
    for single in single_points(&world) {
        let kind = world.get(&single.key).unwrap().kind.clone();
        assert!(
            WORKLOADS.contains(&kind.as_str()) || kind == NODE,
            "{} is a {kind}: only a rack with one pod or a machine that carries a whole rack fails alone",
            single.key
        );
        assert!(!single.cut.is_empty());
    }
    let mut by_node = World::new();
    by_node.apply_all(Sim::new("demo", 6, 7).by(By::Node).start());
    assert_eq!(by_node.kind(POD).copies, Copies::Many, "set out by node, a pod is not taken for the only one");
    assert!(single_points(&by_node).iter().all(|single| by_node.get(&single.key).unwrap().kind != POD));
}

#[test]
fn what_passes_through_the_simulated_cluster_swells_and_surges_and_presses_where_it_is_tight() {
    use diorama_model::Relation;
    let keys = Keys::new("demo");
    let mut sim = Sim::new("demo", 12, 7);
    let mut world = World::new();
    world.apply_all(sim.start());
    let service = |space: &str, name: &str| keys.service(space, name);
    let passing = |world: &World, link: &Relation| {
        let found = world.flows().find(|(other, ..)| *other == link).map(|(_, rate, pressure)| (rate, pressure));
        found.unwrap_or_else(|| panic!("nothing passes from {} to {}", link.from, link.to))
    };
    let into_shop = Relation::new(keys.ingress("shop", "shop"), service("shop", "web"), diorama_kube::ROUTES);
    let to_database = Relation::new(service("shop", "api"), service("data", "postgres"), diorama_kube::CALLS);
    let to_ledger = Relation::new(service("pay", "gateway"), service("pay", "ledger"), diorama_kube::CALLS);
    let (calm_in, _) = passing(&world, &into_shop);
    let (calm, calm_pressure) = passing(&world, &to_database);
    assert!(calm_in > 100.0 && calm > 0.0, "traffic comes in for the shop and reaches the database");
    assert!(calm_pressure < 0.75, "at rest nothing is pressed: {calm_pressure}");
    assert!(world.flows().all(|(_, _, pressure)| pressure < 0.75), "nowhere");
    let revision = world.revision();

    // Forty steps on, the surge for the shop is at its height.
    let mut most = (0.0f32, 0.0f32, 0.0f32);
    for _ in 0..40 {
        world.apply_all(sim.step());
        let (rate, pressure) = passing(&world, &to_database);
        most = (most.0.max(passing(&world, &into_shop).0), most.1.max(rate), most.2.max(pressure));
    }
    assert!(most.0 > 2.0 * calm_in, "what comes in more than doubles: {} from {calm_in}", most.0);
    assert!(most.2 >= 1.0, "and the database gets more than it can take: {}", most.2);
    let (_, upstream) = passing(&world, &into_shop);
    let (_, at_database) = passing(&world, &to_database);
    assert!(upstream < at_database, "the pressure is hardest where it starts and weaker each step back");
    assert!(passing(&world, &to_ledger).1 > 0.6, "the ledger calls the same database, and feels it though pay is calm");
    let to_grafana = Relation::new(keys.ingress("obs", "ops"), service("obs", "grafana"), diorama_kube::ROUTES);
    assert!(passing(&world, &to_grafana).1 < 0.5, "what shares nothing with the shop stays calm");
    assert!(world.revision() > revision, "the cluster went on changing meanwhile");

    // What a service hands to its pods is what its workload takes, shared among those that are ready.
    let web = service("shop", "web");
    let handed: Vec<f32> = world
        .flows()
        .filter(|(link, ..)| link.from == web && link.kind == diorama_kube::ROUTES)
        .map(|(_, rate, _)| rate)
        .collect();
    assert!(handed.len() >= 2 && handed.iter().all(|rate| (rate - handed[0]).abs() < 0.11), "{handed:?}");
    // Twenty-two steps on the surge for the shop is over, and the one for pay has not begun.
    for _ in 0..22 {
        world.apply_all(sim.step());
    }
    let after = passing(&world, &to_database).1;
    assert!(after < 1.0 && after < most.2, "and the surge passes: {after} after {}", most.2);
}

#[test]
fn every_call_is_checked_by_reading_and_breaks_where_a_caller_says_it_was_refused() {
    use diorama_model::{Relation, Rung, Standing};
    let mut sim = Sim::new("demo", 6, 7);
    let mut world = World::new();
    world.apply_all(sim.start());
    let calls: Vec<Relation> = world.relations().filter(|link| link.kind == diorama_kube::CALLS).cloned().collect();
    assert!(calls.len() >= 8, "the calls of the simulated shop: {}", calls.len());
    for call in &calls {
        assert_eq!(world.standing(call), Standing::Holds(Rung::Seen), "at rest {} holds to the last rung", call.from);
        let checks = world.checks(call);
        let rungs: Vec<Rung> = checks.iter().map(|check| check.rung).collect();
        assert_eq!(rungs, [Rung::Declared, Rung::Resolves, Rung::Served, Rung::Seen]);
        assert!(
            checks[0].by.starts_with("ConfigMap ") && checks[0].says.contains(".svc.cluster.local:"),
            "{:?}",
            checks[0]
        );
    }
    let mut broke = None;
    for step in 0..600 {
        world.apply_all(sim.step());
        if let Some((link, check)) = world.broken().next() {
            broke = Some((step, link.clone(), check.clone()));
            break;
        }
    }
    let (step, link, check) = broke.expect("in six hundred steps of trouble some call breaks");
    println!("BROKE at step {step}: {} -> {} : {:?}", link.from, link.to, check);
    match check.rung {
        Rung::Seen => {
            assert!(check.by.starts_with("log of ") && check.says.to_lowercase().contains("refused"), "{check:?}")
        }
        Rung::Served => assert!(check.says.starts_with("no endpoint is ready"), "{check:?}"),
        rung => panic!("the simulated cluster does not break a call at {rung:?}"),
    }
    assert!(matches!(world.standing(&link), Standing::Broken(_)));
    let mended = (0..600).any(|_| {
        world.apply_all(sim.step());
        world.standing(&link) == Standing::Holds(Rung::Seen)
    });
    assert!(mended, "and when the trouble passes it holds again");
}
