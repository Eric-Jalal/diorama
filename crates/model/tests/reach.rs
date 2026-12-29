use diorama_model::{Arrange, Delta, Entity, Kind, Line, Relation, Shape, World, reach};

fn world() -> World {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("internet").shape(Shape::Plaza).arrange(Arrange::Pack)),
        Delta::Kind(Kind::new("network").shape(Shape::Dome).arrange(Arrange::Pack)),
        Delta::Kind(Kind::new("subnet").shape(Shape::Plot).arrange(Arrange::Pack)),
        Delta::Kind(Kind::new("thing")),
        Delta::Kind(Kind::new("group").shape(Shape::Station).arrange(Arrange::Stack)),
        Delta::Kind(Kind::new("member").shape(Shape::Unit)),
        Delta::Kind(Kind::new("store").shape(Shape::Drum)),
        Delta::Kind(Kind::new("door").shape(Shape::Gate)),
        Delta::Kind(Kind::new("calls").line(Line::Cable)),
        Delta::Kind(Kind::new("reads").line(Line::Tie)),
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

/// People on the internet, a balancer in a public subnet, a group and a database in a private one.
fn shop() -> World {
    let mut world = world();
    for (key, kind) in [("net", "internet"), ("net/people", "thing"), ("vpc", "network")] {
        put(&mut world, key, kind);
    }
    for (key, kind) in [("vpc/public", "subnet"), ("vpc/public/lb", "thing"), ("vpc/private", "subnet")] {
        put(&mut world, key, kind);
    }
    for (key, kind) in [("vpc/private/api", "group"), ("vpc/private/api/1", "member"), ("vpc/private/db", "store")] {
        put(&mut world, key, kind);
    }
    put(&mut world, "vpc/private/key", "thing");
    link(&mut world, "net/people", "vpc/public/lb", "calls");
    link(&mut world, "vpc/public/lb", "vpc/private/api", "calls");
    link(&mut world, "vpc/private/api", "vpc/private/db", "calls");
    link(&mut world, "vpc/private/api", "vpc/private/key", "reads");
    world
}

#[test]
fn a_thing_is_as_many_steps_from_outside_as_things_one_must_get_through() {
    let world = shop();
    let found = reach(&world);
    assert_eq!(found.steps("net/people"), None, "what is outside has no steps");
    assert_eq!(found.steps("vpc/public/lb"), Some(1), "what the outside calls is one step in");
    assert_eq!(found.steps("vpc/private/api"), Some(2));
    assert_eq!(found.steps("vpc/private/api/1"), Some(2), "to reach a thing is to reach what is inside it");
    assert_eq!(found.steps("vpc/private/db"), Some(3));
    assert_eq!(found.steps("vpc/private/key"), Some(3), "what a thing reads can be read by who holds the thing");
    assert_eq!(found.steps("vpc"), None, "no way leads to the network as a whole");
    assert_eq!(found.way("vpc/private/db"), ["net/people", "vpc/public/lb", "vpc/private/api", "vpc/private/db"]);
    assert!(found.way("vpc").is_empty());
    let nearest: Vec<&str> = found.reached().iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(nearest[0], "vpc/public/lb", "the nearest to outside comes first");
}

#[test]
fn a_link_nobody_meant_puts_a_store_one_step_from_outside() {
    let mut world = shop();
    link(&mut world, "net/people", "vpc/private/db", "reaches");
    let found = reach(&world);
    assert_eq!(found.steps("vpc/private/db"), Some(1));
    assert_eq!(found.way("vpc/private/db"), ["net/people", "vpc/private/db"], "the short way is the way");
}

#[test]
fn reaching_a_place_is_one_step_short_of_what_stands_on_it() {
    let mut world = shop();
    put(&mut world, "vpc/private/quiet", "thing");
    link(&mut world, "vpc/public/lb", "vpc/private", "calls");
    let found = reach(&world);
    assert_eq!(found.steps("vpc/private"), Some(2), "the subnet as a whole");
    assert_eq!(found.steps("vpc/private/quiet"), Some(3), "and each thing in it a step further");
    assert_eq!(found.steps("vpc/private/api"), Some(2), "unless a shorter way leads to it");
    assert_eq!(found.way("vpc/private/quiet"), ["net/people", "vpc/public/lb", "vpc/private", "vpc/private/quiet"]);
}

#[test]
fn ground_that_trusts_nobody_is_outside_and_a_world_with_no_outside_starts_at_its_gates() {
    let mut world = world();
    for (key, kind) in [("guest", "subnet"), ("guest/phone", "thing"), ("office", "subnet"), ("office/files", "store")]
    {
        put(&mut world, key, kind);
    }
    link(&mut world, "guest/phone", "office/files", "calls");
    assert!(reach(&world).reached().is_empty(), "with no outside and no gate, nothing is reached");
    let mut guest = world.get("guest").unwrap().clone();
    guest.attrs.insert("trust".into(), "none".into());
    world.apply(Delta::Put(guest));
    assert_eq!(reach(&world).steps("office/files"), Some(1), "ground that says it trusts nobody is outside");

    let mut cluster = World::new();
    cluster.apply_all([
        Delta::Kind(Kind::new("door").shape(Shape::Gate)),
        Delta::Kind(Kind::new("thing")),
        Delta::Kind(Kind::new("store").shape(Shape::Drum)),
    ]);
    for (key, kind) in [("in", "door"), ("app", "thing"), ("db", "store"), ("inner", "door")] {
        cluster.apply(Delta::Put(Entity::new(key, kind)));
    }
    for (from, to) in [("in", "app"), ("app", "db"), ("app", "inner")] {
        cluster.apply(Delta::Link(Relation::new(from, to, "routes")));
    }
    let found = reach(&cluster);
    assert_eq!((found.steps("in"), found.steps("app"), found.steps("db")), (Some(1), Some(2), Some(3)));
    assert_eq!(found.steps("inner"), Some(3), "a gate something leads to is not a way in from outside");
    assert!(Shape::Drum.keeps() && Shape::Bucket.keeps() && Shape::Lock.keeps());
    assert!(!Shape::Gate.keeps() && !Shape::Belt.keeps() && !Shape::Server.keeps());
}

#[test]
fn what_stands_on_every_way_in_guards_what_is_behind_it() {
    let world = shop();
    let found = reach(&world);
    assert_eq!(found.guards("vpc/private/db"), ["vpc/public/lb", "vpc/private/api"], "the outermost first");
    assert_eq!(found.guards("vpc/private/api/1"), ["vpc/public/lb", "vpc/private/api"], "a member is behind its group");
    assert!(found.guards("vpc/public/lb").is_empty(), "what the outside calls has nothing before it");
    assert!(found.guards("net/people").is_empty() && found.guards("vpc").is_empty());
    let behind: Vec<&str> = found.behind("vpc/public/lb").into_iter().map(String::as_str).collect();
    assert_eq!(behind, ["vpc/private/api", "vpc/private/api/1", "vpc/private/db", "vpc/private/key"]);
    let behind: Vec<&str> = found.behind("vpc/private/api").into_iter().map(String::as_str).collect();
    assert_eq!(behind, ["vpc/private/api/1", "vpc/private/db", "vpc/private/key"]);
    assert!(found.behind("vpc/private/db").is_empty());
}

#[test]
fn a_second_way_in_leaves_only_what_both_ways_share() {
    // A second balancer that calls the same group: the group still stands on every way to
    // the store, neither balancer does.
    let mut world = shop();
    put(&mut world, "vpc/public/lb2", "thing");
    link(&mut world, "net/people", "vpc/public/lb2", "calls");
    link(&mut world, "vpc/public/lb2", "vpc/private/api", "calls");
    let found = reach(&world);
    assert_eq!(found.guards("vpc/private/db"), ["vpc/private/api"]);
    assert!(found.behind("vpc/public/lb").is_empty() && found.behind("vpc/public/lb2").is_empty());

    // A way that is longer still counts: guards are over all ways, not the shortest.
    put(&mut world, "vpc/private/job", "thing");
    link(&mut world, "vpc/public/lb2", "vpc/private/job", "calls");
    link(&mut world, "vpc/private/job", "vpc/private/db", "calls");
    let found = reach(&world);
    assert_eq!(found.steps("vpc/private/db"), Some(3));
    assert!(found.guards("vpc/private/db").is_empty(), "the job is a way round the group");
    assert_eq!(found.guards("vpc/private/key"), ["vpc/private/api"], "but not to the key");

    // And a link straight from outside leaves a store with no guard at all.
    let mut world = shop();
    link(&mut world, "net/people", "vpc/private/db", "reaches");
    assert!(reach(&world).guards("vpc/private/db").is_empty());
}

#[test]
fn a_gate_is_a_guard_and_a_loop_does_not_confuse_the_count() {
    let mut cluster = World::new();
    cluster.apply_all([
        Delta::Kind(Kind::new("door").shape(Shape::Gate)),
        Delta::Kind(Kind::new("thing")),
        Delta::Kind(Kind::new("store").shape(Shape::Drum)),
    ]);
    for (key, kind) in [("in", "door"), ("a", "thing"), ("b", "thing"), ("db", "store")] {
        cluster.apply(Delta::Put(Entity::new(key, kind)));
    }
    for (from, to) in [("in", "a"), ("a", "b"), ("b", "a"), ("b", "db")] {
        cluster.apply(Delta::Link(Relation::new(from, to, "calls")));
    }
    let found = reach(&cluster);
    assert_eq!(found.guards("db"), ["in", "a", "b"], "a world with no outside is guarded from its gate on");
    assert_eq!(found.guards("a"), ["in"], "the way back from b does not make b a guard of a");
}
