//! A closed line to our server. Reading and writing go on at the same time:
//! whoever waits for the server does not hold up the one who writes.
use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

#[derive(Clone)]
struct Tls(Arc<Both>);
struct Both { c: Mutex<ClientConnection>, s: TcpStream }
#[allow(deprecated)] // (ring is the one that is easy to build for a phone)
fn conf() -> Arc<ClientConfig> { static C: OnceLock<Arc<ClientConfig>> = OnceLock::new(); C.get_or_init(|| { let r = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() }; Arc::new(ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_root_certificates(r).with_no_client_auth()) }).clone() }
/// The words are those that `link::chat` knows as "try again".
fn why(e: &io::Error) -> String { if e.kind() == io::ErrorKind::InvalidData { "The server cannot prove who it is: the line was not opened".into() } else { "The server is not responding".into() } }
pub fn open(host: &str, port: u16) -> Result<Box<dyn post::Two>, String> {
    let l: Vec<_> = (host, port).to_socket_addrs().map_err(|_| "There is no server with this name, or no network".to_string())?.collect(); let mut s = None; for a in &l { if let Ok(x) = TcpStream::connect_timeout(a, Duration::from_secs(8)) { s = Some(x); break; } } let mut s = s.ok_or("The server is not responding")?;
    let t = Some(Duration::from_secs(60)); let _ = s.set_nodelay(true); let _ = s.set_read_timeout(t); let _ = s.set_write_timeout(t); let mut c = ClientConnection::new(conf(), ServerName::try_from(host.to_string()).map_err(|_| "The server name is not valid")?).map_err(|e| e.to_string())?; while c.is_handshaking() { c.complete_io(&mut s).map_err(|e| why(&e))?; }
    Ok(Box::new(Tls(Arc::new(Both { c: Mutex::new(c), s }))))
}
fn out(c: &mut ClientConnection, mut s: &TcpStream) -> io::Result<()> { while c.wants_write() { c.write_tls(&mut s)?; } Ok(()) }
impl Read for Tls { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { let mut raw = [0; 16384]; loop {
    match self.0.c.lock().unwrap().reader().read(b) { Err(e) if e.kind() == io::ErrorKind::WouldBlock => {} r => return r }
    let n = (&self.0.s).read(&mut raw)?; if n == 0 { return Err(io::ErrorKind::UnexpectedEof.into()); } let mut p = &raw[..n]; let mut c = self.0.c.lock().unwrap(); while !p.is_empty() { c.read_tls(&mut p)?; c.process_new_packets().map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?; } out(&mut c, &self.0.s)?;
} } }
impl Write for Tls { fn write(&mut self, b: &[u8]) -> io::Result<usize> { let mut c = self.0.c.lock().unwrap(); let n = c.writer().write(b)?; out(&mut c, &self.0.s)?; Ok(n) } fn flush(&mut self) -> io::Result<()> { out(&mut self.0.c.lock().unwrap(), &self.0.s) } }
impl post::Two for Tls { fn halves(&self, most: Duration) -> io::Result<(Box<dyn Read + Send>, Box<dyn Write + Send>)> { self.0.s.set_read_timeout(Some(most))?; Ok((Box::new(self.clone()), Box::new(self.clone()))) } }
impl Drop for Both { fn drop(&mut self) { let _ = self.s.shutdown(std::net::Shutdown::Both); } }
