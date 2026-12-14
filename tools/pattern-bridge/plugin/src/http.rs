use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn post(host: &str, port: u16, token: &str, body: &str) -> Result<(), String> {
    post_to(host, port, token, "/api/pattern", body)
}

pub fn post_to(host: &str, port: u16, token: &str, path: &str, body: &str) -> Result<(), String> {
    let addr = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("resolve {host}:{port}: {e}"))?
        .next()
        .ok_or_else(|| format!("no address for {host}:{port}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800))
        .map_err(|e| format!("connect {addr}: {e}"))?;
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));

    let mut request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n",
        body.len()
    );
    if !token.is_empty() {
        request.push_str(&format!("X-Bridge-Token: {token}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);

    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("write: {e}"))?;
    let _ = stream.shutdown(std::net::Shutdown::Write);

    let mut response = [0u8; 512];
    let read = stream.read(&mut response).unwrap_or(0);
    let status = String::from_utf8_lossy(&response[..read]);
    let line = status.lines().next().unwrap_or("");
    if line.contains(" 200") || line.contains(" 204") {
        Ok(())
    } else if read == 0 {
        // Some minimal bridges close without a response; treat an empty reply
        // as success only if the write succeeded and the caller will heartbeat.
        Ok(())
    } else {
        Err(format!("bridge replied: {line}"))
    }
}

#[cfg(test)]
mod tests {
    use super::{json_escape, post_to};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn escapes_json() {
        assert_eq!(json_escape("a\"b\\c\n"), "a\\\"b\\\\c\\n");
    }

    #[test]
    fn posts_to_a_local_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap();
            let request = String::from_utf8_lossy(&buf[..n]);
            assert!(request.starts_with("POST /api/game HTTP/1.1"));
            assert!(request.contains("X-Bridge-Token: t"));
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
        });
        post_to("127.0.0.1", port, "t", "/api/game", "{\"available\":true}").unwrap();
        handle.join().unwrap();
    }
}
