import hashlib
import re
import sys
from pathlib import Path

release_tag = sys.argv[1]
binary_checksum = sys.argv[2]
pkgver = re.sub(r"^v([^-]+)-([^-]+)$", r"\1\2", release_tag)
print(pkgver)

source_dir = Path("/tmp/aur-repo")
# Keep this order aligned with PKGBUILD's source array so each hash checks its corresponding asset.
filenames = ("dist/arch/SnITCH.desktop", "images/icon.png")
checksums = [
    hashlib.sha256(Path(filename).read_bytes()).hexdigest()
    for filename in filenames
]
# add the checksum of the binary release to the front of the list so it checks the first source in PKGBUILD.
checksums.insert(0, binary_checksum)

# Start from the checked-in PKGBUILD template and render values for this release.
pkgbuild = Path(f"{source_dir}/PKGBUILD")
text = pkgbuild.read_text()
# Keep the package's AUR identity stable while updating its release version and source tag.
text, pkgname_replacements = re.subn(
    r"^pkgname=.*$",
    "pkgname=snitch-input-display",
    text,
    count=1,
    flags=re.MULTILINE,
)
text, pkgver_replacements = re.subn(
    r"^pkgver=.*$",
    f"pkgver={pkgver}",
    text,
    count=1,
    flags=re.MULTILINE,
)
text, tag_replacements = re.subn(
    r"^_tag=.*$",
    f'_tag="{release_tag}"',
    text,
    count=1,
    flags=re.MULTILINE,
)
# Replace all asset hashes together; makepkg checks them against the downloaded sources.
checksum_lines = "sha256sums=(\n" + "".join(
    f'  "{checksum}"\n' for checksum in checksums
) + ")"
text, replacements = re.subn(
    r"^sha256sums=\(.*?\)",
    checksum_lines,
    text,
    count=1,
    flags=re.MULTILINE | re.DOTALL,
)
# Fail rather than write a partially updated PKGBUILD if its expected fields have changed.
if (
    pkgname_replacements != 1
    or pkgver_replacements != 1
    or tag_replacements != 1
    or replacements != 1
):
    raise SystemExit("Could not render PKGBUILD metadata")
# Write only after every expected field has been rendered successfully.
pkgbuild.write_text(text)
