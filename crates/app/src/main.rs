mod app;
mod camera;
mod feeds;
mod hud;
mod lettering;
mod shot;
mod stage;
#[cfg(test)]
mod vision;
mod window;

use diorama_catalog::{Legend, Provider};
use diorama_feed::{Fixed, Lines, Logs, Pipe};
use diorama_kube::{By, Cluster, Options, Sim};
use diorama_lake::{CloudWatch, Elastic, Fields, Follow, Http, Keys, Loki, Template, Window};
use diorama_layout::View;
use diorama_model::{Delta, Source, World, length, moment};
use feeds::Feeds;
use shot::Shot;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;
use std::time::{Duration, Instant};

/// The estate diorama shows when it is given nothing. The same file is an example to copy.
const ESTATE: &str = include_str!("../../../examples/estate/estate.jsonl");

const HELP: &str = "\
diorama: a cluster mapped into space

  diorama                      a simulated estate, in a window: the internet, two networks and an
                               office, with a simulated cluster in each network
    --nodes N                  how many nodes the larger cluster has (12)
    --seed N                   which story it tells (7)
    --warm N                   steps of trouble before it is shown (0)
    --plain                    only one simulated cluster, standing nowhere
  --view city|country          how the world is laid out: dense and by what belongs to what (city),
                               or wide, with only networks enclosing (country); v switches

  --kube CONTEXT               a real cluster, by the name of its context; may be given more than once
    --kubeconfig FILE          the kubeconfig to read (the usual one)
    --namespace NAME           only this namespace
    --inside KEY               stand the cluster inside a thing another source describes,
                               such as a subnet from --file
                               diorama only reads: get, list, watch and logs

  --by workload|node           how a cluster, simulated or real, is set out (workload):
                               by workload, a namespace is an island and each deployment, stateful
                               set, daemon set or job a rack of its pods, the nodes standing apart;
                               by node, each node is a rack of the pods that run on it

  --legend PROVIDER            every kind of thing a provider has, each drawn as what it is for and
                               standing with its family: kubernetes, argo, aws or gcp

  --file FILE.jsonl            a world written down as lines of JSON; read again whenever the file changes
  --feed COMMAND               a program that writes such lines as its world changes, and may be asked for details
                               both may be given more than once, and beside --kube
  --logs FILE                  log lines, each beginning with the key of the thing that printed it and a
                               tab; read once through as the file grows, faults counted and shown
  --log KEY=FILE               log lines that are all one thing's
                               both may be given more than once, beside any other source

  --loki URL                   a Loki that holds the logs. It is not read: it is asked how many lines
                               announce a fault, for those lines, and once for each new fault for what
                               was printed after its line. May be given more than once
  --elastic URL                an Elasticsearch, asked the same way
  --cloudwatch REGION          CloudWatch Logs in a Region, asked the same way
    --select TEXT              which logs: for Loki a selector of streams ({namespace=\"shop\"}), for
                               Elasticsearch a pattern of indices (logs-*), for CloudWatch a log group
    --as KEY                   the key of the thing a line is of, with the line's labels or fields in
                               braces (k8s/NAME/pod/{namespace}/{pod}, NAME being the one cluster shown)
    --auth VARIABLE            the name of the variable of the environment that holds what proves who
                               asks: a whole Authorization value, user:password, or a token. Never the
                               secret itself: it is not sent in the clear to another machine
    --tenant ID                for Loki, whose logs: sent as X-Scope-OrgID
    --fields ecs|fluent        for Elasticsearch, how the shipper named things (ecs)
    --profile NAME             for CloudWatch, whose keys sign: a profile of the shared credentials
                               file, or env for AWS_ACCESS_KEY_ID and the others. It has to be said
                               each of these follows the store it is about
  --since LENGTH               how far back from now the logs of a store are read, as 15m, 2h or 1d;
                               then they are followed, and what lies further back is let go (15m)
  --from TIME --to TIME        or a stretch that stands still, as 2026-12-29T10:00:00Z

  --dump SECONDS               print the world as lines of JSON after watching this long, and stop

  --shot FILE.png              draw one frame to a file instead of opening a window
    --size WxH                 its size in pixels (2400x1500)
    --scale S                  the size of text and lines (2)
    --frames N                 frames to let things settle (90)
    --find TEXT                select the first thing that matches
    --dive                     and open it
    --at TEXT                  stand before the first thing that matches, open, and select nothing
    --search TEXT              leave the search open with this typed
    --fold PART                draw the card with this part folded, by the name on its head
    --turn DEG --tilt DEG      where the camera stands (29, 32)
    --zoom X                   how much closer than the whole view (1)
    --wait SECONDS             give slow sources this long first (0)

  --bench FRAMES               draw this many frames with no window and say how long a frame takes;
                               takes the settings of --shot, and draws no file unless --shot is given
";

/// The last moment, and the longest length of time, that is taken: in milliseconds since
/// 1970, the first day of 2200. Stores count time in nanoseconds, which run out in 2262.
const FARTHEST: i64 = 7_258_118_400_000;

/// Which kind of store of logs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keeps {
    Loki,
    Elastic,
    CloudWatch,
}

/// A store of logs that is to be asked: where it is, and what was said of it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Store {
    keeps: Keeps,
    /// Its address, or for CloudWatch its Region.
    at: String,
    select: Option<String>,
    key: Option<String>,
    auth: Option<String>,
    tenant: Option<String>,
    fields: Option<String>,
    profile: Option<String>,
}

struct Plan {
    nodes: usize,
    seed: u64,
    warm: usize,
    clusters: Vec<String>,
    files: Vec<PathBuf>,
    feeds: Vec<String>,
    /// Files of log lines, each with the thing all its lines are of, or with none where each
    /// line names its thing.
    logs: Vec<(Option<String>, PathBuf)>,
    /// The stores of logs to ask, and the stretch of time to ask them for: so far back from
    /// now, or from a moment to another, in milliseconds.
    stores: Vec<Store>,
    since: Option<i64>,
    between: (Option<i64>, Option<i64>),
    kubeconfig: Option<PathBuf>,
    namespace: Option<String>,
    inside: Option<String>,
    by: By,
    legend: Option<Provider>,
    plain: bool,
    view: View,
    dump: Option<f32>,
    shot: Option<Shot>,
}

/// The log group the pods of a cluster are logged to where nothing else was said: the one
/// Container Insights writes. A cluster is often known by its ARN, as Amazon's own tool
/// names the context of one; the log group has the cluster's name alone, which the ARN ends
/// with.
fn insights(cluster: &str) -> String {
    let name = cluster.rsplit_once("cluster/").map_or(cluster, |(_, name)| name);
    format!("/aws/containerinsights/{name}/application")
}

impl Plan {
    /// The sources that describe a world, and with them the logs that are read into it.
    fn sources(&self) -> Vec<Box<dyn Source>> {
        let mut sources = self.described();
        let logs = |(thing, path): &(Option<String>, PathBuf)| -> Box<dyn Source> {
            match thing {
                Some(thing) => Box::new(Logs::of(thing, path)),
                None => Box::new(Logs::keyed(path)),
            }
        };
        sources.extend(self.logs.iter().map(logs));
        sources
    }

    /// The one cluster that is shown, by its name in keys: logs are taken to be its pods'
    /// unless it is said otherwise.
    fn cluster(&self) -> Option<&str> {
        match (self.clusters.as_slice(), self.files.is_empty() && self.feeds.is_empty() && self.plain) {
            ([one], _) => Some(one),
            ([], true) => Some("demo"),
            _ => None,
        }
    }

    /// The stretch of time the stores are asked for.
    fn window(&self) -> Window {
        const MILLI: i64 = 1_000_000;
        match self.between {
            (Some(from), Some(to)) => Window::Between(from * MILLI, to * MILLI),
            _ => Window::Last(self.since.unwrap_or(15 * 60_000) * MILLI),
        }
    }

    /// The stores of logs as sources. What is needed to ask one is looked up now: a key, a
    /// variable, a profile. `of` gives the variables of the environment.
    fn lakes(&self, of: &dyn Fn(&str) -> Option<String>) -> Result<Vec<Box<dyn Source>>, String> {
        let mut sources: Vec<Box<dyn Source>> = Vec::new();
        for store in &self.stores {
            let cluster = self.cluster();
            let key = match (&store.key, cluster) {
                (Some(key), _) => key.clone(),
                (None, Some(cluster)) => format!("k8s/{cluster}/pod/{{namespace}}/{{pod}}"),
                (None, None) => return Err("--as is needed: of which cluster's pods are these logs?".into()),
            };
            let key = Template::read(&key).map_err(|error| format!("--as: {error}"))?;
            let mut headers: Vec<(String, String)> = Vec::new();
            if let Some(variable) = &store.auth {
                let kept = of(variable).filter(|kept| !kept.trim().is_empty());
                let kept = kept.ok_or_else(|| format!("--auth: the variable {variable} is not set"))?;
                headers.push(("Authorization".into(), diorama_lake::proof(&kept)));
            }
            // A second store of a kind is told from the first by its number.
            let kind = match store.keeps {
                Keeps::Loki => "loki",
                Keeps::Elastic => "elasticsearch",
                Keeps::CloudWatch => "cloudwatch",
            };
            let before = sources.iter().filter(|source| source.name().starts_with(kind)).count();
            let name = if before == 0 { kind.to_string() } else { format!("{kind} {}", before + 1) };
            let window = self.window();
            let source: Box<dyn Source> = match store.keeps {
                Keeps::Loki => {
                    headers.extend(store.tenant.iter().map(|tenant| ("X-Scope-OrgID".to_string(), tenant.clone())));
                    let all = match &self.namespace {
                        Some(namespace) => format!("{{namespace=\"{namespace}\"}}"),
                        None => "{namespace=~\".+\"}".to_string(),
                    };
                    let select = store.select.clone().unwrap_or(all);
                    Box::new(
                        Follow::new(Loki::new(Http::new(4)?, &store.at, &select, key, headers), window).named(&name),
                    )
                }
                Keeps::Elastic => {
                    let named = store.fields.as_deref().unwrap_or("ecs");
                    let fields = Fields::named(named).ok_or("--fields is ecs or fluent")?;
                    let usual = if named == "ecs" { "logs-*,filebeat-*" } else { "logstash-*,fluent-bit*" };
                    let target = store.select.as_deref().unwrap_or(usual);
                    let mut lake = Elastic::new(Http::new(4)?, &store.at, target, key, fields, headers);
                    if let Some(namespace) = &self.namespace {
                        lake = lake.only("namespace", namespace);
                    }
                    Box::new(Follow::new(lake, window).named(&name))
                }
                Keeps::CloudWatch => {
                    let whose = store.profile.as_deref().ok_or(
                        "--profile is needed: whose keys sign what CloudWatch is asked? a profile of the credentials file, or env",
                    )?;
                    let keys = match whose {
                        "env" => Keys::of_variables(of)?,
                        profile => {
                            let home = of("HOME").unwrap_or_default();
                            let path = of("AWS_SHARED_CREDENTIALS_FILE").unwrap_or(format!("{home}/.aws/credentials"));
                            let file = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
                            Keys::of_profile(&file, profile)?
                        }
                    };
                    let group = match (&store.select, cluster) {
                        (Some(group), _) => group.clone(),
                        (None, Some(cluster)) => insights(cluster),
                        (None, None) => return Err("--select is needed: which log group?".into()),
                    };
                    let lake = CloudWatch::new(Http::new(1)?, &store.at, &group, key, keys)?;
                    Box::new(Follow::new(lake, window).named(&name))
                }
            };
            sources.push(source);
        }
        Ok(sources)
    }

    fn described(&self) -> Vec<Box<dyn Source>> {
        if let Some(provider) = self.legend {
            return vec![Box::new(Legend(provider))];
        }
        let given = !(self.clusters.is_empty() && self.files.is_empty() && self.feeds.is_empty());
        if !given && self.plain {
            return vec![Box::new(Sim::new("demo", self.nodes, self.seed).warmed(self.warm).by(self.by))];
        }
        if !given {
            let smaller = (self.nodes / 3).max(2);
            return vec![
                Box::new(Fixed::new("estate", ESTATE)),
                Box::new(
                    Sim::new("prod", self.nodes, self.seed).warmed(self.warm).by(self.by).inside("net/prod/private"),
                ),
                Box::new(Sim::new("dev", smaller, self.seed + 1).warmed(self.warm).by(self.by).inside("net/dev/apps")),
            ];
        }
        let cluster = |context: &String| -> Box<dyn Source> {
            let (kubeconfig, namespace) = (self.kubeconfig.clone(), self.namespace.clone());
            let (inside, by) = (self.inside.clone(), self.by);
            Box::new(Cluster::new(Options { context: context.clone(), kubeconfig, namespace, inside, by }))
        };
        let file = |path: &PathBuf| -> Box<dyn Source> { Box::new(Lines::new(path)) };
        let feed = |command: &String| -> Box<dyn Source> { Box::new(Pipe::new(command)) };
        self.clusters
            .iter()
            .map(cluster)
            .chain(self.files.iter().map(file))
            .chain(self.feeds.iter().map(feed))
            .collect()
    }
}

fn dump(sources: Vec<Box<dyn Source>>, seconds: f32) -> Result<(), String> {
    let mut feeds = Feeds::start(sources);
    let mut world = World::new();
    let until = Instant::now() + Duration::from_secs_f32(seconds.clamp(0.0, 3600.0));
    while Instant::now() < until {
        feeds.drain(&mut world);
        std::thread::sleep(Duration::from_millis(20));
    }
    feeds.drain(&mut world);
    let kinds = world.kinds().cloned().map(Delta::Kind);
    let entities = world.entities().cloned().map(Delta::Put);
    let relations = world.relations().cloned().map(Delta::Link);
    let mut out = std::io::stdout().lock();
    for delta in kinds.chain(entities).chain(relations) {
        let line = serde_json::to_string(&delta).map_err(|error| error.to_string())?;
        if writeln!(out, "{line}").is_err() {
            return Ok(());
        }
    }
    let failed = |(name, state): &(String, diorama_model::SourceState)| match state {
        diorama_model::SourceState::Failed { reason } => Some(format!("{name}: {reason}")),
        _ => None,
    };
    feeds.states.iter().find_map(failed).map_or(Ok(()), Err)
}

fn number<T: FromStr>(name: &str, value: Option<String>) -> Result<T, String> {
    let value = value.ok_or_else(|| format!("{name} needs a value"))?;
    value.parse().map_err(|_| format!("{name} cannot be {value}"))
}

fn plan(mut words: impl Iterator<Item = String>) -> Result<Option<Plan>, String> {
    let mut plan = Plan {
        nodes: 12,
        seed: 7,
        warm: 0,
        clusters: Vec::new(),
        files: Vec::new(),
        feeds: Vec::new(),
        logs: Vec::new(),
        stores: Vec::new(),
        since: None,
        between: (None, None),
        kubeconfig: None,
        namespace: None,
        inside: None,
        by: By::default(),
        legend: None,
        plain: false,
        view: View::default(),
        dump: None,
        shot: None,
    };
    let mut shot = Shot::new();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--nodes" => plan.nodes = number(&word, words.next())?,
            "--seed" => plan.seed = number(&word, words.next())?,
            "--warm" => plan.warm = number(&word, words.next())?,
            "--kube" => plan.clusters.push(number(&word, words.next())?),
            "--file" => plan.files.push(number::<String>(&word, words.next())?.into()),
            "--feed" => plan.feeds.push(number(&word, words.next())?),
            "--logs" => plan.logs.push((None, number::<String>(&word, words.next())?.into())),
            "--log" => {
                let named: String = number(&word, words.next())?;
                let (thing, path) = named.split_once('=').ok_or("--log is KEY=FILE")?;
                plan.logs.push((Some(thing.to_string()), path.into()));
            }
            "--loki" | "--elastic" | "--cloudwatch" => {
                let keeps = match word.as_str() {
                    "--loki" => Keeps::Loki,
                    "--elastic" => Keeps::Elastic,
                    _ => Keeps::CloudWatch,
                };
                let at: String = number(&word, words.next())?;
                let none = (None, None, None, None, None, None);
                let (select, key, auth, tenant, fields, profile) = none;
                plan.stores.push(Store { keeps, at, select, key, auth, tenant, fields, profile });
            }
            "--select" | "--as" | "--auth" | "--tenant" | "--fields" | "--profile" => {
                let said: String = number(&word, words.next())?;
                let about = format!("{word} follows the store it is about: --loki, --elastic or --cloudwatch");
                let store = plan.stores.last_mut().ok_or(about)?;
                let place = match word.as_str() {
                    "--select" => &mut store.select,
                    "--as" => &mut store.key,
                    "--auth" => &mut store.auth,
                    "--tenant" => &mut store.tenant,
                    "--fields" => &mut store.fields,
                    _ => &mut store.profile,
                };
                *place = Some(said);
            }
            "--since" => {
                let said: String = number(&word, words.next())?;
                let long = length(&said).filter(|long| *long <= FARTHEST);
                plan.since = Some(long.ok_or("--since is a length of time, as 15m, 2h or 1d")?);
            }
            "--from" | "--to" => {
                let said: String = number(&word, words.next())?;
                let at = moment(&said).filter(|at| (0..=FARTHEST).contains(at));
                let at = at.ok_or(format!("{word} is a moment, as 2026-12-29T10:00:00Z"))?;
                match word.as_str() {
                    "--from" => plan.between.0 = Some(at),
                    _ => plan.between.1 = Some(at),
                }
            }
            "--kubeconfig" => plan.kubeconfig = Some(number::<String>(&word, words.next())?.into()),
            "--namespace" => plan.namespace = Some(number(&word, words.next())?),
            "--inside" => plan.inside = Some(number(&word, words.next())?),
            "--by" => {
                plan.by = match words.next().as_deref() {
                    Some("workload") => By::Workload,
                    Some("node") => By::Node,
                    _ => return Err("--by is workload or node".into()),
                }
            }
            "--legend" => {
                let provider = words.next().as_deref().and_then(Provider::named);
                plan.legend = Some(provider.ok_or("--legend is kubernetes, argo, aws or gcp")?);
            }
            "--plain" => plan.plain = true,
            "--view" => {
                let name: String = number(&word, words.next())?;
                plan.view = View::named(&name).ok_or("--view is city or country")?;
            }
            "--dump" => plan.dump = Some(number(&word, words.next())?),
            "--shot" => shot.path = Some(number::<String>(&word, words.next())?.into()),
            "--bench" => shot.bench = number(&word, words.next())?,
            "--size" => {
                let text: String = number(&word, words.next())?;
                let sides =
                    text.split_once('x').and_then(|(wide, tall)| Some([wide.parse().ok()?, tall.parse().ok()?]));
                shot.size =
                    sides.filter(|sides| sides.iter().all(|side| (16..=8192).contains(side))).ok_or("--size is WxH")?;
            }
            "--scale" => shot.scale = number::<f32>(&word, words.next())?.clamp(0.5, 4.0),
            "--frames" => shot.frames = number(&word, words.next())?,
            "--find" => shot.find = Some(number(&word, words.next())?),
            "--dive" => shot.dive = true,
            "--at" => shot.at = Some(number(&word, words.next())?),
            "--search" => shot.search = Some(number(&word, words.next())?),
            "--fold" => shot.fold.push(number(&word, words.next())?),
            "--turn" => shot.turn = Some(number(&word, words.next())?),
            "--tilt" => shot.tilt = Some(number(&word, words.next())?),
            "--zoom" => shot.zoom = number(&word, words.next())?,
            "--wait" => shot.wait = number(&word, words.next())?,
            other => return Err(format!("{other} is not something diorama knows; try --help")),
        }
    }
    match plan.between {
        (Some(from), Some(to)) if to <= from => return Err("--to is later than --from".into()),
        (Some(_), None) | (None, Some(_)) => return Err("--from and --to are given together".into()),
        (Some(_), Some(_)) if plan.since.is_some() => return Err("--since, or --from and --to: not both".into()),
        _ => {}
    }
    shot.view = plan.view;
    plan.shot = (shot.path.is_some() || shot.bench > 0).then_some(shot);
    Ok(Some(plan))
}

fn main() -> ExitCode {
    let plan = match plan(std::env::args().skip(1)) {
        Ok(Some(plan)) => plan,
        Ok(None) => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("diorama: {error}");
            return ExitCode::from(2);
        }
    };
    let mut sources = plan.sources();
    match plan.lakes(&|name| std::env::var(name).ok()) {
        Ok(lakes) => sources.extend(lakes),
        Err(error) => {
            eprintln!("diorama: {error}");
            return ExitCode::from(2);
        }
    }
    let done = match (&plan.shot, plan.dump) {
        (_, Some(seconds)) => dump(sources, seconds),
        (Some(shot), None) => shot::shoot(sources, shot),
        (None, None) => window::run(sources, plan.view),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("diorama: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> impl Iterator<Item = String> {
        line.split_whitespace().map(String::from).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn no_words_mean_the_simulated_estate_in_a_window() {
        let plan = plan(words("")).unwrap().unwrap();
        assert_eq!((plan.nodes, plan.seed, plan.warm), (12, 7, 0));
        assert!(plan.shot.is_none());
        let names: Vec<String> = plan.sources().iter().map(|source| source.name()).collect();
        assert_eq!(names, ["estate", "prod (simulated)", "dev (simulated)"]);
        let alone = super::plan(words("--plain --nodes 5")).unwrap().unwrap();
        let names: Vec<String> = alone.sources().iter().map(|source| source.name()).collect();
        assert_eq!(names, ["demo (simulated)"]);
    }

    #[test]
    fn clusters_are_named_and_replace_the_simulated_one() {
        let plan = plan(words("--kube prod --kube staging --kubeconfig /tmp/k.yaml --namespace shop --dump 2.5"))
            .unwrap()
            .unwrap();
        assert_eq!(plan.clusters, ["prod", "staging"]);
        assert_eq!(plan.kubeconfig.as_deref().and_then(|path| path.to_str()), Some("/tmp/k.yaml"));
        assert_eq!((plan.namespace.as_deref(), plan.dump), (Some("shop"), Some(2.5)));
        assert!(plan.inside.is_none());
        let stood = super::plan(words("--kube dev --inside net/dev/apps")).unwrap().unwrap();
        assert_eq!(stood.inside.as_deref(), Some("net/dev/apps"));
        let names: Vec<String> = plan.sources().iter().map(|source| source.name()).collect();
        assert_eq!(names, ["prod", "staging"]);
        assert_eq!(super::plan(words("--kube")).err().unwrap(), "--kube needs a value");
    }

    #[test]
    fn files_and_programs_are_sources_too() {
        let line =
            ["--file", "examples/bastion/access.jsonl", "--feed", "python3 examples/docker/feed.py", "--kube", "prod"];
        let plan = plan(line.into_iter().map(String::from)).unwrap().unwrap();
        let names: Vec<String> = plan.sources().iter().map(|source| source.name()).collect();
        assert_eq!(names, ["prod", "access.jsonl", "feed.py"]);
    }

    #[test]
    fn a_shot_takes_its_settings() {
        let plan = plan(words("--nodes 40 --shot out/a.png --size 800x600 --find web --dive --zoom 2 --turn 10"))
            .unwrap()
            .unwrap();
        let shot = plan.shot.unwrap();
        assert_eq!(plan.nodes, 40);
        assert_eq!((shot.size, shot.dive, shot.zoom, shot.turn), ([800, 600], true, 2.0, Some(10.0)));
        assert_eq!(shot.find.as_deref(), Some("web"));
        assert_eq!(shot.path.as_deref().and_then(|path| path.to_str()), Some("out/a.png"));
    }

    #[test]
    fn a_bench_draws_frames_and_no_file() {
        let plan = plan(words("--bench 120 --size 1920x1200")).unwrap().unwrap();
        let shot = plan.shot.unwrap();
        assert_eq!((shot.bench, shot.size), (120, [1920, 1200]));
        assert!(shot.path.is_none());
    }

    #[test]
    fn what_is_wrong_is_said() {
        assert!(plan(words("--help")).unwrap().is_none());
        assert_eq!(plan(words("--nodes")).err().unwrap(), "--nodes needs a value");
        assert_eq!(plan(words("--nodes many")).err().unwrap(), "--nodes cannot be many");
        assert_eq!(plan(words("--shot a.png --size 9x9")).err().unwrap(), "--size is WxH");
        assert!(plan(words("--explode")).err().unwrap().contains("--explode"));
    }

    #[test]
    fn the_view_is_named() {
        assert_eq!(plan(words("")).unwrap().unwrap().view, View::City);
        let country = plan(words("--view country --shot /tmp/x.png")).unwrap().unwrap();
        assert_eq!((country.view, country.shot.unwrap().view), (View::Country, View::Country));
        assert!(plan(words("--view town")).is_err_and(|error| error.contains("city or country")));
    }

    #[test]
    fn logs_are_named_with_or_without_the_thing_they_are_of() {
        let plan =
            plan(words("--plain --logs /tmp/all.log --log k8s/demo/pod/shop/api-1=/tmp/api.log")).unwrap().unwrap();
        assert_eq!(plan.logs.len(), 2);
        assert_eq!(plan.logs[0], (None, PathBuf::from("/tmp/all.log")));
        assert_eq!(plan.logs[1], (Some("k8s/demo/pod/shop/api-1".to_string()), PathBuf::from("/tmp/api.log")));
        assert_eq!(plan.sources().len(), 3, "the simulated cluster, and each file of logs beside it");
        assert!(super::plan(words("--log /tmp/api.log")).is_err_and(|error| error.contains("KEY=FILE")));
    }

    #[test]
    fn stores_of_logs_are_named_with_what_is_said_of_each() {
        let line = "--plain --loki http://localhost:3100 --tenant team-a --select {app=\"shop\"} \
                    --elastic https://es.example.com:9200 --fields fluent --auth ES_PROOF \
                    --cloudwatch eu-north-1 --profile env --as k8s/demo/pod/{namespace}/{pod} --since 2h";
        let plan = plan(words(line)).unwrap().unwrap();
        assert_eq!(plan.stores.len(), 3);
        let loki = &plan.stores[0];
        assert_eq!(
            (loki.keeps, loki.at.as_str(), loki.tenant.as_deref()),
            (Keeps::Loki, "http://localhost:3100", Some("team-a"))
        );
        assert_eq!((loki.select.as_deref(), loki.auth.as_deref()), (Some("{app=\"shop\"}"), None));
        let elastic = &plan.stores[1];
        assert_eq!(
            (elastic.keeps, elastic.fields.as_deref(), elastic.auth.as_deref()),
            (Keeps::Elastic, Some("fluent"), Some("ES_PROOF"))
        );
        let cloudwatch = &plan.stores[2];
        assert_eq!(
            (cloudwatch.keeps, cloudwatch.at.as_str(), cloudwatch.profile.as_deref()),
            (Keeps::CloudWatch, "eu-north-1", Some("env"))
        );
        assert_eq!(cloudwatch.key.as_deref(), Some("k8s/demo/pod/{namespace}/{pod}"));
        assert_eq!(plan.window(), Window::Last(7_200_000_000_000));
        // What proves who asks is looked up by name, and each store becomes a source.
        let kept = |name: &str| match name {
            "ES_PROOF" => Some("reader:secret".to_string()),
            "AWS_ACCESS_KEY_ID" => Some("AKIDEXAMPLE".to_string()),
            "AWS_SECRET_ACCESS_KEY" => Some("example".to_string()),
            _ => None,
        };
        let names: Vec<String> = plan.lakes(&kept).unwrap().iter().map(|source| source.name()).collect();
        assert_eq!(names, ["loki", "elasticsearch", "cloudwatch"]);
        assert!(
            plan.lakes(&|_| None).is_err_and(|error| error.contains("ES_PROOF is not set")),
            "a secret that is not there"
        );
        let twice = super::plan(words("--plain --loki http://a:3100 --loki http://b:3100")).unwrap().unwrap();
        let names: Vec<String> = twice.lakes(&|_| None).unwrap().iter().map(|source| source.name()).collect();
        assert_eq!(names, ["loki", "loki 2"]);
        assert_eq!(twice.window(), Window::Last(900_000_000_000), "a quarter of an hour, if nothing is said");
    }

    #[test]
    fn what_a_store_needs_and_is_not_given_is_said() {
        let wrong = |line: &str| super::plan(words(line)).err().unwrap_or_default();
        assert!(wrong("--select logs-*").contains("follows the store it is about"));
        assert!(wrong("--loki").contains("needs a value"));
        assert!(wrong("--loki http://a --since soon").contains("length of time"));
        assert!(wrong("--loki http://a --from yesterday --to 2026-12-29T10:00:00Z").contains("is a moment"));
        assert!(wrong("--loki http://a --from 2026-12-29T10:00:00Z").contains("given together"));
        assert!(wrong("--loki http://a --from 2026-12-29T10:00:00Z --to 2026-12-29T09:00:00Z").contains("later than"));
        assert!(
            wrong("--loki http://a --since 1h --from 2026-12-29T10:00:00Z --to 2026-12-29T11:00:00Z")
                .contains("not both")
        );
        // A moment or a length that does not fit the clock of a store is refused, not wrapped round;
        // and so is a day its month does not have.
        assert!(wrong("--loki http://a --from 2026-12-29T10:00:00Z --to 2300-01-01T00:00:00Z").contains("is a moment"));
        assert!(wrong("--loki http://a --since 110000d").contains("length of time"));
        assert!(wrong("--loki http://a --from 2026-02-30T10:00:00Z --to 2026-03-01T00:00:00Z").contains("is a moment"));
        let still = super::plan(words("--plain --loki http://a --from 2026-12-29T10:00:00Z --to 2026-12-29T11:00:00Z"));
        let still = still.unwrap().unwrap();
        assert_eq!(still.window(), Window::Between(1_798_538_400_000_000_000, 1_798_542_000_000_000_000));
        let built = |line: &str| match super::plan(words(line)).unwrap().unwrap().lakes(&|_| None) {
            Ok(_) => String::new(),
            Err(error) => error,
        };
        // With two simulated clusters, or two real ones, it has to be said whose pods the logs are of.
        assert!(built("--loki http://a").contains("--as is needed"));
        assert!(built("--kube one --kube two --loki http://a").contains("--as is needed"));
        assert_eq!(built("--kube one --loki http://a"), "", "with one cluster they are its");
        assert!(built("--plain --loki http://a --as k8s/{pod").contains("--as: "));
        assert!(built("--plain --elastic http://a --fields beats").contains("ecs or fluent"));
        // Keys are never taken without being named.
        assert!(built("--plain --cloudwatch eu-north-1").contains("--profile is needed"));
        assert!(built("--plain --cloudwatch eu-north-1 --profile env").contains("AWS_ACCESS_KEY_ID"));
        assert!(built("--plain --cloudwatch Europe --profile env").contains("AWS_ACCESS_KEY_ID"));
        // The log group of a cluster's pods is named after the cluster, not after its ARN.
        assert_eq!(super::insights("demo"), "/aws/containerinsights/demo/application");
        assert_eq!(
            super::insights("arn:aws:eks:eu-north-1:123456789012:cluster/demo"),
            "/aws/containerinsights/demo/application"
        );
    }
}
