use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{Receiver, Sender, channel, sync_channel};

const STDERR_LIMIT: u64 = 1_048_576;

pub(crate) struct WriteRequest {
    pub(crate) bytes: Vec<u8>,
    pub(crate) completion: Sender<Result<(), String>>,
}

pub(crate) fn read_responses(
    output: std::process::ChildStdout,
) -> Receiver<Result<String, String>> {
    let (sender, receiver) = sync_channel(4);
    std::thread::spawn(move || {
        let mut reader = BufReader::new(output);
        loop {
            let mut line = String::new();
            let result = reader.by_ref().take(1_048_577).read_line(&mut line);
            let response = match result {
                Ok(0) => break,
                Ok(length) if length > 1_048_576 => {
                    Err("SEE-PROTOCOL: oversized response".to_owned())
                }
                Ok(_) => Ok(line),
                Err(error) => Err(error.to_string()),
            };
            if sender.send(response).is_err() {
                break;
            }
        }
    });
    receiver
}

pub(crate) fn read_errors(mut stderr: std::process::ChildStderr) -> Receiver<String> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let outcome = stderr.by_ref().take(STDERR_LIMIT).read_to_string(&mut text);
        if let Err(error) = outcome {
            text.push_str(&error.to_string());
        }
        let _drained = std::io::copy(&mut stderr, &mut std::io::sink());
        let _sent = sender.send(text);
    });
    receiver
}

pub(crate) fn write_requests(mut input: std::process::ChildStdin) -> Sender<WriteRequest> {
    let (sender, receiver) = channel::<WriteRequest>();
    std::thread::spawn(move || {
        for request in receiver {
            let result = input
                .write_all(&request.bytes)
                .and_then(|_| input.write_all(b"\n"))
                .and_then(|_| input.flush())
                .map_err(|error| error.to_string());
            if request.completion.send(result).is_err() {
                break;
            }
        }
    });
    sender
}
