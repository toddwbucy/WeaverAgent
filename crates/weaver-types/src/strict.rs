//! **Strict reading of JSON**: an object with every member known and named once, and the
//! digest that such an object carries. The config, the replay stream and the
//! coordinator's reading of an open read by it.

use std::collections::BTreeSet;
use std::{fmt, str::FromStr};

use serde::de::{DeserializeOwned, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, de};

/// A structural contract violation, not a language-conformance verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidationError(pub &'static str);

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for ValidationError {}

/// Read the original JSON without constructing a Value or changing any raw spelling.
pub fn reject_duplicate_keys(json: &str) -> Result<(), serde_json::Error> {
    let mut deserializer = serde_json::Deserializer::from_str(json);
    UniqueJson::deserialize(&mut deserializer)?;
    deserializer.end()
}

/// Used for complete results as well as frames. RawValue fields retain their bytes.
pub fn decode_strict<T: DeserializeOwned>(json: &str) -> Result<T, serde_json::Error> {
    reject_duplicate_keys(json)?;
    serde_json::from_str(json)
}

/// Delegate a typed field map without accepting serde's struct-as-array form.
pub(crate) fn deserialize_object<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Object<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;
        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a JSON object")
        }
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
            T::deserialize(serde::de::value::MapAccessDeserializer::new(map))
        }
    }
    deserializer.deserialize_map(Object(std::marker::PhantomData))
}

// One field list defines the public carrier and its private closed map decoder.
// The private helper cannot expose a second public deserialization entry point.
macro_rules! closed_object {
    (@attributes [$($public:tt)*] [$($decoder:tt)*]
        #[serde(rename_all = $rename:literal)] $($rest:tt)*) => {
        $crate::strict::closed_object! {
            @attributes [$($public)* #[serde(rename_all = $rename)]]
            [$($decoder)* #[serde(rename_all = $rename)]] $($rest)*
        }
    };
    (@attributes [$($public:tt)*] [$($decoder:tt)*]
        #[serde($($unsupported:tt)*)] $($rest:tt)*) => {
        compile_error!("closed_object supports only rename_all as a container serde attribute");
    };
    (@attributes [$($public:tt)*] [$($decoder:tt)*]
        #[$attribute:meta] $($rest:tt)*) => {
        $crate::strict::closed_object! {
            @attributes [$($public)* #[$attribute]] [$($decoder)*] $($rest)*
        }
    };
    (@attributes [$($public:tt)*] [$($decoder:tt)*]
        @struct $visibility:vis struct $name:ident {
            $($(#[$field_attribute:meta])* $field_visibility:vis $field:ident: $kind:ty),* $(,)?
        }) => {
        $($public)*
        $visibility struct $name {
            $($(#[$field_attribute])* $field_visibility $field: $kind,)*
        }
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields)]
                $($decoder)*
                struct Fields {
                    $($(#[$field_attribute])* $field: $kind,)*
                }
                let Fields { $($field,)* } =
                    $crate::strict::deserialize_object(deserializer)?;
                Ok(Self { $($field,)* })
            }
        }
    };
    ($(#[$($attribute:tt)*])* $visibility:vis struct $name:ident {
        $($(#[$field_attribute:meta])* $field_visibility:vis $field:ident: $kind:ty),* $(,)?
    }) => {
        $crate::strict::closed_object! {
            @attributes [] [] $(#[$($attribute)*])* @struct $visibility struct $name {
                $($(#[$field_attribute])* $field_visibility $field: $kind,)*
            }
        }
    };
}
pub(crate) use closed_object;

struct UniqueJson;

impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct UniqueVisitor;
        impl<'de> Visitor<'de> for UniqueVisitor {
            type Value = UniqueJson;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("JSON with unique object keys")
            }
            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Self::Value, E> {
                Ok(UniqueJson)
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Self::Value, E> {
                Ok(UniqueJson)
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Self::Value, E> {
                Ok(UniqueJson)
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Self::Value, E> {
                Ok(UniqueJson)
            }
            fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<Self::Value, E> {
                Ok(UniqueJson)
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(UniqueJson)
            }
            fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(UniqueJson)
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut sequence: A,
            ) -> Result<Self::Value, A::Error> {
                while sequence.next_element::<UniqueJson>()?.is_some() {}
                Ok(UniqueJson)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut keys = BTreeSet::new();
                while let Some(key) = map.next_key::<String>()? {
                    if !keys.insert(key) {
                        return Err(serde::de::Error::custom("duplicate JSON object key"));
                    }
                    map.next_value::<UniqueJson>()?;
                }
                Ok(UniqueJson)
            }
        }
        deserializer.deserialize_any(UniqueVisitor)
    }
}

/// A SHA-256 identity. Construction never normalizes an invalid spelling.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Digest(String);

impl Digest {
    pub fn new(value: impl Into<String>) -> Result<Self, ValidationError> {
        let value = value.into();
        if value.len() != 64
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(ValidationError(
                "digest must be exactly 64 lowercase hexadecimal bytes",
            ));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Digest {
    type Err = ValidationError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl<'de> Deserialize<'de> for Digest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(String::deserialize(deserializer)?).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests;
