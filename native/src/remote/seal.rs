//! Each relay socket negotiates fresh P-256 keys. The two public keys bind
//! the channel, the human comparison code and both reconnect proofs. Trust
//! in the origin delivering the browser code remains necessary.
//! After the two raw SEC1 public keys, only AES-GCM(kind || payload) frames
//! are allowed. The directional counters start at one. Any error is fatal.
use axum::extract::ws::Message;
use ring::{
    aead::{self, Aad, BoundKey, Nonce, NonceSequence, OpeningKey, SealingKey, UnboundKey},
    agreement::{self, EphemeralPrivateKey, UnparsedPublicKey, ECDH_P256},
    digest,
    error::Unspecified,
    hkdf, hmac,
    rand::SystemRandom,
};
use uuid::Uuid;

const TEXT: u8 = 1;
const PCM: u8 = 2;

pub(super) struct Exchange {
    private: EphemeralPrivateKey,
    public: agreement::PublicKey,
}

impl Exchange {
    pub(super) fn public_key(&self) -> Vec<u8> {
        self.public.as_ref().to_vec()
    }

    pub(super) fn finish(self, client: &[u8]) -> Result<(Channel, String), ()> {
        if client.len() != 65 || client[0] != 4 || client == self.public.as_ref() {
            return Err(());
        }
        let transcript = [self.public.as_ref(), client].concat();
        let binding = digest::digest(&digest::SHA256, &transcript)
            .as_ref()
            .try_into()
            .map_err(|_| ())?;
        let peer = UnparsedPublicKey::new(&ECDH_P256, client);
        agreement::agree_ephemeral(self.private, &peer, |secret| {
            Channel::derive(secret, binding)
        })
        .map_err(|_| ())?
    }
}

// The original 128-bit UUID is exchanged only during the initial pairing.
// Subsequent connections prove possession without retransmitting the token.
fn proof(binding: &[u8; 32], original: Uuid, label: &[u8]) -> Uuid {
    let key = hmac::Key::new(hmac::HMAC_SHA256, original.as_bytes());
    let mut mac = hmac::Context::with_key(&key);
    mac.update(label);
    mac.update(binding);
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&mac.sign().as_ref()[..16]);
    uuid::Builder::from_random_bytes(bytes).into_uuid()
}

pub(super) fn resume_matches(binding: &[u8; 32], original: Uuid, supplied: Uuid) -> bool {
    proof(binding, original, b"MeetingCopilot/v2/client-proof") == supplied
}

pub(super) fn server_proof(binding: &[u8; 32], original: Uuid) -> Uuid {
    proof(binding, original, b"MeetingCopilot/v2/server-proof")
}

fn derive(prk: &hkdf::Prk, info: &[u8]) -> Result<UnboundKey, ()> {
    Ok(prk
        .expand(&[info], &aead::AES_256_GCM)
        .map_err(|_| ())?
        .into())
}

struct Counter(u32);

impl NonceSequence for Counter {
    fn advance(&mut self) -> Result<Nonce, Unspecified> {
        self.0 = self.0.checked_add(1).ok_or(Unspecified)?;
        let mut iv = [0; 12];
        iv[8..].copy_from_slice(&self.0.to_be_bytes());
        Ok(Nonce::assume_unique_for_key(iv))
    }
}

pub(super) struct Channel {
    binding: [u8; 32],
    rx: OpeningKey<Counter>,
    tx: SealingKey<Counter>,
}

impl Channel {
    pub(super) fn handshake() -> Result<Exchange, ()> {
        let private =
            EphemeralPrivateKey::generate(&ECDH_P256, &SystemRandom::new()).map_err(|_| ())?;
        let public = private.compute_public_key().map_err(|_| ())?;
        Ok(Exchange { private, public })
    }

    fn derive(secret: &[u8], binding: [u8; 32]) -> Result<(Self, String), ()> {
        let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, &binding).extract(secret);
        let mut output = [0; 32];
        prk.expand(&[b"MeetingCopilot/v2/code"], hkdf::HKDF_SHA256)
            .map_err(|_| ())?
            .fill(&mut output)
            .map_err(|_| ())?;
        let code = u64::from_be_bytes(output[..8].try_into().map_err(|_| ())?) % 1_000_000;
        let channel = Self {
            binding,
            rx: OpeningKey::new(derive(&prk, b"MeetingCopilot/v2/client")?, Counter(0)),
            tx: SealingKey::new(derive(&prk, b"MeetingCopilot/v2/server")?, Counter(0)),
        };
        Ok((channel, format!("{code:06}")))
    }

    pub(super) fn binding(&self) -> [u8; 32] {
        self.binding
    }

    pub(super) fn open(&mut self, frame: &[u8]) -> Result<Message, ()> {
        let mut buffer = frame.to_vec();
        let clear = self
            .rx
            .open_in_place(Aad::empty(), &mut buffer)
            .map_err(|_| ())?;
        match clear.split_first() {
            Some((&TEXT, body)) => Ok(Message::text(
                std::str::from_utf8(body).map_err(|_| ())?.to_owned(),
            )),
            Some((&PCM, body)) => Ok(Message::Binary(body.to_vec().into())),
            _ => Err(()),
        }
    }

    pub(super) fn text(&mut self, text: &str) -> Result<Message, ()> {
        let mut frame = Vec::with_capacity(1 + text.len() + aead::MAX_TAG_LEN);
        frame.push(TEXT);
        frame.extend_from_slice(text.as_bytes());
        self.tx
            .seal_in_place_append_tag(Aad::empty(), &mut frame)
            .map_err(|_| ())?;
        Ok(Message::Binary(frame.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    const PING: &str = "z_DFf7moD-AQH479AuTYimOMWutnxoTsXcXHe2sHAyk";
    const AUDIO: &str = "FQ3uxF1VW977GOmNSW_2ktr5HiW3Y2W7";
    const PONG: &str = "sZ-33KSErUBiOPLRadSDkL_PSSmtL9HsDYw7PIL597E";
    const STATE: &str = "46eRvLsKmFiWMdQYPVgRsHm0JcFN2mTDI2iUjTBc6mbvhl9K2Yl9BmOrFhVM8JPvjXkD9Q";

    fn fixture() -> Channel {
        let secret: [u8; 32] = std::array::from_fn(|i| i as u8);
        let (channel, code) =
            Channel::derive(&secret, std::array::from_fn(|i| i as u8 + 32)).unwrap();
        assert_eq!(code, "596816");
        channel
    }

    #[test]
    fn ephemeral_agreement_and_fresh_binding() {
        let server = Channel::handshake().unwrap();
        let client = Channel::handshake().unwrap();
        let raw = server.public_key();
        let peer = UnparsedPublicKey::new(&ECDH_P256, &raw);
        let pubkey = client.public_key();
        let (channel, code) = server.finish(&pubkey).unwrap();
        let binding = digest::digest(&digest::SHA256, &[raw.as_slice(), &pubkey].concat());
        assert_eq!(channel.binding().as_slice(), binding.as_ref());
        let expected = agreement::agree_ephemeral(client.private, &peer, |secret| {
            Channel::derive(secret, channel.binding()).unwrap().1
        })
        .unwrap();
        assert_eq!(code, expected);
        assert_eq!(code.len(), 6);
        assert_ne!(
            channel.binding(),
            Channel::handshake()
                .unwrap()
                .finish(&pubkey)
                .unwrap()
                .0
                .binding()
        );
    }

    #[test]
    fn rejects_bad_keys_and_reflection() {
        for key in [vec![], vec![4; 65], vec![2; 33], vec![0; 65]] {
            assert!(Channel::handshake().unwrap().finish(&key).is_err());
        }
        let server = Channel::handshake().unwrap();
        let key = server.public_key();
        assert!(server.finish(&key).is_err());
    }

    #[test]
    fn proofs_are_bound_to_role_and_connection() {
        let mut b = fixture().binding();
        let original = Uuid::from_u128(0xd6474dd5686c434ba2dff25a9efecec7);
        let client = Uuid::from_u128(0x1c6cc9277b4843059409b712fae42a34);
        let server = Uuid::from_u128(0x9fa6f815a622429eac0316bcf9e47a54);
        assert!(resume_matches(&b, original, client));
        assert_eq!(server_proof(&b, original), server);
        assert!(!resume_matches(&b, original, server));
        assert!(!resume_matches(&b, original, original));
        b[0] ^= 1;
        assert!(!resume_matches(&b, original, client));
        assert_ne!(server_proof(&b, original), server);
    }

    fn decode(s: &str) -> Vec<u8> {
        URL_SAFE_NO_PAD.decode(s).unwrap()
    }

    #[test]
    fn interop_for_json_and_pcm() {
        let mut channel = fixture();
        assert_eq!(
            channel.open(&decode(PING)).unwrap(),
            Message::text(r#"{"type":"ping"}"#)
        );
        assert_eq!(
            channel.text(r#"{"type":"pong"}"#).unwrap(),
            Message::Binary(decode(PONG).into())
        );
        assert_eq!(
            channel.open(&decode(AUDIO)).unwrap(),
            Message::Binary(b"MCR1\xff\x80\0".to_vec().into())
        );
        assert_eq!(
            channel
                .text(r#"{"type":"state","lines":["你好"]}"#)
                .unwrap(),
            Message::Binary(decode(STATE).into())
        );
    }

    #[test]
    fn rejects_tampering_replays_gaps_and_reflections() {
        assert!(fixture().open(&decode(AUDIO)).is_err());
        assert!(fixture().open(&decode(PONG)).is_err());
        let mut channel = fixture();
        assert!(channel.open(&decode(PING)).is_ok());
        assert!(channel.open(&decode(PING)).is_err());
        let mut frame = decode(PING);
        frame[0] ^= 1;
        assert!(fixture().open(&frame).is_err());
    }
    #[test]
    fn counter_never_wraps() {
        let mut counter = Counter(u32::MAX - 1);
        assert!(counter.advance().is_ok());
        assert!(counter.advance().is_err());
        assert!(counter.advance().is_err());
    }
}
