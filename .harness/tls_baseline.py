"""Observe compatible TLS 1.3 key exchange and peer authentication."""
import argparse
import ipaddress
import json
import os
import re
import subprocess

HOSTNAME = "principles.me"
GROUPS = ("X25519", "X25519MLKEM768")


def observe(openssl, address, group):
    result = {"offered_group": group, "status": "FAIL"}
    try:
        handshake = subprocess.run(
            [
                openssl, "s_client", "-connect", address, "-servername", HOSTNAME,
                "-verify_hostname", HOSTNAME, "-verify_return_error", "-tls1_3",
                "-groups", group, "-brief",
            ],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            text=True, encoding="utf-8", errors="replace", timeout=12, check=False,
            env={**os.environ, "LC_ALL": "C"},
        )
    except FileNotFoundError:
        return {**result, "reason": "OpenSSL executable unavailable"}
    except (OSError, subprocess.TimeoutExpired):
        return {**result, "reason": "could not complete handshake probe"}

    if handshake.returncode or "Verification: OK" not in handshake.stdout.splitlines():
        return {**result, "reason": "handshake or peer verification failed"}

    def read_field(pattern):
        match = re.search(pattern, handshake.stdout, re.MULTILINE)
        return match.group(1) if match else None

    protocol = read_field(r"^Protocol version: (TLSv1[.]3)$")
    negotiated = read_field(r"^Negotiated TLS1[.]3 group: ([A-Za-z0-9_-]+)$")
    if negotiated is None:
        negotiated = read_field(r"^Peer Temp Key: ([A-Za-z0-9_-]+), [0-9]+ bits$")
    signature = read_field(r"^Signature type: ([A-Za-z0-9_-]+)$")
    if not (protocol and negotiated == group and signature):
        return {**result, "reason": "could not verify protocol, group and signature"}
    return {
        **result, "status": "PASS", "protocol": protocol,
        "negotiated_group": negotiated, "peer_signature": signature,
    }


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--openssl", default="openssl", help="OpenSSL 3.5+ executable")
    cli.add_argument("--origin", type=ipaddress.ip_address, help="optional public IP of the VPS origin")
    args = cli.parse_args()
    targets = {"client-to-edge": HOSTNAME + ":443"}
    if args.origin:
        if not args.origin.is_global or args.origin.is_multicast:
            cli.error("origin must be a public unicast IP")
        host = f"[{args.origin}]" if args.origin.version == 6 else str(args.origin)
        targets["direct-to-origin"] = host + ":443"

    report = {
        boundary: [observe(args.openssl, address, group) for group in GROUPS]
        for boundary, address in targets.items()
    }
    print(json.dumps(report, indent=2))
    return int(any(probe["status"] != "PASS" for probes in report.values() for probe in probes))


if __name__ == "__main__":
    raise SystemExit(main())
