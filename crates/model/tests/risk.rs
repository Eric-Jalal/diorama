use diorama_model::{Arrange, Copies, Delta, Entity, Kind, Line, Relation, Shape, Status, World, single_points};

/// A world of the kinds a single point is worked out from: a thing there is one of, a group and
/// its members, a thing kept by whoever runs it, a place, a link that carries and one that ties.
fn world() -> World {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("thing")),
        Delta::Kind(Kind::new("group").shape(Shape::Station).arrange(Arrange::Stack).copies(Copies::Members)),
        Delta::Kind(Kind::new("member").shape(Shape::Unit)),
        Delta::Kind(Kind::new("router").shape(Shape::Hub).plane(1).copies(Copies::Many)),
        Delta::Kind(Kind::new("kept").copies(Copies::Many)),
        Delta::Kind(Kind::new("place").shape(Shape::Isle).arrange(Arrange::Pack)),
        Delta::Kind(Kind::new("calls").line(Line::Cable)),
        Delta::Kind(Kind::new("runs on").line(Line::Tie)),
    ]);
    world
}

fn put(world: &mut World, key: &str, kind: &str) {
    let thing = Entity::new(key, kind);
    let thing = match key.rsplit_once('/') {
        Some((above, _)) => thing.inside(above),
        None => thing,
    };
    world.apply(Delta::Put(thing));
}

fn link(world: &mut World, from: &str, to: &str, kind: &str) {
    world.apply(Delta::Link(Relation::new(from, to, kind)));
}

/// What is lost with a thing, or nothing if it is no single point.
fn cut(world: &World, key: &str) -> Vec<String> {
    single_points(world).into_iter().find(|single| single.key == key).map_or(Vec::new(), |single| single.cut)
}

/// People reach a balancer, the balancer a group of three, the group a database.
fn shop() -> World {
    let mut world = world();
    for (key, kind) in [("people", "thing"), ("lb", "thing"), ("api", "group"), ("db", "thing")] {
        put(&mut world, key, kind);
    }
    for member in ["api/1", "api/2", "api/3"] {
        put(&mut world, member, "member");
    }
    link(&mut world, "people", "lb", "calls");
    link(&mut world, "lb", "api", "calls");
    link(&mut world, "api", "db", "calls");
    world
}

#[test]
fn what_rests_on_a_single_thing_stops_with_it_and_what_only_it_feeds_goes_quiet() {
    let world = shop();
    assert_eq!(cut(&world, "db"), ["api", "lb", "people"], "all that calls the database, and all that calls those");
    assert_eq!(cut(&world, "lb"), ["api", "db", "people"], "who calls it stops; what only it reaches goes quiet");
    assert!(cut(&world, "api").is_empty(), "a group of three is no single point");
    assert!(cut(&world, "people").is_empty(), "nothing rests on where the traffic comes from");
    let keys: Vec<String> = single_points(&world).into_iter().map(|single| single.key).collect();
    assert_eq!(keys, ["db", "lb"], "the two there is one of, and no other");
}

#[test]
fn a_group_is_as_many_as_its_members_that_are_well() {
    let mut world = shop();
    assert!(cut(&world, "api").is_empty());
    for member in ["api/2", "api/3"] {
        let mut down = world.get(member).unwrap().clone();
        down.status = Status::Error;
        world.apply(Delta::Put(down));
    }
    assert_eq!(cut(&world, "api"), ["db", "lb", "people"], "with one member left, the group is a single point");
    let keys: Vec<String> = single_points(&world).into_iter().map(|single| single.key).collect();
    assert_eq!(keys, ["api", "db", "lb"], "each would take three with it; where they tie, they stand by name");
    put(&mut world, "admin", "thing");
    link(&mut world, "admin", "db", "calls");
    let first = single_points(&world).into_iter().next().unwrap();
    assert_eq!((first.key.as_str(), first.cut.len()), ("db", 4), "the one with the most to lose comes first");
    world.apply(Delta::remove("api/1"));
    world.apply(Delta::remove("api/2"));
    world.apply(Delta::remove("api/3"));
    assert!(cut(&world, "api").is_empty(), "a group with no members has nothing left to lose");
}

#[test]
fn a_machine_that_carries_every_member_of_a_group_is_a_single_point_and_one_that_carries_some_is_not() {
    let mut world = shop();
    for (key, kind) in
        [("node-a", "thing"), ("node-b", "thing"), ("web", "group"), ("web/1", "member"), ("web/2", "member")]
    {
        put(&mut world, key, kind);
    }
    link(&mut world, "people", "web", "calls");
    for member in ["api/1", "api/2", "api/3", "web/1"] {
        link(&mut world, member, "node-a", "runs on");
    }
    link(&mut world, "web/2", "node-b", "runs on");
    let lost = cut(&world, "node-a");
    assert_eq!(
        lost,
        ["api", "db", "lb", "people"],
        "all three of one group ran on it, and what only that group fed is quiet"
    );
    assert!(!lost.contains(&"web".to_string()), "the other group has a member elsewhere, and people go on calling it");
    assert!(cut(&world, "node-b").is_empty(), "what ran on this one has a fellow elsewhere");
    assert!(!cut(&world, "db").contains(&"web".to_string()), "where traffic comes from goes on sending to the rest");
}

#[test]
fn what_links_to_several_members_of_a_group_loses_it_only_with_all_of_them() {
    let mut world = world();
    for (key, kind) in [("people", "thing"), ("pods", "group"), ("pods/1", "member"), ("pods/2", "member")] {
        put(&mut world, key, kind);
    }
    put(&mut world, "pods/route", "router");
    for (key, kind) in [("node-a", "thing"), ("node-b", "thing")] {
        put(&mut world, key, kind);
    }
    link(&mut world, "people", "pods/route", "calls");
    link(&mut world, "pods/route", "pods/1", "calls");
    link(&mut world, "pods/route", "pods/2", "calls");
    link(&mut world, "pods/1", "node-a", "runs on");
    link(&mut world, "pods/2", "node-b", "runs on");
    assert!(single_points(&world).is_empty(), "each machine carries one of two, and the router is kept by others");
    link(&mut world, "pods/2", "node-a", "runs on");
    assert_eq!(
        cut(&world, "node-a"),
        ["people", "pods"],
        "now both run on one machine, and what hovers over the group goes with it"
    );
}

#[test]
fn a_kind_or_a_thing_may_say_that_there_is_more_than_one() {
    let mut world = shop();
    put(&mut world, "store", "kept");
    link(&mut world, "api", "store", "calls");
    assert!(cut(&world, "store").is_empty(), "what its keeper keeps many of is no single point");
    let mut twice = world.get("db").unwrap().clone();
    twice.attrs.insert("copies".into(), "2".into());
    world.apply(Delta::Put(twice));
    assert!(cut(&world, "db").is_empty(), "a thing that says it has two copies is not alone");
    let mut once = world.get("store").unwrap().clone();
    once.attrs.insert("copies".into(), "1".into());
    world.apply(Delta::Put(once));
    assert_eq!(
        cut(&world, "store"),
        ["api", "db", "lb", "people"],
        "and one that says it has one is, whatever its kind"
    );
    let kind = serde_json::to_string(&Delta::Kind(Kind::new("x").copies(Copies::Members))).unwrap();
    assert!(kind.contains(r#""copies":"members""#), "{kind}");
    assert!(
        !serde_json::to_string(&Delta::Kind(Kind::new("x"))).unwrap().contains("copies"),
        "one is not worth saying"
    );
}

#[test]
fn a_place_that_is_linked_as_a_whole_is_lost_as_a_whole() {
    let mut world = world();
    for (key, kind) in [("people", "thing"), ("lb", "thing"), ("cluster", "place"), ("db", "thing")] {
        put(&mut world, key, kind);
    }
    for inside in ["cluster/a", "cluster/b"] {
        put(&mut world, inside, "thing");
    }
    link(&mut world, "people", "lb", "calls");
    link(&mut world, "lb", "cluster", "calls");
    link(&mut world, "cluster", "db", "calls");
    assert_eq!(cut(&world, "db"), ["cluster", "lb", "people"], "the place, not each thing in it");
    assert!(cut(&world, "cluster").is_empty(), "a place is not a thing that fails alone");
    assert!(cut(&world, "cluster/a").is_empty(), "and nothing rests on what stands in it");
}
