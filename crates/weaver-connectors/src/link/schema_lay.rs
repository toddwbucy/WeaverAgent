//! **A schema that admin-con has judged** (`weaver-admin-operator-contract`
//! section 8.16; toddwbucy/WeaverWeb#571). The grammar is read once, where
//! the frame arrives, and an invoker takes no schema but one of these, so the
//! bytes that go to the service are the bytes that were judged.

use weaver_link::link::admin_service::{check_schema, sha256_hex};

/// A schema file with the version and the origin it is laid under.
///
/// **Its fields are private, so [`SchemaLay::judged`] is the one way to have
/// one**, and no caller can hand an invoker a schema that nobody judged:
///
/// ```compile_fail,E0451
/// let unjudged = weaver_connectors::link::schema_lay::SchemaLay {
///     sha256: String::new(),
///     version: 1,
///     origin: "file".to_owned(),
///     bytes: Vec::new(),
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaLay {
    sha256: String,
    version: u64,
    origin: String,
    bytes: Vec<u8>,
}

impl SchemaLay {
    /// The one way to have one: `bytes` are those `sha256` names, and the file,
    /// its version and its origin hold the contract's rules. The first sentence
    /// that fails.
    pub fn judged(
        sha256: String,
        version: u64,
        origin: String,
        bytes: Vec<u8>,
    ) -> Result<Self, String> {
        if sha256_hex(&bytes) != sha256 {
            return Err("its bytes are not the digest it names".to_owned());
        }
        check_schema(&bytes, version, &origin)?;
        Ok(Self {
            sha256,
            version,
            origin,
            bytes,
        })
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
