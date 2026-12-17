//! Mutual TLS 1.3 with self-signed certificates that are trusted by fingerprint only.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{ring, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, DistinguishedName, Error, ServerConfig,
    SignatureScheme,
};
use sha2::{Digest, Sha256};

use crate::crypto;
use crate::error::{AppError, AppResult};
use crate::platform::Secrets;

const SECRET_NAME: &str = "tls_key";

/// This device's certificate and private key, created once and kept in the OS key store.
pub struct Identity {
    cert: CertificateDer<'static>,
    key: Vec<u8>,
    pub fingerprint: String,
}

pub fn fingerprint(cert: &CertificateDer<'_>) -> String {
    crypto::hex(&Sha256::digest(cert.as_ref())).to_lowercase()
}

fn broken() -> AppError {
    AppError::network("Không tạo được kết nối an toàn", "tls_setup_failed")
}

/// `ring` builds without extra tools. It lacks post-quantum key exchange, which matters little
/// for traffic that never leaves the local network.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

impl Identity {
    pub fn load_or_create(secrets: &dyn Secrets) -> AppResult<Self> {
        if let Some(raw) = secrets.get_secret(SECRET_NAME)? {
            if let Some((cert, key)) = Self::unpack(&raw) {
                return Ok(Self::new(cert, key));
            }
        }
        let made = rcgen::generate_simple_self_signed(vec!["selfmanager.local".into()])
            .map_err(|_| broken())?;
        let cert = made.cert.der().to_vec();
        let key = made.signing_key.serialize_der();
        let mut raw = u32::try_from(cert.len()).map_err(|_| broken())?.to_be_bytes().to_vec();
        raw.extend(&cert);
        raw.extend(&key);
        secrets.set_secret(SECRET_NAME, &raw)?;
        Ok(Self::new(cert, key))
    }

    fn unpack(raw: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        let length = u32::from_be_bytes(raw.get(..4)?.try_into().ok()?) as usize;
        let cert = raw.get(4..4 + length)?.to_vec();
        let key = raw.get(4 + length..)?.to_vec();
        (!key.is_empty()).then_some((cert, key))
    }

    fn new(cert: Vec<u8>, key: Vec<u8>) -> Self {
        let cert = CertificateDer::from(cert);
        Self { fingerprint: fingerprint(&cert), cert, key }
    }

    fn private_key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone()))
    }

    /// Accepts any certificate whose key the client holds; the caller decides what that
    /// fingerprint may do.
    pub fn server_config(&self) -> AppResult<Arc<ServerConfig>> {
        let provider = provider();
        let config = ServerConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| broken())?
            .with_client_cert_verifier(Arc::new(AnyClient(provider)))
            .with_single_cert(vec![self.cert.clone()], self.private_key())
            .map_err(|_| broken())?;
        Ok(Arc::new(config))
    }

    /// Connects only to the device with this fingerprint.
    pub fn client_config(&self, expected: &str) -> AppResult<Arc<ClientConfig>> {
        let provider = provider();
        let verifier = Pinned { provider: provider.clone(), expected: expected.to_string() };
        let config = ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|_| broken())?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_client_auth_cert(vec![self.cert.clone()], self.private_key())
            .map_err(|_| broken())?;
        Ok(Arc::new(config))
    }
}

#[derive(Debug)]
struct Pinned {
    provider: Arc<CryptoProvider>,
    expected: String,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        if fingerprint(end_entity) == self.expected {
            return Ok(ServerCertVerified::assertion());
        }
        Err(Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure))
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General("TLS 1.3 only".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

#[derive(Debug)]
struct AnyClient(Arc<CryptoProvider>);

impl ClientCertVerifier for AnyClient {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General("TLS 1.3 only".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}
