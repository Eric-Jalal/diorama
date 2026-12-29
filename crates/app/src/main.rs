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
use diorama_layout::View;
use diorama_model::{Delta, Source, World};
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
    let sources = plan.sources();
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
}
