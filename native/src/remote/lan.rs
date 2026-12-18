//! Explicit LAN trial. Only the public certificate can be exported.
//! The issuer signs exactly one server key and is dropped before the UI returns.
use super::{egui, net};
use crate::{
    settings::{label, subtle},
    Palette,
};
use rcgen::{
    BasicConstraints, CertificateParams, CidrSubnet, DistinguishedName, DnType,
    ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, KeyPair, KeyUsagePurpose, NameConstraints,
};
use std::{
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::{Duration, Instant},
};
use time::OffsetDateTime;
use tokio_rustls::rustls;

pub(super) struct Trial {
    pub ip: Ipv4Addr,
    pub tls: Arc<rustls::ServerConfig>,
    pub expires: Instant,
    public: Vec<u8>,
    fingerprint: String,
}

impl Trial {
    fn create(ip: Ipv4Addr) -> Result<Self, ()> {
        if !ip.is_private() {
            return Err(());
        }
        let now = OffsetDateTime::now_utc();
        let expiry = now + time::Duration::hours(12);
        let mut ca = CertificateParams::default();
        ca.distinguished_name = DistinguishedName::new();
        ca.distinguished_name
            .push(DnType::CommonName, format!("MeetingCopilot trial {ip}"));
        ca.not_before = now - time::Duration::minutes(3);
        ca.not_after = expiry;
        ca.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        ca.key_usages = vec![KeyUsagePurpose::KeyCertSign];
        ca.name_constraints = Some(NameConstraints {
            permitted_subtrees: vec![GeneralSubtree::IpAddress(CidrSubnet::from_addr_prefix(
                IpAddr::V4(ip),
                32,
            ))],
            excluded_subtrees: vec![],
        });
        let signer = KeyPair::generate().map_err(|_| ())?;
        let issuer = ca.self_signed(&signer).map_err(|_| ())?;
        let mut leaf = CertificateParams::new(vec![ip.to_string()]).map_err(|_| ())?;
        leaf.use_authority_key_identifier_extension = true;
        leaf.distinguished_name = DistinguishedName::new();
        leaf.distinguished_name
            .push(DnType::CommonName, ip.to_string());
        leaf.not_before = now - time::Duration::minutes(3);
        leaf.not_after = expiry;
        leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        let key = KeyPair::generate().map_err(|_| ())?;
        let cert = leaf.signed_by(&key, &issuer, &signer).map_err(|_| ())?;
        drop(signer);
        let public = issuer.der().to_vec();
        let digest = ring::digest::digest(&ring::digest::SHA256, &public);
        let fingerprint = digest
            .as_ref()
            .chunks(2)
            .map(|x| format!("{:02X}{:02X}", x[0], x[1]))
            .collect::<Vec<_>>()
            .join(" ");
        let tls = net::build_tls(
            vec![cert.der().clone()],
            rustls::pki_types::PrivateKeyDer::Pkcs8(key.serialize_der().into()),
        )?;
        Ok(Self {
            ip,
            tls: Arc::new(tls),
            expires: Instant::now() + Duration::from_secs(12 * 3600),
            public,
            fingerprint,
        })
    }
    fn export(&self) {
        let public = self.public.clone();
        let name = format!("MeetingCopilot-{}.cer", &self.fingerprint[..4]);
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(name)
                .add_filter("Certificate", &["cer"])
                .save_file()
            {
                if std::fs::write(path, public).is_err() {
                    rfd::MessageDialog::new()
                        .set_title("MeetingCopilot")
                        .set_description("证书导出失败 · Failed to export certificate")
                        .show();
                }
            }
        });
    }
}

#[derive(Default)]
pub(crate) struct Lan {
    pub open: bool,
    addresses: Vec<(String, Ipv4Addr)>,
    pub(super) trial: Option<Trial>,
    failed: bool,
}

fn addresses() -> Vec<(String, Ipv4Addr)> {
    let mut items = Vec::new();
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        let IpAddr::V4(ip) = iface.ip() else { continue };
        if ip.is_private() {
            items.push((iface.name, ip));
        }
    }
    items.sort_by_key(|(name, ip)| {
        let name = name.to_ascii_lowercase();
        let priority = if ["wlan", "wi-fi", "en0", "无线"]
            .iter()
            .any(|n| name.contains(n))
        {
            0
        } else if [
            "veth",
            "vmware",
            "virtual",
            "vethernet",
            "bridge",
            "vpn",
            "utun",
            "wsl",
            "vmnet",
        ]
        .iter()
        .any(|n| name.contains(n))
        {
            2
        } else {
            1
        };
        (priority, *ip)
    });
    items
}
impl Lan {
    pub fn refresh(&mut self) {
        self.open = true;
        self.addresses = addresses();
        self.failed = false;
    }
    pub fn panel(&mut self, ui: &mut egui::Ui, p: Palette, en: bool) -> bool {
        let t = |zh, eng| label(en, zh, eng);
        if let Some(trial) = &self.trial {
            ui.label(format!(
                "{} · {}",
                trial.ip,
                t("临时证书", "Trial certificate")
            ));
            subtle(ui,p,t("只向自己的测试设备传送公开证书。核对指纹后手动信任，测试后移除。退出应用或 12 小时后失效。","Transfer the public certificate to your own test device. Verify its fingerprint before trusting it and remove it after testing. Valid until quit or 12 hours."));
            ui.collapsing("SHA-256", |ui| {
                ui.label(egui::RichText::new(&trial.fingerprint).monospace());
            });
            let mut pair = false;
            let mut forget = false;
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("导出证书", "Export certificate")).clicked() {
                    trial.export()
                }
                pair = ui.button(t("开启配对", "Pair")).clicked();
                forget = ui.button(t("作废", "Discard")).clicked();
            });
            if forget {
                self.trial = None;
                self.refresh();
            }
            return pair;
        }
        subtle(ui,p,t("选与手机同网的地址，生成本次专用的测试证书。不会自动安装或开放端口。","Choose the interface on your phone’s network. This creates a trial certificate without installing it or starting a listener."));
        for (name, ip) in &self.addresses {
            if ui.button(format!("{ip}   {name}")).clicked() {
                self.trial = Trial::create(*ip).ok();
                self.failed = self.trial.is_none();
            }
        }
        if self.failed {
            subtle(ui, p, t("无法生成证书", "Failed to create certificate"));
        }
        if ui.button(t("刷新网卡", "Refresh interfaces")).clicked() {
            self.refresh()
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConnection};
    fn handshake(trial: &Trial, name: &str, trust: bool) -> bool {
        let mut roots = RootCertStore::empty();
        if trust {
            roots.add(trial.public.clone().into()).unwrap();
        }
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let mut client =
            ClientConnection::new(Arc::new(config), name.to_owned().try_into().unwrap()).unwrap();
        let mut server = ServerConnection::new(trial.tls.clone()).unwrap();
        for _ in 0..8 {
            let mut wire = Vec::new();
            client.write_tls(&mut wire).unwrap();
            server.read_tls(&mut wire.as_slice()).unwrap();
            if server.process_new_packets().is_err() {
                return false;
            }
            wire.clear();
            server.write_tls(&mut wire).unwrap();
            client.read_tls(&mut wire.as_slice()).unwrap();
            if client.process_new_packets().is_err() {
                return false;
            }
            if !client.is_handshaking() && !server.is_handshaking() {
                return true;
            }
        }
        false
    }
    #[test]
    fn only_explicit_private_ip_and_trusted_certificate_work() {
        for bad in ["0.0.0.0", "127.0.0.1", "192.0.2.1", "169.254.10.12"] {
            assert!(Trial::create(bad.parse().unwrap()).is_err());
        }
        let t = Trial::create("192.168.1.22".parse().unwrap()).unwrap();
        assert!(handshake(&t, "192.168.1.22", true));
        assert!(!handshake(&t, "192.168.1.23", true));
        assert!(!handshake(&t, "192.168.1.22", false));
        let other = Trial::create(t.ip).unwrap();
        assert_ne!(t.public, other.public);
    }
}
