use diorama_model::{Delta, Entity, Flow, Kind, Relation, Shape, Status, World};

fn put(world: &mut World, entity: Entity) -> bool {
    world.apply(Delta::Put(entity))
}

fn keys<'a>(entities: impl Iterator<Item = &'a Entity>) -> Vec<&'a str> {
    entities.map(|entity| entity.key.as_str()).collect()
}

fn cluster() -> World {
    let mut world = World::new();
    put(&mut world, Entity::new("c", "cluster"));
    put(&mut world, Entity::new("c/n1", "node").inside("c"));
    put(&mut world, Entity::new("c/n2", "node").inside("c"));
    put(&mut world, Entity::new("c/p1", "pod").inside("c/n1").attr("namespace", "shop"));
    put(&mut world, Entity::new("c/p1/app", "container").inside("c/p1"));
    put(&mut world, Entity::new("c/p1/proxy", "sidecar").inside("c/p1"));
    world
}

#[test]
fn a_name_comes_from_the_last_part_of_the_key() {
    assert_eq!(Entity::new("k8s/prod/pod/shop/web-1", "pod").name, "web-1");
    assert_eq!(Entity::new("solo", "host").label(), "solo");
    assert_eq!(Entity::new("a/b", "host").named("").label(), "a/b");
}

#[test]
fn entities_form_a_tree() {
    let world = cluster();
    assert_eq!(keys(world.roots()), ["c"]);
    assert_eq!(keys(world.children("c")), ["c/n1", "c/n2"]);
    assert_eq!(keys(world.children("c/p1")), ["c/p1/app", "c/p1/proxy"]);
    assert_eq!(keys(world.ancestors("c/p1/app")), ["c/p1", "c/n1", "c"]);
    assert_eq!(world.child_count("c/n2"), 0);
    assert_eq!(world.len(), 6);
}

#[test]
fn the_same_fact_twice_changes_nothing() {
    let mut world = cluster();
    let revision = world.revision();
    assert!(!put(&mut world, Entity::new("c/n1", "node").inside("c")));
    assert!(!world.apply(Delta::remove("nobody")));
    assert!(!world.apply(Delta::Unlink(Relation::new("a", "b", "x"))));
    assert_eq!(world.revision(), revision);
    assert!(world.apply(Delta::Kind(Kind::new("node"))));
    assert!(!world.apply(Delta::Kind(Kind::new("node"))));
    assert_eq!(world.revision(), revision + 1);
}

#[test]
fn a_change_moves_the_revision() {
    let mut world = cluster();
    let revision = world.revision();
    assert!(put(&mut world, Entity::new("c/n1", "node").inside("c").status(Status::Error)));
    assert_eq!(world.revision(), revision + 1);
    assert_eq!(world.get("c/n1").unwrap().status, Status::Error);
}

#[test]
fn a_child_may_arrive_before_its_parent() {
    let mut world = World::new();
    put(&mut world, Entity::new("c/p1/app", "container").inside("c/p1"));
    assert_eq!(keys(world.roots()), ["c/p1/app"]);
    put(&mut world, Entity::new("c/p1", "pod"));
    assert_eq!(keys(world.roots()), ["c/p1"]);
    assert_eq!(keys(world.children("c/p1")), ["c/p1/app"]);
}

#[test]
fn moving_an_entity_leaves_the_old_parent() {
    let mut world = cluster();
    put(&mut world, Entity::new("c/p1", "pod").inside("c/n2").attr("namespace", "shop"));
    assert_eq!(world.child_count("c/n1"), 0);
    assert_eq!(keys(world.children("c/n2")), ["c/p1"]);
    assert_eq!(keys(world.children("c/p1")), ["c/p1/app", "c/p1/proxy"]);
}

#[test]
fn removing_takes_everything_inside() {
    let mut world = cluster();
    assert!(world.apply(Delta::remove("c/n1")));
    assert_eq!(keys(world.entities()), ["c", "c/n2"]);
    assert_eq!(keys(world.children("c")), ["c/n2"]);
    assert_eq!(world.child_count("c/p1"), 0);
}

#[test]
fn a_loop_of_parents_is_cut() {
    let mut world = World::new();
    put(&mut world, Entity::new("a", "x").inside("b"));
    put(&mut world, Entity::new("b", "x").inside("c"));
    put(&mut world, Entity::new("c", "x").inside("a"));
    put(&mut world, Entity::new("self", "x").inside("self"));
    assert_eq!(world.get("c").unwrap().parent, None);
    assert_eq!(world.get("self").unwrap().parent, None);
    assert_eq!(keys(world.roots()), ["c", "self"]);
    assert_eq!(keys(world.ancestors("a")), ["b", "c"]);
}

#[test]
fn a_relation_waits_for_its_ends() {
    let mut world = World::new();
    assert!(world.apply(Delta::Link(Relation::new("svc", "pod", "routes"))));
    assert!(!world.apply(Delta::Link(Relation::new("svc", "pod", "routes"))));
    assert_eq!(world.relations_of("pod").count(), 1);
    assert_eq!(world.relations_of("pod").next().unwrap().other("pod"), "svc");
    put(&mut world, Entity::new("pod", "pod"));
    world.apply(Delta::remove("pod"));
    assert_eq!(world.relations().count(), 1);
    assert!(world.apply(Delta::Unlink(Relation::new("svc", "pod", "routes"))));
    assert_eq!(world.relations().count(), 0);
}

#[test]
fn clear_takes_one_source_and_leaves_the_others() {
    let mut world = cluster();
    put(&mut world, Entity::new("edge/bastion", "bastion"));
    world.apply(Delta::Link(Relation::new("edge/bastion", "c/n1", "tunnels")));
    world.apply(Delta::Link(Relation::new("c/n1", "c/n2", "peers")));
    assert!(world.apply(Delta::clear("c")));
    assert_eq!(keys(world.entities()), ["edge/bastion"]);
    assert_eq!(world.relations().count(), 1);
    assert!(!world.apply(Delta::clear("c")));
}

#[test]
fn a_kind_can_be_defined_and_redefined_while_running() {
    let mut world = World::new();
    assert_eq!(world.kind("gpu").shape, Shape::Box);
    world.apply(Delta::Kind(Kind::new("gpu").shape(Shape::Hexagon).plane(1).color(0xDDFD02)));
    assert_eq!(world.kind("gpu").shape, Shape::Hexagon);
    assert_eq!(world.kind("gpu").color, Some([221.0 / 255.0, 253.0 / 255.0, 2.0 / 255.0]));
    world.apply(Delta::Kind(Kind::new("gpu").shape(Shape::Sphere)));
    assert_eq!(world.kind("gpu").shape, Shape::Sphere);
    assert_eq!(world.kinds().count(), 1);
}

#[test]
fn search_puts_names_first_and_reads_attributes() {
    let mut world = cluster();
    put(&mut world, Entity::new("c/shopfront", "pod").inside("c/n2"));
    put(&mut world, Entity::new("c/workshop", "pod").inside("c/n2"));
    assert_eq!(keys(world.search("shop", 10).into_iter()), ["c/shopfront", "c/workshop", "c/p1"]);
    put(&mut world, Entity::new("c/svc", "service").named("app").inside("c"));
    assert_eq!(keys(world.search("app", 10).into_iter()), ["c/svc", "c/p1/app"]);
    assert_eq!(keys(world.search("SIDECAR p1", 10).into_iter()), ["c/p1/proxy"]);
    assert_eq!(world.search("node", 1).len(), 1);
    assert!(world.search("   ", 10).is_empty());
    assert!(world.search("nothing-like-this", 10).is_empty());
}

#[test]
fn the_worst_status_wins() {
    assert_eq!(Status::Ok.worst(Status::Warn), Status::Warn);
    assert_eq!(Status::Error.worst(Status::Warn), Status::Error);
    assert_eq!(Status::Ok.worst(Status::Done), Status::Ok);
    assert_eq!(Status::Progressing.worst(Status::Unknown), Status::Progressing);
}

#[test]
fn one_world_can_be_turned_into_another() {
    let mut wanted = cluster();
    wanted.apply(Delta::Kind(Kind::new("node").shape(Shape::Hexagon)));
    wanted.apply(Delta::remove("c/n2"));
    wanted.apply(Delta::remove("c/p1/proxy"));
    put(&mut wanted, Entity::new("c/n1", "node").inside("c").status(Status::Warn));
    put(&mut wanted, Entity::new("c/n3", "node").inside("c"));
    wanted.apply(Delta::Link(Relation::new("c/n1", "c/n3", "peers")));

    let mut world = cluster();
    world.apply(Delta::Link(Relation::new("c/n1", "c/n2", "peers")));
    let steps = world.toward(&wanted);
    assert_eq!(steps.len(), 7, "{steps:?}");
    world.apply_all(steps);
    assert_eq!(keys(world.entities()), keys(wanted.entities()));
    assert_eq!(world.get("c/n1").unwrap().status, Status::Warn);
    assert_eq!(world.kind("node").shape, Shape::Hexagon);
    assert_eq!(world.relations().collect::<Vec<_>>(), wanted.relations().collect::<Vec<_>>());
    assert!(world.toward(&wanted).is_empty());
    assert_eq!(World::new().toward(&World::new()), []);
}

#[test]
fn what_passes_along_a_link_is_kept_with_it_and_moves_nothing() {
    let mut world = World::new();
    world.apply_all([
        Delta::Put(Entity::new("a", "host")),
        Delta::Put(Entity::new("b", "host").load(0.7)),
        Delta::Link(Relation::new("a", "b", "calls")),
    ]);
    let (revision, pulse) = (world.revision(), world.pulse());
    let link = Relation::new("a", "b", "calls");
    assert!(world.traffic(&link).is_none() && world.flows().count() == 0, "nothing is known to pass yet");

    assert!(world.apply(Delta::Flow(Flow::new(&link, 120.0))));
    assert_eq!(
        (world.revision(), world.pulse()),
        (revision, pulse + 1),
        "a rate changes no place: only the pulse counts it"
    );
    let flows: Vec<(Relation, f32, f32)> =
        world.flows().map(|(link, rate, pressure)| (link.clone(), rate, pressure)).collect();
    assert_eq!(flows, [(link.clone(), 120.0, 0.7)], "with no pressure given, it is the load of the far end");
    assert!(!world.apply(Delta::Flow(Flow::new(&link, 120.0))), "the same again changes nothing");
    assert_eq!(world.pulse(), pulse + 1);

    world.apply(Delta::Flow(Flow::new(&link, 300.0).pressed(1.4)));
    assert_eq!(
        world.flows().next().map(|(_, rate, pressure)| (rate, pressure)),
        Some((300.0, 1.4)),
        "pressure may pass one"
    );
    world.apply(Delta::Flow(Flow::new(&link, -5.0).pressed(-1.0)));
    assert_eq!(
        world.traffic(&link).map(|traffic| (traffic.rate, traffic.pressure)),
        Some((0.0, Some(0.0))),
        "neither is below nothing"
    );

    let other = Relation::new("b", "c", "calls");
    assert!(world.apply(Delta::Flow(Flow::new(&other, 9.0))));
    assert!(
        world.relations().any(|relation| *relation == other),
        "a flow makes its link, though an end is not there yet"
    );
    assert_eq!(world.revision(), revision + 1, "and a new link is a revision");
    assert_eq!(world.flows().find(|(link, ..)| **link == other).map(|(_, _, pressure)| pressure), Some(0.0));

    world.apply(Delta::Unlink(link.clone()));
    assert!(world.traffic(&link).is_none(), "what passed along a link goes with the link");
    assert!(world.traffic(&other).is_some());
}

#[test]
fn one_world_is_led_toward_another_with_what_passes_too() {
    let link = Relation::new("a", "b", "calls");
    let mut wanted = World::new();
    wanted.apply_all([
        Delta::Put(Entity::new("a", "host")),
        Delta::Put(Entity::new("b", "host")),
        Delta::Flow(Flow::new(&link, 40.0).pressed(0.9)),
    ]);
    let mut world = World::new();
    world.apply_all(World::new().toward(&wanted));
    assert_eq!(world.traffic(&link), wanted.traffic(&link));
    assert!(world.toward(&wanted).is_empty(), "then nothing more is to be said");
    wanted.apply(Delta::Flow(Flow::new(&link, 55.0).pressed(0.9)));
    assert_eq!(world.toward(&wanted), [Delta::Flow(Flow::new(&link, 55.0).pressed(0.9))], "only what moved is said");
}

#[test]
fn a_number_is_a_revision_and_not_a_change_of_shape() {
    use diorama_model::{Check, Rung};
    let mut world = World::new();
    world.apply(Delta::Kind(Kind::new("pod").group_by("namespace")));
    world.apply(Delta::Put(Entity::new("rack", "thing")));
    let pod = Entity::new("rack/pod", "pod").inside("rack").attr("namespace", "shop").attr("restarts", "0");
    world.apply(Delta::Put(pod.clone()));
    let (shape, revision) = (world.shape(), world.revision());
    assert!(world.touched().is_empty(), "a thing that is new is a change of shape, not a number");

    // A load, a count: revisions, and the shape holds.
    assert!(world.apply(Delta::Put(pod.clone().load(0.7))));
    assert!(world.apply(Delta::Put(pod.clone().load(0.7).attr("restarts", "3"))));
    assert_eq!((world.shape(), world.revision()), (shape, revision + 2));
    assert_eq!(world.touched(), ["rack/pod".to_string()], "the thing is named once, however often it changed");
    assert!(world.touched().is_empty(), "and not again until it changes again");

    // What a thing stands by: each of these is a change of shape.
    let steps: [(&str, Entity); 5] = [
        ("its status", pod.clone().status(Status::Error)),
        ("its name", pod.clone().named("other")),
        ("the attribute its kind is grouped by", pod.clone().attr("namespace", "pay")),
        ("how many copies of it there are", pod.clone().attr("copies", "3")),
        ("where it stands", Entity::new("rack/pod", "pod").attr("namespace", "shop")),
    ];
    for (what, changed) in steps {
        let before = world.shape();
        world.apply(Delta::Put(changed));
        assert_eq!(world.shape(), before + 1, "{what} changes the shape");
    }
    let before = world.shape();
    world.apply(Delta::Put(Entity::new("db", "thing")));
    let link = Relation::new("rack/pod", "db", "calls");
    world.apply(Delta::Check(Check::new(&link, Rung::Declared, true)));
    assert_eq!(world.shape(), before + 2, "a new thing, and a check that makes a link");
    world.apply(Delta::Check(Check::new(&link, Rung::Served, false)));
    world.apply(Delta::Flow(diorama_model::Flow::new(&link, 12.0)));
    assert_eq!(world.shape(), before + 2, "what is known of a link and what passes along it move nothing");
}
