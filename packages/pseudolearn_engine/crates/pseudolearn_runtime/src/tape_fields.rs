use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::fmt;

#[derive(Clone, Debug)]
pub enum TapeLabel {
    Static(&'static str),
    Owned(Box<str>),
}

impl TapeLabel {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Static(text) => text,
            Self::Owned(text) => text,
        }
    }
}

impl PartialEq for TapeLabel {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for TapeLabel {}

impl PartialEq<str> for TapeLabel {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for TapeLabel {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl From<&'static str> for TapeLabel {
    fn from(text: &'static str) -> Self {
        Self::Static(text)
    }
}

impl From<String> for TapeLabel {
    fn from(text: String) -> Self {
        Self::Owned(text.into_boxed_str())
    }
}

impl Serialize for TapeLabel {
    fn serialize<Target: Serializer>(
        &self,
        serializer: Target,
    ) -> Result<Target::Ok, Target::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'input> Deserialize<'input> for TapeLabel {
    fn deserialize<Source: Deserializer<'input>>(
        deserializer: Source,
    ) -> Result<Self, Source::Error> {
        struct LabelVisitor;

        impl de::Visitor<'_> for LabelVisitor {
            type Value = TapeLabel;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a tape label string")
            }

            fn visit_str<Failure: de::Error>(self, text: &str) -> Result<Self::Value, Failure> {
                Ok(TapeLabel::Owned(text.into()))
            }

            fn visit_string<Failure: de::Error>(
                self,
                text: String,
            ) -> Result<Self::Value, Failure> {
                Ok(TapeLabel::Owned(text.into_boxed_str()))
            }
        }

        deserializer.deserialize_string(LabelVisitor)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TapeDigest {
    Sha256([u8; 32]),
    Text(Box<str>),
}

impl TapeDigest {
    pub fn from_sha256(bytes: [u8; 32]) -> Self {
        Self::Sha256(bytes)
    }

    pub fn from_text(text: &str) -> Self {
        match crate::hex_digits::decode_sha256_hex(text) {
            Some(bytes) => Self::Sha256(bytes),
            None => Self::Text(text.into()),
        }
    }

    pub fn to_hex_string(&self) -> String {
        match self {
            Self::Sha256(bytes) => crate::hex_digits::lowercase_hex(bytes),
            Self::Text(text) => text.to_string(),
        }
    }

    pub(crate) fn with_str<Output>(&self, consumer: impl FnOnce(&str) -> Output) -> Output {
        match self {
            Self::Sha256(bytes) => {
                let encoded = crate::hex_digits::encode_sha256_hex(bytes);
                let text = std::str::from_utf8(&encoded).unwrap_or("");
                consumer(text)
            }
            Self::Text(text) => consumer(text),
        }
    }
}

impl PartialEq<str> for TapeDigest {
    fn eq(&self, other: &str) -> bool {
        self.with_str(|text| text == other)
    }
}

impl PartialEq<&str> for TapeDigest {
    fn eq(&self, other: &&str) -> bool {
        self.with_str(|text| text == *other)
    }
}

impl From<&str> for TapeDigest {
    fn from(text: &str) -> Self {
        Self::from_text(text)
    }
}

impl From<String> for TapeDigest {
    fn from(text: String) -> Self {
        match crate::hex_digits::decode_sha256_hex(&text) {
            Some(bytes) => Self::Sha256(bytes),
            None => Self::Text(text.into_boxed_str()),
        }
    }
}

impl Serialize for TapeDigest {
    fn serialize<Target: Serializer>(
        &self,
        serializer: Target,
    ) -> Result<Target::Ok, Target::Error> {
        self.with_str(|text| serializer.serialize_str(text))
    }
}

impl<'input> Deserialize<'input> for TapeDigest {
    fn deserialize<Source: Deserializer<'input>>(
        deserializer: Source,
    ) -> Result<Self, Source::Error> {
        struct DigestVisitor;

        impl de::Visitor<'_> for DigestVisitor {
            type Value = TapeDigest;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a tape digest string")
            }

            fn visit_str<Failure: de::Error>(self, text: &str) -> Result<Self::Value, Failure> {
                Ok(TapeDigest::from_text(text))
            }

            fn visit_string<Failure: de::Error>(
                self,
                text: String,
            ) -> Result<Self::Value, Failure> {
                Ok(TapeDigest::from(text))
            }
        }

        deserializer.deserialize_string(DigestVisitor)
    }
}
