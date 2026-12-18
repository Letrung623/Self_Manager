use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use rand::RngExt;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
    fn local_offset_secs(&self) -> i32;

    fn local_datetime(&self) -> DateTime<FixedOffset> {
        let offset = FixedOffset::east_opt(self.local_offset_secs())
            .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
        let dt = DateTime::<Utc>::from_timestamp_millis(self.now_ms())
            .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).unwrap());
        dt.with_timezone(&offset)
    }

    fn today(&self) -> NaiveDate {
        self.local_datetime().date_naive()
    }

    fn today_str(&self) -> String {
        self.today().format("%Y-%m-%d").to_string()
    }

    fn date_of_ms(&self, utc_ms: i64) -> NaiveDate {
        let offset = FixedOffset::east_opt(self.local_offset_secs())
            .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
        let dt = DateTime::<Utc>::from_timestamp_millis(utc_ms)
            .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).unwrap());
        dt.with_timezone(&offset).date_naive()
    }

    fn date_str_of_ms(&self, utc_ms: i64) -> String {
        self.date_of_ms(utc_ms).format("%Y-%m-%d").to_string()
    }

    fn midnight_ms(&self, date: NaiveDate) -> i64 {
        let offset = FixedOffset::east_opt(self.local_offset_secs())
            .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
        let naive = NaiveDateTime::new(date, NaiveTime::from_hms_opt(0, 0, 0).unwrap());
        offset
            .from_local_datetime(&naive)
            .earliest()
            .unwrap_or_else(|| offset.from_utc_datetime(&naive))
            .timestamp_millis()
    }
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        Utc::now().timestamp_millis()
    }

    fn local_offset_secs(&self) -> i32 {
        Local::now().offset().local_minus_utc()
    }
}

#[derive(Debug, Clone)]
pub struct FakeClock {
    now_ms: Arc<AtomicI64>,
    offset_secs: i32,
}

impl FakeClock {
    pub fn new(now_ms: i64, offset_secs: i32) -> Self {
        Self {
            now_ms: Arc::new(AtomicI64::new(now_ms)),
            offset_secs,
        }
    }

    /// Wed 16/12/2026 13:00 local (+07:00)
    pub fn spec_default() -> Self {
        let offset = 7 * 3600;
        let fixed = FixedOffset::east_opt(offset).unwrap();
        let dt = fixed
            .with_ymd_and_hms(2026, 12, 16, 13, 0, 0)
            .single()
            .unwrap();
        Self::new(dt.timestamp_millis(), offset)
    }

    pub fn set_ms(&self, ms: i64) {
        self.now_ms.store(ms, Ordering::SeqCst);
    }

    pub fn advance_ms(&self, delta_ms: i64) {
        self.now_ms.fetch_add(delta_ms, Ordering::SeqCst);
    }

    pub fn set_local(&self, y: i32, m: u32, d: u32, hh: u32, mm: u32, ss: u32) {
        let fixed = FixedOffset::east_opt(self.offset_secs).unwrap();
        let dt = fixed
            .with_ymd_and_hms(y, m, d, hh, mm, ss)
            .single()
            .unwrap();
        self.set_ms(dt.timestamp_millis());
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> i64 {
        self.now_ms.load(Ordering::SeqCst)
    }

    fn local_offset_secs(&self) -> i32 {
        self.offset_secs
    }
}

pub trait RandomSource: Send + Sync {
    fn fill_bytes(&self, dest: &mut [u8]);
    fn gen_range_usize(&self, upper_exclusive: usize) -> usize;
    fn new_uuid_v7(&self, now_ms: i64) -> String;
}

pub struct OsRandom;

impl RandomSource for OsRandom {
    fn fill_bytes(&self, dest: &mut [u8]) {
        rand::rng().fill(dest);
    }

    fn gen_range_usize(&self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            return 0;
        }
        rand::rng().random_range(0..upper_exclusive)
    }

    fn new_uuid_v7(&self, now_ms: i64) -> String {
        let secs = (now_ms.max(0) as u64) / 1000;
        let nanos = ((now_ms.max(0) as u64) % 1000) * 1_000_000;
        let ts = uuid::Timestamp::from_unix(uuid::NoContext, secs, nanos as u32);
        uuid::Uuid::new_v7(ts).to_string()
    }
}

#[derive(Debug, Clone)]
pub struct FakeRandom {
    counter: Arc<AtomicU64>,
}

impl FakeRandom {
    pub fn new(seed: u64) -> Self {
        Self {
            counter: Arc::new(AtomicU64::new(seed)),
        }
    }
}

impl RandomSource for FakeRandom {
    fn fill_bytes(&self, dest: &mut [u8]) {
        for b in dest.iter_mut() {
            let v = self.counter.fetch_add(1, Ordering::SeqCst);
            *b = ((v.wrapping_mul(6364136223846793005).wrapping_add(1)) >> 32) as u8;
        }
    }

    fn gen_range_usize(&self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            return 0;
        }
        let v = self.counter.fetch_add(1, Ordering::SeqCst) as usize;
        v % upper_exclusive
    }

    fn new_uuid_v7(&self, now_ms: i64) -> String {
        let seq = self.counter.fetch_add(1, Ordering::SeqCst);
        let mut bytes = [0u8; 16];
        let ts = now_ms.max(0) as u64;
        bytes[0] = ((ts >> 40) & 0xff) as u8;
        bytes[1] = ((ts >> 32) & 0xff) as u8;
        bytes[2] = ((ts >> 24) & 0xff) as u8;
        bytes[3] = ((ts >> 16) & 0xff) as u8;
        bytes[4] = ((ts >> 8) & 0xff) as u8;
        bytes[5] = (ts & 0xff) as u8;
        bytes[6] = 0x70 | (((seq >> 8) & 0x0f) as u8);
        bytes[7] = (seq & 0xff) as u8;
        bytes[8] = 0x80;
        bytes[9..16].copy_from_slice(&seq.to_be_bytes()[1..8]);
        uuid::Uuid::from_bytes(bytes).to_string()
    }
}

pub trait Alarm: Send + Sync {
    fn schedule_phase_ends(&self, ends_at_ms: &[i64]);
    fn cancel_all(&self);
    fn ring_and_notify(&self, title: &str, body: &str);
    fn is_ready(&self) -> bool;
}

#[derive(Default)]
pub struct FakeAlarm {
    pub scheduled: Mutex<Vec<i64>>,
    pub rings: Mutex<Vec<(String, String)>>,
    pub ready: Mutex<bool>,
}

impl FakeAlarm {
    pub fn new(ready: bool) -> Self {
        Self {
            scheduled: Mutex::new(Vec::new()),
            rings: Mutex::new(Vec::new()),
            ready: Mutex::new(ready),
        }
    }
}

impl Alarm for FakeAlarm {
    fn schedule_phase_ends(&self, ends_at_ms: &[i64]) {
        *self.scheduled.lock().unwrap() = ends_at_ms.to_vec();
    }

    fn cancel_all(&self) {
        self.scheduled.lock().unwrap().clear();
    }

    fn ring_and_notify(&self, title: &str, body: &str) {
        self.rings
            .lock()
            .unwrap()
            .push((title.to_string(), body.to_string()));
    }

    fn is_ready(&self) -> bool {
        *self.ready.lock().unwrap()
    }
}

pub trait Secrets: Send + Sync {
    fn get_secret(&self, name: &str) -> AppResult<Option<Vec<u8>>>;
    fn set_secret(&self, name: &str, value: &[u8]) -> AppResult<()>;
    fn delete_secret(&self, name: &str) -> AppResult<()>;
}

#[derive(Default)]
pub struct FakeSecrets {
    store: Mutex<HashMap<String, Vec<u8>>>,
}

impl Secrets for FakeSecrets {
    fn get_secret(&self, name: &str) -> AppResult<Option<Vec<u8>>> {
        Ok(self.store.lock().unwrap().get(name).cloned())
    }

    fn set_secret(&self, name: &str, value: &[u8]) -> AppResult<()> {
        self.store
            .lock()
            .unwrap()
            .insert(name.to_string(), value.to_vec());
        Ok(())
    }

    fn delete_secret(&self, name: &str) -> AppResult<()> {
        self.store.lock().unwrap().remove(name);
        Ok(())
    }
}

/// 8-bit grayscale pixels, row by row.
#[derive(Debug, Clone)]
pub struct GrayImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// The answer to an HTTPS request.
pub struct WebResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

pub type WebFuture<'a> = Pin<Box<dyn Future<Output = AppResult<WebResponse>> + Send + 'a>>;

/// HTTPS to the fixed AI provider hosts. Header values may hold an API key: an implementation
/// never logs them and never follows a redirect.
pub trait Web: Send + Sync {
    fn post_json<'a>(
        &'a self,
        url: &'a str,
        headers: &'a [(&'static str, Zeroizing<String>)],
        body: Vec<u8>,
    ) -> WebFuture<'a>;
}

pub struct NoWeb;

impl Web for NoWeb {
    fn post_json<'a>(
        &'a self,
        _url: &'a str,
        _headers: &'a [(&'static str, Zeroizing<String>)],
        _body: Vec<u8>,
    ) -> WebFuture<'a> {
        Box::pin(async {
            Err(AppError::network("Bản cài này không gọi được mạng", "web_unavailable"))
        })
    }
}

/// Records requests and answers them from a queue, for tests.
#[derive(Default)]
pub struct FakeWeb {
    pub requests: Mutex<Vec<(String, Vec<(String, String)>, Vec<u8>)>>,
    pub replies: Mutex<std::collections::VecDeque<AppResult<WebResponse>>>,
}

impl FakeWeb {
    pub fn reply(&self, status: u16, body: impl Into<Vec<u8>>) {
        self.replies.lock().unwrap().push_back(Ok(WebResponse { status, body: body.into() }));
    }
}

impl Web for FakeWeb {
    fn post_json<'a>(
        &'a self,
        url: &'a str,
        headers: &'a [(&'static str, Zeroizing<String>)],
        body: Vec<u8>,
    ) -> WebFuture<'a> {
        let heads = headers.iter().map(|(k, v)| ((*k).to_string(), v.to_string())).collect();
        self.requests.lock().unwrap().push((url.to_string(), heads, body));
        let next = self.replies.lock().unwrap().pop_front();
        Box::pin(async move {
            next.unwrap_or_else(|| Err(AppError::network("Không có mạng", "offline")))
        })
    }
}

pub type PipeFuture<'a, T> = Pin<Box<dyn Future<Output = AppResult<T>> + Send + 'a>>;

/// A line-by-line conversation with an AI program already installed on this computer.
/// Dropping it stops the program.
pub trait AgentPipe: Send {
    /// The empty folder the program was started in.
    fn folder(&self) -> &str;
    fn send<'a>(&'a mut self, line: String) -> PipeFuture<'a, ()>;
    /// The next line the program wrote, or None once it closed its output.
    /// Fails with `agent_timeout` after `wait_ms`.
    fn recv<'a>(&'a mut self, wait_ms: u64) -> PipeFuture<'a, Option<String>>;
}

/// Finds and starts AI programs the owner installed. Never downloads or installs anything.
pub trait Agents: Send + Sync {
    /// Whether this device can run local AI programs at all (laptop yes, phone no).
    fn available(&self) -> bool;
    /// Full path of the first of `names` installed here.
    fn locate(&self, names: &[&str]) -> Option<String>;
    /// Starts `program` in a new empty folder, with no window.
    fn start<'a>(&'a self, program: &'a str, args: &'a [String]) -> PipeFuture<'a, Box<dyn AgentPipe>>;
}

pub struct NoAgents;

impl Agents for NoAgents {
    fn available(&self) -> bool {
        false
    }

    fn locate(&self, _names: &[&str]) -> Option<String> {
        None
    }

    fn start<'a>(&'a self, _program: &'a str, _args: &'a [String]) -> PipeFuture<'a, Box<dyn AgentPipe>> {
        Box::pin(async { Err(AppError::unsupported("Máy này không chạy được AI cài sẵn", "agents_unavailable")) })
    }
}

/// Programs that answer from a script, for tests. Each `start` takes the next script.
#[derive(Default)]
pub struct FakeAgents {
    pub installed: Mutex<HashMap<String, String>>,
    pub scripts: Mutex<std::collections::VecDeque<Vec<String>>>,
    /// Every start: program, args, and the lines sent to it.
    pub runs: Arc<Mutex<Vec<(String, Vec<String>, Vec<String>)>>>,
}

impl FakeAgents {
    pub fn install(&self, name: &str, path: &str) {
        self.installed.lock().unwrap().insert(name.to_string(), path.to_string());
    }

    pub fn script(&self, lines: &[&str]) {
        self.scripts.lock().unwrap().push_back(lines.iter().map(|l| l.to_string()).collect());
    }
}

struct FakePipe {
    lines: std::collections::VecDeque<String>,
    runs: Arc<Mutex<Vec<(String, Vec<String>, Vec<String>)>>>,
    index: usize,
}

impl AgentPipe for FakePipe {
    fn folder(&self) -> &str {
        "C:\\fake\\agent"
    }

    fn send<'a>(&'a mut self, line: String) -> PipeFuture<'a, ()> {
        self.runs.lock().unwrap()[self.index].2.push(line);
        Box::pin(async { Ok(()) })
    }

    fn recv<'a>(&'a mut self, _wait_ms: u64) -> PipeFuture<'a, Option<String>> {
        let next = self.lines.pop_front();
        Box::pin(async move { Ok(next) })
    }
}

impl Agents for FakeAgents {
    fn available(&self) -> bool {
        true
    }

    fn locate(&self, names: &[&str]) -> Option<String> {
        let installed = self.installed.lock().unwrap();
        names.iter().find_map(|n| installed.get(*n).cloned())
    }

    fn start<'a>(&'a self, program: &'a str, args: &'a [String]) -> PipeFuture<'a, Box<dyn AgentPipe>> {
        let lines = self.scripts.lock().unwrap().pop_front().unwrap_or_default();
        let index = {
            let mut runs = self.runs.lock().unwrap();
            runs.push((program.to_string(), args.to_vec(), Vec::new()));
            runs.len() - 1
        };
        let pipe = FakePipe { lines: lines.into(), runs: self.runs.clone(), index };
        Box::pin(async move { Ok(Box::new(pipe) as Box<dyn AgentPipe>) })
    }
}

/// One character with its box in pixels of the rendered page.
#[derive(Debug, Clone)]
pub struct PdfChar {
    pub ch: char,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

pub struct PdfPage {
    pub image: GrayImage,
    /// Empty for a scanned page, which only AI image reading can read.
    pub chars: Vec<PdfChar>,
}

pub trait Pdf: Send + Sync {
    fn pages(&self, bytes: &[u8]) -> AppResult<Vec<PdfPage>>;
}

pub struct UnavailablePdf;

impl Pdf for UnavailablePdf {
    fn pages(&self, _bytes: &[u8]) -> AppResult<Vec<PdfPage>> {
        Err(AppError::unsupported("Bản cài này chưa đọc được file PDF", "pdf_unavailable"))
    }
}

pub trait Files: Send + Sync {
    fn open_external_url(&self, url: &str) -> AppResult<()>;
    fn open_system_settings(&self, kind: &str) -> AppResult<()>;
}

#[derive(Default)]
pub struct FakeFiles {
    pub opened_urls: Mutex<Vec<String>>,
}

impl Files for FakeFiles {
    fn open_external_url(&self, url: &str) -> AppResult<()> {
        self.opened_urls.lock().unwrap().push(url.to_string());
        Ok(())
    }

    fn open_system_settings(&self, kind: &str) -> AppResult<()> {
        Err(AppError::unsupported(
            format!("Không hỗ trợ mở cài đặt '{kind}' trong môi trường kiểm thử"),
            "unsupported_settings",
        ))
    }
}

/// Called with the first 16 hex digits of a certificate fingerprint and where it was seen.
pub type PeerFound = Box<dyn Fn(String, Vec<std::net::SocketAddr>) + Send + Sync>;

/// Finds other devices on the local network. Nothing but the id and the port is announced.
pub trait Discovery: Send + Sync {
    fn start(&self, id: &str, port: u16, found: PeerFound) -> AppResult<()>;
    fn stop(&self);
    /// Addresses of this device on local networks.
    fn local_addresses(&self) -> Vec<std::net::IpAddr>;
}

pub struct NoopDiscovery;
impl Discovery for NoopDiscovery {
    fn start(&self, _id: &str, _port: u16, _found: PeerFound) -> AppResult<()> {
        Ok(())
    }

    fn stop(&self) {}

    fn local_addresses(&self) -> Vec<std::net::IpAddr> {
        vec![std::net::Ipv4Addr::LOCALHOST.into()]
    }
}

pub trait Qr: Send + Sync {
    fn render_svg(&self, payload: &str) -> AppResult<String>;
}

pub struct LocalQr;
impl Qr for LocalQr {
    fn render_svg(&self, payload: &str) -> AppResult<String> {
        // A screen has no dirt or folds: the lowest correction level gives the largest dots.
        let code = qrcode::QrCode::with_error_correction_level(payload.as_bytes(), qrcode::EcLevel::L)
            .map_err(|_| AppError::validation("Không thể tạo mã QR", "qr_encode_failed"))?;
        Ok(code.render::<qrcode::render::svg::Color>().build())
    }
}

pub trait EventSink: Send + Sync {
    fn emit(&self, event_name: &str, payload: serde_json::Value);
}

#[derive(Default)]
pub struct RecordingEventSink {
    pub events: Mutex<Vec<(String, serde_json::Value)>>,
}

impl EventSink for RecordingEventSink {
    fn emit(&self, event_name: &str, payload: serde_json::Value) {
        self.events
            .lock()
            .unwrap()
            .push((event_name.to_string(), payload));
    }
}

pub struct Platform {
    pub clock: Arc<dyn Clock>,
    pub random: Arc<dyn RandomSource>,
    pub alarm: Arc<dyn Alarm>,
    pub secrets: Arc<dyn Secrets>,
    pub web: Arc<dyn Web>,
    pub agents: Arc<dyn Agents>,
    pub pdf: Arc<dyn Pdf>,
    pub files: Arc<dyn Files>,
    pub discovery: Arc<dyn Discovery>,
    pub qr: Arc<dyn Qr>,
    pub events: Arc<dyn EventSink>,
    pub platform_name: &'static str,
}

impl Platform {
    pub fn fake_windows() -> (Self, Arc<FakeClock>, Arc<FakeAlarm>, Arc<FakeSecrets>, Arc<FakeFiles>, Arc<RecordingEventSink>) {
        let clock = Arc::new(FakeClock::spec_default());
        let random = Arc::new(FakeRandom::new(1));
        let alarm = Arc::new(FakeAlarm::new(true));
        let secrets = Arc::new(FakeSecrets::default());
        let files = Arc::new(FakeFiles::default());
        let events = Arc::new(RecordingEventSink::default());
        let plat = Self {
            clock: clock.clone(),
            random,
            alarm: alarm.clone(),
            secrets: secrets.clone(),
            web: Arc::new(NoWeb),
            agents: Arc::new(NoAgents),
            pdf: Arc::new(UnavailablePdf),
            files: files.clone(),
            discovery: Arc::new(NoopDiscovery),
            qr: Arc::new(LocalQr),
            events: events.clone(),
            platform_name: "windows",
        };
        (plat, clock, alarm, secrets, files, events)
    }
}
