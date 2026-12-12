#!/bin/sh
# Network-free profile transitions with genuine Nix manifests. Run inside nixos/nix.
set -eu
export FURNISH_DATA_DIR=/tmp/managed FURNISH_POLICY_FILE=/tmp/managed.json
export NIX_CONFIG='experimental-features = nix-command flakes
sandbox = false
substituters ='
mkdir -p /tmp/approved/apps /tmp/source
cd /tmp/approved
git init -q
git config user.name t
git config user.email t@example.test
app() {
    cat >apps/tool.dsc.yaml <<YAML
resources:
  - name: Tool
    type: Furnish/Package
    properties: {name: demo, packageManager: nix$1}
YAML
    git add apps && git commit -qm app
}
pin() {
    cat >/tmp/source/flake.nix <<FLAKE
{outputs = {self}: {packages.x86_64-linux.demo = derivation {
  name="demo-1.0"; version="1.0"; system="x86_64-linux"; builder="$(which bash)";
  args=["-c" "$(which mkdir) -p \$out; echo $1 > \$out/payload; $2"];
};};}
FLAKE
    ref=path:$(nix store add-path /tmp/source)
    echo "{\"nix\":{\"deployment\":\"profile-only\",\"source\":\"$ref\",\"strict\":true}}" >"$FURNISH_POLICY_FILE"
}
profile=/nix/var/nix/profiles/furnish
pin one true
app ''
mkdir -p "$FURNISH_DATA_DIR"
echo '{"nix":{"deployment":"auto","strict":false}}' >"$FURNISH_DATA_DIR/settings.json"
furnish collection add /tmp/approved --name approved
nix registry add nixpkgs path:/nonexistent
furnish install --dry-run tool | grep -F "$ref#demo"
furnish install tool
test "$(cat "$profile/payload")" = one
echo '{"nix":{"strict":true,"source":"path:/nix/store/00000000000000000000000000000000-missing"}}' >"$FURNISH_POLICY_FILE"
if furnish install --dry-run tool; then exit 1; fi
test "$(cat "$profile/payload")" = one
pin broken false
if furnish install tool; then exit 1; fi
test "$(cat "$profile/payload")" = one
pin two true
furnish install tool
test "$(cat "$profile/payload")" = two
mkdir -p files/local
cp /tmp/source/flake.nix files/local
git add files
app ', flake: "files/local"'
furnish collection update approved
if furnish install tool; then exit 1; fi
app ', nixpkgs: "nixpkgs"'
furnish collection update approved
if furnish install tool; then exit 1; fi
app ", nixpkgs: \"$ref\", versions: ['>=2.0']"
furnish collection update approved
if furnish install tool; then exit 1; fi
test "$(cat "$profile/payload")" = two
app ", nixpkgs: \"$ref\""
furnish collection update approved
furnish uninstall tool
test ! -f "$profile/payload"
if echo '{"name":"test","packages":["hello"]}' | furnish nixos-resource set --what-if; then exit 1; fi
echo 'Managed profile OK'
