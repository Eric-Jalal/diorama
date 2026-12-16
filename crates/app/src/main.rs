mod app;
mod camera;
mod feeds;
mod hud;
mod shot;
mod stage;
mod window;

use diorama_kube::Sim;
use diorama_model::Source;
use shot::Shot;
use std::process::ExitCode;
use std::str::FromStr;

const HELP: &str = "\
diorama: a cluster mapped into space

  diorama                      a simulated cluster, in a window
    --nodes N                  how many nodes it has (12)
    --seed N                   which story it tells (7)
    --warm N                   steps of trouble before it is shown (0)

  --shot FILE.png              draw one frame to a file instead of opening a window
    --size WxH                 its size in pixels (2400x1500)
    --scale S                  the size of text and lines (2)
    --frames N                 frames to let things settle (90)
    --find TEXT                select the first thing that matches
    --dive                     and open it
    --search TEXT              leave the search open with this typed
    --turn DEG --tilt DEG      where the camera stands (34, 41)
    --zoom X                   how much closer than the whole view (1)
";

struct Plan {
    nodes: usize,
    seed: u64,
    warm: usize,
    shot: Option<Shot>,
}

fn number<T: FromStr>(name: &str, value: Option<String>) -> Result<T, String> {
    let value = value.ok_or_else(|| format!("{name} needs a value"))?;
    value.parse().map_err(|_| format!("{name} cannot be {value}"))
}

fn plan(mut words: impl Iterator<Item = String>) -> Result<Option<Plan>, String> {
    let mut plan = Plan { nodes: 12, seed: 7, warm: 0, shot: None };
    let mut shot = Shot::to("diorama.png".into());
    let mut shooting = false;
    while let Some(word) = words.next() {
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--nodes" => plan.nodes = number(&word, words.next())?,
            "--seed" => plan.seed = number(&word, words.next())?,
            "--warm" => plan.warm = number(&word, words.next())?,
            "--shot" => {
                shot.path = number::<String>(&word, words.next())?.into();
                shooting = true;
            }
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
            "--search" => shot.search = Some(number(&word, words.next())?),
            "--turn" => shot.turn = Some(number(&word, words.next())?),
            "--tilt" => shot.tilt = Some(number(&word, words.next())?),
            "--zoom" => shot.zoom = number(&word, words.next())?,
            other => return Err(format!("{other} is not something diorama knows; try --help")),
        }
    }
    plan.shot = shooting.then_some(shot);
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
    let sources: Vec<Box<dyn Source>> = vec![Box::new(Sim::new("demo", plan.nodes, plan.seed).warmed(plan.warm))];
    let done = match &plan.shot {
        Some(shot) => shot::shoot(sources, shot),
        None => window::run(sources),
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
    fn no_words_mean_the_simulated_cluster_in_a_window() {
        let plan = plan(words("")).unwrap().unwrap();
        assert_eq!((plan.nodes, plan.seed, plan.warm), (12, 7, 0));
        assert!(plan.shot.is_none());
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
        assert_eq!(shot.path.to_str(), Some("out/a.png"));
    }

    #[test]
    fn what_is_wrong_is_said() {
        assert!(plan(words("--help")).unwrap().is_none());
        assert_eq!(plan(words("--nodes")).err().unwrap(), "--nodes needs a value");
        assert_eq!(plan(words("--nodes many")).err().unwrap(), "--nodes cannot be many");
        assert_eq!(plan(words("--shot a.png --size 9x9")).err().unwrap(), "--size is WxH");
        assert!(plan(words("--explode")).err().unwrap().contains("--explode"));
    }
}
