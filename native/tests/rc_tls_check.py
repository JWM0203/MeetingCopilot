"""Offline Remote Control TLS preflight. Requires Python 3.9+ and cryptography 42+.

Set MC_REMOTE_BIND, MC_REMOTE_CERT (leaf-first PEM) and MC_REMOTE_KEY
(unencrypted PEM) in the environment, then run this script without arguments.
"""

import os
import sys
import warnings
from datetime import datetime, timezone
from ipaddress import IPv4Address, IPv4Network
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import serialization as pem
from cryptography.x509.oid import ExtendedKeyUsageOID

# Match Ipv4Addr::is_private() in remote/net.rs. Python's is_private also
# includes documentation and link-local networks that the Rust host rejects.
LAN = tuple(
    IPv4Network(net) for net in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")
)


def read_local(name):
    value = os.environ[name]
    if value.startswith(("\\\\", "//")) or not Path(value).is_file():
        raise ValueError
    return Path(value).read_bytes()


def check():
    problem = "Set MC_REMOTE_BIND to an explicit private or loopback IPv4 address."
    try:
        ip = IPv4Address(os.environ["MC_REMOTE_BIND"])
        if not (ip.is_loopback or any(ip in net for net in LAN)):
            return problem

        problem = (
            "Check MC_REMOTE_CERT. Supply a readable leaf-first PEM certificate chain."
        )
        leaf = x509.load_pem_x509_certificates(read_local("MC_REMOTE_CERT"))[0]
        problem = (
            "The leaf certificate needs an exact IP subjectAltName for MC_REMOTE_BIND."
        )
        san = leaf.extensions.get_extension_for_class(x509.SubjectAlternativeName).value
        if ip not in san.get_values_for_type(x509.IPAddress):
            return problem
        now = datetime.now(timezone.utc)  # noqa: UP017 - also support Python 3.9 and 3.10.
        if now < leaf.not_valid_before_utc:
            return "The leaf certificate is not yet valid."
        if now > leaf.not_valid_after_utc:
            return "The leaf certificate has expired."
        problem = "The leaf certificate's extended key usage must allow server authentication."
        try:
            eku = leaf.extensions.get_extension_for_class(x509.ExtendedKeyUsage).value
        except x509.ExtensionNotFound:
            pass
        else:
            if ExtendedKeyUsageOID.SERVER_AUTH not in eku:
                return problem

        problem = "Check MC_REMOTE_KEY. Supply a readable unencrypted PEM private key."
        key = pem.load_pem_private_key(read_local("MC_REMOTE_KEY"), password=None)
        fmt = (pem.Encoding.DER, pem.PublicFormat.SubjectPublicKeyInfo)
        if key.public_key().public_bytes(*fmt) != leaf.public_key().public_bytes(*fmt):
            return "The private key does not match the leaf certificate."
    except Exception:  # noqa: BLE001 - parser and filesystem exceptions can reveal private data.
        return problem
    return None


if __name__ == "__main__":
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        error = check()
    if error:
        sys.exit("FAIL  " + error)
    print(
        "PASS  Leaf and key checks passed. Browser trust and network reachability are untested."
    )
