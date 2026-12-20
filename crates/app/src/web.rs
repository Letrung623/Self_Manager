//! HTTPS client for AI image reading: only the fixed provider addresses, no redirects, and
//! nothing about a request is logged.

use std::time::Duration;

use self_manager_core::ai::providers::is_allowed_url;
use self_manager_core::error::AppError;
use self_manager_core::platform::{Web, WebFuture, WebResponse};
use zeroize::Zeroizing;

const MAX_ANSWER: usize = 2 * 1024 * 1024;

pub struct HttpsWeb {
    client: Option<reqwest::Client>,
}

impl HttpsWeb {
    pub fn new() -> Self {
        // Same reviewed crypto as device sync. Fails harmlessly if already installed.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let builder = reqwest::Client::builder();
        // Android has no Java-side verifier wired up, so check certificates against the
        // Mozilla root list built into the app. Windows uses the system's verifier.
        #[cfg(target_os = "android")]
        let builder = builder.use_preconfigured_tls(
            rustls::ClientConfig::builder()
                .with_root_certificates(rustls::RootCertStore {
                    roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
                })
                .with_no_client_auth(),
        );
        let client = builder
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(120))
            .build()
            .ok();
        Self { client }
    }
}

fn offline() -> AppError {
    AppError::network("Không kết nối được tới máy chủ AI. Kiểm tra mạng rồi thử lại.", "ai_offline")
}

impl Web for HttpsWeb {
    fn post_json<'a>(
        &'a self,
        url: &'a str,
        headers: &'a [(&'static str, Zeroizing<String>)],
        body: Vec<u8>,
    ) -> WebFuture<'a> {
        Box::pin(async move {
            if !is_allowed_url(url) {
                return Err(AppError::validation("Địa chỉ AI không được phép", "ai_host_not_allowed"));
            }
            let client = self.client.as_ref().ok_or_else(offline)?;
            let mut req = client.post(url).body(body);
            for (name, value) in headers {
                let mut value = reqwest::header::HeaderValue::from_str(value)
                    .map_err(|_| AppError::validation("Khóa API không hợp lệ", "invalid_api_key"))?;
                value.set_sensitive(true);
                req = req.header(*name, value);
            }
            // Errors from reqwest can name the URL but never the headers; still, say nothing.
            let res = req.send().await.map_err(|e| {
                if e.is_timeout() {
                    AppError::network("AI trả lời quá lâu, thử lại sau", "ai_timeout")
                } else {
                    offline()
                }
            })?;
            let status = res.status().as_u16();
            let bytes = res.bytes().await.map_err(|_| offline())?;
            if bytes.len() > MAX_ANSWER {
                return Err(AppError::network("Câu trả lời của AI quá dài", "ai_bad_answer"));
            }
            Ok(WebResponse { status, body: bytes.to_vec() })
        })
    }
}
