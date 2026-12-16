use std::process::Command;

#[test]
fn the_program_draws_the_simulated_cluster_to_a_file() {
    let file = std::env::temp_dir().join(format!("diorama-shot-{}.png", std::process::id()));
    let run = Command::new(env!("CARGO_BIN_EXE_diorama"))
        .args([
            "--nodes", "4", "--warm", "30", "--find", "api", "--size", "640x400", "--scale", "1", "--frames", "20",
            "--shot",
        ])
        .arg(&file)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stderr);
    if said.contains("no graphics adapter") {
        eprintln!("no graphics adapter here; nothing drawn");
        return;
    }
    assert!(run.status.success(), "{said}");
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&file).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!((info.width, info.height), (640, 400));
    let mut colours: Vec<&[u8]> = pixels.chunks(4).collect();
    colours.sort_unstable();
    colours.dedup();
    assert!(colours.len() > 500, "only {} colours in the picture", colours.len());
    let lime = pixels.chunks(4).filter(|pixel| pixel[0] > 180 && pixel[1] > 220 && pixel[2] < 90).count();
    assert!(lime > 30, "what was found is marked: {lime} lime pixels");
}

#[test]
fn the_program_says_what_it_does_not_understand() {
    let run = Command::new(env!("CARGO_BIN_EXE_diorama")).arg("--sideways").output().unwrap();
    assert_eq!(run.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&run.stderr).contains("--sideways"));
    let help = Command::new(env!("CARGO_BIN_EXE_diorama")).arg("--help").output().unwrap();
    assert!(help.status.success() && String::from_utf8_lossy(&help.stdout).contains("--shot"));
    let nothing = Command::new(env!("CARGO_BIN_EXE_diorama"))
        .args(["--find", "no-such-thing", "--shot", "x.png"])
        .output()
        .unwrap();
    assert!(!nothing.status.success());
    assert!(String::from_utf8_lossy(&nothing.stderr).contains("nothing is called no-such-thing"));
}
