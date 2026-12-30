//! A server on this machine, for the tests: it takes calls off a socket, gives each to
//! whatever answers calls, and writes the answer back. It speaks as much HTTP as the wire
//! under test needs heard.

use diorama_lake::{Answer, Call, Wire};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

fn method(name: &str) -> &'static str {
    match name {
        "POST" => "POST",
        "DELETE" => "DELETE",
        _ => "GET",
    }
}

fn talk(stream: TcpStream, answers: &(dyn Fn(&Call) -> Answer + Send + Sync)) -> Option<()> {
    let mut input = BufReader::new(stream.try_clone().ok()?);
    let mut output = stream;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return Some(());
        }
        let mut words = line.split_whitespace();
        let (name, path) = (words.next()?.to_string(), words.next()?.to_string());
        let (mut headers, mut length) = (Vec::new(), 0);
        loop {
            let mut header = String::new();
            input.read_line(&mut header).ok()?;
            let Some((name, value)) = header.trim_end().split_once(':') else {
                break;
            };
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().ok()?;
            }
            headers.push((name.trim().to_string(), value.trim().to_string()));
        }
        let mut body = vec![0; length];
        input.read_exact(&mut body).ok()?;
        let call = Call {
            method: method(&name),
            url: format!("http://served{path}"),
            headers,
            body: String::from_utf8_lossy(&body).into_owned(),
        };
        let answer = answers(&call);
        let moved = if answer.status == 302 { "Location: http://127.0.0.1:9/elsewhere\r\n" } else { "" };
        let head = format!(
            "HTTP/1.1 {} said\r\nContent-Type: application/json\r\n{moved}Content-Length: {}\r\n\r\n",
            answer.status,
            answer.body.len()
        );
        output.write_all(head.as_bytes()).ok()?;
        output.write_all(answer.body.as_bytes()).ok()?;
        output.flush().ok()?;
    }
}

/// Serves what answers calls on a port of this machine, and gives the address. Calls that
/// come at the same time are answered at the same time. The server lives as long as the
/// test does.
pub fn serve(answers: Arc<dyn Fn(&Call) -> Answer + Send + Sync>) -> String {
    serve_on(0, answers)
}

/// The same on a port that is named; nought is any port that is free.
pub fn serve_on(port: u16, answers: Arc<dyn Fn(&Call) -> Answer + Send + Sync>) -> String {
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("a port on this machine");
    let address = format!("http://{}", listener.local_addr().expect("its address"));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let answers = answers.clone();
            std::thread::spawn(move || talk(stream, &*answers));
        }
    });
    address
}

/// Serves a store made up for the tests: what answers calls as a wire does, one at a time.
pub fn serve_wire<W: Wire + 'static>(wire: Arc<Mutex<W>>) -> String {
    serve(Arc::new(move |call: &Call| {
        let answered = wire.lock().ok().and_then(|mut wire| wire.send(vec![call.clone()]).pop());
        answered.and_then(Result::ok).unwrap_or(Answer { status: 500, body: "the made-up store broke".into() })
    }))
}
