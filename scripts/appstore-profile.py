"""Decode public provisioning metadata; never read a private key."""
import hashlib
import json
import plistlib
import sys

profile = plistlib.loads(sys.stdin.buffer.read())
json.dump({
    "name": profile.get("Name"),
    "uuid": profile.get("UUID"),
    "team": profile.get("TeamIdentifier", []),
    "platform": profile.get("Platform", []),
    "expires": profile["ExpirationDate"].isoformat() + "Z",
    "devices": profile.get("ProvisionedDevices", []),
    "allDevices": profile.get("ProvisionsAllDevices", False),
    "entitlements": profile.get("Entitlements", {}),
    "certificates": [hashlib.sha1(cert).hexdigest().upper()
                     for cert in profile.get("DeveloperCertificates", [])],
}, sys.stdout)
