"""Check the public IPA before advertising it to AltStore Classic."""
import hashlib
import json
import plistlib
import re
import sys
import zipfile
from pathlib import Path

release = json.loads(Path("release.json").read_text())
feed = Path("site/source.json")
source = json.loads(feed.read_text())
app = source["apps"][0]
old = app["versions"][0]
ipa = Path("RuForma-Studio.ipa")
asset, = [x for x in release["assets"] if x["name"] == ipa.name and x["state"] == "uploaded"]
tag = release["tag_name"]
assert re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag)
assert not release["draft"] and not release["prerelease"]
assert asset["browser_download_url"] == f"https://github.com/imnotnathan99-dev/RuForma-Studio/releases/download/{tag}/{ipa.name}"
digest = hashlib.sha256(ipa.read_bytes()).hexdigest()
assert asset["digest"] == "sha256:" + digest and asset["size"] == ipa.stat().st_size
assert [digest, ipa.name] in [line.split() for line in Path("SHA256SUMS.txt").read_text().splitlines()]
with zipfile.ZipFile(ipa) as z:
    assert z.testzip() is None
    root = "Payload/RuForma.app/"
    info = plistlib.loads(z.read(root + "Info.plist"))
    assert info["CFBundleIdentifier"] == app["bundleIdentifier"] == "app.real.studio"
    assert info["CFBundleShortVersionString"] == tag[1:]
    assert set(info["UIDeviceFamily"]) == {1,2}
    assert info["CFBundleExecutable"] == "RuForma"
    assert z.read(root + "RuForma")[:8] == bytes.fromhex("cffaedfe0c000001")
    assert not any("UsageDescription" in k for k in info), "Review new privacy permissions"
    assert not any(x.endswith((".appex/Info.plist","embedded.mobileprovision")) for x in z.namelist()), "Review new signing permissions"
build = str(info["CFBundleVersion"])
v = dict(version=tag[1:], buildVersion=build, date=release["published_at"], downloadURL=asset["browser_download_url"],size=asset["size"],minOSVersion=info["MinimumOSVersion"],sha256=digest)
print("Verified", app["bundleIdentifier"], v)
if v != old:
    assert int(build) > int(old["buildVersion"]), "Build number must increase"
    assert tuple(map(int,v["version"].split("."))) >= tuple(map(int,old["version"].split(".")))
    app["versions"] = [v] + app["versions"][:9]
    feed.write_text(json.dumps(source,indent=2)+"\n")
