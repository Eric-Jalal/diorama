use crate::{CONTAINER, INGRESS, INIT, Keys, NODE, POD, SERVICE, SIDECAR};
use diorama_model::{Entity, Key, Status};
use k8s_openapi::api::core::v1::{Container, ContainerStatus, Node, Pod, Service};
use k8s_openapi::api::networking::v1::Ingress;
use k8s_openapi::apimachinery::pkg::api::resource::Quantity;
use std::collections::BTreeMap;

const HELPERS: [&str; 16] = [
    "istio-proxy",
    "linkerd-proxy",
    "envoy",
    "envoy-sidecar",
    "cloud-sql-proxy",
    "cloudsql-proxy",
    "vault-agent",
    "datadog-agent",
    "fluent-bit",
    "fluentd",
    "filebeat",
    "oauth2-proxy",
    "kube-rbac-proxy",
    "config-reloader",
    "otel-agent",
    "exporter",
];
const BROKEN: [&str; 8] = [
    "CrashLoopBackOff",
    "ImagePullBackOff",
    "ErrImagePull",
    "CreateContainerConfigError",
    "CreateContainerError",
    "InvalidImageName",
    "RunContainerError",
    "ErrImageNeverPull",
];
const POOLS: [&str; 4] = [
    "cloud.google.com/gke-nodepool",
    "eks.amazonaws.com/nodegroup",
    "karpenter.sh/nodepool",
    "kubernetes.azure.com/agentpool",
];

pub fn cores(quantity: &Quantity) -> f64 {
    let text = quantity.0.trim();
    let scaled = |suffix: char, scale: f64| {
        text.strip_suffix(suffix).and_then(|number| number.parse::<f64>().ok()).map(|n| n * scale)
    };
    scaled('n', 1e-9).or(scaled('u', 1e-6)).or(scaled('m', 1e-3)).or(text.parse().ok()).unwrap_or(0.0)
}

pub fn bytes(quantity: &Quantity) -> f64 {
    let text = quantity.0.trim();
    let units = [
        ("Ki", 1024f64),
        ("Mi", 1024f64.powi(2)),
        ("Gi", 1024f64.powi(3)),
        ("Ti", 1024f64.powi(4)),
        ("k", 1e3),
        ("M", 1e6),
        ("G", 1e9),
        ("T", 1e12),
        ("m", 1e-3),
    ];
    for (suffix, scale) in units {
        if let Some(number) = text.strip_suffix(suffix).and_then(|number| number.parse::<f64>().ok()) {
            return number * scale;
        }
    }
    text.parse().unwrap_or(0.0)
}

pub fn amount(bytes: f64) -> String {
    match bytes {
        b if b >= 1024f64.powi(3) => format!("{:.1}Gi", b / 1024f64.powi(3)),
        b if b >= 1024f64.powi(2) => format!("{:.0}Mi", b / 1024f64.powi(2)),
        b => format!("{:.0}Ki", b / 1024.0),
    }
}

fn listed(quantities: Option<&BTreeMap<String, Quantity>>) -> String {
    let pairs = quantities.into_iter().flatten().map(|(name, quantity)| format!("{name} {}", quantity.0));
    pairs.collect::<Vec<_>>().join(", ")
}

pub fn node(keys: &Keys, node: &Node) -> Entity {
    let name = node.metadata.name.as_deref().unwrap_or_default();
    let labels = node.metadata.labels.clone().unwrap_or_default();
    let label = |name: &str| labels.get(name).cloned().unwrap_or_default();
    let status = node.status.as_ref();
    let conditions = status.and_then(|status| status.conditions.as_ref());
    let holds = |kind: &str| {
        conditions.into_iter().flatten().any(|condition| condition.type_ == kind && condition.status == "True")
    };
    let pressed: Vec<&str> = conditions
        .into_iter()
        .flatten()
        .filter(|condition| condition.type_ != "Ready" && condition.status == "True")
        .map(|condition| condition.type_.as_str())
        .collect();
    let cordoned = node.spec.as_ref().and_then(|spec| spec.unschedulable) == Some(true);
    let mut words = vec![if holds("Ready") { "Ready" } else { "NotReady" }];
    words.extend(&pressed);
    if cordoned {
        words.push("SchedulingDisabled");
    }
    let health = match (holds("Ready"), pressed.is_empty() && !cordoned) {
        (false, _) => Status::Error,
        (true, false) => Status::Warn,
        (true, true) => Status::Ok,
    };
    let roles: Vec<&str> = labels.keys().filter_map(|label| label.strip_prefix("node-role.kubernetes.io/")).collect();
    let pool = POOLS.iter().map(|name| label(name)).find(|pool| !pool.is_empty()).unwrap_or_default();
    let info = status.and_then(|status| status.node_info.as_ref());
    let room = status.and_then(|status| status.allocatable.as_ref());
    let had = |name: &str| room.and_then(|room| room.get(name)).map(|quantity| quantity.0.clone()).unwrap_or_default();
    let address = status
        .and_then(|status| status.addresses.as_ref())
        .and_then(|addresses| addresses.iter().find(|address| address.type_ == "InternalIP"))
        .map(|address| address.address.clone());
    Entity::new(keys.node(name), NODE)
        .inside(keys.cluster())
        .status(health)
        .attr("condition", words.join(", "))
        .attr("roles", roles.join(", "))
        .attr("zone", label("topology.kubernetes.io/zone"))
        .attr("instance", label("node.kubernetes.io/instance-type"))
        .attr("pool", pool)
        .attr("ip", address.unwrap_or_default())
        .attr("cpu", had("cpu"))
        .attr(
            "memory",
            room.and_then(|room| room.get("memory")).map(|memory| amount(bytes(memory))).unwrap_or_default(),
        )
        .attr("pods", had("pods"))
        .attr("kubelet", info.map(|info| info.kubelet_version.clone()).unwrap_or_default())
        .attr("os", info.map(|info| format!("{} ({})", info.os_image, info.architecture)).unwrap_or_default())
        .attr("runtime", info.map(|info| info.container_runtime_version.clone()).unwrap_or_default())
}

pub fn allocatable(node: &Node) -> f64 {
    let room = node.status.as_ref().and_then(|status| status.allocatable.as_ref());
    room.and_then(|room| room.get("cpu")).map_or(0.0, cores)
}

fn condition(state: Option<&ContainerStatus>) -> (Status, String) {
    let Some(state) = state.and_then(|status| status.state.as_ref().map(|state| (status, state))) else {
        return (Status::Progressing, "Waiting".into());
    };
    let (status, state) = state;
    if let Some(waiting) = &state.waiting {
        let reason = waiting.reason.clone().unwrap_or_else(|| "Waiting".into());
        let health = if BROKEN.contains(&reason.as_str()) { Status::Error } else { Status::Progressing };
        return (health, reason);
    }
    if let Some(ended) = &state.terminated {
        let reason = ended.reason.clone().unwrap_or_else(|| "Terminated".into());
        return match ended.exit_code {
            0 => (Status::Done, reason),
            code => (Status::Error, format!("{reason} (exit {code})")),
        };
    }
    match status.ready {
        true => (Status::Ok, "Running".into()),
        false => (Status::Warn, "Running, not ready".into()),
    }
}

fn request(container: &Container) -> f64 {
    let resources = container.resources.as_ref();
    let named = |set: Option<&BTreeMap<String, Quantity>>| set.and_then(|set| set.get("cpu")).map(cores);
    let limit = named(resources.and_then(|resources| resources.limits.as_ref()));
    limit.or(named(resources.and_then(|resources| resources.requests.as_ref()))).unwrap_or(0.0)
}

/// What owns a pod: its kind as Kubernetes writes it, and its name. The replica set of a
/// deployment is read as the deployment. A pod nobody owns has no owner.
fn owner(pod: &Pod) -> Option<(String, String)> {
    let owner = pod.metadata.owner_references.as_ref().and_then(|owners| owners.first())?;
    let hashed = pod.metadata.labels.as_ref().is_some_and(|labels| labels.contains_key("pod-template-hash"));
    Some(match (owner.kind.as_str(), owner.name.rsplit_once('-'), hashed) {
        ("ReplicaSet", Some((deployment, _)), true) => ("Deployment".to_string(), deployment.to_string()),
        (kind, _, _) => (kind.to_string(), owner.name.clone()),
    })
}

/// The group a pod stands in when the cluster is set out by workload: the kind of its owner as a
/// lower-case word, and the owner's name. The static pods of every node stand together, and so
/// do the pods nobody owns.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Set {
    pub form: String,
    pub name: String,
}

fn set(owner: Option<&(String, String)>) -> Set {
    let (form, name) = match owner {
        Some((kind, _)) if kind == "Node" => ("static".to_string(), "static pods".to_string()),
        Some((kind, name)) => (kind.to_lowercase(), name.clone()),
        None => ("bare".to_string(), "bare pods".to_string()),
    };
    Set { form, name }
}

pub struct Mapped {
    pub entities: Vec<Entity>,
    pub space: String,
    pub labels: BTreeMap<String, String>,
    pub ready: bool,
    pub placed: bool,
    pub budgets: Vec<(Key, f64)>,
    /// The group of pods it belongs to, and the node it runs on.
    pub set: Set,
    pub node: Option<Key>,
}

pub fn pod(keys: &Keys, pod: &Pod) -> Mapped {
    let name = pod.metadata.name.as_deref().unwrap_or_default();
    let space = pod.metadata.namespace.as_deref().unwrap_or_default();
    let key = keys.pod(space, name);
    let spec = pod.spec.as_ref();
    let status = pod.status.as_ref();
    let states = |set: Option<&Vec<ContainerStatus>>, name: &str| {
        set.and_then(|set| set.iter().find(|state| state.name == name)).cloned()
    };
    let running = status.and_then(|status| status.container_statuses.as_ref());
    let starting = status.and_then(|status| status.init_container_statuses.as_ref());

    let main = spec.map(|spec| spec.containers.as_slice()).unwrap_or_default();
    let first = spec.and_then(|spec| spec.init_containers.as_deref()).unwrap_or_default();
    let chosen =
        pod.metadata.annotations.as_ref().and_then(|notes| notes.get("kubectl.kubernetes.io/default-container"));
    let helper = |container: &Container| match chosen {
        Some(chosen) => main.len() > 1 && &container.name != chosen,
        None => main.len() > 1 && HELPERS.contains(&container.name.as_str()),
    };

    let mut parts = Vec::new();
    let mut budgets = Vec::new();
    let mut part = |container: &Container, kind: &str, state: Option<ContainerStatus>| {
        let (health, word) = condition(state.as_ref());
        let ports: Vec<String> = container
            .ports
            .iter()
            .flatten()
            .map(|port| format!("{}/{}", port.container_port, port.protocol.as_deref().unwrap_or("TCP")))
            .collect();
        let resources = container.resources.as_ref();
        let entity = Entity::new(keys.container(space, name, &container.name), kind)
            .inside(key.clone())
            .status(health)
            .attr("namespace", space)
            .attr("image", container.image.clone().unwrap_or_default())
            .attr("state", word)
            .attr("restarts", state.as_ref().map(|state| state.restart_count.to_string()).unwrap_or_default())
            .attr("ports", ports.join(", "))
            .attr("requests", listed(resources.and_then(|resources| resources.requests.as_ref())))
            .attr("limits", listed(resources.and_then(|resources| resources.limits.as_ref())));
        budgets.push((entity.key.clone(), request(container)));
        parts.push(entity);
    };
    for container in main {
        let kind = if helper(container) { SIDECAR } else { CONTAINER };
        part(container, kind, states(running, &container.name));
    }
    for container in first {
        let kind = if container.restart_policy.as_deref() == Some("Always") { SIDECAR } else { INIT };
        part(container, kind, states(starting, &container.name));
    }

    let phase = status.and_then(|status| status.phase.as_deref()).unwrap_or("Unknown");
    let leaving = pod.metadata.deletion_timestamp.is_some();
    let broken = parts
        .iter()
        .find(|part| part.status == Status::Error && part.kind != INIT)
        .map(|part| part.attrs["state"].clone());
    let stuck = parts.iter().find(|part| part.status == Status::Error).map(|part| part.attrs["state"].clone());
    let ready = !main.is_empty()
        && main.iter().all(|container| states(running, &container.name).is_some_and(|state| state.ready));
    let reason = status.and_then(|status| status.reason.clone());
    let (health, word) = match (leaving, phase) {
        (true, _) => (Status::Progressing, "Terminating".to_string()),
        (_, "Succeeded") => (Status::Done, "Completed".to_string()),
        (_, "Failed") => (Status::Error, reason.unwrap_or_else(|| "Failed".into())),
        (_, "Pending") => match stuck {
            Some(word) => (Status::Error, word),
            None => (Status::Progressing, reason.unwrap_or_else(|| "Pending".into())),
        },
        (_, "Running") => match (broken, ready) {
            (Some(word), _) => (Status::Error, word),
            (None, true) => (Status::Ok, "Running".to_string()),
            (None, false) => (Status::Warn, "Running, not ready".to_string()),
        },
        (_, other) => (Status::Unknown, other.to_string()),
    };
    let restarts: i32 = running.into_iter().flatten().map(|state| state.restart_count).sum();
    let owned = owner(pod);
    let node = spec.and_then(|spec| spec.node_name.clone());
    let home = node.as_ref().map_or(keys.pending(), |node| keys.node(node));
    let entity = Entity::new(key.clone(), POD)
        .inside(home)
        .status(health)
        .attr("namespace", space)
        .attr("phase", word)
        .attr("node", node.clone().unwrap_or_default())
        .attr("ip", status.and_then(|status| status.pod_ip.clone()).unwrap_or_default())
        .attr("restarts", restarts.to_string())
        .attr("owner", owned.as_ref().map(|(kind, name)| format!("{kind}/{name}")).unwrap_or_default())
        .attr("qos", status.and_then(|status| status.qos_class.clone()).unwrap_or_default())
        .attr(
            "started",
            status.and_then(|status| status.start_time.as_ref()).map(|time| time.0.to_string()).unwrap_or_default(),
        );
    budgets.push((key, budgets.iter().map(|(_, budget)| budget).sum()));
    let mut entities = vec![entity];
    entities.extend(parts);
    Mapped {
        entities,
        space: space.to_string(),
        labels: pod.metadata.labels.clone().unwrap_or_default(),
        ready: ready && !leaving,
        placed: node.is_some(),
        budgets,
        set: set(owned.as_ref()),
        node: node.as_ref().map(|node| keys.node(node)),
    }
}

pub fn service(keys: &Keys, service: &Service) -> (Entity, String, BTreeMap<String, String>) {
    let name = service.metadata.name.as_deref().unwrap_or_default();
    let space = service.metadata.namespace.as_deref().unwrap_or_default();
    let spec = service.spec.as_ref();
    let selector = spec.and_then(|spec| spec.selector.clone()).unwrap_or_default();
    let ports: Vec<String> = spec
        .and_then(|spec| spec.ports.as_ref())
        .into_iter()
        .flatten()
        .map(|port| format!("{}/{}", port.port, port.protocol.as_deref().unwrap_or("TCP")))
        .collect();
    let chosen: Vec<String> = selector.iter().map(|(label, value)| format!("{label}={value}")).collect();
    let balancer = service
        .status
        .as_ref()
        .and_then(|status| status.load_balancer.as_ref())
        .and_then(|balancer| balancer.ingress.as_ref());
    let outside: Vec<String> =
        balancer.into_iter().flatten().filter_map(|entry| entry.ip.clone().or(entry.hostname.clone())).collect();
    let entity = Entity::new(keys.service(space, name), SERVICE)
        .inside(keys.cluster())
        .attr("namespace", space)
        .attr("type", spec.and_then(|spec| spec.type_.clone()).unwrap_or_default())
        .attr("cluster-ip", spec.and_then(|spec| spec.cluster_ip.clone()).unwrap_or_default())
        .attr("ports", ports.join(", "))
        .attr("selector", chosen.join(", "))
        .attr("external", outside.join(", "))
        .attr("external-name", spec.and_then(|spec| spec.external_name.clone()).unwrap_or_default());
    (entity, space.to_string(), selector)
}

pub fn ingress(keys: &Keys, ingress: &Ingress) -> (Entity, Vec<Key>) {
    let name = ingress.metadata.name.as_deref().unwrap_or_default();
    let space = ingress.metadata.namespace.as_deref().unwrap_or_default();
    let spec = ingress.spec.as_ref();
    let rules = spec.and_then(|spec| spec.rules.as_ref());
    let hosts: Vec<String> = rules.into_iter().flatten().filter_map(|rule| rule.host.clone()).collect();
    let mut behind: Vec<Key> = rules
        .into_iter()
        .flatten()
        .filter_map(|rule| rule.http.as_ref())
        .flat_map(|http| &http.paths)
        .filter_map(|path| path.backend.service.as_ref())
        .chain(spec.and_then(|spec| spec.default_backend.as_ref()).and_then(|backend| backend.service.as_ref()))
        .map(|service| keys.service(space, &service.name))
        .collect();
    behind.sort();
    behind.dedup();
    let balancer = ingress
        .status
        .as_ref()
        .and_then(|status| status.load_balancer.as_ref())
        .and_then(|balancer| balancer.ingress.as_ref());
    let address: Vec<String> =
        balancer.into_iter().flatten().filter_map(|entry| entry.ip.clone().or(entry.hostname.clone())).collect();
    let entity = Entity::new(keys.ingress(space, name), INGRESS)
        .inside(keys.cluster())
        .status(Status::Ok)
        .attr("namespace", space)
        .attr("class", spec.and_then(|spec| spec.ingress_class_name.clone()).unwrap_or_default())
        .attr("hosts", hosts.join(", "))
        .attr("address", address.join(", "))
        .attr("tls", if spec.is_some_and(|spec| spec.tls.is_some()) { "yes" } else { "" });
    (entity, behind)
}
