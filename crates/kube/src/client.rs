use crate::keys::Named;
use crate::objects::{self, Mapped, Set, amount, bytes, cores};
use crate::{By, CLUSTER, Keys, MACHINES, NAMESPACE, PENDING, ROUTES, RUNS, kinds, workload};
use diorama_model::{Delta, Detail, Entity, Event, Key, Port, Relation, Request, Source, SourceState, Status};
use futures::StreamExt;
use k8s_openapi::api::core::v1::{Event as Happening, Node, Pod, Service};
use k8s_openapi::api::networking::v1::Ingress;
use k8s_openapi::apimachinery::pkg::api::resource::Quantity;
use kube::api::{Api, ApiResource, DynamicObject, ListParams, LogParams};
use kube::config::{KubeConfigOptions, Kubeconfig};
use kube::runtime::{WatchStreamExt, watcher};
use kube::{Client, Config, Resource};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

const NODES: &str = "nodes";
const PODS: &str = "pods";
const SERVICES: &str = "services";
const INGRESSES: &str = "ingresses";

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub context: String,
    pub kubeconfig: Option<PathBuf>,
    pub namespace: Option<String>,
    /// The key of a thing, described by another source, that the cluster stands in: a subnet.
    pub inside: Option<String>,
    /// How the cluster is set out: by workload or by node.
    pub by: By,
}

pub struct Cluster {
    options: Options,
}

type Usage = BTreeMap<Key, (f64, f64)>;

pub enum Thing {
    Node(Box<Node>),
    Pod(Box<Pod>),
    Service(Box<Service>),
    Ingress(Box<Ingress>),
}

pub enum Seen {
    Reset(&'static str),
    Put(&'static str, Thing),
    Gone(&'static str, Key),
    Done(&'static str),
    Usage(Usage),
    Trouble(String),
}

/// What owns a group of pods: the rack as it was first described, the namespace it is in, and
/// the pods it holds.
struct Group {
    entity: Entity,
    space: String,
    pods: BTreeSet<Key>,
}

pub struct State {
    keys: Keys,
    cluster: Entity,
    by: By,
    base: BTreeMap<Key, Entity>,
    sent: BTreeMap<Key, Entity>,
    parts: BTreeMap<Key, Vec<Key>>,
    known: BTreeMap<&'static str, BTreeSet<Key>>,
    fresh: BTreeMap<&'static str, BTreeSet<Key>>,
    pods: BTreeMap<Key, (String, BTreeMap<String, String>, bool)>,
    services: BTreeMap<Key, (String, BTreeMap<String, String>)>,
    routes: BTreeSet<Relation>,
    behind: BTreeMap<Key, Vec<Key>>,
    waiting: BTreeSet<Key>,
    budgets: BTreeMap<Key, f64>,
    usage: Usage,
    stale: BTreeSet<String>,
    /// Set out by workload: the group each pod stands in, each group, what stands on the island
    /// of each namespace, and the node each pod is tied to.
    homes: BTreeMap<Key, Key>,
    sets: BTreeMap<Key, Group>,
    spaces: BTreeMap<String, BTreeSet<Key>>,
    runs: BTreeMap<Key, Key>,
}

impl State {
    pub fn new(keys: Keys, cluster: Entity, by: By) -> State {
        State {
            keys,
            cluster,
            by,
            base: BTreeMap::new(),
            sent: BTreeMap::new(),
            parts: BTreeMap::new(),
            known: BTreeMap::new(),
            fresh: BTreeMap::new(),
            pods: BTreeMap::new(),
            services: BTreeMap::new(),
            routes: BTreeSet::new(),
            behind: BTreeMap::new(),
            waiting: BTreeSet::new(),
            budgets: BTreeMap::new(),
            usage: Usage::new(),
            stale: BTreeSet::new(),
            homes: BTreeMap::new(),
            sets: BTreeMap::new(),
            spaces: BTreeMap::new(),
            runs: BTreeMap::new(),
        }
    }

    pub fn start(&mut self) -> Vec<Delta> {
        let mut out = kinds(self.by);
        self.show(self.cluster.clone(), &mut out);
        if self.by == By::Workload {
            let machines = Entity::new(self.keys.machines(), MACHINES).named("nodes").inside(self.keys.cluster());
            self.show(machines, &mut out);
        }
        out
    }

    /// Puts a pod in the group that owns it. The group's rack and its namespace's island are
    /// made when the first thing arrives for them. Returns the key of the rack.
    fn house(&mut self, pod: &Key, space: &str, set: Set, out: &mut Vec<Delta>) -> Key {
        let home = self.keys.workload(space, &set.form, &set.name);
        if let Some(old) = self.homes.insert(pod.clone(), home.clone()).filter(|old| *old != home) {
            self.leave(&old, pod, out);
        }
        self.enter(space, &home, out);
        if !self.sets.contains_key(&home) {
            let entity = Entity::new(home.clone(), workload(&set.form))
                .named(&set.name)
                .inside(self.keys.space(space))
                .attr("namespace", space)
                .attr("owner", &set.form);
            self.show(entity.clone(), out);
            self.sets.insert(home.clone(), Group { entity, space: space.to_string(), pods: BTreeSet::new() });
        }
        if let Some(group) = self.sets.get_mut(&home) {
            group.pods.insert(pod.clone());
        }
        home
    }

    /// Takes a pod out of its group. A group with no pod left is gone, and what hovered over it
    /// is shown again where it hovers next.
    fn leave(&mut self, home: &Key, pod: &Key, out: &mut Vec<Delta>) {
        let Some(group) = self.sets.get_mut(home) else {
            return;
        };
        group.pods.remove(pod);
        if !group.pods.is_empty() {
            return;
        }
        let space = group.space.clone();
        self.sets.remove(home);
        self.hide(home, out);
        self.sent.retain(|_, entity| entity.parent.as_ref() != Some(home));
        self.stale.insert(space.clone());
        self.quit(&space, home, out);
    }

    /// Notes that a thing stands on the island of a namespace, which is made for the first.
    fn enter(&mut self, space: &str, member: &Key, out: &mut Vec<Delta>) {
        if !self.spaces.contains_key(space) {
            let island = Entity::new(self.keys.space(space), NAMESPACE)
                .inside(self.keys.cluster())
                .status(Status::Ok)
                .attr("namespace", space);
            self.show(island, out);
        }
        self.spaces.entry(space.to_string()).or_default().insert(member.clone());
    }

    /// Notes that a thing left the island of a namespace, which goes with the last.
    fn quit(&mut self, space: &str, member: &Key, out: &mut Vec<Delta>) {
        let Some(members) = self.spaces.get_mut(space) else {
            return;
        };
        members.remove(member);
        if members.is_empty() {
            self.spaces.remove(space);
            self.hide(&self.keys.space(space), out);
        }
    }

    /// Ties a pod to the node it runs on, and unties it from the one it ran on before.
    fn tie(&mut self, pod: &Key, node: Option<Key>, out: &mut Vec<Delta>) {
        if self.runs.get(pod) == node.as_ref() {
            return;
        }
        if let Some(old) = self.runs.remove(pod) {
            out.push(Delta::Unlink(Relation::new(pod, old, RUNS)));
        }
        if let Some(node) = node {
            out.push(Delta::Link(Relation::new(pod, &node, RUNS)));
            self.runs.insert(pod.clone(), node);
        }
    }

    /// The group a service's pods all stand in, if they stand in one.
    fn over(&self, pods: &[&Key]) -> Option<Key> {
        let mut homes = pods.iter().filter_map(|pod| self.homes.get(*pod));
        let first = homes.next()?;
        homes.all(|home| home == first).then(|| first.clone())
    }

    /// How a group of pods is: well when all are ready, on its way when some are starting,
    /// unwell when one has failed, failed when none is ready.
    fn condition(&self, group: &Group) -> Entity {
        let ready = |pod: &&Key| self.pods.get(*pod).is_some_and(|(_, _, ready)| *ready);
        let broken = |pod: &Key| self.base.get(pod).is_some_and(|entity| entity.status == Status::Error);
        let (all, well) = (group.pods.len(), group.pods.iter().filter(ready).count());
        let status = match (all, well, group.pods.iter().any(broken)) {
            (0, _, _) => Status::Unknown,
            (all, well, _) if well == all => Status::Ok,
            (_, 0, _) => Status::Error,
            (_, _, true) => Status::Warn,
            _ => Status::Progressing,
        };
        group.entity.clone().status(status).attr("ready", format!("{well} of {all}"))
    }

    pub fn take(&mut self, seen: Seen, out: &mut Vec<Delta>) {
        match seen {
            Seen::Reset(tag) => {
                self.fresh.insert(tag, BTreeSet::new());
            }
            Seen::Put(tag, thing) => {
                let key = self.put(thing, out);
                if let Some(fresh) = self.fresh.get_mut(tag) {
                    fresh.insert(key.clone());
                }
                self.known.entry(tag).or_default().insert(key);
            }
            Seen::Gone(tag, key) => self.forget(tag, &key, out),
            Seen::Done(tag) => {
                if let Some(fresh) = self.fresh.remove(tag) {
                    let known = self.known.get(tag).into_iter().flatten();
                    let gone: Vec<Key> = known.filter(|key| !fresh.contains(*key)).cloned().collect();
                    for key in gone {
                        self.forget(tag, &key, out);
                    }
                }
                if self.cluster.attrs.get("trouble").is_some_and(|trouble| trouble.starts_with(tag)) {
                    self.cluster.attrs.remove("trouble");
                    self.show(self.cluster.clone(), out);
                }
            }
            Seen::Usage(usage) => {
                self.usage = usage;
                for entity in self.base.values().cloned().collect::<Vec<_>>() {
                    self.show(entity, out);
                }
            }
            Seen::Trouble(text) => {
                self.cluster = self.cluster.clone().attr("trouble", text);
                self.show(self.cluster.clone(), out);
            }
        }
    }

    pub fn settle(&mut self, out: &mut Vec<Delta>) {
        for space in std::mem::take(&mut self.stale) {
            let mut wanted = BTreeSet::new();
            let mut health = Vec::new();
            for (service, (home, selector)) in self.services.iter().filter(|(_, (home, _))| home == &space) {
                let chosen = |labels: &BTreeMap<String, String>| {
                    selector.iter().all(|(label, value)| labels.get(label) == Some(value))
                };
                let behind = self
                    .pods
                    .iter()
                    .filter(|(_, (place, labels, _))| place == home && !selector.is_empty() && chosen(labels));
                let mut state = if selector.is_empty() { Status::Unknown } else { Status::Warn };
                let mut reached = Vec::new();
                for (pod, (_, _, ready)) in behind {
                    wanted.insert(Relation::new(service, pod, ROUTES));
                    reached.push(pod);
                    if *ready {
                        state = Status::Ok;
                    }
                }
                // A service hovers over the rack of its pods if they stand in one, and over the
                // island of its namespace if they stand in several or it reaches none.
                let home = match self.by {
                    By::Workload => self.over(&reached).unwrap_or_else(|| self.keys.space(&space)),
                    By::Node => self.keys.cluster(),
                };
                health.push((service.clone(), state, home));
            }
            let prefix = self.keys.service(&space, "");
            let held: Vec<Relation> =
                self.routes.iter().filter(|route| route.from.starts_with(&prefix)).cloned().collect();
            for route in held.into_iter().filter(|route| !wanted.contains(route)) {
                self.routes.remove(&route);
                out.push(Delta::Unlink(route));
            }
            for route in wanted {
                if self.routes.insert(route.clone()) {
                    out.push(Delta::Link(route));
                }
            }
            for (service, state, home) in health {
                let moved = |entity: &&Entity| entity.status != state || entity.parent.as_ref() != Some(&home);
                if let Some(entity) = self.base.get(&service).filter(moved).cloned() {
                    self.show(entity.status(state).inside(home), out);
                }
            }
            let racks: Vec<Entity> =
                self.sets.values().filter(|group| group.space == space).map(|group| self.condition(group)).collect();
            for rack in racks {
                self.show(rack, out);
            }
        }
    }

    fn show(&mut self, entity: Entity, out: &mut Vec<Delta>) {
        self.base.insert(entity.key.clone(), entity.clone());
        let mut shown = entity;
        if let Some(&(used, held)) = self.usage.get(&shown.key) {
            shown = shown.attr("usage", format!("cpu {:.0}m · memory {}", used * 1000.0, amount(held)));
            if let Some(budget) = self.budgets.get(&shown.key).filter(|budget| **budget > 0.0) {
                shown = shown.load((used / budget) as f32);
            }
        }
        if self.sent.get(&shown.key) != Some(&shown) {
            self.sent.insert(shown.key.clone(), shown.clone());
            out.push(Delta::Put(shown));
        }
    }

    fn hide(&mut self, key: &Key, out: &mut Vec<Delta>) {
        if self.base.remove(key).is_some() {
            self.sent.remove(key);
            self.budgets.remove(key);
            out.push(Delta::remove(key.clone()));
        }
    }

    fn pool(&mut self, out: &mut Vec<Delta>) {
        let key = self.keys.pending();
        match (self.waiting.is_empty(), self.base.contains_key(&key)) {
            (false, false) => {
                self.show(Entity::new(key, PENDING).named("unscheduled").inside(self.keys.cluster()), out)
            }
            (true, true) => self.hide(&key, out),
            _ => {}
        }
    }

    fn put(&mut self, thing: Thing, out: &mut Vec<Delta>) -> Key {
        match thing {
            Thing::Node(node) => {
                let entity = objects::node(&self.keys, &node);
                let entity = match self.by {
                    By::Workload => entity.inside(self.keys.machines()),
                    By::Node => entity,
                };
                let key = entity.key.clone();
                self.budgets.insert(key.clone(), objects::allocatable(&node));
                self.show(entity, out);
                key
            }
            Thing::Pod(pod) => {
                let Mapped { mut entities, space, labels, ready, placed, budgets, set, node } =
                    objects::pod(&self.keys, &pod);
                let key = entities[0].key.clone();
                let now: Vec<Key> = entities[1..].iter().map(|part| part.key.clone()).collect();
                for old in self.parts.insert(key.clone(), now.clone()).unwrap_or_default() {
                    if !now.contains(&old) {
                        self.hide(&old, out);
                    }
                }
                self.budgets.extend(budgets);
                match self.by {
                    By::Node => {
                        match placed {
                            true => self.waiting.remove(&key),
                            false => self.waiting.insert(key.clone()),
                        };
                        self.pool(out);
                    }
                    By::Workload => {
                        let home = self.house(&key, &space, set, out);
                        entities[0] = std::mem::take(&mut entities[0]).inside(home);
                        self.tie(&key, node, out);
                    }
                }
                for entity in entities {
                    self.show(entity, out);
                }
                self.pods.insert(key.clone(), (space.clone(), labels, ready));
                self.stale.insert(space);
                key
            }
            Thing::Service(service) => {
                let (entity, space, selector) = objects::service(&self.keys, &service);
                let key = entity.key.clone();
                let before = self.base.get(&key);
                let state = before.map_or(Status::Unknown, |before| before.status);
                let held = before.and_then(|before| before.parent.clone());
                let entity = match self.by {
                    By::Node => entity,
                    By::Workload => {
                        self.enter(&space, &key, out);
                        entity.inside(held.unwrap_or_else(|| self.keys.space(&space)))
                    }
                };
                self.show(entity.status(state), out);
                self.services.insert(key.clone(), (space.clone(), selector));
                self.stale.insert(space);
                key
            }
            Thing::Ingress(ingress) => {
                let (entity, behind) = objects::ingress(&self.keys, &ingress);
                let key = entity.key.clone();
                let entity = match self.by {
                    By::Node => entity,
                    By::Workload => {
                        let space = entity.attrs.get("namespace").cloned().unwrap_or_default();
                        self.enter(&space, &key, out);
                        entity.inside(self.keys.space(&space))
                    }
                };
                let before = self.behind.insert(key.clone(), behind.clone()).unwrap_or_default();
                for gone in before.iter().filter(|service| !behind.contains(service)) {
                    out.push(Delta::Unlink(Relation::new(&key, gone, ROUTES)));
                }
                for new in behind.iter().filter(|service| !before.contains(service)) {
                    out.push(Delta::Link(Relation::new(&key, new, ROUTES)));
                }
                self.show(entity, out);
                key
            }
        }
    }

    fn forget(&mut self, tag: &'static str, key: &Key, out: &mut Vec<Delta>) {
        if let Some(known) = self.known.get_mut(tag) {
            known.remove(key);
        }
        self.hide(key, out);
        for part in self.parts.remove(key).unwrap_or_default() {
            self.base.remove(&part);
            self.sent.remove(&part);
            self.budgets.remove(&part);
        }
        if let Some((space, ..)) = self.pods.remove(key) {
            self.stale.insert(space);
        }
        if let Some(home) = self.homes.remove(key) {
            self.leave(&home, key, out);
        }
        if let Some(node) = self.runs.remove(key) {
            out.push(Delta::Unlink(Relation::new(key, node, RUNS)));
        }
        if let Some((space, _)) = self.services.remove(key) {
            self.quit(&space, key, out);
            self.stale.insert(space);
        }
        if let Some(behind) = self.behind.remove(key) {
            for service in behind {
                out.push(Delta::Unlink(Relation::new(key, service, ROUTES)));
            }
            if let Some(Named::Ingress(space, _)) = self.keys.parse(key) {
                self.quit(space, key, out);
            }
        }
        if self.waiting.remove(key) {
            self.pool(out);
        }
    }
}

fn follow<K>(
    api: Api<K>,
    tag: &'static str,
    out: UnboundedSender<Seen>,
    wrap: fn(K) -> Thing,
    name: fn(&Keys, &K) -> Key,
    keys: Keys,
) where
    K: Resource + Clone + DeserializeOwned + Debug + Send + 'static,
{
    tokio::spawn(async move {
        let mut stream = std::pin::pin!(watcher(api, watcher::Config::default()).default_backoff());
        while let Some(step) = stream.next().await {
            let seen = match step {
                Ok(watcher::Event::Init) => Seen::Reset(tag),
                Ok(watcher::Event::InitApply(thing) | watcher::Event::Apply(thing)) => Seen::Put(tag, wrap(thing)),
                Ok(watcher::Event::InitDone) => Seen::Done(tag),
                Ok(watcher::Event::Delete(thing)) => Seen::Gone(tag, name(&keys, &thing)),
                Err(error) => Seen::Trouble(format!("{tag}: {error}")),
            };
            if out.send(seen).is_err() {
                break;
            }
        }
    });
}

fn called<K: Resource>(thing: &K) -> (&str, &str) {
    (thing.meta().namespace.as_deref().unwrap_or_default(), thing.meta().name.as_deref().unwrap_or_default())
}

async fn connect(options: &Options) -> Result<(Client, String), String> {
    let file = match &options.kubeconfig {
        Some(path) => Kubeconfig::read_from(path),
        None => Kubeconfig::read(),
    };
    let file = file.map_err(|error| format!("the kubeconfig could not be read: {error}"))?;
    if !file.contexts.iter().any(|context| context.name == options.context) {
        let names: Vec<&str> = file.contexts.iter().map(|context| context.name.as_str()).collect();
        return Err(format!("the kubeconfig has no context called {}; it has: {}", options.context, names.join(", ")));
    }
    let choice = KubeConfigOptions { context: Some(options.context.clone()), ..Default::default() };
    let mut config = Config::from_custom_kubeconfig(file, &choice).await.map_err(|error| error.to_string())?;
    config.connect_timeout = Some(Duration::from_secs(10));
    let server = config.cluster_url.host().unwrap_or_default().to_string();
    Ok((Client::try_from(config).map_err(|error| error.to_string())?, server))
}

async fn usage(client: Client, keys: Keys, space: Option<String>) -> Option<Usage> {
    let kind = |kind: &str, plural: &str| ApiResource {
        group: "metrics.k8s.io".into(),
        version: "v1beta1".into(),
        api_version: "metrics.k8s.io/v1beta1".into(),
        kind: kind.into(),
        plural: plural.into(),
    };
    let read = |used: &serde_json::Value| {
        let part = |name: &str| Quantity(used[name].as_str().unwrap_or("0").to_string());
        (cores(&part("cpu")), bytes(&part("memory")))
    };
    let mut usage = Usage::new();
    let nodes: Api<DynamicObject> = Api::all_with(client.clone(), &kind("NodeMetrics", "nodes"));
    for node in nodes.list(&ListParams::default()).await.ok()? {
        usage.insert(keys.node(node.metadata.name.as_deref().unwrap_or_default()), read(&node.data["usage"]));
    }
    let pods: Api<DynamicObject> = match &space {
        Some(space) => Api::namespaced_with(client, space, &kind("PodMetrics", "pods")),
        None => Api::all_with(client, &kind("PodMetrics", "pods")),
    };
    for pod in pods.list(&ListParams::default()).await.ok()? {
        let (space, name) = called(&pod);
        let mut whole = (0.0, 0.0);
        for container in pod.data["containers"].as_array().into_iter().flatten() {
            let used = read(&container["usage"]);
            whole = (whole.0 + used.0, whole.1 + used.1);
            usage.insert(keys.container(space, name, container["name"].as_str().unwrap_or_default()), used);
        }
        usage.insert(keys.pod(space, name), whole);
    }
    Some(usage)
}

async fn happenings(client: &Client, space: Option<&str>, kind: &str, name: &str) -> String {
    let api: Api<Happening> = match space {
        Some(space) => Api::namespaced(client.clone(), space),
        None => Api::all(client.clone()),
    };
    let wanted = ListParams::default().fields(&format!("involvedObject.kind={kind},involvedObject.name={name}"));
    let Ok(list) = api.list(&wanted).await else {
        return String::new();
    };
    let mut lines: Vec<(String, String)> = list
        .items
        .iter()
        .map(|event| {
            let seen = event.last_timestamp.as_ref().or(event.first_timestamp.as_ref()).map(|time| time.0.to_string());
            let when = seen.or(event.event_time.as_ref().map(|time| time.0.to_string())).unwrap_or_default();
            let clock = when.get(11..19).unwrap_or(&when).to_string();
            let (kind, reason) = (event.type_.as_deref().unwrap_or(""), event.reason.as_deref().unwrap_or(""));
            (when, format!("{clock} {kind:<7} {reason:<16} {}", event.message.as_deref().unwrap_or("").trim()))
        })
        .collect();
    lines.sort();
    let recent = lines.len().saturating_sub(15);
    lines[recent..].iter().map(|(_, line)| line.as_str()).collect::<Vec<_>>().join("\n")
}

fn pairs<T>(items: Option<&Vec<T>>, pair: impl Fn(&T) -> (String, String)) -> Vec<(String, String)> {
    items.into_iter().flatten().map(pair).collect()
}

async fn detail(client: Client, keys: Keys, key: Key) -> Option<Detail> {
    match keys.parse(&key)? {
        Named::Pod(space, name) => {
            let pod = Api::<Pod>::namespaced(client.clone(), space).get(name).await.ok()?;
            let status = pod.status.as_ref();
            let conditions = pairs(status.and_then(|status| status.conditions.as_ref()), |condition| {
                let why = condition.reason.as_deref().map(|reason| format!(" ({reason})")).unwrap_or_default();
                (condition.type_.clone(), format!("{}{why}", condition.status))
            });
            let volumes = pairs(pod.spec.as_ref().and_then(|spec| spec.volumes.as_ref()), |volume| {
                let claim = volume.persistent_volume_claim.as_ref().map(|claim| format!("claim {}", claim.claim_name));
                let config = volume.config_map.as_ref().map(|config| format!("config map {}", config.name));
                let secret = volume
                    .secret
                    .as_ref()
                    .and_then(|secret| secret.secret_name.as_ref())
                    .map(|name| format!("secret {name}"));
                let scratch = volume.empty_dir.as_ref().map(|_| "empty dir".to_string());
                (volume.name.clone(), claim.or(config).or(secret).or(scratch).unwrap_or_else(|| "other".into()))
            });
            let events = happenings(&client, Some(space), "Pod", name).await;
            Some(Detail::default().fields("Conditions", conditions).fields("Volumes", volumes).text("Events", events))
        }
        Named::Container(space, pod, name) => {
            let wanted = LogParams { container: Some(name.to_string()), tail_lines: Some(60), ..Default::default() };
            let log = match Api::<Pod>::namespaced(client, space).logs(pod, &wanted).await {
                Ok(log) if log.trim().is_empty() => "(nothing written yet)".to_string(),
                Ok(log) => log,
                Err(error) => format!("the log could not be read: {error}"),
            };
            Some(Detail::default().text("Log", log))
        }
        Named::Node(name) => {
            let node = Api::<Node>::all(client.clone()).get(name).await.ok()?;
            let conditions = pairs(node.status.as_ref().and_then(|status| status.conditions.as_ref()), |condition| {
                (
                    condition.type_.clone(),
                    format!("{} ({})", condition.status, condition.reason.as_deref().unwrap_or("-")),
                )
            });
            let taints = pairs(node.spec.as_ref().and_then(|spec| spec.taints.as_ref()), |taint| {
                (taint.key.clone(), format!("{} {}", taint.value.as_deref().unwrap_or(""), taint.effect))
            });
            let events = happenings(&client, None, "Node", name).await;
            Some(Detail::default().fields("Conditions", conditions).fields("Taints", taints).text("Events", events))
        }
        Named::Service(space, name) => {
            let service = Api::<Service>::namespaced(client.clone(), space).get(name).await.ok()?;
            let ports = pairs(service.spec.as_ref().and_then(|spec| spec.ports.as_ref()), |port| {
                let target =
                    port.target_port.as_ref().map(|target| serde_json::json!(target).to_string()).unwrap_or_default();
                let label = port.name.clone().unwrap_or_else(|| port.port.to_string());
                (
                    label,
                    format!(
                        "{} → {} {}",
                        port.port,
                        target.trim_matches('"'),
                        port.protocol.as_deref().unwrap_or("TCP")
                    ),
                )
            });
            let events = happenings(&client, Some(space), "Service", name).await;
            Some(Detail::default().fields("Ports", ports).text("Events", events))
        }
        Named::Ingress(space, name) => {
            let ingress = Api::<Ingress>::namespaced(client.clone(), space).get(name).await.ok()?;
            let mut rules = Vec::new();
            for rule in ingress.spec.as_ref().and_then(|spec| spec.rules.as_ref()).into_iter().flatten() {
                for path in rule.http.as_ref().map(|http| http.paths.as_slice()).unwrap_or_default() {
                    let place =
                        format!("{}{}", rule.host.as_deref().unwrap_or("*"), path.path.as_deref().unwrap_or("/"));
                    let service = path.backend.service.as_ref();
                    let port = service.and_then(|service| service.port.as_ref());
                    let door = port.map(|port| {
                        port.number.map_or(port.name.clone().unwrap_or_default(), |number| number.to_string())
                    });
                    rules.push((
                        place,
                        format!("{}:{}", service.map_or("", |service| &service.name), door.unwrap_or_default()),
                    ));
                }
            }
            let events = happenings(&client, Some(space), "Ingress", name).await;
            Some(Detail::default().fields("Rules", rules).text("Events", events))
        }
        Named::Cluster | Named::Pending | Named::Machines | Named::Space(_) | Named::Workload(..) => None,
    }
}

impl Cluster {
    pub fn new(options: Options) -> Cluster {
        Cluster { options }
    }

    async fn watch(self, events: Sender<Event>, requests: std::sync::mpsc::Receiver<Request>) -> Result<(), String> {
        let name = self.options.context.clone();
        let keys = Keys::new(&name);
        let (client, server) = connect(&self.options).await?;
        let version =
            client.apiserver_version().await.map_err(|error| format!("the API server did not answer: {error}"))?;
        let cluster = Entity::new(keys.cluster(), CLUSTER)
            .named(&name)
            .status(Status::Ok)
            .attr("server", server)
            .attr("version", version.git_version)
            .attr("platform", version.platform)
            .attr("namespace", self.options.namespace.clone().unwrap_or_default());
        let cluster = match &self.options.inside {
            Some(home) => cluster.inside(home),
            None => cluster,
        };
        let mut state = State::new(keys.clone(), cluster, self.options.by);
        let mut batch = state.start();
        let live = Event::State { source: name.clone(), state: SourceState::Live };
        if events.send(live).is_err() {
            return Ok(());
        }

        let (found, mut seen) = unbounded_channel();
        let space = self.options.namespace.as_deref();
        let within = |client: Client| -> (Api<Pod>, Api<Service>, Api<Ingress>) {
            match space {
                Some(space) => (
                    Api::namespaced(client.clone(), space),
                    Api::namespaced(client.clone(), space),
                    Api::namespaced(client, space),
                ),
                None => (Api::all(client.clone()), Api::all(client.clone()), Api::all(client)),
            }
        };
        let (pods, services, ingresses) = within(client.clone());
        follow(
            Api::<Node>::all(client.clone()),
            NODES,
            found.clone(),
            |node| Thing::Node(Box::new(node)),
            |keys, node| keys.node(called(node).1),
            keys.clone(),
        );
        follow(
            pods,
            PODS,
            found.clone(),
            |pod| Thing::Pod(Box::new(pod)),
            |keys, pod| keys.pod(called(pod).0, called(pod).1),
            keys.clone(),
        );
        follow(
            services,
            SERVICES,
            found.clone(),
            |service| Thing::Service(Box::new(service)),
            |keys, service| keys.service(called(service).0, called(service).1),
            keys.clone(),
        );
        follow(
            ingresses,
            INGRESSES,
            found.clone(),
            |ingress| Thing::Ingress(Box::new(ingress)),
            |keys, ingress| keys.ingress(called(ingress).0, called(ingress).1),
            keys.clone(),
        );

        let (forward, mut asks) = unbounded_channel();
        std::thread::spawn(move || {
            while let Ok(request) = requests.recv() {
                if forward.send(request).is_err() {
                    break;
                }
            }
        });

        let mut flush = tokio::time::interval(Duration::from_millis(120));
        let mut meter = tokio::time::interval(Duration::from_secs(15));
        loop {
            tokio::select! {
                Some(seen) = seen.recv() => state.take(seen, &mut batch),
                request = asks.recv() => match request {
                    Some(Request::Detail { key }) if keys.owns(&key) => {
                        let (client, keys, events) = (client.clone(), keys.clone(), events.clone());
                        tokio::spawn(async move {
                            let fetched = tokio::time::timeout(Duration::from_secs(10), detail(client, keys, key.clone())).await;
                            if let Ok(Some(detail)) = fetched {
                                let _ = events.send(Event::Detail { key, detail });
                            }
                        });
                    }
                    Some(_) => {}
                    None => return Ok(()),
                },
                _ = flush.tick() => {
                    state.settle(&mut batch);
                    if !batch.is_empty() && events.send(Event::Deltas { deltas: std::mem::take(&mut batch) }).is_err() {
                        return Ok(());
                    }
                }
                _ = meter.tick() => {
                    let (client, keys, found, space) = (client.clone(), keys.clone(), found.clone(), self.options.namespace.clone());
                    tokio::spawn(async move {
                        if let Some(usage) = usage(client, keys, space).await {
                            let _ = found.send(Seen::Usage(usage));
                        }
                    });
                }
            }
        }
    }
}

impl Source for Cluster {
    fn name(&self) -> String {
        self.options.context.clone()
    }

    fn run(self: Box<Self>, port: Port) {
        let name = self.name();
        let Port { events, requests } = port;
        let failed = |reason: String| {
            let _ = events.send(Event::State { source: name.clone(), state: SourceState::Failed { reason } });
        };
        let _ = events.send(Event::State { source: name.clone(), state: SourceState::Connecting });
        match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
            Ok(runtime) => {
                if let Err(reason) = runtime.block_on(self.watch(events.clone(), requests)) {
                    failed(reason);
                }
            }
            Err(error) => failed(error.to_string()),
        }
    }
}
