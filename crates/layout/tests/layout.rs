use diorama_layout::{Item, Layout, Lod, Scene};
use diorama_model::{Delta, Entity, Kind, Relation, Shape, Status, World};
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
    assert_eq!((shut.size.x, shut.size.z), (tray.size.x, tray.size.z));
    assert_eq!((shut.center.x, shut.center.z), (tray.center.x, tray.center.z));
    assert!(tray.size.y < shut.size.y);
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
