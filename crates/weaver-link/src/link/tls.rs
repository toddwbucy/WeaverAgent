//! **The TLS pieces both ends of the link use** (Spec 8): a certificate's
//! fingerprint, the client half's configuration, and the readers of a PEM.
//! The authority's own minting and signing are the server's
//! (`link::authority`).

use std::sync::Arc;

use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use sha2::{Digest, Sha256};

/// SHA-256 over a certificate's DER, as sixty-four hex digits.
pub fn fingerprint(der: &[u8]) -> String {
    format!("{:x}", Sha256::digest(der))
}

/// A connector's TLS configuration from the three PEMs its config carries:
/// the authority it pins, its own certificate and its own key. Used by this
/// crate's tests as the fake connectors, and by acts 3 and 4 as the
/// connectors' own.
pub fn client_tls(
    authority_pem: &str,
    certificate_pem: &str,
    key_pem: &str,
) -> anyhow::Result<Arc<rustls::ClientConfig>> {
    let provider = provider();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(first_certificate(authority_pem)?)?;
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_client_auth_cert(
            vec![first_certificate(certificate_pem)?],
            private_key(key_pem)?,
        )?;
    Ok(Arc::new(config))
}

pub fn first_certificate(pem: &str) -> anyhow::Result<CertificateDer<'static>> {
    rustls_pemfile::certs(&mut pem.as_bytes())
        .next()
        .ok_or_else(|| anyhow::anyhow!("no certificate in the PEM"))?
        .map_err(|e| anyhow::anyhow!("certificate PEM did not parse: {e}"))
}

pub fn private_key(pem: &str) -> anyhow::Result<PrivateKeyDer<'static>> {
    rustls_pemfile::private_key(&mut pem.as_bytes())
        .map_err(|e| anyhow::anyhow!("key PEM did not parse: {e}"))?
        .ok_or_else(|| anyhow::anyhow!("no private key in the PEM"))
}

pub fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}
