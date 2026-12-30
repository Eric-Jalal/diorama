use crate::verify::{self, Service};
use crate::{
    By, CALLS, CLUSTER, CONTAINER, DAEMONSET, DEPLOYMENT, INGRESS, INIT, Keys, MACHINES, NAMESPACE, NODE, PENDING, POD,
    ROUTES, RUNS, SERVICE, SIDECAR, STATEFULSET, kinds,
};
use diorama_model::{
    Check, Delta, Detail, Entity, Flow, Key, Port, Relation, Request, Rung, Source, SourceState, Status,
};
use std::collections::BTreeMap;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Form {
    Deployment,
    Stateful,
    Daemon,
}

impl Form {
    fn kind(self) -> &'static str {
        match self {
            Form::Deployment => DEPLOYMENT,
            Form::Stateful => STATEFULSET,
            Form::Daemon => DAEMONSET,
        }
    }
}

struct Workload {
    space: &'static str,
    name: &'static str,
    form: Form,
    replicas: usize,
    containers: &'static [&'static str],
    sidecars: &'static [&'static str],
    init: bool,
    port: u16,
    host: &'static str,
}

const fn work(
    space: &'static str,
    name: &'static str,
    form: Form,
    replicas: usize,
    containers: &'static [&'static str],
    sidecars: &'static [&'static str],
) -> Workload {
    Workload { space, name, form, replicas, containers, sidecars, init: false, port: 0, host: "" }
}

const fn served(mut workload: Workload, port: u16, host: &'static str, init: bool) -> Workload {
    workload.port = port;
    workload.host = host;
    workload.init = init;
    workload
}

const MESH: &[&str] = &["istio-proxy"];
const WORKLOADS: &[Workload] = &[
    served(work("shop", "web", Form::Deployment, 2, &["nginx"], &[]), 80, "shop.example.com", false),
    served(work("shop", "api", Form::Deployment, 3, &["api"], MESH), 8080, "shop.example.com", true),
    served(work("shop", "cart", Form::Deployment, 1, &["cart"], MESH), 8080, "", false),
    served(work("shop", "search", Form::Deployment, 1, &["search", "indexer"], &[]), 9200, "", false),
    served(work("pay", "gateway", Form::Deployment, 1, &["gateway"], MESH), 8443, "pay.example.com", true),
    served(work("pay", "ledger", Form::Deployment, 1, &["ledger"], &["vault-agent", "istio-proxy"]), 9000, "", true),
    served(work("data", "postgres", Form::Stateful, 1, &["postgres"], &["exporter"]), 5432, "", true),
    served(work("data", "redis", Form::Stateful, 1, &["redis"], &[]), 6379, "", false),
    served(work("data", "kafka", Form::Stateful, 1, &["kafka"], &["exporter"]), 9092, "", false),
    served(work("obs", "prometheus", Form::Stateful, 0, &["prometheus", "config-reloader"], &[]), 9090, "", false),
    served(work("obs", "grafana", Form::Deployment, 0, &["grafana"], &[]), 3000, "ops.example.com", false),
    work("obs", "otel-agent", Form::Daemon, 0, &["otel"], &[]),
    served(work("kube-system", "coredns", Form::Deployment, 0, &["coredns"], &[]), 53, "", false),
    work("kube-system", "kube-proxy", Form::Daemon, 0, &["kube-proxy"], &[]),
    served(work("ingress", "ingress-nginx", Form::Deployment, 0, &["controller"], &[]), 443, "", false),
];
/// What a container that keeps crashing printed last, in the four ways a program prints a
/// fault, and where in its tree its code lies. A workload has one of them by its place in the
/// list: the simulated cluster breaks in every language.
const TRACES: [(&str, &str); 4] = [
    (
        "src/main/java/com/example/app",
        "12:00:02 ERROR c.e.app.OrderController - request failed\n\
java.lang.IllegalStateException: no connection to the store\n\
\tat com.example.app.OrderService.reserve(OrderService.java:88)\n\
\tat com.example.app.OrderController.add(OrderController.java:41)\n\
\tat java.base/jdk.internal.reflect.DirectMethodHandleAccessor.invoke(DirectMethodHandleAccessor.java:103)\n\
\tat org.springframework.web.servlet.FrameworkServlet.service(FrameworkServlet.java:885)\n\
Caused by: java.net.ConnectException: Connection refused: {UPSTREAM}\n\
\tat java.base/sun.nio.ch.Net.pollConnect(Native Method)\n\
\t... 14 more\n",
    ),
    (
        "",
        r#"Traceback (most recent call last):
  File "/app/service/api.py", line 52, in post_entry
    balance = accounts[entry.account]
  File "/app/service/store.py", line 17, in __getitem__
    return self.rows[key]
KeyError: 'acc-991'
"#,
    ),
    (
        "",
        "panic: runtime error: invalid memory address or nil pointer dereference\n\
[signal SIGSEGV: segmentation violation code=0x1 addr=0x18 pc=0x4a2f1d]\n\
\n\
goroutine 34 [running]:\n\
panic({0x6f1a20, 0x9c2a10})\n\
\t/usr/local/go/src/runtime/panic.go:884 +0x213\n\
main.(*Server).route(0x0, {0x7ffd1c2e, 0x9})\n\
\t/src/cmd/server/route.go:42 +0x1d\n\
main.main()\n\
\t/src/cmd/server/main.go:17 +0x25\n",
    ),
    (
        "",
        r#"TypeError: Cannot read properties of undefined (reading 'id')
    at getUser (/app/src/users.js:14:22)
    at /app/src/server.js:40:5
    at Layer.handle [as handle_request] (/app/node_modules/express/lib/router/layer.js:95:5)
"#,
    ),
];

/// The address a workload is reached at from inside the cluster, as configuration writes it.
fn address(workload: &Workload) -> String {
    let scheme = match workload.port {
        5432 => "postgres",
        6379 => "redis",
        _ => "http",
    };
    format!("{scheme}://{}.{}.svc.cluster.local:{}", workload.name, workload.space, workload.port)
}

/// What a container of a workload printed when it broke. Where the fault is a refused
/// connection, it is the connection to the first thing the workload calls.
fn printed(index: usize) -> String {
    let called = CALLED.iter().find(|call| call.0 == WORKLOADS[index].name).map(|call| call.1);
    let upstream = called.and_then(|name| WORKLOADS.iter().find(|workload| workload.name == name));
    let place = upstream.map_or("localhost:5432".to_string(), |workload| {
        address(workload).split_once("://").map_or(String::new(), |(_, place)| place.to_string())
    });
    TRACES[index % TRACES.len()].1.replace("{UPSTREAM}", &place)
}

const ZONES: [&str; 3] = ["europe-north1-a", "europe-north1-b", "europe-north1-c"];

/// Who calls whom: a workload, one it calls, and how much of what it passes on goes there. A
/// caller stands before what it calls in the list of workloads.
const CALLED: &[(&str, &str, f32)] = &[
    ("web", "api", 1.0),
    ("api", "cart", 0.4),
    ("api", "search", 0.3),
    ("api", "postgres", 0.9),
    ("api", "kafka", 0.2),
    ("cart", "redis", 1.0),
    ("gateway", "ledger", 1.0),
    ("ledger", "postgres", 1.0),
    ("ledger", "kafka", 0.6),
];

/// A host, what comes in for it, and the workloads behind it with the share each gets.
type Arrival = (&'static str, f32, &'static [(&'static str, f32)]);

/// What comes in from outside for a host in a second, for each step of the cluster's size, and
/// how it is shared among the workloads behind the host.
const ARRIVES: &[Arrival] = &[
    ("shop.example.com", 80.0, &[("web", 0.6), ("api", 0.4)]),
    ("pay.example.com", 20.0, &[("gateway", 1.0)]),
    ("ops.example.com", 2.0, &[("grafana", 1.0)]),
];

/// A surge of what comes in for a host: it returns every so many steps, starts so many steps
/// into each round, lasts so many, and at its height multiplies what comes in by so much.
const SURGES: &[(&str, u64, u64, u64, f32)] =
    &[("shop.example.com", 80, 25, 30, 2.4), ("pay.example.com", 110, 70, 24, 3.0)];

/// How much one pod of a workload takes in a second.
fn takes(workload: &str) -> f32 {
    match workload {
        "web" => 120.0,
        "api" => 110.0,
        "cart" => 140.0,
        "search" => 90.0,
        "gateway" => 50.0,
        "ledger" => 60.0,
        "postgres" => 150.0,
        "redis" => 300.0,
        "kafka" => 200.0,
        _ => 40.0,
    }
}

/// How much of the pressure on what a workload calls is felt by what calls the workload: a
/// queue that forms at the far end reaches back, weaker each step.
const BACK: f32 = 0.7;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() >> 33) as usize % limit.max(1)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn word(&mut self, length: usize) -> String {
        const LETTERS: &[u8] = b"bcdfghjklmnpqrstvwxz2456789";
        (0..length).map(|_| LETTERS[self.below(LETTERS.len())] as char).collect()
    }
}

struct Node {
    name: String,
    zone: &'static str,
    status: Status,
    load: f32,
}

struct Pod {
    workload: usize,
    name: String,
    node: Option<usize>,
    status: Status,
    state: &'static str,
    restarts: u32,
    load: f32,
    born: u64,
    address: String,
}

enum Due {
    Ready(Key),
    Schedule(Key),
    Mend(usize),
}

pub struct Sim {
    name: String,
    keys: Keys,
    rng: Rng,
    tick: u64,
    period: Duration,
    nodes: Vec<Node>,
    pods: BTreeMap<Key, Pod>,
    due: Vec<(u64, Due)>,
    sets: Vec<String>,
    warm: usize,
    home: Option<Key>,
    by: By,
}

impl Sim {
    pub fn new(cluster: &str, nodes: usize, seed: u64) -> Sim {
        let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        let nodes = (0..nodes.max(1))
            .map(|index| Node {
                name: format!("node-{}-{}", ["a", "b", "c"][index % 3], rng.word(4)),
                zone: ZONES[index % 3],
                status: Status::Ok,
                load: 0.25 + rng.unit() * 0.45,
            })
            .collect();
        let sets = WORKLOADS.iter().map(|_| rng.word(9)).collect();
        Sim {
            name: cluster.to_string(),
            keys: Keys::new(cluster),
            rng,
            tick: 0,
            period: Duration::from_millis(900),
            nodes,
            pods: BTreeMap::new(),
            due: Vec::new(),
            sets,
            warm: 0,
            home: None,
            by: By::default(),
        }
    }

    /// Sets the cluster out by workload or by node.
    pub fn by(mut self, by: By) -> Sim {
        self.by = by;
        self
    }

    /// Stands the cluster inside a thing another source describes: a subnet of a network.
    pub fn inside(mut self, home: impl Into<Key>) -> Sim {
        self.home = Some(home.into());
        self
    }

    pub fn warmed(mut self, steps: usize) -> Sim {
        self.warm = steps;
        self
    }

    pub fn every(mut self, period: Duration) -> Sim {
        self.period = period;
        self
    }

    pub fn start(&mut self) -> Vec<Delta> {
        let mut out = kinds(self.by);
        let cluster = Entity::new(self.keys.cluster(), CLUSTER)
            .named(&self.name)
            .status(Status::Ok)
            .attr("version", "v1.34.2")
            .attr("provider", "simulated");
        let cluster = match &self.home {
            Some(home) => cluster.inside(home.clone()),
            None => cluster,
        };
        out.push(Delta::Put(cluster));
        if self.by == By::Workload {
            let machines = Entity::new(self.keys.machines(), MACHINES).named("nodes").inside(self.keys.cluster());
            out.push(Delta::Put(machines));
            let mut spaces: Vec<&str> = WORKLOADS.iter().map(|workload| workload.space).collect();
            spaces.sort_unstable();
            spaces.dedup();
            for space in spaces {
                let island = Entity::new(self.keys.space(space), NAMESPACE)
                    .inside(self.keys.cluster())
                    .status(Status::Ok)
                    .attr("namespace", space);
                out.push(Delta::Put(island));
            }
            for workload in 0..WORKLOADS.len() {
                out.push(Delta::Put(self.workload(workload)));
            }
        }
        for node in 0..self.nodes.len() {
            out.push(Delta::Put(self.node(node)));
        }
        let scale = (self.nodes.len() / 2).max(1);
        for (index, workload) in WORKLOADS.iter().enumerate() {
            if workload.port > 0 {
                let kind = if workload.name.starts_with("ingress") { "LoadBalancer" } else { "ClusterIP" };
                let service = Entity::new(self.keys.service(workload.space, workload.name), SERVICE)
                    .inside(self.over(index))
                    .status(Status::Ok)
                    .attr("namespace", workload.space)
                    .attr("type", kind)
                    .attr("port", workload.port.to_string())
                    .attr("selector", format!("app={}", workload.name))
                    .attr("cluster-ip", format!("10.96.{}.{}", index, 10 + index * 7));
                out.push(Delta::Put(service));
            }
            if workload.form == Form::Daemon {
                for node in 0..self.nodes.len() {
                    self.spawn(index, Some(node), true, &mut out);
                }
            } else {
                for _ in 0..(workload.replicas * scale).max(1 + workload.replicas.min(1)) {
                    let node = self.rng.below(self.nodes.len());
                    self.spawn(index, Some(node), true, &mut out);
                }
            }
        }
        let mut hosts: Vec<&str> =
            WORKLOADS.iter().map(|workload| workload.host).filter(|host| !host.is_empty()).collect();
        hosts.dedup();
        for host in hosts {
            let behind: Vec<&Workload> = WORKLOADS.iter().filter(|workload| workload.host == host).collect();
            let key = self.keys.ingress(behind[0].space, host.split('.').next().unwrap_or(host));
            let home = match self.by {
                By::Workload => self.keys.space(behind[0].space),
                By::Node => self.keys.cluster(),
            };
            let ingress = Entity::new(key.clone(), INGRESS)
                .inside(home)
                .status(Status::Ok)
                .attr("namespace", behind[0].space)
                .attr("host", host)
                .attr("class", "nginx");
            out.push(Delta::Put(ingress));
            for workload in behind {
                out.push(Delta::Link(Relation::new(&key, self.keys.service(workload.space, workload.name), ROUTES)));
            }
        }
        out.extend(self.flows());
        out.extend(self.checks());
        out
    }

    /// The key of the service of a workload, by the workload's name.
    fn serving(&self, name: &str) -> Option<(usize, Key)> {
        let index = WORKLOADS.iter().position(|workload| workload.name == name)?;
        Some((index, self.keys.service(WORKLOADS[index].space, name)))
    }

    /// How much more than usual comes in for a host at this step: a slow swell, and now and
    /// then a surge that rises and falls.
    fn swell(&self, host: &str) -> f32 {
        let turn = self.tick as f32 / 45.0 * std::f32::consts::TAU;
        let swell = 1.0 + 0.2 * (turn + host.len() as f32).sin();
        let surge =
            SURGES.iter().filter(|surge| surge.0 == host).fold(1.0, |most: f32, &(_, every, from, long, times)| {
                let into = (self.tick % every) as f32 - from as f32;
                let height = if into > 0.0 && into < long as f32 {
                    (into / long as f32 * std::f32::consts::PI).sin().powi(2)
                } else {
                    0.0
                };
                most.max(1.0 + (times - 1.0) * height)
            });
        swell * surge
    }

    /// What passes through the cluster at this step. What comes in for each host goes to the
    /// services behind it; a workload passes on what it can take, shared among what it calls;
    /// a service hands what its workload takes to the pods that are ready. The pressure on a
    /// link is what arrives at its far end against what that can take, or, if it is more, most
    /// of the pressure the far end itself is under from what it calls.
    /// What reading shows of every call the cluster makes, as the reader of a real cluster
    /// would find it: the caller's configuration declares the address, the name leads to a
    /// service with that port, endpoints behind it are ready or not, and a caller that is
    /// crashing has printed that the connection was refused, or has not.
    pub fn checks(&self) -> Vec<Delta> {
        let spaces = |space: &str| WORKLOADS.iter().any(|workload| workload.space == space);
        let mut out = Vec::new();
        for &(caller, called, _) in CALLED {
            let (Some((from, calls)), Some((to, serves))) = (self.serving(caller), self.serving(called)) else {
                continue;
            };
            let (source, target) = (&WORKLOADS[from], &WORKLOADS[to]);
            let link = Relation::new(calls, serves, CALLS);
            let (key, value) = (format!("{}_URL", called.to_uppercase()), address(target));
            let Some(aim) = verify::declared(&[(key.as_str(), value.as_str())]).into_iter().next() else {
                continue;
            };
            let Some((space, name)) = verify::service(&aim.host, source.space, spaces) else {
                continue;
            };
            let behind = self.pods.values().filter(|pod| pod.workload == to);
            let (total, ready) =
                behind.fold((0, 0), |(total, ready), pod| (total + 1, ready + (pod.status == Status::Ok) as usize));
            let found = Service { ports: vec![target.port], ready, total };
            let written = format!("ConfigMap {}/{}-config", source.space, source.name);
            let checks = verify::checked(&link, &aim, &written, (&space, &name), Some(&found));
            let climbed = checks.iter().all(|check| check.ok);
            out.extend(checks.into_iter().map(Delta::Check));
            if !climbed {
                continue;
            }
            // The last rung: what the callers printed. A caller that is crashing and names this
            // place as refused says the connection does not happen, whatever else holds.
            let says_so = |line: &(String, Option<u16>, String)| {
                verify::service(&line.0, source.space, spaces)
                    .is_some_and(|named| named == (space.clone(), name.clone()))
            };
            let crashing = self.pods.values().find(|pod| pod.workload == from && pod.status == Status::Error);
            let refused =
                crashing.and_then(|pod| Some((pod, verify::refused(&printed(from)).into_iter().find(says_so)?)));
            out.push(Delta::Check(match refused {
                Some((pod, (_, _, line))) => {
                    Check::new(&link, Rung::Seen, false).by(format!("log of {}", pod.name)).says(line)
                }
                None => Check::new(&link, Rung::Seen, true).by("what passes along it").says("requests are answered"),
            }));
        }
        out
    }

    pub fn flows(&self) -> Vec<Delta> {
        let size = (self.nodes.len() / 2).max(1) as f32;
        let ready =
            |index: usize| self.pods.iter().filter(move |(_, pod)| pod.workload == index && pod.status == Status::Ok);
        let room: Vec<f32> = WORKLOADS
            .iter()
            .enumerate()
            .map(|(index, workload)| (ready(index).count() as f32 * takes(workload.name)).max(1.0))
            .collect();
        let mut arrives = vec![0.0f32; WORKLOADS.len()];
        let mut links: Vec<(Relation, f32, usize)> = Vec::new();
        for &(host, base, shares) in ARRIVES {
            let Some(first) = WORKLOADS.iter().find(|workload| workload.host == host) else {
                continue;
            };
            let ingress = self.keys.ingress(first.space, host.split('.').next().unwrap_or(host));
            let rate = base * size * self.swell(host);
            for &(name, share) in shares {
                if let Some((index, service)) = self.serving(name) {
                    arrives[index] += rate * share;
                    links.push((Relation::new(&ingress, service, ROUTES), rate * share, index));
                }
            }
        }
        for (index, workload) in WORKLOADS.iter().enumerate() {
            let passes = arrives[index].min(room[index]);
            for &(_, called, share) in CALLED.iter().filter(|call| call.0 == workload.name) {
                if let (Some((_, from)), Some((to, service))) = (self.serving(workload.name), self.serving(called)) {
                    arrives[to] += passes * share;
                    links.push((Relation::new(from, service, CALLS), passes * share, to));
                }
            }
        }
        let own: Vec<f32> = arrives.iter().zip(&room).map(|(arrives, room)| arrives / room).collect();
        let mut felt = own.clone();
        for (index, workload) in WORKLOADS.iter().enumerate().rev() {
            for &(_, called, _) in CALLED.iter().filter(|call| call.0 == workload.name) {
                if let Some((to, _)) = self.serving(called) {
                    felt[index] = felt[index].max(BACK * felt[to]);
                }
            }
        }
        let round = |value: f32, to: f32| (value * to).round() / to;
        let mut out: Vec<Delta> = links
            .into_iter()
            .map(|(link, rate, to)| {
                Delta::Flow(Flow::new(&link, round(rate, 10.0)).pressed(round(felt[to].min(2.0), 100.0)))
            })
            .collect();
        for (index, workload) in WORKLOADS.iter().enumerate().filter(|(_, workload)| workload.port > 0) {
            let pods: Vec<&Key> = ready(index).map(|(key, _)| key).collect();
            let service = self.keys.service(workload.space, workload.name);
            let each = arrives[index].min(room[index]) / pods.len().max(1) as f32;
            for pod in pods {
                let link = Relation::new(&service, pod, ROUTES);
                out.push(Delta::Flow(Flow::new(&link, round(each, 10.0)).pressed(round(own[index].min(2.0), 100.0))));
            }
        }
        out
    }

    pub fn step(&mut self) -> Vec<Delta> {
        self.tick += 1;
        let mut out = Vec::new();
        let (now, later): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.due).into_iter().partition(|(at, _)| *at <= self.tick);
        self.due = later;
        for (_, due) in now {
            self.settle(due, &mut out);
        }
        for node in 0..self.nodes.len() {
            self.nodes[node].load = drift(self.nodes[node].load, self.rng.unit(), 0.05);
            out.push(Delta::Put(self.node(node)));
        }
        let keys: Vec<Key> = self.pods.keys().cloned().collect();
        for _ in 0..(keys.len() / 16).max(1) {
            let key = &keys[self.rng.below(keys.len())];
            let nudge = self.rng.unit();
            if let Some(pod) = self.pods.get_mut(key) {
                pod.load = drift(pod.load, nudge, 0.18);
                self.pod(key, &mut out);
            }
        }
        let chosen = keys[self.rng.below(keys.len())].clone();
        match self.rng.below(100) {
            0..14 => self.crash(&chosen, &mut out),
            14..30 => self.roll(&chosen, &mut out),
            30..36 => self.grow(&chosen, &mut out),
            36..42 => self.shrink(&chosen, &mut out),
            42..45 => self.trouble(&mut out),
            _ => {}
        }
        out.extend(self.flows());
        out.extend(self.checks());
        out
    }

    pub fn detail(&self, key: &str) -> Option<Detail> {
        if let Some(pod) = self.pods.get(key) {
            let workload = &WORKLOADS[pod.workload];
            let age = self.tick - pod.born;
            let mut events = format!("{age:>4}s ago  Scheduled   assigned to {}\n", self.place(pod));
            events += &format!("{age:>4}s ago  Pulled      image for {} already present\n", workload.containers[0]);
            if pod.status == Status::Error {
                events += "   2s ago  BackOff     back-off restarting failed container\n";
            }
            let rows = vec![
                ("workload".to_string(), format!("{}/{}", workload.space, workload.name)),
                ("qos".to_string(), "Burstable".to_string()),
                ("service account".to_string(), workload.name.to_string()),
            ];
            return Some(Detail::default().fields("Spec", rows).text("Events", events));
        }
        let (pod, container) = key.rsplit_once('/')?;
        let owner = self.pods.get(pod)?;
        // Only a container has a log, be it the pod's own, a sidecar or the one that ran
        // first: a fault that stands in the pod, the pod's own or one another source read out
        // of a store of logs, has none to make up.
        let work = &WORKLOADS[owner.workload];
        let runs = work.containers.iter().chain(work.sidecars).any(|name| *name == container);
        if !runs && !(work.init && container == "migrate") {
            return None;
        }
        let mut log = String::new();
        for line in 0..14u64 {
            let moment = self.tick.saturating_sub(13 - line);
            let text = match (owner.status, line % 5) {
                (Status::Error, 4) => "panic: connection refused: upstream 10.96.4.38:5432",
                (_, 0) => "GET /healthz 200 1ms",
                (_, 1) => "handled request path=/v1/items status=200 took=12ms",
                (_, 2) => "cache refreshed entries=1284",
                _ => "GET /readyz 200 0ms",
            };
            log += &format!("12:{:02}:{:02} {container} {text}\n", moment / 60 % 60, moment % 60);
        }
        if owner.status == Status::Error {
            log += &printed(owner.workload);
        }
        Some(Detail::default().text("Log", log))
    }

    /// The key of what owns the pods of a workload.
    fn set(&self, index: usize) -> Key {
        let work = &WORKLOADS[index];
        self.keys.workload(work.space, work.form.kind(), work.name)
    }

    /// Where the service of a workload hovers: over its rack, or over the whole cluster when
    /// the racks are nodes.
    fn over(&self, index: usize) -> Key {
        match self.by {
            By::Workload => self.set(index),
            By::Node => self.keys.cluster(),
        }
    }

    /// What owns the pods of a workload: how many it has and how many of them are ready. It is
    /// well when all are, on its way when some are starting, unwell when one has failed, and
    /// failed when none is ready.
    fn workload(&self, index: usize) -> Entity {
        let work = &WORKLOADS[index];
        let pods: Vec<&Pod> = self.pods.values().filter(|pod| pod.workload == index).collect();
        let ready = pods.iter().filter(|pod| pod.status == Status::Ok).count();
        let broken = pods.iter().any(|pod| pod.status == Status::Error);
        let status = match (pods.len(), ready, broken) {
            (0, _, _) => Status::Unknown,
            (all, ready, _) if ready == all => Status::Ok,
            (_, 0, _) => Status::Error,
            (_, _, true) => Status::Warn,
            _ => Status::Progressing,
        };
        let load = pods.iter().map(|pod| pod.load).sum::<f32>() / pods.len().max(1) as f32;
        Entity::new(self.set(index), work.form.kind())
            .named(work.name)
            .inside(self.keys.space(work.space))
            .status(status)
            .load(load)
            .attr("namespace", work.space)
            .attr("ready", format!("{ready} of {}", pods.len()))
            .attr(
                "image",
                format!("registry.example.com/{}:1.{}.{index}", work.containers[0], work.containers[0].len()),
            )
    }

    fn node(&self, index: usize) -> Entity {
        let node = &self.nodes[index];
        let home = match self.by {
            By::Workload => self.keys.machines(),
            By::Node => self.keys.cluster(),
        };
        Entity::new(self.keys.node(&node.name), NODE)
            .inside(home)
            .status(node.status)
            .load(node.load)
            .attr("zone", node.zone)
            .attr("instance", "n2-standard-8")
            .attr("kubelet", "v1.34.2")
            .attr("cpu", "8")
            .attr("memory", "32Gi")
            .attr("ip", format!("10.0.{}.{}", index / 200, 10 + index % 200))
            .attr("condition", if node.status == Status::Ok { "Ready" } else { "MemoryPressure" })
    }

    fn place(&self, pod: &Pod) -> String {
        pod.node.map_or("nowhere yet".to_string(), |node| self.nodes[node].name.clone())
    }

    fn pod(&self, key: &Key, out: &mut Vec<Delta>) {
        let pod = &self.pods[key];
        let workload = &WORKLOADS[pod.workload];
        let home = match self.by {
            By::Workload => self.set(pod.workload),
            By::Node => pod.node.map_or(self.keys.pending(), |node| self.keys.node(&self.nodes[node].name)),
        };
        let entity = Entity::new(key.clone(), POD)
            .named(&pod.name)
            .inside(home)
            .status(pod.status)
            .load(pod.load)
            .attr("namespace", workload.space)
            .attr("workload", workload.name)
            .attr("phase", pod.state)
            .attr("restarts", pod.restarts.to_string())
            .attr("ip", &pod.address)
            .attr("node", self.place(pod));
        out.push(Delta::Put(entity));
        let part = |name: &str, kind: &str, status: Status, state: &str| {
            Entity::new(format!("{key}/{name}"), kind)
                .inside(key.clone())
                .status(status)
                .attr("namespace", workload.space)
                .attr("image", format!("registry.example.com/{name}:1.{}.{}", name.len(), pod.workload))
                .attr("state", state)
        };
        let side = if pod.status == Status::Progressing { Status::Progressing } else { Status::Ok };
        for name in workload.containers {
            let entity =
                part(name, CONTAINER, pod.status, pod.state).load(pod.load).attr("restarts", pod.restarts.to_string());
            out.push(Delta::Put(entity));
        }
        for name in workload.sidecars {
            out.push(Delta::Put(part(name, SIDECAR, side, "Running").load(0.1)));
        }
        if workload.init {
            out.push(Delta::Put(part("migrate", INIT, Status::Done, "Completed")));
        }
        // A pod that keeps crashing shows what its container printed: the fault, as a stack.
        match pod.status {
            Status::Error => {
                let (tree, _) = TRACES[pod.workload % TRACES.len()];
                let source = format!(
                    "https://git.example.com/{}/{}/blob/{:07x}/{tree}",
                    workload.space,
                    workload.name,
                    0x3f2a91c + pod.workload
                );
                for fault in diorama_model::faults(&printed(pod.workload)) {
                    let mut deltas = fault.deltas(key, "fault", Some(&source));
                    if let Some(Delta::Put(thing)) = deltas.first_mut() {
                        thing.attrs.insert("container".into(), workload.containers[0].to_string());
                    }
                    out.extend(deltas);
                }
            }
            _ => out.push(Delta::Remove { key: format!("{key}/fault") }),
        }
        if self.by == By::Workload {
            out.push(Delta::Put(self.workload(pod.workload)));
        }
    }

    /// The tie from a pod to the node it runs on, shown when either is chosen.
    fn runs(&self, key: &Key, node: usize) -> Relation {
        Relation::new(key, self.keys.node(&self.nodes[node].name), RUNS)
    }

    fn spawn(&mut self, workload: usize, node: Option<usize>, ready: bool, out: &mut Vec<Delta>) -> Key {
        let work = &WORKLOADS[workload];
        let name = match work.form {
            Form::Deployment => format!("{}-{}-{}", work.name, self.sets[workload], self.rng.word(5)),
            Form::Daemon => format!("{}-{}", work.name, self.rng.word(5)),
            Form::Stateful => {
                let taken = |ordinal: &usize| {
                    self.pods.contains_key(&self.keys.pod(work.space, &format!("{}-{ordinal}", work.name)))
                };
                format!("{}-{}", work.name, (0..).find(|ordinal| !taken(ordinal)).unwrap_or(0))
            }
        };
        let key = self.keys.pod(work.space, &name);
        let (status, state) = match (node, ready) {
            (None, _) => (Status::Progressing, "Pending"),
            (Some(_), true) => (Status::Ok, "Running"),
            (Some(_), false) => (Status::Progressing, "ContainerCreating"),
        };
        let address = format!("10.{}.{}.{}", 20 + workload, self.rng.below(250), 2 + self.rng.below(250));
        let load = 0.08 + self.rng.unit() * 0.6;
        let pod = Pod { workload, name, node, status, state, restarts: 0, load, born: self.tick, address };
        self.pods.insert(key.clone(), pod);
        if node.is_none() {
            if self.by == By::Node {
                let pool = Entity::new(self.keys.pending(), PENDING).named("unscheduled").inside(self.keys.cluster());
                out.push(Delta::Put(pool));
            }
            self.due.push((self.tick + 4 + self.rng.below(5) as u64, Due::Schedule(key.clone())));
        } else if !ready {
            self.due.push((self.tick + 2 + self.rng.below(4) as u64, Due::Ready(key.clone())));
        }
        self.pod(&key, out);
        if let (By::Workload, Some(node)) = (self.by, node) {
            out.push(Delta::Link(self.runs(&key, node)));
        }
        if work.port > 0 {
            out.push(Delta::Link(Relation::new(self.keys.service(work.space, work.name), &key, ROUTES)));
        }
        key
    }

    fn retire(&mut self, key: &Key, out: &mut Vec<Delta>) {
        let Some(pod) = self.pods.remove(key) else {
            return;
        };
        let work = &WORKLOADS[pod.workload];
        out.push(Delta::remove(key.clone()));
        out.push(Delta::Unlink(Relation::new(self.keys.service(work.space, work.name), key, ROUTES)));
        if self.by == By::Workload {
            out.extend(pod.node.map(|node| Delta::Unlink(self.runs(key, node))));
            out.push(Delta::Put(self.workload(pod.workload)));
        }
        self.empty_pool(out);
    }

    fn empty_pool(&self, out: &mut Vec<Delta>) {
        if self.by == By::Node && self.pods.values().all(|pod| pod.node.is_some()) {
            out.push(Delta::remove(self.keys.pending()));
        }
    }

    fn settle(&mut self, due: Due, out: &mut Vec<Delta>) {
        match due {
            Due::Ready(key) => {
                if let Some(pod) = self.pods.get_mut(&key) {
                    (pod.status, pod.state) = (Status::Ok, "Running");
                    self.pod(&key, out);
                }
            }
            Due::Schedule(key) => {
                let node = self.rng.below(self.nodes.len());
                if let Some(pod) = self.pods.get_mut(&key) {
                    (pod.node, pod.state) = (Some(node), "ContainerCreating");
                    self.due.push((self.tick + 3, Due::Ready(key.clone())));
                    self.pod(&key, out);
                    self.empty_pool(out);
                    if self.by == By::Workload {
                        out.push(Delta::Link(self.runs(&key, node)));
                    }
                }
            }
            Due::Mend(node) => {
                self.nodes[node].status = Status::Ok;
                out.push(Delta::Put(self.node(node)));
            }
        }
    }

    fn crash(&mut self, key: &Key, out: &mut Vec<Delta>) {
        let after = self.tick + 6 + self.rng.below(8) as u64;
        if let Some(pod) = self.pods.get_mut(key).filter(|pod| pod.status == Status::Ok) {
            (pod.status, pod.state) = (Status::Error, "CrashLoopBackOff");
            pod.restarts += 1;
            self.due.push((after, Due::Ready(key.clone())));
            self.pod(key, out);
        }
    }

    fn roll(&mut self, key: &Key, out: &mut Vec<Delta>) {
        let Some(pod) = self.pods.get(key).filter(|pod| pod.status == Status::Ok) else {
            return;
        };
        let (workload, node) = (pod.workload, pod.node);
        if WORKLOADS[workload].form == Form::Stateful {
            return;
        }
        let next = if WORKLOADS[workload].form == Form::Daemon { node } else { Some(self.rng.below(self.nodes.len())) };
        self.retire(key, out);
        self.spawn(workload, next, false, out);
    }

    fn grow(&mut self, key: &Key, out: &mut Vec<Delta>) {
        let workload = self.pods[key].workload;
        let scale = (self.nodes.len() / 2).max(1);
        let running = self.pods.values().filter(|pod| pod.workload == workload).count();
        if WORKLOADS[workload].form == Form::Deployment && running < WORKLOADS[workload].replicas * scale + 3 {
            self.spawn(workload, None, false, out);
        }
    }

    fn shrink(&mut self, key: &Key, out: &mut Vec<Delta>) {
        let workload = self.pods[key].workload;
        let running = self.pods.values().filter(|pod| pod.workload == workload).count();
        if WORKLOADS[workload].form == Form::Deployment && running > 1 {
            self.retire(key, out);
        }
    }

    fn trouble(&mut self, out: &mut Vec<Delta>) {
        let node = self.rng.below(self.nodes.len());
        if self.nodes[node].status == Status::Ok {
            self.nodes[node].status = Status::Warn;
            self.due.push((self.tick + 8 + self.rng.below(8) as u64, Due::Mend(node)));
            out.push(Delta::Put(self.node(node)));
        }
    }
}

fn drift(value: f32, chance: f32, reach: f32) -> f32 {
    (value + (chance - 0.5) * 2.0 * reach).clamp(0.03, 0.97)
}

impl Source for Sim {
    fn name(&self) -> String {
        format!("{} (simulated)", self.name)
    }

    fn run(mut self: Box<Self>, port: Port) {
        let name = Source::name(&*self);
        let mut world = self.start();
        for _ in 0..self.warm {
            world.extend(self.step());
        }
        if !port.state(&name, SourceState::Live) || !port.send(world) {
            return;
        }
        let mut next = Instant::now() + self.period;
        loop {
            match port.requests.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(Request::Detail { key }) => {
                    if let Some(detail) = self.detail(&key) {
                        port.detail(&key, detail);
                    }
                }
                Ok(Request::Open { .. } | Request::Window { .. }) => {}
                Err(RecvTimeoutError::Timeout) => {
                    next = Instant::now() + self.period;
                    if !port.send(self.step()) {
                        return;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}
