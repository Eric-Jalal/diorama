use diorama_layout::{Item, Layout, Lod, Scene};
use diorama_model::{Arrange, Delta, Entity, Kind, Line, Relation, Shape, Status, World};
use glam::Vec3;
use std::collections::HashSet;

fn deltas(nodes: usize, pods: usize) -> Vec<Delta> {
    let mut deltas = vec![
        Delta::Kind(Kind::new("cluster").size(8.0, 0.4, 8.0)),
        Delta::Kind(Kind::new("node").size(4.0, 0.3, 4.0)),
        Delta::Kind(Kind::new("pod").size(1.2, 1.0, 1.2).group_by("namespace")),
        Delta::Kind(Kind::new("service").shape(Shape::Sphere).plane(1)),
        Delta::Kind(Kind::new("ingress").shape(Shape::Octahedron).plane(2)),
        Delta::Put(Entity::new("c", "cluster")),
    ];
    for node in 0..nodes {
        let node = format!("c/n{node:02}");
        deltas.push(Delta::Put(Entity::new(&node, "node").inside("c")));
        for pod in 0..pods {
            let space = ["shop", "pay", "ops"][pod % 3];
            let pod_key = format!("{node}/p{pod:02}");
            deltas.push(Delta::Put(Entity::new(&pod_key, "pod").inside(&node).attr("namespace", space)));
            for container in 0..=(pod % 3) {
                deltas.push(Delta::Put(Entity::new(format!("{pod_key}/c{container}"), "container").inside(&pod_key)));
            }
        }
    }
    deltas
}

fn world(nodes: usize, pods: usize) -> World {
    let mut world = World::new();
    world.apply_all(deltas(nodes, pods));
    world
}

fn put(world: &mut World, entity: Entity) {
    world.apply(Delta::Put(entity));
}

fn link(world: &mut World, from: &str, to: &str) {
    world.apply(Delta::Link(Relation::new(from, to, "routes")));
}

fn apart(a: &Item, b: &Item) -> bool {
    let slack = 1e-4;
    a.max().x <= b.min().x + slack
        || b.max().x <= a.min().x + slack
        || a.max().z <= b.min().z + slack
        || b.max().z <= a.min().z + slack
}

fn everything_open(layout: &Layout) -> Lod {
    let pinned: HashSet<String> = layout.items().iter().map(|item| item.key.clone()).collect();
    let mut lod = Lod::new();
    lod.update(layout, Vec3::splat(1e6), &pinned);
    lod
}

#[test]
fn children_stand_on_their_parent_inside_it_and_apart() {
    let layout = Layout::build(&world(7, 11));
    assert_eq!(layout.len(), 1 + 7 + 7 * 11 + 7 * (4 + 8 + 9));
    for parent in layout.items().iter().filter(|item| !item.children.is_empty()) {
        let kids: Vec<&Item> = parent.children.iter().map(|&kid| layout.item(kid)).collect();
        for (at, kid) in kids.iter().enumerate() {
            assert!(kid.min().x >= parent.min().x && kid.max().x <= parent.max().x, "{} in {}", kid.key, parent.key);
            assert!(kid.min().z >= parent.min().z && kid.max().z <= parent.max().z, "{} in {}", kid.key, parent.key);
            assert!((kid.base().y - (parent.base().y + parent.floor)).abs() < 1e-4, "{} on {}", kid.key, parent.key);
            assert!(kid.max().y <= parent.max().y + 1e-4);
            for other in &kids[at + 1..] {
                assert!(apart(kid, other), "{} overlaps {}", kid.key, other.key);
            }
        }
    }
    assert!(layout.get("c").unwrap().base().y.abs() < 1e-6);
}

#[test]
fn the_order_of_arrival_does_not_change_the_map() {
    let forward = Layout::build(&world(5, 9));
    let mut backward = World::new();
    backward.apply_all(deltas(5, 9).into_iter().rev());
    let backward = Layout::build(&backward);
    assert_eq!(forward.len(), backward.len());
    for item in forward.items() {
        let twin = backward.get(&item.key).unwrap();
        assert!(item.center.distance(twin.center) < 1e-4, "{}", item.key);
        assert_eq!(item.size, twin.size);
    }
}

#[test]
fn siblings_of_one_group_sit_together_and_share_a_colour() {
    let layout = Layout::build(&world(1, 9));
    let node = layout.get("c/n00").unwrap();
    let spaces: Vec<[f32; 3]> = node.children.iter().map(|&kid| layout.item(kid).color).collect();
    let mut runs = spaces.clone();
    runs.dedup();
    assert_eq!(runs.len(), 3);
    assert_eq!(spaces.len(), 9);
}

#[test]
fn planes_hover_above_the_floor_and_over_what_they_reach() {
    let mut world = world(9, 6);
    put(&mut world, Entity::new("c/svc/web", "service").inside("c"));
    put(&mut world, Entity::new("c/svc/idle", "service").inside("c"));
    put(&mut world, Entity::new("c/ing/www", "ingress").inside("c"));
    for pod in 0..6 {
        link(&mut world, "c/svc/web", &format!("c/n07/p{pod:02}"));
    }
    link(&mut world, "c/ing/www", "c/svc/web");
    let layout = Layout::build(&world);
    let (cluster, node) = (layout.get("c").unwrap(), layout.get("c/n07").unwrap());
    let (service, idle, ingress) =
        (layout.get("c/svc/web").unwrap(), layout.get("c/svc/idle").unwrap(), layout.get("c/ing/www").unwrap());
    assert!(service.min().y > cluster.max().y);
    assert!(ingress.min().y > service.max().y);
    assert!((idle.center.y - service.center.y).abs() < 1e-4);
    let over = |above: &Item, below: &Item| {
        Vec3::new(above.center.x - below.center.x, 0.0, above.center.z - below.center.z).length()
    };
    assert!(over(service, node) < node.radius() * 1.5, "{} from its pods", over(service, node));
    assert!(over(ingress, service) < node.radius() * 1.5);
    assert!(over(idle, service) > 0.5);
}

#[test]
fn a_parent_shows_the_worst_inside_it_and_how_much_it_holds() {
    let mut world = world(2, 3);
    put(&mut world, Entity::new("c/n01/p02/c1", "container").inside("c/n01/p02").status(Status::Error));
    put(&mut world, Entity::new("c/n00/p00", "pod").inside("c/n00").status(Status::Warn));
    let layout = Layout::build(&world);
    assert_eq!(layout.get("c").unwrap().worst, Status::Error);
    assert_eq!(layout.get("c/n01").unwrap().worst, Status::Error);
    assert_eq!(layout.get("c/n00").unwrap().worst, Status::Warn);
    assert_eq!(layout.get("c/n01").unwrap().status, Status::Unknown);
    assert_eq!(layout.get("c/n00").unwrap().inside, 3 + 1 + 2 + 3);
    assert_eq!(layout.get("c").unwrap().inside as usize, layout.len() - 1);
}

#[test]
fn distance_decides_what_is_open() {
    let layout = Layout::build(&world(6, 8));
    let node = layout.get("c/n02").unwrap();
    let nothing = HashSet::new();
    let mut lod = Lod::new();

    assert!(!lod.update(&layout, Vec3::new(0.0, 5000.0, 0.0), &nothing));
    assert_eq!(Scene::build(&layout, &lod).solids.len(), 1);

    assert!(lod.update(&layout, node.center + Vec3::Y * 12.0, &nothing));
    assert!(lod.is_open("c") && lod.is_open("c/n02"));
    assert!(!lod.is_open("c/n02/p00"));

    lod.update(&layout, node.center + Vec3::Y * 2.0, &nothing);
    assert!(lod.is_open("c/n02/p04") || lod.is_open("c/n02/p00"));
}

#[test]
fn an_open_thing_stays_open_a_little_longer() {
    let layout = Layout::build(&world(6, 8));
    let node = layout.get("c/n02").unwrap();
    let nothing = HashSet::new();
    let opens_at = node.radius() / node.open_at;
    let outside = node.center + Vec3::Y * (node.size.y / 2.0 + opens_at * 1.2);
    let inside = node.center + Vec3::Y * (node.size.y / 2.0 + opens_at * 0.9);

    let mut fresh = Lod::new();
    fresh.update(&layout, outside, &nothing);
    assert!(!fresh.is_open("c/n02"));

    let mut held = Lod::new();
    held.update(&layout, inside, &nothing);
    assert!(held.is_open("c/n02"));
    assert!(!held.update(&layout, outside, &nothing));
    assert!(held.is_open("c/n02"));
    held.update(&layout, node.center + Vec3::Y * opens_at * 2.0, &nothing);
    assert!(!held.is_open("c/n02"));
}

#[test]
fn a_pinned_thing_is_open_from_any_distance() {
    let layout = Layout::build(&world(3, 3));
    let pinned: HashSet<String> = ["c", "c/n01", "c/n01/p02"].map(String::from).into();
    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &pinned);
    let scene = Scene::build(&layout, &lod);
    assert!(scene.solid(layout.find("c/n01/p02/c2").unwrap()).is_some());
    assert!(scene.solid(layout.find("c/n00/p00").unwrap()).is_none());
    assert_eq!(lod.count(), 3);
}

#[test]
fn opening_changes_what_is_drawn_and_never_where() {
    let layout = Layout::build(&world(3, 5));
    let index = layout.find("c/n01").unwrap();
    let closed = Scene::build(&layout, &{
        let mut lod = Lod::new();
        lod.update(&layout, Vec3::splat(9000.0), &["c".to_string()].into());
        lod
    });
    let open = Scene::build(&layout, &everything_open(&layout));
    let (shut, tray) = (closed.solid(index).unwrap(), open.solid(index).unwrap());
    assert!(!shut.open && tray.open);
    assert_eq!((shut.center, shut.size), (tray.center, tray.size), "open or shut, it is the same box");
    assert_eq!(shut.grip(), (shut.center, shut.size), "a shut thing is met anywhere on it");
    let (floor, reach) = tray.grip();
    assert!(reach.y < shut.size.y / 2.0, "an open thing is met only on its floor: {reach}");
    let foot = tray.center.y - tray.size.y / 2.0;
    assert!((floor.y - reach.y / 2.0 - foot).abs() < 1e-5, "which lies at its foot");
    assert_eq!(closed.solids.len(), 1 + 3);
    assert_eq!(open.solids.len(), layout.len());
}

#[test]
fn an_edge_ends_at_what_can_be_seen_and_merges() {
    let mut world = world(3, 4);
    put(&mut world, Entity::new("c/svc/web", "service").inside("c"));
    for pod in 0..3 {
        link(&mut world, "c/svc/web", &format!("c/n02/p{pod:02}"));
    }
    link(&mut world, "c/n02/p00", "c/n02/p01");
    link(&mut world, "c/svc/web", "elsewhere/unknown");
    let layout = Layout::build(&world);
    let (service, node) = (layout.find("c/svc/web").unwrap(), layout.find("c/n02").unwrap());

    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &HashSet::new());
    assert!(Scene::build(&layout, &lod).edges.is_empty());

    lod.update(&layout, Vec3::splat(9000.0), &["c".to_string()].into());
    let scene = Scene::build(&layout, &lod);
    assert_eq!(scene.edges.len(), 1);
    assert_eq!((scene.edges[0].from, scene.edges[0].to, scene.edges[0].count), (service, node, 3));
    assert!(scene.edges[0].start.y > scene.edges[0].end.y);
    assert_eq!(scene.shown(&layout, layout.find("c/n02/p01/c0").unwrap()), node);

    let scene = Scene::build(&layout, &everything_open(&layout));
    assert_eq!(scene.edges.len(), 4);
    assert!(scene.edges.iter().all(|edge| edge.count == 1));
}

#[test]
fn a_ray_finds_the_nearest_thing() {
    let layout = Layout::build(&world(3, 5));
    let pod = layout.find("c/n01/p03").unwrap();
    let above = layout.item(pod).center + Vec3::Y * 50.0;

    let scene = Scene::build(&layout, &everything_open(&layout));
    let hit = scene.pick(above, Vec3::NEG_Y).unwrap();
    assert_eq!(layout.item(hit.item).parent, Some(pod));
    assert!((hit.point.y - layout.item(pod).max().y).abs() < 1e-3);

    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &["c".to_string()].into());
    let hit = Scene::build(&layout, &lod).pick(above, Vec3::NEG_Y).unwrap();
    assert_eq!(hit.item, layout.find("c/n01").unwrap());
    assert!((hit.distance - (50.0 - layout.item(pod).size.y / 2.0)).abs() < 0.2);

    assert!(scene.pick(above, Vec3::Y).is_none());
    assert!(scene.pick(Vec3::new(1e4, 50.0, 1e4), Vec3::NEG_Y).is_none());
}

#[test]
fn an_empty_world_is_an_empty_map() {
    let layout = Layout::build(&World::new());
    assert!(layout.is_empty());
    assert_eq!(layout.bounds(), (Vec3::ZERO, Vec3::ZERO));
    let scene = Scene::build(&layout, &Lod::new());
    assert!(scene.solids.is_empty() && scene.pick(Vec3::Y, Vec3::NEG_Y).is_none());
}

#[test]
fn a_kind_nobody_defined_still_gets_a_place() {
    let mut world = World::new();
    put(&mut world, Entity::new("rack", "rack"));
    put(&mut world, Entity::new("rack/gpu0", "gpu").inside("rack"));
    put(&mut world, Entity::new("rack/gpu1", "gpu").inside("rack"));
    put(&mut world, Entity::new("lonely", "thing"));
    let layout = Layout::build(&world);
    assert_eq!(layout.roots().len(), 2);
    assert_eq!(layout.get("rack/gpu0").unwrap().size, Vec3::ONE);
    assert_eq!(layout.get("rack/gpu0").unwrap().color, layout.get("rack/gpu1").unwrap().color);
    assert!(apart(layout.get("rack").unwrap(), layout.get("lonely").unwrap()));
}

#[test]
fn a_very_deep_tree_is_cut_not_followed_forever() {
    let mut world = World::new();
    put(&mut world, Entity::new("d0", "x"));
    for depth in 1..200 {
        put(&mut world, Entity::new(format!("d{depth}"), "x").inside(format!("d{}", depth - 1)));
    }
    let layout = Layout::build(&world);
    assert_eq!(layout.len(), 25);
    assert!(layout.get("d0").unwrap().size.x.is_finite());
}

#[test]
fn a_large_cluster_is_mapped_whole_and_drawn_in_part() {
    let layout = Layout::build(&world(300, 40));
    assert_eq!(layout.len(), 1 + 300 + 300 * 40 + 300 * (14 + 13 * 2 + 13 * 3));
    let mut lod = Lod::new();
    let (low, high) = layout.bounds();
    lod.update(&layout, Vec3::new(0.0, (high - low).length(), 0.0), &HashSet::new());
    let far = Scene::build(&layout, &lod).solids.len();
    assert!(far <= 301, "{far} solids from far away");
    let node = layout.get("c/n150").unwrap();
    lod.update(&layout, node.center + Vec3::Y * 4.0, &HashSet::new());
    let near = Scene::build(&layout, &lod).solids.len();
    assert!(near > far && near < layout.len() / 4, "{near} solids from close by");
}

/// A hall of racks: each node a rack of pods, each pod a row of containers and a sidecar.
fn hall(nodes: usize, pods: usize) -> World {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("cluster").shape(Shape::Hall).size(12.0, 0.4, 12.0)),
        Delta::Kind(Kind::new("node").shape(Shape::Rack).arrange(Arrange::Stack).size(1.9, 3.2, 1.3)),
        Delta::Kind(Kind::new("pod").shape(Shape::Unit).arrange(Arrange::Row).size(1.3, 0.5, 1.15)),
        Delta::Kind(Kind::new("container").shape(Shape::Crate).size(0.8, 0.36, 0.96)),
        Delta::Kind(Kind::new("sidecar").shape(Shape::Clip).size(0.44, 0.27, 0.72).order(1)),
        Delta::Put(Entity::new("c", "cluster")),
    ]);
    for node in 0..nodes {
        let rack = format!("c/n{node:02}");
        put(&mut world, Entity::new(&rack, "node").inside("c"));
        for pod in 0..pods + node {
            let unit = format!("{rack}/p{pod:02}");
            put(&mut world, Entity::new(&unit, "pod").inside(&rack));
            put(&mut world, Entity::new(format!("{unit}/app"), "container").inside(&unit));
            if pod % 2 == 1 {
                put(&mut world, Entity::new(format!("{unit}/mesh"), "sidecar").inside(&unit));
            }
        }
    }
    world
}

#[test]
fn the_units_of_a_rack_are_alike_one_above_the_other_and_inside_its_frame() {
    let layout = Layout::build(&hall(1, 11));
    let rack = layout.get("c/n00").unwrap();
    let units: Vec<&Item> = rack.children.iter().map(|&unit| layout.item(unit)).collect();
    assert_eq!(units.len(), 11);
    assert!(units.iter().all(|unit| unit.size == units[0].size), "every unit is the size of the largest");
    let columns: HashSet<i32> = units.iter().map(|unit| (unit.center.x * 100.0).round() as i32).collect();
    assert_eq!(columns.len(), 2, "eleven units make a column of eight and a second one");
    for (below, above) in units.iter().zip(&units[1..]).filter(|(below, above)| below.center.x == above.center.x) {
        assert!(above.min().y > below.max().y, "units of a column do not touch");
        assert_eq!(above.center.z, below.center.z);
    }
    let head = rack.max().y - units.iter().map(|unit| unit.max().y).fold(f32::MIN, f32::max);
    assert!(head > 0.2 * 1.3, "there is room above the top unit for the rack's name: {head}");
    for unit in &units {
        assert!(unit.min().x > rack.min().x && unit.max().x < rack.max().x);
        assert!(unit.min().z > rack.min().z && unit.max().z < rack.max().z);
        assert!(unit.min().y >= rack.min().y + rack.floor - 1e-5);
    }
}

#[test]
fn a_row_keeps_each_thing_its_own_size_with_faces_flush() {
    let layout = Layout::build(&hall(1, 2));
    let (app, mesh) = (layout.get("c/n00/p01/app").unwrap(), layout.get("c/n00/p01/mesh").unwrap());
    assert_eq!(app.size, Vec3::new(0.8, 0.36, 0.96));
    assert_eq!(mesh.size, Vec3::new(0.44, 0.27, 0.72));
    assert!(mesh.min().x > app.max().x, "the sidecar stands to the right of what it serves");
    assert!(mesh.min().x - app.max().x < 0.1, "and close to it");
    assert!((mesh.max().z - app.max().z).abs() < 1e-5, "their faces are flush");
    assert!((mesh.min().y - app.min().y).abs() < 1e-5, "and they stand on the same floor");
    let unit = layout.get("c/n00/p01").unwrap();
    assert!(unit.min().x < app.min().x && unit.max().x > mesh.max().x);
}

#[test]
fn racks_in_a_hall_are_equally_tall_and_rows_leave_an_aisle() {
    let layout = Layout::build(&hall(9, 2));
    let racks: Vec<&Item> = (0..9).map(|node| layout.get(&format!("c/n{node:02}")).unwrap()).collect();
    assert!(racks.iter().all(|rack| rack.size.y == racks[0].size.y), "a full rack and a half-empty one are as tall");
    assert!(layout.get("c/n08/p09").is_some() && layout.get("c/n00/p02").is_none());
    let mut rows: Vec<f32> = racks.iter().map(|rack| rack.center.z).collect();
    rows.sort_by(f32::total_cmp);
    rows.dedup();
    assert!(rows.len() > 1, "nine racks stand in more than one row");
    let between = rows[1] - rows[0] - racks[0].size.z;
    assert!(between >= 0.8 * racks[0].size.y - 1e-4, "an aisle of {between} for racks {} tall", racks[0].size.y);
    for (at, one) in racks.iter().enumerate() {
        assert!(racks[at + 1..].iter().all(|other| apart(one, other)));
    }
}

#[test]
fn a_hall_keeps_room_in_front_for_its_name() {
    let layout = Layout::build(&hall(4, 3));
    let hall = layout.get("c").unwrap();
    let racks: Vec<&Item> = hall.children.iter().map(|&rack| layout.item(rack)).collect();
    let front = hall.max().z - racks.iter().map(|rack| rack.max().z).fold(f32::MIN, f32::max);
    let back = racks.iter().map(|rack| rack.min().z).fold(f32::MAX, f32::min) - hall.min().z;
    assert!(front > back + 1.0, "the front has an apron: {front} in front, {back} behind");
    assert_eq!(hall.floor, 0.5 * 0.4);
}

#[test]
fn a_link_meets_a_unit_on_its_face_and_a_rack_on_its_top() {
    let mut world = hall(2, 2);
    world.apply(Delta::Kind(Kind::new("service").shape(Shape::Hub).size(1.5, 0.55, 1.5).plane(1)));
    put(&mut world, Entity::new("c/svc", "service").inside("c"));
    link(&mut world, "c/svc", "c/n00/p01");
    let layout = Layout::build(&world);
    let (unit, rack) = (layout.find("c/n00/p01").unwrap(), layout.find("c/n00").unwrap());

    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &["c", "c/n00"].map(String::from).into());
    let scene = Scene::build(&layout, &lod);
    let edge = scene.edges.iter().find(|edge| edge.to == unit).unwrap();
    let item = layout.item(unit);
    assert_eq!(edge.end, Vec3::new(item.center.x, item.center.y, item.max().z), "the middle of the unit's face");

    lod.update(&layout, Vec3::splat(9000.0), &["c".to_string()].into());
    let scene = Scene::build(&layout, &lod);
    let edge = scene.edges.iter().find(|edge| edge.to == rack).unwrap();
    let item = layout.item(rack);
    assert_eq!(edge.end, Vec3::new(item.center.x, item.max().y, item.center.z), "the top of the shut rack");
    let service = layout.get("c/svc").unwrap();
    assert!(service.min().y > item.max().y, "the hub hovers over the racks");
}

/// Two networks and the internet beside them, a host in each.
fn networks() -> World {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("internet").shape(Shape::Plaza).size(16.0, 0.5, 16.0)),
        Delta::Kind(Kind::new("vpc").shape(Shape::Plot).size(20.0, 0.5, 20.0).order(1)),
        Delta::Kind(Kind::new("subnet").shape(Shape::Plot).size(10.0, 0.3, 10.0)),
        Delta::Kind(Kind::new("office").shape(Shape::Plot).size(12.0, 0.5, 12.0).order(2)),
        Delta::Kind(Kind::new("host").size(1.5, 1.5, 1.5)),
        Delta::Kind(Kind::new("interconnect").line(Line::Pipe).color(0x5599FF)),
    ]);
    for (key, kind, parent) in [
        ("net/internet", "internet", None),
        ("net/internet/anyone", "host", Some("net/internet")),
        ("net/prod", "vpc", None),
        ("net/prod/private", "subnet", Some("net/prod")),
        ("net/prod/private/a", "host", Some("net/prod/private")),
        ("net/prod/private/b", "host", Some("net/prod/private")),
        ("net/dev", "vpc", None),
        ("net/dev/a", "host", Some("net/dev")),
        ("net/office", "office", None),
        ("net/office/laptop", "host", Some("net/office")),
        ("loose", "host", None),
    ] {
        let entity = Entity::new(key, kind);
        put(&mut world, parent.map_or(entity.clone(), |parent| entity.inside(parent)));
    }
    link(&mut world, "net/prod/private/a", "net/prod/private/b");
    link(&mut world, "net/internet/anyone", "net/prod/private/a");
    world.apply(Delta::Link(Relation::new("net/prod/private/a", "net/dev/a", "interconnect")));
    world
}

#[test]
fn a_thing_stands_in_the_nearest_network_around_it() {
    let layout = Layout::build(&networks());
    let zone = |key: &str| layout.get(key).unwrap().zone.map(|zone| layout.item(zone).key.as_str());
    assert_eq!(zone("net/prod/private/a"), Some("net/prod/private"), "the subnet, not the network round it");
    assert_eq!(zone("net/prod/private"), Some("net/prod/private"), "a network is its own");
    assert_eq!(zone("net/dev/a"), Some("net/dev"));
    assert_eq!(zone("net/internet/anyone"), Some("net/internet"), "open ground marks off a network too");
    assert_eq!(zone("loose"), None);
}

#[test]
fn a_link_carries_how_its_kind_is_drawn() {
    let layout = Layout::build(&networks());
    let drawn = |from: &str, to: &str| {
        let ends = (layout.find(from).unwrap(), layout.find(to).unwrap());
        let found = layout.links().iter().find(|link| (link.0, link.1) == ends).unwrap();
        layout.wire(found.2).clone()
    };
    let pipe = drawn("net/prod/private/a", "net/dev/a");
    assert_eq!((pipe.kind.as_str(), pipe.line), ("interconnect", Line::Pipe));
    assert!(pipe.color.is_some());
    let plain = drawn("net/internet/anyone", "net/prod/private/a");
    assert_eq!((plain.kind.as_str(), plain.line, plain.color), ("routes", Line::Thread, None));
    let scene = Scene::build(&layout, &everything_open(&layout));
    assert_eq!(scene.edges.len(), 3);
    assert!(scene.edges.iter().any(|edge| layout.wire(edge.wire).line == Line::Pipe));
}

#[test]
fn networks_of_different_orders_stand_side_by_side_with_their_fronts_in_line() {
    let layout = Layout::build(&networks());
    let of = |key: &str| layout.get(key).unwrap();
    let (internet, prod, dev, office) = (of("net/internet"), of("net/prod"), of("net/dev"), of("net/office"));
    assert!(internet.max().x < prod.min().x.min(dev.min().x), "the internet stands to the left of the networks");
    assert!(office.min().x > prod.max().x.max(dev.max().x), "and the office to their right");
    let front = |block: &[&Item]| block.iter().map(|item| item.max().z).fold(f32::MIN, f32::max);
    let fronts = [front(&[internet, of("loose")]), front(&[prod, dev]), front(&[office])];
    assert!(fronts.iter().all(|at| (at - fronts[0]).abs() < 1e-3), "the fronts are in line: {fronts:?}");
    for (at, one) in [internet, prod, dev, office].iter().enumerate() {
        assert!([internet, prod, dev, office][at + 1..].iter().all(|other| apart(one, other)));
    }
    let hosts = [of("net/prod/private/a"), of("net/prod/private/b")];
    assert!(hosts[1].min().x - hosts[0].max().x > 1.0, "things in a network stand well apart, for their names");
    let subnet = of("net/prod/private");
    let mat = subnet.max().z - hosts.iter().map(|host| host.max().z).fold(f32::MIN, f32::max);
    assert!(mat > 6.0 * 0.3, "there is a mat in front for the network's name: {mat}");
}
