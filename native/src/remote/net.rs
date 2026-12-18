//! Sessions have an ephemeral port, a single TLS identity and a bounded input queue.
//! No API settings are reachable from this thread.
use super::{relay::Tunnel, seal::Channel};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Request, State,
    },
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use hyper_util::{rt::TokioIo, service::TowerToHyperService};
use serde::Deserialize;
use std::{
    env,
    net::{Ipv4Addr, TcpListener},
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
use tokio::sync::{oneshot, watch, Semaphore};
use tokio::time::timeout;
use tokio_rustls::{
    rustls::{
        self,
        pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer},
    },
    TlsAcceptor,
};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Command {
    Ask { segment: u64, request: Uuid },
    Cancel { turn: Uuid },
    Start { stream: u32 },
    Stop { stream: u32 },
    Leave,
    Ping,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    pub invite: Option<Uuid>,
    pub resume: Uuid,
}

pub struct Peer {
    pub binding: Option<[u8; 32]>,
    pub code: Option<String>,
    pub id: Uuid,
    pub out: watch::Sender<Option<Arc<str>>>,
}
pub enum Event {
    Connect(Peer, Hello),
    Control(Uuid, Command),
    Pcm(Uuid, axum::body::Bytes, Instant),
}
pub struct Server {
    pub host: String,
    pub rx: mpsc::Receiver<Event>,
    shutdown: Option<oneshot::Sender<Option<Tunnel>>>,
    relay: Option<Tunnel>,
}
#[derive(Clone)]
struct App {
    wan: bool,
    tx: mpsc::SyncSender<Event>,
    host: String,
    limits: Arc<Semaphore>,
    ctx: eframe::egui::Context,
}

// A single self-contained download avoids opening four more relay connections
// for every scan, and never fetches a module after microphone access starts.
fn page(relay: bool) -> Response {
    let html = include_str!("web/index.html");
    if !relay {
        return axum::response::Html(html).into_response();
    }
    let nonce = Uuid::new_v4().simple().to_string();
    let text=html.replace(r#"<link rel="stylesheet" href="style.css">"#,
        &format!(r#"<style nonce="{nonce}">{}</style>"#,include_str!("web/style.css")))
        .replace(r#"<script src="/seal.js"></script>"#,
        &format!(r#"<script id="audio-module" type="text/plain">{}</script><script nonce="{nonce}">{}</script>"#,
        include_str!("web/frames.js"),include_str!("web/seal.js")))
        .replace(r#"<script src="/app.js"></script>"#,
        &format!(r#"<script nonce="{nonce}">{}</script>"#,include_str!("web/app.js")));
    let mut response = axum::response::Html(text).into_response();
    response.extensions_mut().insert(PageNonce(nonce));
    response
}
#[derive(Clone)]
struct PageNonce(String);

async fn checked(State(app): State<App>, req: Request, next: Next) -> Response {
    if req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        != Some(&app.host)
        || req.uri().query().is_some()
        || req.headers().get_all(header::HOST).iter().count() != 1
        || req
            .headers()
            .get_all("x-forwarded-host")
            .iter()
            .any(|v| !app.wan || v.as_bytes() != app.host.as_bytes())
        || req
            .headers()
            .get_all("x-forwarded-proto")
            .iter()
            .any(|v| v != "https")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    let nonce = response.extensions_mut().remove::<PageNonce>();
    let h = response.headers_mut();
    h.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    h.insert(
        "referrer-policy",
        header::HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        "x-content-type-options",
        header::HeaderValue::from_static("nosniff"),
    );
    h.insert(
        "permissions-policy",
        header::HeaderValue::from_static("microphone=(self), camera=(), geolocation=()"),
    );
    let assets = match nonce {
        Some(PageNonce(n)) => {
            format!("script-src 'nonce-{n}' blob:; style-src 'nonce-{n}'; worker-src blob:")
        }
        None => "script-src 'self'; style-src 'self'; worker-src 'self'".to_owned(),
    };
    let csp=format!("default-src 'none'; {assets}; connect-src wss://{}; frame-ancestors 'none'; form-action 'none'; base-uri 'none'",app.host);
    h.insert(
        "content-security-policy",
        header::HeaderValue::from_str(&csp).unwrap(),
    );
    response
}

async fn upgrade(State(state): State<App>, headers: HeaderMap, ws: WebSocketUpgrade) -> Response {
    let origin = format!("https://{}", state.host);
    if headers.get(header::ORIGIN).and_then(|x| x.to_str().ok()) != Some(&origin)
        || headers.get_all(header::ORIGIN).iter().count() != 1
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(permit) = state.limits.clone().try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    ws.max_frame_size(4096)
        .max_message_size(4096)
        .on_upgrade(move |socket| async move {
            let _permit = permit;
            session(socket, state).await
        })
}

fn encode(channel: &mut Option<Channel>, text: &str) -> Result<Message, ()> {
    match channel {
        Some(c) => c.text(text),
        None => Ok(Message::text(text.to_owned())),
    }
}
async fn session(mut ws: WebSocket, app: App) {
    let (mut channel, code, line) = if app.wan {
        let Ok(exchange) = Channel::handshake() else {
            return;
        };
        let intro = Message::Binary(exchange.public_key().into());
        if !matches!(
            timeout(Duration::from_secs(3), ws.send(intro)).await,
            Ok(Ok(()))
        ) {
            return;
        }
        let Ok(Some(Ok(Message::Binary(key)))) = timeout(Duration::from_secs(8), ws.recv()).await
        else {
            return;
        };
        let Ok((mut channel, code)) = exchange.finish(&key) else {
            return;
        };
        let Ok(Some(Ok(Message::Binary(frame)))) = timeout(Duration::from_secs(8), ws.recv()).await
        else {
            return;
        };
        let Ok(Message::Text(line)) = channel.open(&frame) else {
            return;
        };
        (Some(channel), Some(code), line)
    } else {
        let Ok(Some(Ok(Message::Text(line)))) = timeout(Duration::from_secs(4), ws.recv()).await
        else {
            return;
        };
        (None, None, line)
    };
    let binding = channel.as_ref().map(Channel::binding);
    let Ok(hello) = serde_json::from_str::<Hello>(&line) else {
        return;
    };
    let id = Uuid::new_v4();
    let (out, mut snapshot) = watch::channel(None);
    if app
        .tx
        .try_send(Event::Connect(
            Peer {
                id,
                out,
                code,
                binding,
            },
            hello,
        ))
        .is_err()
    {
        return;
    }
    app.ctx.request_repaint();
    let mut last = Instant::now();
    let mut window = last;
    let (mut cmds, mut frames) = (0, 0);
    let mut timer = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            changed=snapshot.changed()=>{
                if changed.is_err(){break}
                let current=snapshot.borrow_and_update().clone();
                if let Some(body)=current {
                    let Ok(frame)=encode(&mut channel,&body) else{break};
                    if !matches!(timeout(Duration::from_secs(4),ws.send(frame)).await,Ok(Ok(()))){break}
                }
            }
            msg=ws.recv()=>{
                last=Instant::now();
                if window.elapsed()>=Duration::from_secs(1){window=last;cmds=0;frames=0;}
                let msg=match (channel.as_mut(),msg) {
                    (Some(c),Some(Ok(Message::Binary(bytes))))=>match c.open(&bytes) {
                        Ok(m)=>Some(Ok(m)),
                        Err(())=>break,
                    },
                    (Some(_),Some(Ok(Message::Text(_))))=>break,
                    (_,other)=>other,
                };
                let event=match msg{
                    Some(Ok(Message::Text(line)))=>{
                        cmds+=1;
                        if cmds>16{break}
                        let Ok(command)=serde_json::from_str::<Command>(&line) else{break};
                        if matches!(command,Command::Ping){
                            let Ok(frame)=encode(&mut channel,r#"{"type":"pong"}"#) else{break};
                            if !matches!(timeout(Duration::from_secs(2),ws.send(frame)).await, Ok(Ok(()))){break}
                            continue
                        }
                        Event::Control(id,command)
                    }
                    Some(Ok(Message::Binary(data)))=>{
                        frames+=1;
                        if frames>80||data.len()>3860{break}
                        Event::Pcm(id,data,last)
                    }
                    Some(Ok(Message::Pong(_)|Message::Ping(_)))=>continue,
                    _=>break,
                };
                if app.tx.try_send(event).is_err(){break}
                app.ctx.request_repaint();
            }
            _=timer.tick()=>if last.elapsed()>Duration::from_secs(8){break},
        }
    }
    drop(snapshot);
    app.ctx.request_repaint();
    let _ = timeout(Duration::from_millis(300), ws.send(Message::Close(None))).await;
}

fn identity(ip: Ipv4Addr) -> Result<rustls::ServerConfig, ()> {
    let (certs, key) = match (env::var_os("MC_REMOTE_CERT"), env::var_os("MC_REMOTE_KEY")) {
        (Some(cert), Some(key)) => {
            let chain = CertificateDer::pem_file_iter(cert)
                .map_err(|_| ())?
                .take(8)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| ())?;
            (chain, PrivateKeyDer::from_pem_file(key).map_err(|_| ())?)
        }
        (None, None) if ip.is_loopback() => {
            let pair = rcgen::generate_simple_self_signed(vec!["localhost".into(), ip.to_string()])
                .map_err(|_| ())?;
            (
                vec![pair.cert.der().clone()],
                PrivateKeyDer::Pkcs8(pair.key_pair.serialize_der().into()),
            )
        }
        _ => return Err(()),
    };
    build_tls(certs, key)
}
pub(super) fn build_tls(
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
) -> Result<rustls::ServerConfig, ()> {
    rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|_| ())?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|_| ())
}
enum Link {
    Local(TlsAcceptor),
    Relay(Tunnel),
}

async fn serve<S>(stream: S, router: Router)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin + 'static,
{
    let http = hyper::server::conn::http1::Builder::new()
        .max_buf_size(16384)
        .serve_connection(TokioIo::new(stream), TowerToHyperService::new(router))
        .with_upgrades();
    let _ = timeout(Duration::from_secs(8), http).await;
}
impl Drop for Server {
    fn drop(&mut self) {
        // The network task can still flush the final encrypted revocation.
        if let Some(stop) = self.shutdown.take() {
            let _ = stop.send(self.relay.take());
        }
    }
}
impl Server {
    pub fn start(ctx: &eframe::egui::Context) -> Result<Self, ()> {
        // No discovery, wildcard listener, public route or automatic firewall exceptions.
        let ip = match env::var("MC_REMOTE_BIND") {
            Ok(addr) => addr.parse::<Ipv4Addr>().map_err(|_| ())?,
            Err(_) => Ipv4Addr::LOCALHOST,
        };
        if !(ip.is_loopback() || ip.is_private()) {
            return Err(());
        }
        Self::listen(ctx, ip, Arc::new(identity(ip)?))
    }
    pub(super) fn trial(ctx: &eframe::egui::Context, t: &super::lan::Trial) -> Result<Self, ()> {
        if !t.ip.is_private() || t.expires <= Instant::now() {
            return Err(());
        }
        Self::listen(ctx, t.ip, t.tls.clone())
    }
    fn listen(
        ctx: &eframe::egui::Context,
        ip: Ipv4Addr,
        tls: Arc<rustls::ServerConfig>,
    ) -> Result<Self, ()> {
        let tcp = TcpListener::bind((ip, 0)).map_err(|_| ())?;
        let host = tcp.local_addr().map_err(|_| ())?.to_string();
        Self::run(ctx, tcp, host, Link::Local(TlsAcceptor::from(tls)))
    }
    pub(super) fn is_relay(&self) -> bool {
        self.relay.is_some()
    }
    pub(super) fn alive(&mut self) -> bool {
        self.relay.as_mut().is_none_or(Tunnel::alive)
    }
    pub(super) fn link(&self, id: Uuid) -> String {
        if self.is_relay() {
            format!("https://{}/pair/{id}", self.host)
        } else {
            format!("https://{}/#{id}", self.host)
        }
    }
    pub(super) fn relay(
        ctx: &eframe::egui::Context,
        tcp: TcpListener,
        host: String,
        tunnel: Tunnel,
    ) -> Result<Self, ()> {
        if !tcp.local_addr().map_err(|_| ())?.ip().is_loopback() {
            return Err(());
        }
        Self::run(ctx, tcp, host, Link::Relay(tunnel))
    }
    fn run(
        ctx: &eframe::egui::Context,
        tcp: TcpListener,
        host: String,
        link: Link,
    ) -> Result<Self, ()> {
        tcp.set_nonblocking(true).map_err(|_| ())?;
        let (acceptor, relay) = match link {
            Link::Local(a) => (Some(a), None),
            Link::Relay(t) => (None, Some(t)),
        };
        let (tx, rx) = mpsc::sync_channel(48);
        let (shutdown, mut stopped) = oneshot::channel();
        let state = App {
            wan: relay.is_some(),
            tx,
            host: host.clone(),
            ctx: ctx.clone(),
            limits: Arc::new(Semaphore::new(4)),
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| ())?;
        std::thread::Builder::new()
            .name("remote-web".into())
            .spawn(move || {
                runtime.block_on(async move {
                    let Ok(listener) = tokio::net::TcpListener::from_std(tcp) else {
                        return;
                    };
                    let router = Router::new()
                        .route(
                            "/",
                            get(|State(app):State<App>| async move {if app.wan {StatusCode::NOT_FOUND.into_response()}else{page(false)}}),
                        )
                        .route("/pair/{invite}",
                            get(|State(app):State<App>, axum::extract::Path(path):axum::extract::Path<String>|async move{
                                if app.wan && Uuid::parse_str(&path).is_ok(){page(true)}else{StatusCode::NOT_FOUND.into_response()}
                            }),
                        )
                        .route(
                            "/style.css",
                            get(|| async {
                                (
                                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                                    include_str!("web/style.css"),
                                )
                            }),
                        )
                        .route(
                            "/app.js",
                            get(|| async {
                                (
                                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                                    include_str!("web/app.js"),
                                )
                            }),
                        )
                        .route(
                            "/frames.js",
                            get(|| async {
                                (
                                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                                    include_str!("web/frames.js"),
                                )
                            }),
                        )
                        .route(
                            "/seal.js",
                            get(|| async {
                                (
                                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                                    include_str!("web/seal.js"),
                                )
                            }),
                        )
                        .route("/link", get(upgrade))
                        .layer(middleware::from_fn_with_state(state.clone(), checked))
                        .with_state(state);
                    let limit = Arc::new(Semaphore::new(12));
                    let relay = loop {
                        let Ok((tcp, _)) =
                            (tokio::select! { result=&mut stopped=>break result.ok().flatten(),r=listener.accept()=>r })
                        else {
                            break None;
                        };
                        let Ok(permit) = limit.clone().try_acquire_owned() else {
                            continue;
                        };
                        let tls = acceptor.clone();
                        let router = router.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            match tls {
                                Some(tls) => {
                                    if let Ok(Ok(stream)) =
                                        timeout(Duration::from_secs(4), tls.accept(tcp)).await
                                    {
                                        serve(stream, router).await;
                                    }
                                }
                                None => serve(tcp, router).await,
                            }
                        });
                    };
                    // Stop accepting requests now. Keep the port reserved until the
                    // reverse tunnel shuts down, so it can never forward to a new owner.
                    if let Some(tunnel) = relay {
                        tokio::time::sleep(Duration::from_millis(900)).await;
                        drop(tunnel);
                        drop(listener);
                    } else {
                        drop(listener);
                        tokio::time::sleep(Duration::from_millis(160)).await;
                    }
                });
            })
            .map_err(|_| ())?;
        Ok(Self {
            host,
            rx,
            shutdown: Some(shutdown),
            relay,
        })
    }
}
