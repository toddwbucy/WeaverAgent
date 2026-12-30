//! **A server for a connector's tests, with certificates of its own**: one
//! connection over mutual TLS, the hello read and answered, and the rest left
//! to the test. It makes its authority here, in memory, so it needs nothing of
//! the console's. `client_tests` holds the console's own authority to the same
//! client, so the two cannot drift apart unseen.

use super::client::LinkConfig;
use super::frames::{FromClient, LineReader, Plane, ToClient};
use super::tls::{first_certificate, private_key, provider};
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

/// A client's certificate and its key, as the register hands them out.
pub struct FakeCredential {
    pub certificate_pem: String,
    pub key_pem: String,
}

/// **An authority in memory**, of the shape Spec 8.1 gives the console's: it
/// signs a server's certificate for one name, and a client's for an agent
/// and a plane.
pub struct FakeAuthority {
    key: KeyPair,
    certificate_pem: String,
    server_name: String,
}

impl FakeAuthority {
    pub fn new(server_name: &str) -> Self {
        let key = KeyPair::generate().unwrap();
        let certificate = Self::params().self_signed(&key).unwrap();
        Self {
            key,
            certificate_pem: certificate.pem(),
            server_name: server_name.into(),
        }
    }

    fn params() -> CertificateParams {
        let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
        params.distinguished_name = named(&[(DnType::CommonName, "a test's authority")]);
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
        params
    }

    fn sign(&self, params: CertificateParams, key: &impl rcgen::PublicKeyData) -> String {
        let own = Self::params();
        params
            .signed_by(key, &Issuer::from_params(&own, &self.key))
            .unwrap()
            .pem()
    }

    pub fn certificate_pem(&self) -> &str {
        &self.certificate_pem
    }

    pub fn mint_client(&self, agent: &str, plane: Plane) -> FakeCredential {
        let key = KeyPair::generate().unwrap();
        FakeCredential {
            certificate_pem: self.sign_client(agent, plane, &key),
            key_pem: key.serialize_pem(),
        }
    }

    /// A client's certificate over a key whose private half stays with the
    /// caller.
    pub fn sign_client(
        &self,
        agent: &str,
        plane: Plane,
        key: &impl rcgen::PublicKeyData,
    ) -> String {
        let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
        params.distinguished_name = named(&[
            (DnType::CommonName, agent),
            (DnType::OrganizationalUnitName, plane.as_str()),
        ]);
        params.is_ca = IsCa::ExplicitNoCa;
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        self.sign(params, key)
    }

    /// Mutual TLS: a certificate for the server's name, and a client's of this
    /// authority required.
    pub fn server_tls(&self) -> Arc<rustls::ServerConfig> {
        let key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(vec![self.server_name.clone()]).unwrap();
        params.distinguished_name = named(&[(DnType::CommonName, &self.server_name)]);
        params.is_ca = IsCa::ExplicitNoCa;
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        let certificate = self.sign(params, &key);
        let mut roots = rustls::RootCertStore::empty();
        roots
            .add(first_certificate(&self.certificate_pem).unwrap())
            .unwrap();
        let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(
            Arc::new(roots),
            provider(),
        )
        .build()
        .unwrap();
        let config = rustls::ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_client_cert_verifier(verifier)
            .with_single_cert(
                vec![first_certificate(&certificate).unwrap()],
                private_key(&key.serialize_pem()).unwrap(),
            )
            .unwrap();
        Arc::new(config)
    }
}

fn named(entries: &[(DnType, &str)]) -> DistinguishedName {
    let mut name = DistinguishedName::new();
    for (kind, value) in entries {
        name.push(kind.clone(), *value);
    }
    name
}

/// A fake server: its own authority's TLS, one connection, the hello read and
/// answered with the given cadence, and the rest left to the test.
pub struct FakeServer {
    pub authority: FakeAuthority,
    /// What it answers a dial with, its own authority's unless a test sets
    /// another.
    pub tls: Arc<rustls::ServerConfig>,
    pub listener: TcpListener,
}

pub type ServerStream = tokio_rustls::server::TlsStream<tokio::net::TcpStream>;

impl FakeServer {
    pub async fn start() -> Self {
        let authority = FakeAuthority::new("weaver-web");
        let tls = authority.server_tls();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        Self {
            authority,
            tls,
            listener,
        }
    }

    pub fn link(&self, plane: Plane) -> LinkConfig {
        let credential = self.authority.mint_client("karl", plane);
        LinkConfig {
            server: self.listener.local_addr().unwrap().to_string(),
            server_name: "weaver-web".into(),
            agent: "karl".into(),
            agent_id: "ag-0000000000000001".into(),
            plane,
            server_certificate: self.authority.certificate_pem().to_owned(),
            certificate: credential.certificate_pem,
            key_file: PathBuf::new(),
            key: credential.key_pem,
            local_address: None,
        }
    }

    /// Accept one connection, read its hello, answer it.
    pub async fn admit(
        &self,
        cadence_secs: u64,
    ) -> (
        LineReader<tokio::io::ReadHalf<ServerStream>>,
        tokio::io::WriteHalf<ServerStream>,
    ) {
        self.admit_with(cadence_secs, None).await
    }

    /// As `admit`, with the accepted socket's receive buffer set, so a
    /// slow reader stands for a slow link and the bytes the path holds are
    /// few.
    pub async fn admit_with(
        &self,
        cadence_secs: u64,
        receive_buffer: Option<usize>,
    ) -> (
        LineReader<tokio::io::ReadHalf<ServerStream>>,
        tokio::io::WriteHalf<ServerStream>,
    ) {
        self.admit_answering(cadence_secs, None, receive_buffer)
            .await
    }

    /// As `admit_answering`, the answer naming a server position and sent
    /// only after `delay`: a slow server's hello.
    pub async fn admit_late(
        &self,
        cadence_secs: u64,
        acknowledged: Option<super::frames::Position>,
        delay: Duration,
    ) -> (
        LineReader<tokio::io::ReadHalf<ServerStream>>,
        tokio::io::WriteHalf<ServerStream>,
    ) {
        let (_, reader, write) = self
            .admit_full(cadence_secs, None, None, acknowledged, delay)
            .await;
        (reader, write)
    }

    /// As `admit`, handing back the hello the connector sent.
    pub async fn admit_hello(
        &self,
        cadence_secs: u64,
    ) -> (
        FromClient,
        LineReader<tokio::io::ReadHalf<ServerStream>>,
        tokio::io::WriteHalf<ServerStream>,
    ) {
        self.admit_full(cadence_secs, None, None, None, Duration::ZERO)
            .await
    }

    /// As `admit_with`, naming the silence bound the answer carries, four
    /// cadences where none is given.
    pub async fn admit_answering(
        &self,
        cadence_secs: u64,
        silence_secs: Option<u64>,
        receive_buffer: Option<usize>,
    ) -> (
        LineReader<tokio::io::ReadHalf<ServerStream>>,
        tokio::io::WriteHalf<ServerStream>,
    ) {
        let (_, reader, write) = self
            .admit_full(
                cadence_secs,
                silence_secs,
                receive_buffer,
                None,
                Duration::ZERO,
            )
            .await;
        (reader, write)
    }

    async fn admit_full(
        &self,
        cadence_secs: u64,
        silence_secs: Option<u64>,
        receive_buffer: Option<usize>,
        acknowledged: Option<super::frames::Position>,
        delay: Duration,
    ) -> (
        FromClient,
        LineReader<tokio::io::ReadHalf<ServerStream>>,
        tokio::io::WriteHalf<ServerStream>,
    ) {
        let acceptor = tokio_rustls::TlsAcceptor::from(self.tls.clone());
        let (tcp, _) = self.listener.accept().await.unwrap();
        if let Some(bytes) = receive_buffer {
            use std::os::fd::AsRawFd;
            let value = bytes as libc::c_int;
            // SAFETY: a valid descriptor and a c_int option of its size.
            let set = unsafe {
                libc::setsockopt(
                    tcp.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_RCVBUF,
                    &value as *const libc::c_int as *const libc::c_void,
                    std::mem::size_of::<libc::c_int>() as libc::socklen_t,
                )
            };
            assert_eq!(set, 0, "SO_RCVBUF");
        }
        let stream = acceptor.accept(tcp).await.unwrap();
        let (read, mut write) = tokio::io::split(stream);
        let mut reader = LineReader::new(read);
        let hello = match reader.next().await {
            super::frames::Line::Frame(line) => {
                let hello = serde_json::from_str::<FromClient>(&line).unwrap();
                assert!(matches!(hello, FromClient::Hello { .. }));
                hello
            }
            other => panic!("expected the hello, got {other:?}"),
        };
        tokio::time::sleep(delay).await;
        let mut answer = serde_json::to_vec(&ToClient::HelloAnswer {
            cadence_secs,
            silence_secs: silence_secs.unwrap_or(cadence_secs.saturating_mul(4)),
            acknowledged,
        })
        .unwrap();
        answer.push(b'\n');
        write.write_all(&answer).await.unwrap();
        write.flush().await.unwrap();
        (hello, reader, write)
    }
}
